//! The JSON wire representation of the knowledge server API.
//!
//! The types in this crate describe the request and response bodies that the
//! server and its clients exchange. They are independent of the web framework,
//! so both sides can share them.

#![forbid(unsafe_code)]

mod base;
mod blob;
mod change;
mod iterator;
mod object;
mod scalars;
mod validation;

#[cfg(test)]
mod tests;

pub use base::JsonAddBaseKnowledgeRequest;
pub use blob::{
    JsonBlobId, JsonBlobUploadResponse, JsonCollectGarbageRequest, JsonCollectGarbageResponse,
};
pub use change::JsonChangeStatementsRequest;
pub use iterator::{
    DslEvaluateResponse, DslIteratorPage, DslValues, JsonEvaluateResponse, JsonIteratorPage,
    JsonIteratorRequest, JsonIteratorToken,
};
pub use object::{JsonConstructionValuesRequest, JsonObject};
pub use scalars::{JsonAtom, JsonInteger};
pub use validation::{JsonValidationEvent, JsonValidationResponse};
