use super::{ContextError, TOPICS, render};

/// The subcommands that the card must name.
const SUBCOMMANDS: [&str; 10] = [
    "agent-context",
    "evaluate",
    "values-of",
    "construction-values",
    "change-statements",
    "iterator-values",
    "delete-iterator",
    "known-atoms",
    "serving-path",
    "validate",
];

#[test]
fn default_card_mentions_every_subcommand() {
    let card = render(false, None).unwrap();

    for subcommand in SUBCOMMANDS {
        assert!(
            card.contains(subcommand),
            "card does not mention {subcommand}"
        );
    }
}

#[test]
fn default_card_mentions_both_formats() {
    let card = render(false, None).unwrap();

    assert!(card.contains("--format dsl"));
    assert!(card.contains("--format json"));
}

#[test]
fn every_topic_renders_non_empty_text() {
    for topic in TOPICS {
        let text = render(false, Some(topic)).unwrap();

        assert!(!text.trim().is_empty(), "topic {topic} rendered no text");
    }
}

#[test]
fn full_is_longer_than_the_default_card() {
    let card = render(false, None).unwrap();
    let full = render(true, None).unwrap();

    assert!(full.len() > card.len());
    assert!(full.contains("# Everything Client: Agent Context Card"));
    for title in [
        "# Card",
        "# Guide",
        "# Grammar",
        "# Computation",
        "# Specification",
        "# Common Models",
    ] {
        assert!(full.contains(title), "full output misses {title}");
    }
}

#[test]
fn unknown_topic_lists_the_valid_topics() {
    let error = render(false, Some("nope")).unwrap_err();

    match error {
        ContextError::UnknownTopic { topic, valid } => {
            assert_eq!(topic, "nope");
            for known in TOPICS {
                assert!(valid.contains(known), "valid topics miss {known}");
            }
        }
    }
}
