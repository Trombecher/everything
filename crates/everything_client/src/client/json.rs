//! The JSON representation of the API.

use everything_wire::{
    JsonChangeStatementsRequest, JsonConstructionValuesRequest, JsonEvaluateResponse,
    JsonIteratorPage, JsonIteratorRequest, JsonObject,
};

use super::{Error, EverythingClient};

/// The JSON representation of the knowledge server API.
///
/// Every request body is a JSON document and every response is read from the
/// `?format=json` variant of the endpoint.
pub struct JsonApi<'a> {
    pub(super) client: &'a EverythingClient,
}

impl JsonApi<'_> {
    /// Evaluates an object.
    pub async fn evaluate(&self, object: &JsonObject) -> Result<JsonEvaluateResponse, Error> {
        let request = self.post_json("evaluate?format=json", object);

        self.client.send_json(request).await
    }

    /// Returns the values of an object.
    pub async fn values_of(&self, object: &JsonObject) -> Result<Vec<JsonObject>, Error> {
        let request = self.post_json("valuesOf?format=json", object);

        self.client.send_json(request).await
    }

    /// Returns the construction values of a pair.
    pub async fn construction_values(
        &self,
        request: &JsonConstructionValuesRequest,
    ) -> Result<Vec<JsonObject>, Error> {
        let request = self.post_json("constructionValues?format=json", request);

        self.client.send_json(request).await
    }

    /// Applies a set of statement changes.
    pub async fn change_statements(
        &self,
        request: &JsonChangeStatementsRequest,
    ) -> Result<(), Error> {
        let request = self.post_json("changeStatements?format=json", request);

        self.client.send_empty(request).await
    }

    /// Returns the next page of a lazy set iterator.
    pub async fn iterator_values(
        &self,
        token: u64,
        skip: usize,
        limit: usize,
    ) -> Result<JsonIteratorPage, Error> {
        let request = self.post_json(
            "iteratorValues?format=json",
            &JsonIteratorRequest { token, skip, limit },
        );

        self.client.send_json(request).await
    }

    fn post_json<T: serde::Serialize>(&self, path: &str, body: &T) -> reqwest::RequestBuilder {
        self.client
            .http
            .post(self.client.endpoint(path))
            .timeout(self.client.timeout)
            .json(body)
    }
}
