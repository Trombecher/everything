//! Curated onboarding text for agents.
//!
//! The default output is a short card that fits into a context window. The
//! long-form documentation is embedded in the binary so that `agent-context`
//! works without a checkout of the documentation.

#[cfg(test)]
mod tests;

/// The short onboarding card.
const CARD: &str = include_str!("card.md");

/// The protocol guide.
const GUIDE: &str = include_str!("../../../../docs/agent/README.md");

/// The grammar card.
const GRAMMAR: &str = include_str!("../../../../docs/agent/grammar.md");

/// The computation guide.
const COMPUTATION: &str = include_str!("../../../../docs/agent/computation.md");

/// The normative Agent Text Format specification.
const SPEC: &str = include_str!("../../../../docs/spec/Agent Text Format.md");

/// The common models reference.
const MODELS: &str = include_str!("../../../../docs/public/5 - Common Models.md");

/// The topics accepted by [`render`].
pub const TOPICS: [&str; 5] = ["guide", "grammar", "computation", "spec", "models"];

/// An error returned while rendering agent context.
#[derive(Debug, thiserror::Error)]
pub enum ContextError {
    /// The requested topic is not known.
    #[error("unknown topic `{topic}`; valid topics are: {valid}")]
    UnknownTopic {
        /// The topic that was requested.
        topic: String,

        /// The comma-separated list of valid topics.
        valid: String,
    },
}

/// Renders the agent context.
///
/// The default is the short card. `full` concatenates every long-form topic
/// with a heading per section, and `topic` selects one topic. A topic wins over
/// `full`; the command line rejects the combination.
pub fn render(full: bool, topic: Option<&str>) -> Result<String, ContextError> {
    if let Some(topic) = topic {
        return topic_text(topic).map(str::to_owned);
    }

    if full {
        let mut rendered = String::new();

        for (title, body) in [
            ("Card", CARD),
            ("Guide", GUIDE),
            ("Grammar", GRAMMAR),
            ("Computation", COMPUTATION),
            ("Specification", SPEC),
            ("Common Models", MODELS),
        ] {
            push_section(&mut rendered, title, body);
        }

        return Ok(rendered);
    }

    Ok(CARD.to_owned())
}

/// Returns the text of one topic.
fn topic_text(topic: &str) -> Result<&'static str, ContextError> {
    match topic {
        "guide" => Ok(GUIDE),
        "grammar" => Ok(GRAMMAR),
        "computation" => Ok(COMPUTATION),
        "spec" => Ok(SPEC),
        "models" => Ok(MODELS),
        other => Err(ContextError::UnknownTopic {
            topic: other.to_owned(),
            valid: TOPICS.join(", "),
        }),
    }
}

/// Appends a titled section to `rendered`.
fn push_section(rendered: &mut String, title: &str, body: &str) {
    rendered.push_str("# ");
    rendered.push_str(title);
    rendered.push_str("\n\n");
    rendered.push_str(body.trim_end());
    rendered.push_str("\n\n");
}
