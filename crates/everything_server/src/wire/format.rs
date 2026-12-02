use std::collections::HashMap;

use axum::{
    extract::{FromRequestParts, Query},
    http::{StatusCode, request::Parts},
};

/// The representation of object payloads in a request or response body.
///
/// The JSON representation is the default and is unchanged. The DSL
/// representation is the Agent Text Format: bodies are raw UTF-8 text and
/// transport metadata moves into headers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObjectFormat {
    /// The lossless JSON wire representation (`JsonObject`).
    #[default]
    Json,
    /// The Agent Text Format (`everything_dsl`).
    Dsl,
}

impl<S: Send + Sync> FromRequestParts<S> for ObjectFormat {
    type Rejection = (StatusCode, String);

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Query(query) = Query::<HashMap<String, String>>::from_request_parts(parts, state)
            .await
            .map_err(|_| (StatusCode::BAD_REQUEST, "invalid query string".to_owned()))?;

        match query.get("format").map(String::as_str) {
            None | Some("json") => Ok(Self::Json),
            Some("dsl") => Ok(Self::Dsl),
            Some(other) => Err((
                StatusCode::BAD_REQUEST,
                format!("unknown format `{other}`: expected `json` or `dsl`"),
            )),
        }
    }
}
