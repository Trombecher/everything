//! A client for the knowledge server HTTP API.
//!
//! The client wraps the endpoints under `/api/v1` and exposes them in two
//! representations: [`DslApi`] sends and receives the Agent Text format, while
//! [`JsonApi`] exchanges the lossless JSON representation.

#![forbid(unsafe_code)]

pub mod client;
pub mod context;

pub use client::{DslApi, Error, EverythingClient, JsonApi};
pub use everything_wire::*;
