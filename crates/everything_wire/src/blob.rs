use std::str::FromStr;

use everything_blobs::{BlobId, InvalidBlobId};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A blob id in its wire representation.
///
/// Blob ids are transferred as exactly 64 lowercase hexadecimal characters, the
/// same form in which they appear in URLs. Deserialization is strict and
/// rejects uppercase letters, other lengths and non-hexadecimal characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JsonBlobId(BlobId);

/// The response body of a successful blob upload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsonBlobUploadResponse {
    /// The id that the server computed for the uploaded content.
    pub id: JsonBlobId,
}

/// The request body of a garbage collection run.
///
/// The field defaults to `true`, so an absent field or an empty JSON object
/// requests a dry run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonCollectGarbageRequest {
    /// Whether to report candidates without deleting them.
    #[serde(default = "dry_run_by_default")]
    pub dry_run: bool,
}

/// The result of a garbage collection run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonCollectGarbageResponse {
    /// Whether this run was a dry run.
    pub dry_run: bool,
    /// All unreferenced blobs that were old enough to collect.
    ///
    /// This includes the blobs that an applying run removed.
    pub candidates: Vec<JsonBlobId>,
    /// The blobs that were actually deleted. Empty in a dry run.
    pub removed: Vec<JsonBlobId>,
    /// The total size of the removed blobs in bytes. Zero in a dry run.
    pub bytes_freed: u64,
    /// Unreferenced blobs that are younger than the grace period.
    pub skipped_recent: Vec<JsonBlobId>,
}

/// The default of [`JsonCollectGarbageRequest::dry_run`].
fn dry_run_by_default() -> bool {
    true
}

impl JsonBlobId {
    /// Returns the blob id that this wire value denotes.
    #[must_use]
    pub fn inner(self) -> BlobId {
        self.0
    }
}

impl From<BlobId> for JsonBlobId {
    fn from(id: BlobId) -> Self {
        Self(id)
    }
}

impl From<JsonBlobId> for BlobId {
    fn from(id: JsonBlobId) -> Self {
        id.0
    }
}

impl FromStr for JsonBlobId {
    type Err = InvalidBlobId;

    fn from_str(string: &str) -> Result<Self, Self::Err> {
        BlobId::from_str(string).map(Self)
    }
}

impl std::fmt::Display for JsonBlobId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

impl Serialize for JsonBlobId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for JsonBlobId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let string = String::deserialize(deserializer)?;

        string.parse().map(Self).map_err(|error| {
            serde::de::Error::custom(format!("invalid blob id {string:?}: {error}"))
        })
    }
}
