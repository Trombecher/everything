use serde::{Deserialize, Serialize};

/// The request body of a request to add base knowledge.
///
/// The field defaults to `false`, so an absent field or an empty JSON object
/// adds the minimal base knowledge that is required for a valid knowledge base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonAddBaseKnowledgeRequest {
    /// Whether to add the base knowledge that also names every built-in atom.
    #[serde(default)]
    pub with_names: bool,
}
