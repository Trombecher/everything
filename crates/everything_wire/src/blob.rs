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
