use serde::{Deserialize, Serialize};

use super::JsonObject;

/// The response of an evaluation.
///
/// Only the payload type differs per representation: the JSON form carries a
/// [`JsonObject`], the Agent Text form carries the printed object. The rest of
/// the shape is shared, so the two representations cannot drift apart.
///
/// If the evaluation result is a lazily computed set, the server stores a lazy
/// iterator for it and returns a token instead of materializing the whole set.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EvaluateResponse<T> {
    Object { object: T },
    Iterator { token: u64 },
}

/// The JSON representation of an evaluation response.
pub type JsonEvaluateResponse = EvaluateResponse<JsonObject>;

/// The Agent Text representation of an evaluation response.
pub type DslEvaluateResponse = EvaluateResponse<String>;

/// A request for the next page of a lazy set iterator.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonIteratorRequest {
    pub token: u64,

    /// The number of values to consume and discard before collecting values.
    #[serde(default)]
    pub skip: usize,

    /// The maximum number of values to return.
    pub limit: usize,
}

/// A page of values of a lazy set iterator.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonIteratorPage {
    pub objects: Vec<JsonObject>,

    /// Whether the iterator has no more values and was deleted on the server.
    pub exhausted: bool,
}

/// A page of values of a lazy set iterator in the Agent Text representation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DslIteratorPage {
    /// The page printed as a canonical set.
    pub objects: String,

    /// Whether the iterator has no more values and was deleted on the server.
    pub exhausted: bool,
}

/// A set of values in the Agent Text representation.
///
/// The JSON endpoints return a bare array, so there is no field name to mirror;
/// the field is named after the endpoint vocabulary instead.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DslValues {
    /// The values printed as a canonical set.
    pub values: String,
}

/// Identifies a lazy set iterator on the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonIteratorToken {
    pub token: u64,
}
