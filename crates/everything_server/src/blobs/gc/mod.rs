//! Garbage collection for the blob store.
//!
//! Garbage collection runs only on explicit request. It marks every blob that
//! is reachable from a statement and deletes the unmarked ones that are older
//! than [`BLOB_GARBAGE_GRACE_PERIOD`]. Freshly uploaded blobs are therefore kept
//! until their reference can be stored.
//!
//! Removal is permanent. The Explorer, not the server, owns trashing a blob if
//! it wants reversible removal.

use std::{
    collections::BTreeSet,
    io,
    sync::Arc,
    time::{Duration, SystemTime},
};

use axum::{Json, body::Bytes, extract::State, http::StatusCode};
use everything::{
    knowledge::Knowledge,
    model::{Atom, ByteComposite, Composite, CompositeApi, Object},
};
use everything_blobs::{BlobId, BlobStore, RemoveBlobMode};
use everything_wire::{JsonBlobId, JsonCollectGarbageRequest, JsonCollectGarbageResponse};
use fallible_iterator::FallibleIterator;

use crate::WebServerState;

#[cfg(test)]
mod tests;

/// How long an unreferenced blob is protected after its last modification.
///
/// An upload and the statement that refers to it are separate requests. The
/// grace period keeps a blob that has just been uploaded but is not referenced
/// yet from being collected in between.
pub const BLOB_GARBAGE_GRACE_PERIOD: Duration = Duration::from_secs(60 * 60);

/// Collects unreferenced blobs, or reports them in a dry run.
///
/// The request body is JSON. An empty body means `{}`, which is a dry run.
pub async fn collect_garbage(
    State(state): State<Arc<WebServerState>>,
    body: Bytes,
) -> Result<Json<JsonCollectGarbageResponse>, (StatusCode, String)> {
    let request = parse_request(&body)?;
    let store = state.blobs().await;
    let knowledge = state.knowledge().await;

    let response = tokio::task::spawn_blocking(move || {
        collect_garbage_blocking(&store, &knowledge, request.dry_run, SystemTime::now())
    })
    .await
    .map_err(|error| internal_error(format!("the garbage collection task failed: {error}")))?
    .map_err(|error| internal_error(format!("failed to collect garbage: {error}")))?;

    Ok(Json(response))
}

/// Parses the request body, treating an empty body as `{}`.
fn parse_request(body: &[u8]) -> Result<JsonCollectGarbageRequest, (StatusCode, String)> {
    if body.iter().all(u8::is_ascii_whitespace) {
        return serde_json::from_str("{}").map_err(invalid_json);
    }

    serde_json::from_slice(body).map_err(invalid_json)
}

fn invalid_json(error: serde_json::Error) -> (StatusCode, String) {
    (
        StatusCode::BAD_REQUEST,
        format!("invalid JSON body: {error}"),
    )
}

/// Marks referenced blobs and sweeps the rest.
fn collect_garbage_blocking(
    store: &BlobStore,
    knowledge: &Knowledge,
    dry_run: bool,
    now: SystemTime,
) -> Result<JsonCollectGarbageResponse, io::Error> {
    let marked = marked_blob_ids(knowledge);

    let mut stored = match store.blob_ids() {
        Ok(ids) => ids.collect::<Vec<_>>()?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    stored.sort_unstable();

    let cutoff = now.checked_sub(BLOB_GARBAGE_GRACE_PERIOD);
    let mut candidates = Vec::new();
    let mut removed = Vec::new();
    let mut skipped_recent = Vec::new();
    let mut bytes_freed = 0_u64;

    for id in stored {
        if marked.contains(&id) {
            continue;
        }

        // A cutoff that underflows means the clock is unusable. Treat every
        // unmarked blob as recent rather than deleting content by accident.
        let Some(cutoff) = cutoff else {
            skipped_recent.push(JsonBlobId::from(id));
            continue;
        };

        let modified = match store.last_modified(id) {
            Ok(modified) => modified,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };

        // A modified time in the future is as suspicious as a very young one.
        if modified >= cutoff {
            skipped_recent.push(JsonBlobId::from(id));
            continue;
        }

        candidates.push(JsonBlobId::from(id));

        if dry_run {
            continue;
        }

        // Read the size before removing the file.
        let size = store.size_of(id)?;
        store
            .remove_blob(id, RemoveBlobMode::DeletePermanently)
            .map_err(io::Error::other)?;
        removed.push(JsonBlobId::from(id));
        bytes_freed = bytes_freed.saturating_add(size);
    }

    candidates.sort_unstable();
    removed.sort_unstable();
    skipped_recent.sort_unstable();

    Ok(JsonCollectGarbageResponse {
        dry_run,
        candidates,
        removed,
        bytes_freed,
        skipped_recent,
    })
}

/// Returns every blob id reachable from a statement object.
///
/// A reference is a construction whose constructor is
/// [`Atom::BLOB_REFERENCE`] and whose value is a list of exactly 32 bytes. The
/// list is parsed strictly; malformed values are ignored. References may be
/// nested anywhere inside constructions and composites.
fn marked_blob_ids(knowledge: &Knowledge) -> BTreeSet<BlobId> {
    let mut marked = BTreeSet::new();

    for atom in knowledge.clone().known_atoms() {
        for object in knowledge.properties_of_atom(&atom) {
            mark_object(&object, knowledge, &mut marked);
        }
    }

    marked
}

/// Adds the blob ids referenced by `object` and its nested objects.
fn mark_object(object: &Object, knowledge: &Knowledge, marked: &mut BTreeSet<BlobId>) {
    match object {
        Object::Atom(_) => {}
        Object::Construction(construction) => {
            if let Object::Atom(Atom::BLOB_REFERENCE) = construction.constructor.as_ref()
                && let Some(id) = blob_id_from_value(&construction.value, knowledge)
            {
                marked.insert(id);
            }

            mark_object(&construction.constructor, knowledge, marked);
            mark_object(&construction.value, knowledge, marked);
        }
        Object::Composite(composite) => {
            for member in composite.clone() {
                mark_object(&member, knowledge, marked);
            }
        }
    }
}

/// Returns the blob id encoded by a reference value.
///
/// The value must be a list of exactly [`BlobId::LENGTH`] bytes. Canonical
/// bytes are recognized directly; other list shapes are walked through the
/// knowledge so that open lists work as well.
fn blob_id_from_value(value: &Object, knowledge: &Knowledge) -> Option<BlobId> {
    if let Object::Composite(Composite::Bytes(bytes)) = value {
        return <[u8; BlobId::LENGTH]>::try_from(bytes.as_slice())
            .ok()
            .map(BlobId);
    }

    let mut bytes = [0_u8; BlobId::LENGTH];
    let mut list = value.clone();

    for byte in &mut bytes {
        let Object::Composite(Composite::Byte(ByteComposite(item))) =
            unique_list_value(&list, Atom::LIST_ITEM, knowledge)?
        else {
            return None;
        };

        *byte = item;
        list = unique_list_value(&list, Atom::LIST_TAIL, knowledge)?;
    }

    // The tail after the 32nd byte must be the empty list; otherwise the value
    // has more than 32 bytes.
    match &list {
        Object::Composite(composite) if composite.size() == 0 => Some(BlobId(bytes)),
        _ => None,
    }
}

/// Returns the single value of the property `constructor` on `object`, if there
/// is exactly one.
fn unique_list_value(object: &Object, constructor: Atom, knowledge: &Knowledge) -> Option<Object> {
    let mut values = knowledge.query_construction_values(object, constructor.into())?;
    let value = values.next()?;

    if values.next().is_some() {
        return None;
    }

    Some(value)
}

fn internal_error(error: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}
