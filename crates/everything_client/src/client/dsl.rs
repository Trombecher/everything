//! The Agent Text representation of the API.

use everything_wire::{DslEvaluateResponse, DslIteratorPage, DslValues, JsonIteratorRequest};

use super::{Error, EverythingClient};

/// The Agent Text representation of the knowledge server API.
///
/// Every request body is sent as a plain text document and every response is
/// read from the `?format=dsl` variant of the endpoint.
pub struct DslApi<'a> {
    pub(super) client: &'a EverythingClient,
}

impl DslApi<'_> {
    /// Evaluates an Agent Text expression.
    pub async fn evaluate(&self, source: &str) -> Result<DslEvaluateResponse, Error> {
        let request = self.post_text("evaluate?format=dsl", source);

        self.client.send_json(request).await
    }

    /// Returns the values of an object given as Agent Text.
    pub async fn values_of(&self, object: &str) -> Result<DslValues, Error> {
        let request = self.post_text("valuesOf?format=dsl", object);

        self.client.send_json(request).await
    }

    /// Returns the construction values of a pair given as Agent Text.
    pub async fn construction_values(&self, pair: &str) -> Result<DslValues, Error> {
        let request = self.post_text("constructionValues?format=dsl", pair);

        self.client.send_json(request).await
    }

    /// Applies a knowledge document.
    pub async fn change_statements(&self, document: &str) -> Result<(), Error> {
        let request = self.post_text("changeStatements?format=dsl", document);

        self.client.send_empty(request).await
    }

    /// Returns the next page of a lazy set iterator.
    pub async fn iterator_values(
        &self,
        token: u64,
        skip: usize,
        limit: usize,
    ) -> Result<DslIteratorPage, Error> {
        let request = self
            .client
            .http
            .post(self.client.endpoint("iteratorValues?format=dsl"))
            .timeout(self.client.timeout)
            .json(&JsonIteratorRequest { token, skip, limit });

        self.client.send_json(request).await
    }

    fn post_text(&self, path: &str, body: &str) -> reqwest::RequestBuilder {
        self.client
            .http
            .post(self.client.endpoint(path))
            .timeout(self.client.timeout)
            .header(reqwest::header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(body.to_owned())
    }
}
