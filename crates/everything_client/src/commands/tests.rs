use std::str::FromStr;

use clap::Parser;
use clap::error::ErrorKind;
use everything_client::{DslEvaluateResponse, DslIteratorPage, DslValues, JsonAtom, JsonBlobId};

use super::{
    DEFAULT_KNOWN_ATOMS_LIMIT, KnownAtomsOutput, MAX_ITERATOR_PAGES, ensure_page_capacity,
    format_atom_ids, format_blob_ids, format_evaluate, format_iterator_page, format_values,
    page_is_empty, resolve_input, select_known_atoms, truncate_atoms,
};
use crate::cli::{Cli, Command, Format, normalized_server};

#[test]
fn resolves_a_positional_input() {
    let text = resolve_input(Some("literal 1"), None, &mut &b"ignored"[..]).unwrap();

    assert_eq!(text, "literal 1");
}

#[test]
fn resolves_input_from_a_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("input.everything");
    std::fs::write(&path, "literal 2").unwrap();

    let text = resolve_input(None, Some(path.as_path()), &mut &b"ignored"[..]).unwrap();

    assert_eq!(text, "literal 2");
}

#[test]
fn reads_standard_input_without_a_positional_input() {
    let text = resolve_input(None, None, &mut &b"from stdin"[..]).unwrap();

    assert_eq!(text, "from stdin");
}

#[test]
fn a_dash_reads_standard_input() {
    let text = resolve_input(Some("-"), None, &mut &b"from stdin"[..]).unwrap();

    assert_eq!(text, "from stdin");
}

#[test]
fn file_and_positional_input_conflict() {
    let error = Cli::try_parse_from([
        "everything_client",
        "evaluate",
        "literal 1",
        "--file",
        "input.everything",
    ])
    .unwrap_err();

    assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
}

#[test]
fn formats_an_evaluated_object() {
    let response = DslEvaluateResponse::Object {
        object: "3".to_owned(),
    };

    assert_eq!(format_evaluate(&response), "3");
}

#[test]
fn formats_an_evaluated_iterator() {
    let response = DslEvaluateResponse::Iterator { token: 7 };

    assert_eq!(format_evaluate(&response), "iterator 7");
}

#[test]
fn formats_values() {
    let values = DslValues {
        values: "{42}".to_owned(),
    };

    assert_eq!(format_values(&values), "{42}");
}

#[test]
fn formats_an_iterator_page() {
    let page = DslIteratorPage {
        objects: "{1, 2}".to_owned(),
        exhausted: false,
    };

    assert_eq!(format_iterator_page(&page), "{1, 2}\nexhausted: false");
}

#[test]
fn detects_an_empty_iterator_page() {
    let empty = DslIteratorPage {
        objects: "⟨⟩".to_owned(),
        exhausted: false,
    };
    let non_empty = DslIteratorPage {
        objects: "{1}".to_owned(),
        exhausted: false,
    };

    assert!(page_is_empty(&empty));
    assert!(!page_is_empty(&non_empty));
}

#[test]
fn formats_atom_ids_one_per_line() {
    let atoms = [JsonAtom(1), JsonAtom(2)];

    assert_eq!(format_atom_ids(&atoms), "@1\n@2");
}

#[test]
fn formats_blob_ids_one_per_line() {
    let first = JsonBlobId::from_str(&"a".repeat(64)).unwrap();
    let second = JsonBlobId::from_str(&"b".repeat(64)).unwrap();

    assert_eq!(
        format_blob_ids(&[first, second]),
        format!("{first}\n{second}")
    );
}

#[test]
fn truncates_known_atoms_with_a_note() {
    let atoms = (1..=5).map(JsonAtom).collect::<Vec<_>>();

    let (shown, note) = truncate_atoms(&atoms, Some(3));

    assert_eq!(shown.len(), 3);
    assert_eq!(
        note.as_deref(),
        Some("note: showing first 3 atoms; pass --all for all")
    );
}

#[test]
fn keeps_all_known_atoms_without_a_limit() {
    let atoms = (1..=5).map(JsonAtom).collect::<Vec<_>>();

    let (shown, note) = truncate_atoms(&atoms, None);

    assert_eq!(shown.len(), 5);
    assert!(note.is_none());
}

#[test]
fn known_atoms_defaults_to_the_first_200() {
    let atoms = (1..=250).map(JsonAtom).collect::<Vec<_>>();

    let (rendered, note) = select_known_atoms(&atoms, Format::Dsl, false, None, false);

    match rendered {
        KnownAtomsOutput::Ids(shown) => assert_eq!(shown.len(), DEFAULT_KNOWN_ATOMS_LIMIT),
        other => panic!("expected id lines, got {other:?}"),
    }
    assert_eq!(
        note.as_deref(),
        Some("note: showing first 200 atoms; pass --all for all")
    );
}

#[test]
fn known_atoms_respects_an_explicit_limit() {
    let atoms = (1..=250).map(JsonAtom).collect::<Vec<_>>();

    let (rendered, note) = select_known_atoms(&atoms, Format::Dsl, false, Some(7), false);

    match rendered {
        KnownAtomsOutput::Ids(shown) => assert_eq!(shown.len(), 7),
        other => panic!("expected id lines, got {other:?}"),
    }
    assert!(note.is_some());
}

#[test]
fn known_atoms_all_disables_the_limit() {
    let atoms = (1..=250).map(JsonAtom).collect::<Vec<_>>();

    let (rendered, note) = select_known_atoms(&atoms, Format::Dsl, false, None, true);

    match rendered {
        KnownAtomsOutput::Ids(shown) => assert_eq!(shown.len(), 250),
        other => panic!("expected id lines, got {other:?}"),
    }
    assert!(note.is_none());
}

#[test]
fn known_atoms_json_mode_respects_the_limit() {
    let atoms = (1..=250).map(JsonAtom).collect::<Vec<_>>();

    let (rendered, note) = select_known_atoms(&atoms, Format::Json, false, Some(12), false);

    match rendered {
        KnownAtomsOutput::Json(shown) => assert_eq!(shown.len(), 12),
        other => panic!("expected a JSON array, got {other:?}"),
    }
    assert!(note.is_some());
}

#[test]
fn known_atoms_raw_in_json_mode_still_respects_the_limit() {
    let atoms = (1..=250).map(JsonAtom).collect::<Vec<_>>();

    let (rendered, _) = select_known_atoms(&atoms, Format::Json, true, Some(12), false);

    match rendered {
        KnownAtomsOutput::Json(shown) => assert_eq!(shown.len(), 12),
        other => panic!("expected a JSON array, got {other:?}"),
    }
}

#[test]
fn known_atoms_raw_in_dsl_mode_ignores_the_limit() {
    let atoms = (1..=250).map(JsonAtom).collect::<Vec<_>>();

    let (rendered, note) = select_known_atoms(&atoms, Format::Dsl, true, Some(12), false);

    match rendered {
        KnownAtomsOutput::Json(shown) => assert_eq!(shown.len(), 250),
        other => panic!("expected a JSON array, got {other:?}"),
    }
    assert!(note.is_none());
}

#[test]
fn iterator_page_cap_is_enforced() {
    assert!(ensure_page_capacity(MAX_ITERATOR_PAGES - 1).is_ok());
    assert!(ensure_page_capacity(MAX_ITERATOR_PAGES).is_err());
}

#[test]
fn cli_defaults_are_dsl_with_sixty_seconds_on_localhost() {
    let cli = Cli::try_parse_from(["everything_client", "serving-path"]).unwrap();

    assert_eq!(cli.format, Format::Dsl);
    assert_eq!(cli.timeout, 60);
    assert_eq!(cli.server, "http://127.0.0.1:3000");
    assert!(!cli.raw);
}

#[test]
fn parses_json_format() {
    let cli = Cli::try_parse_from([
        "everything_client",
        "--format",
        "json",
        "evaluate",
        "literal 1",
    ])
    .unwrap();

    assert_eq!(cli.format, Format::Json);
}

#[test]
fn rejects_a_zero_timeout() {
    let error =
        Cli::try_parse_from(["everything_client", "--timeout", "0", "serving-path"]).unwrap_err();

    assert_eq!(error.kind(), ErrorKind::ValueValidation);
}

#[test]
fn rejects_a_zero_limit() {
    let known =
        Cli::try_parse_from(["everything_client", "known-atoms", "--limit", "0"]).unwrap_err();
    assert_eq!(known.kind(), ErrorKind::ValueValidation);

    let iterator =
        Cli::try_parse_from(["everything_client", "iterator-values", "1", "--limit", "0"])
            .unwrap_err();
    assert_eq!(iterator.kind(), ErrorKind::ValueValidation);
}

#[test]
fn blank_server_falls_back_to_localhost() {
    assert_eq!(normalized_server(""), "http://127.0.0.1:3000");
    assert_eq!(normalized_server("   "), "http://127.0.0.1:3000");
    assert_eq!(
        normalized_server(" http://example.test "),
        "http://example.test"
    );
}

#[test]
fn known_atoms_all_and_limit_conflict() {
    let error = Cli::try_parse_from(["everything_client", "known-atoms", "--all", "--limit", "5"])
        .unwrap_err();

    assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
}

#[test]
fn agent_context_full_and_topic_conflict() {
    let error = Cli::try_parse_from(["everything_client", "agent-context", "--full", "grammar"])
        .unwrap_err();

    assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
}

#[test]
fn iterator_limit_is_required_without_all() {
    let error = Cli::try_parse_from(["everything_client", "iterator-values", "1"]).unwrap_err();

    assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);

    let cli = Cli::try_parse_from(["everything_client", "iterator-values", "1", "--all"]).unwrap();

    assert!(matches!(
        cli.command,
        Command::IteratorValues { all: true, .. }
    ));
}
