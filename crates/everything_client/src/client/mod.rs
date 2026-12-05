//! The HTTP client and its representation-specific APIs.

mod dsl;
mod json;

#[cfg(test)]
mod tests;

use std::time::Duration;

use everything_wire::{
    JsonAtom, JsonBlobId, JsonBlobUploadResponse, JsonCollectGarbageRequest,
    JsonCollectGarbageResponse, JsonIteratorToken, JsonValidationEvent, JsonValidationResponse,
};
use reqwest::{RequestBuilder, Response, StatusCode, Url};
use serde::de::DeserializeOwned;

pub use dsl::DslApi;
pub use json::JsonApi;

/// The default request timeout.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);

/// An error returned by the client.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The base URL could not be parsed.
    #[error("invalid URL `{url}`: {message}")]
    InvalidUrl { url: String, message: String },

    /// The request could not be sent or its response could not be read.
    #[error("transport error: {0}")]
    Transport(#[from] reqwest::Error),

    /// The server responded with a non-success status.
    #[error("server returned {status}: {body}")]
    Status { status: StatusCode, body: String },

    /// A response body could not be decoded.
    #[error("failed to decode response: {0}")]
    Decode(#[from] serde_json::Error),

    /// The server violated the expected response protocol.
    #[error("protocol error: {0}")]
    Protocol(String),
}

/// A client for the knowledge server API.
///
/// The base URL may be an origin such as `http://localhost:8080`, the API root
/// `http://localhost:8080/api/v1`, or any base path that is prefixed to the API
/// routes.
pub struct EverythingClient {
    base_url: Url,
    /// The base URL without a trailing slash, used to build endpoint URLs.
    base: String,
    http: reqwest::Client,
    timeout: Duration,
}

impl EverythingClient {
    /// Creates a client for the server at `base_url`.
    pub fn new(base_url: impl AsRef<str>) -> Result<Self, Error> {
        let input = base_url.as_ref().trim();
        let trimmed = input.trim_end_matches('/');
        let without_api_root = trimmed.strip_suffix("/api/v1").unwrap_or(trimmed);

        let url = Url::parse(without_api_root).map_err(|error| Error::InvalidUrl {
            url: input.to_owned(),
            message: error.to_string(),
        })?;
        let base = url.as_str().trim_end_matches('/').to_owned();

        Ok(Self {
            base_url: url,
            base,
            http: reqwest::Client::new(),
            timeout: DEFAULT_TIMEOUT,
        })
    }

    /// Sets the timeout applied to every request.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Returns the normalized base URL.
    pub fn base_url(&self) -> &Url {
        &self.base_url
    }

    /// Returns the Agent Text representation of the API.
    pub fn dsl(&self) -> DslApi<'_> {
        DslApi { client: self }
    }

    /// Returns the JSON representation of the API.
    pub fn json(&self) -> JsonApi<'_> {
        JsonApi { client: self }
    }

    /// Returns all atoms known to the server.
    pub async fn known_atoms(&self) -> Result<Vec<JsonAtom>, Error> {
        let request = self
            .http
            .get(self.endpoint("knownAtoms"))
            .timeout(self.timeout);

        self.send_json(request).await
    }

    /// Deletes a lazy set iterator.
    pub async fn delete_iterator(&self, token: u64) -> Result<(), Error> {
        let request = self
            .http
            .post(self.endpoint("deleteIterator"))
            .timeout(self.timeout)
            .json(&JsonIteratorToken { token });

        self.send_empty(request).await
    }

    /// Returns the path of the knowledge base that the server is serving.
    pub async fn serving_path(&self) -> Result<String, Error> {
        let request = self
            .http
            .get(self.endpoint("servingPath"))
            .timeout(self.timeout);

        self.send_text(request).await
    }

    /// Uploads a blob and returns the id that the server computed.
    ///
    /// The id is the BLAKE3-256 hash of the content, so uploading the same
    /// bytes twice yields the same id.
    pub async fn put_blob(&self, bytes: Vec<u8>) -> Result<JsonBlobId, Error> {
        let request = self
            .http
            .post(self.endpoint("blobs"))
            .timeout(self.timeout)
            .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
            .body(bytes);
        let response: JsonBlobUploadResponse = self.send_json(request).await?;

        Ok(response.id)
    }

    /// Downloads a blob and returns its bytes.
    pub async fn get_blob(&self, id: JsonBlobId) -> Result<Vec<u8>, Error> {
        let request = self
            .http
            .get(self.endpoint(&format!("blobs/{id}")))
            .timeout(self.timeout);

        self.send_bytes(request).await
    }

    /// Returns the canonical URL of a blob.
    pub fn blob_url(&self, id: JsonBlobId) -> Url {
        self.endpoint(&format!("blobs/{id}"))
    }

    /// Returns the ids of all stored blobs, sorted by the server.
    pub async fn blob_ids(&self) -> Result<Vec<JsonBlobId>, Error> {
        let request = self.http.get(self.endpoint("blobs")).timeout(self.timeout);

        self.send_json(request).await
    }

    /// Collects unreferenced blobs, or reports them when `dry_run` is set.
    ///
    /// Removal is permanent. A dry run changes nothing.
    pub async fn collect_garbage(
        &self,
        dry_run: bool,
    ) -> Result<JsonCollectGarbageResponse, Error> {
        let request = self
            .http
            .post(self.endpoint("collectGarbage"))
            .timeout(self.timeout)
            .json(&JsonCollectGarbageRequest { dry_run });

        self.send_json(request).await
    }

    /// Validates the complete knowledge and reports progress.
    ///
    /// `on_progress` is called for every progress event with the number of
    /// validated statements and the total number of statements.
    pub async fn validate(
        &self,
        mut on_progress: impl FnMut(u64, u64),
    ) -> Result<JsonValidationResponse, Error> {
        let request = self
            .http
            .post(self.endpoint("validate"))
            .timeout(self.timeout);
        let response = request.send().await.map_err(Error::Transport)?;
        let mut response = Self::ensure_success(response).await?;

        let mut stream = ValidationStream::default();
        let mut finished = None;

        while let Some(chunk) = response.chunk().await.map_err(Error::Transport)? {
            let events = stream.push(&chunk)?;
            apply_validation_events(events, &mut finished, &mut on_progress);
        }

        let events = stream.finish()?;
        apply_validation_events(events, &mut finished, &mut on_progress);

        require_finished(finished)
    }

    /// Builds the URL of an endpoint below the `/api/v1` root.
    fn endpoint(&self, path: &str) -> Url {
        Url::parse(&format!("{}/api/v1/{path}", self.base))
            .expect("an endpoint built from a valid base URL is valid")
    }

    /// Sends a request and decodes its JSON body.
    async fn send_json<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T, Error> {
        let response = request.send().await.map_err(Error::Transport)?;
        let response = Self::ensure_success(response).await?;
        let body = response.bytes().await.map_err(Error::Transport)?;

        serde_json::from_slice(&body).map_err(Error::Decode)
    }

    /// Sends a request and returns its body as text.
    async fn send_text(&self, request: RequestBuilder) -> Result<String, Error> {
        let response = request.send().await.map_err(Error::Transport)?;
        let response = Self::ensure_success(response).await?;

        response.text().await.map_err(Error::Transport)
    }

    /// Sends a request and returns its body as bytes.
    async fn send_bytes(&self, request: RequestBuilder) -> Result<Vec<u8>, Error> {
        let response = request.send().await.map_err(Error::Transport)?;
        let response = Self::ensure_success(response).await?;

        Ok(response.bytes().await.map_err(Error::Transport)?.to_vec())
    }

    /// Sends a request that has no response body.
    async fn send_empty(&self, request: RequestBuilder) -> Result<(), Error> {
        let response = request.send().await.map_err(Error::Transport)?;

        Self::ensure_success(response).await?;

        Ok(())
    }

    /// Returns a successful response, or reads a non-success body into an error.
    async fn ensure_success(response: Response) -> Result<Response, Error> {
        if response.status().is_success() {
            return Ok(response);
        }

        let status = response.status();
        let body = response.text().await.map_err(Error::Transport)?;

        Err(Error::Status { status, body })
    }
}

/// Incrementally parses a stream of newline-delimited validation events.
#[derive(Debug, Default)]
struct ValidationStream {
    buffer: Vec<u8>,
}

impl ValidationStream {
    /// Appends a chunk and returns the events whose lines are complete.
    fn push(&mut self, chunk: &[u8]) -> Result<Vec<JsonValidationEvent>, Error> {
        self.buffer.extend_from_slice(chunk);

        let mut events = Vec::new();

        while let Some(line) = self.take_line() {
            if let Some(event) = parse_validation_line(&line)? {
                events.push(event);
            }
        }

        Ok(events)
    }

    /// Returns the event of a final line that has no trailing newline.
    fn finish(&mut self) -> Result<Vec<JsonValidationEvent>, Error> {
        if self.buffer.is_empty() {
            return Ok(Vec::new());
        }

        let mut line = std::mem::take(&mut self.buffer);
        strip_line_ending(&mut line);

        Ok(parse_validation_line(&line)?.into_iter().collect())
    }

    fn take_line(&mut self) -> Option<Vec<u8>> {
        let newline = self.buffer.iter().position(|&byte| byte == b'\n')?;
        let mut line = self.buffer.drain(..=newline).collect::<Vec<_>>();

        line.pop();
        strip_line_ending(&mut line);

        Some(line)
    }
}

/// Removes a trailing carriage return from a line.
fn strip_line_ending(line: &mut Vec<u8>) {
    if line.last() == Some(&b'\r') {
        line.pop();
    }
}

/// Parses one line, skipping blank lines.
fn parse_validation_line(line: &[u8]) -> Result<Option<JsonValidationEvent>, Error> {
    if line.is_empty() {
        return Ok(None);
    }

    serde_json::from_slice(line)
        .map(Some)
        .map_err(|error| Error::Protocol(format!("invalid validation event: {error}")))
}

/// Applies parsed events to the progress callback and the finished result.
fn apply_validation_events(
    events: Vec<JsonValidationEvent>,
    finished: &mut Option<JsonValidationResponse>,
    on_progress: &mut impl FnMut(u64, u64),
) {
    for event in events {
        match event {
            JsonValidationEvent::Progress { validated, total } => on_progress(validated, total),
            JsonValidationEvent::Finished { result } => *finished = Some(result),
        }
    }
}

/// Returns the finished validation result, or an error if the stream ended early.
fn require_finished(
    finished: Option<JsonValidationResponse>,
) -> Result<JsonValidationResponse, Error> {
    finished.ok_or_else(|| {
        Error::Protocol("the validation stream ended without a finished event".to_owned())
    })
}
