//! The blob endpoints.
//!
//! Uploads are streamed from the request body into the blocking
//! [`everything_blobs::BlobStore`], downloads are streamed out of it. Nothing is
//! buffered in memory as a whole.

use std::{
    io::{self, Read, SeekFrom},
    sync::Arc,
};

use axum::{
    Json,
    body::{Body, Bytes},
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header, response::Builder},
    response::Response,
};
use everything_blobs::{BlobId, BlobStore};
use everything_wire::JsonBlobId;
use fallible_iterator::FallibleIterator;
use serde::Serialize;
use tokio::{
    io::{AsyncReadExt, AsyncSeekExt},
    sync::mpsc,
};
use tokio_stream::StreamExt;
use tokio_util::io::ReaderStream;

use crate::WebServerState;

#[cfg(test)]
mod tests;

/// The number of body chunks that may wait between the HTTP stream and the
/// blocking writer.
const UPLOAD_CHANNEL_CAPACITY: usize = 8;

/// The body of a successful upload.
#[derive(Serialize)]
pub(crate) struct UploadBlobResponse {
    id: JsonBlobId,
}

/// Stores a blob from the raw request body.
///
/// The body is streamed: chunks are passed through a bounded channel to a
/// blocking task that hashes and writes them. An upload that exceeds the
/// configured maximum is rejected with `413` and stores nothing. The response
/// names the BLAKE3 hash of the content, so uploading the same bytes twice
/// yields the same id.
pub async fn upload_blob(
    State(state): State<Arc<WebServerState>>,
    body: Body,
) -> Result<(StatusCode, Json<UploadBlobResponse>), (StatusCode, String)> {
    let store = state.blobs().await;
    let max_blob_size = state.max_blob_size();
    let (sender, receiver) = mpsc::channel(UPLOAD_CHANNEL_CAPACITY);

    let upload = tokio::task::spawn_blocking(move || store.put(ChannelReader::new(receiver)));

    let mut stream = body.into_data_stream();
    let mut received = 0_u64;
    let mut rejection = None;

    while let Some(chunk) = stream.next().await {
        match chunk {
            Ok(bytes) => {
                received = received.saturating_add(bytes.len() as u64);

                if received > max_blob_size {
                    // Send an error instead of dropping the sender: `put` then
                    // unwinds through its error path and deletes the temporary
                    // file rather than storing a truncated blob.
                    let _ = sender
                        .send(UploadChunk::Failed(io::Error::other(
                            "the blob exceeded the size limit",
                        )))
                        .await;
                    rejection = Some(blob_too_large(max_blob_size));
                    break;
                }

                if sender.send(UploadChunk::Bytes(bytes)).await.is_err() {
                    // The writer has already failed and reports why below.
                    break;
                }
            }
            Err(error) => {
                let message = format!("failed to read the request body: {error}");
                let _ = sender
                    .send(UploadChunk::Failed(io::Error::other(message.clone())))
                    .await;
                rejection = Some((StatusCode::BAD_REQUEST, message));
                break;
            }
        }
    }

    // Only a body that ended cleanly is marked as complete. Without the marker
    // the reader treats a closed channel as an interruption, so a cancelled
    // request cannot store a truncated blob.
    if rejection.is_none() {
        let _ = sender.send(UploadChunk::End).await;
    }

    drop(sender);

    let result = upload
        .await
        .map_err(|error| internal_error(format!("the blob upload task failed: {error}")))?;

    if let Some(rejection) = rejection {
        return Err(rejection);
    }

    let id =
        result.map_err(|error| internal_error(format!("failed to store the blob: {error}")))?;

    Ok((
        StatusCode::CREATED,
        Json(UploadBlobResponse { id: id.into() }),
    ))
}

/// Streams the bytes of a blob.
///
/// Responses carry a quoted-hex `ETag`, `Cache-Control: immutable` and
/// `Accept-Ranges: bytes`, and support a single byte range.
pub async fn get_blob(
    State(state): State<Arc<WebServerState>>,
    Path(segment): Path<String>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    let id = parse_blob_id(&segment)?;
    let store = state.blobs().await;

    let (file, length) = tokio::task::spawn_blocking(move || {
        let file = store.open(id)?;
        let length = file.metadata()?.len();

        Ok::<_, io::Error>((file, length))
    })
    .await
    .map_err(|error| internal_error(format!("the blob read task failed: {error}")))?
    .map_err(open_error)?;

    match parse_range(range_header(&headers), length) {
        ByteRange::Unsatisfiable => Ok(cache_headers(
            Response::builder().status(StatusCode::RANGE_NOT_SATISFIABLE),
            id,
        )
        .header(header::CONTENT_RANGE, format!("bytes */{length}"))
        .body(Body::empty())
        .expect("the range error response is valid")),
        ByteRange::Full => {
            let body = Body::from_stream(ReaderStream::new(tokio::fs::File::from_std(file)));

            Ok(
                cache_headers(Response::builder().status(StatusCode::OK), id)
                    .header(header::CONTENT_LENGTH, length)
                    .body(body)
                    .expect("the blob response is valid"),
            )
        }
        ByteRange::Partial { start, end } => {
            let mut file = tokio::fs::File::from_std(file);

            file.seek(SeekFrom::Start(start))
                .await
                .map_err(|error| internal_error(format!("failed to seek in the blob: {error}")))?;

            let content_length = end - start + 1;
            let body = Body::from_stream(ReaderStream::new(file.take(content_length)));

            Ok(
                cache_headers(Response::builder().status(StatusCode::PARTIAL_CONTENT), id)
                    .header(
                        header::CONTENT_RANGE,
                        format!("bytes {start}-{end}/{length}"),
                    )
                    .header(header::CONTENT_LENGTH, content_length)
                    .body(body)
                    .expect("the blob range response is valid"),
            )
        }
    }
}

/// Reports the size of a blob without streaming it.
pub async fn head_blob(
    State(state): State<Arc<WebServerState>>,
    Path(segment): Path<String>,
) -> Result<Response, (StatusCode, String)> {
    let id = parse_blob_id(&segment)?;
    let store = state.blobs().await;

    let length = tokio::task::spawn_blocking(move || store.size_of(id))
        .await
        .map_err(|error| internal_error(format!("the blob read task failed: {error}")))?
        .map_err(open_error)?;

    Ok(
        cache_headers(Response::builder().status(StatusCode::OK), id)
            .header(header::CONTENT_LENGTH, length)
            .body(Body::empty())
            .expect("the blob head response is valid"),
    )
}

/// Lists the ids of all stored blobs.
///
/// A knowledge base without a blob store directory has no blobs.
pub async fn list_blobs(
    State(state): State<Arc<WebServerState>>,
) -> Result<Json<Vec<JsonBlobId>>, (StatusCode, String)> {
    let store = state.blobs().await;

    let ids = tokio::task::spawn_blocking(move || collect_ids(&store))
        .await
        .map_err(|error| internal_error(format!("the blob list task failed: {error}")))?
        .map_err(|error| internal_error(format!("failed to list blobs: {error}")))?;

    Ok(Json(ids))
}

/// Collects the stored ids, treating a missing store directory as empty.
fn collect_ids(store: &BlobStore) -> Result<Vec<JsonBlobId>, io::Error> {
    let ids = match store.blob_ids() {
        Ok(ids) => ids,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };

    let mut ids: Vec<JsonBlobId> = ids.map(|id| Ok(JsonBlobId::from(id))).collect()?;
    ids.sort();

    Ok(ids)
}

/// The value a successful GET or HEAD may cache forever.
fn cache_headers(builder: Builder, id: BlobId) -> Builder {
    builder
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::ETAG, format!("\"{id}\""))
        .header(header::CACHE_CONTROL, "immutable")
        .header(header::ACCEPT_RANGES, "bytes")
}

fn parse_blob_id(segment: &str) -> Result<BlobId, (StatusCode, String)> {
    segment
        .parse()
        .map_err(|error| (StatusCode::BAD_REQUEST, format!("invalid blob id: {error}")))
}

fn range_header(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
}

/// The effect of a `Range` request header on one blob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ByteRange {
    /// Serve the whole representation with `200 OK`.
    Full,
    /// Serve the inclusive `start`–`end` byte range with `206 Partial Content`.
    Partial { start: u64, end: u64 },
    /// The requested range cannot be satisfied, so answer `416`.
    Unsatisfiable,
}

/// Parses a single byte range.
///
/// Per RFC 7233 a malformed or multiple range is ignored, so the whole
/// representation is served. Syntactically valid ranges that lie beyond the
/// representation are unsatisfiable.
pub(crate) fn parse_range(range: Option<&str>, length: u64) -> ByteRange {
    let Some(range) = range else {
        return ByteRange::Full;
    };
    let Some(specification) = range.trim().strip_prefix("bytes=") else {
        return ByteRange::Full;
    };

    if specification.contains(',') {
        return ByteRange::Full;
    }

    let Some((start, end)) = specification.trim().split_once('-') else {
        return ByteRange::Full;
    };
    let (start, end) = (start.trim(), end.trim());

    // `bytes=-suffix`: the last `suffix` bytes.
    if start.is_empty() {
        let Ok(suffix) = end.parse::<u64>() else {
            return ByteRange::Full;
        };

        if suffix == 0 || length == 0 {
            return ByteRange::Unsatisfiable;
        }

        return ByteRange::Partial {
            start: length.saturating_sub(suffix),
            end: length - 1,
        };
    }

    let Ok(start) = start.parse::<u64>() else {
        return ByteRange::Full;
    };
    let end = if end.is_empty() {
        None
    } else {
        match end.parse::<u64>() {
            Ok(end) => Some(end),
            Err(_) => return ByteRange::Full,
        }
    };

    // An explicit last-byte-pos before the first-byte-pos is an invalid range.
    if end.is_some_and(|end| end < start) {
        return ByteRange::Full;
    }

    if start >= length {
        return ByteRange::Unsatisfiable;
    }

    let end = end.map_or(length - 1, |end| end.min(length - 1));

    ByteRange::Partial { start, end }
}

fn blob_too_large(max_blob_size: u64) -> (StatusCode, String) {
    (
        StatusCode::PAYLOAD_TOO_LARGE,
        format!("the blob exceeds the maximum size of {max_blob_size} bytes"),
    )
}

fn open_error(error: io::Error) -> (StatusCode, String) {
    if error.kind() == io::ErrorKind::NotFound {
        (StatusCode::NOT_FOUND, "blob not found".to_owned())
    } else {
        internal_error(format!("failed to open the blob: {error}"))
    }
}

fn internal_error(error: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}

/// One message from the async body stream to the blocking writer.
enum UploadChunk {
    /// The next part of the body.
    Bytes(Bytes),
    /// The body ended cleanly.
    End,
    /// The body failed or the upload must be aborted.
    Failed(io::Error),
}

/// Reads a request body from the bounded channel that bridges the async stream
/// to the blocking store.
struct ChannelReader {
    receiver: mpsc::Receiver<UploadChunk>,
    pending: Option<Bytes>,
}

impl ChannelReader {
    fn new(receiver: mpsc::Receiver<UploadChunk>) -> Self {
        Self {
            receiver,
            pending: None,
        }
    }
}

impl Read for ChannelReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }

        loop {
            if let Some(pending) = self.pending.take() {
                if pending.is_empty() {
                    continue;
                }

                let length = pending.len().min(buffer.len());
                buffer[..length].copy_from_slice(&pending[..length]);

                if length < pending.len() {
                    self.pending = Some(pending.slice(length..));
                }

                return Ok(length);
            }

            match self.receiver.blocking_recv() {
                Some(UploadChunk::Bytes(bytes)) => self.pending = Some(bytes),
                Some(UploadChunk::End) => return Ok(0),
                Some(UploadChunk::Failed(error)) => return Err(error),
                None => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "the upload was interrupted before the body ended",
                    ));
                }
            }
        }
    }
}
