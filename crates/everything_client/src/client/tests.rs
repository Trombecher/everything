use everything_wire::{JsonValidationEvent, JsonValidationResponse};
use reqwest::StatusCode;

use super::{Error, EverythingClient, ValidationStream, apply_validation_events, require_finished};

#[test]
fn accepts_plain_origin() {
    let client = EverythingClient::new("http://localhost:8080").unwrap();

    assert_eq!(client.base_url().as_str(), "http://localhost:8080/");
}

#[test]
fn trims_trailing_slashes_and_whitespace() {
    let client = EverythingClient::new("  http://localhost:8080/  ").unwrap();

    assert_eq!(client.base_url().as_str(), "http://localhost:8080/");
}

#[test]
fn strips_the_api_root_suffix() {
    let client = EverythingClient::new("http://localhost:8080/api/v1").unwrap();

    assert_eq!(client.base_url().as_str(), "http://localhost:8080/");
    assert_eq!(
        client.endpoint("evaluate?format=dsl").as_str(),
        "http://localhost:8080/api/v1/evaluate?format=dsl"
    );
}

#[test]
fn preserves_a_base_path() {
    let client = EverythingClient::new("http://localhost:8080/prefix").unwrap();

    assert_eq!(client.base_url().as_str(), "http://localhost:8080/prefix");
    assert_eq!(
        client.endpoint("servingPath").as_str(),
        "http://localhost:8080/prefix/api/v1/servingPath"
    );
}

#[test]
fn strips_the_api_root_suffix_after_a_base_path() {
    let client = EverythingClient::new("http://localhost:8080/prefix/api/v1/").unwrap();

    assert_eq!(
        client.endpoint("servingPath").as_str(),
        "http://localhost:8080/prefix/api/v1/servingPath"
    );
}

#[test]
fn rejects_an_invalid_url() {
    let error = match EverythingClient::new("not a url") {
        Ok(_) => panic!("expected an invalid URL to be rejected"),
        Err(error) => error,
    };

    match error {
        Error::InvalidUrl { url, message } => {
            assert_eq!(url, "not a url");
            assert!(!message.is_empty());
        }
        other => panic!("expected an invalid URL error, got {other:?}"),
    }
}

#[test]
fn builds_every_endpoint() {
    let client = EverythingClient::new("http://localhost:8080").unwrap();

    for path in [
        "servingPath",
        "knownAtoms",
        "deleteIterator",
        "validate",
        "compact",
        "clear",
    ] {
        assert_eq!(
            client.endpoint(path).as_str(),
            format!("http://localhost:8080/api/v1/{path}")
        );
    }

    for path in [
        "evaluate",
        "valuesOf",
        "constructionValues",
        "changeStatements",
        "iteratorValues",
    ] {
        for format in ["dsl", "json"] {
            assert_eq!(
                client.endpoint(&format!("{path}?format={format}")).as_str(),
                format!("http://localhost:8080/api/v1/{path}?format={format}")
            );
        }
    }
}

#[test]
fn error_display_preserves_status_and_body() {
    let error = Error::Status {
        status: StatusCode::UNPROCESSABLE_ENTITY,
        body: "unexpected token\nliteral 1 +\n          ^".to_owned(),
    };

    let displayed = error.to_string();

    assert!(displayed.contains("422"));
    assert!(displayed.contains("unexpected token\nliteral 1 +\n          ^"));
}

#[test]
fn validation_stream_reassembles_split_lines() {
    let mut stream = ValidationStream::default();
    let line = r#"{"kind":"progress","validated":0,"total":10}"#;
    let split = 20;

    let events = stream.push(&line.as_bytes()[..split]).unwrap();
    assert!(events.is_empty());

    let mut rest = line.as_bytes()[split..].to_vec();
    rest.push(b'\n');
    let events = stream.push(&rest).unwrap();

    assert_eq!(
        events,
        vec![JsonValidationEvent::Progress {
            validated: 0,
            total: 10,
        }]
    );
}

#[test]
fn validation_stream_accepts_crlf() {
    let mut stream = ValidationStream::default();

    let events = stream
        .push(b"{\"kind\":\"progress\",\"validated\":4,\"total\":8}\r\n")
        .unwrap();

    assert_eq!(
        events,
        vec![JsonValidationEvent::Progress {
            validated: 4,
            total: 8,
        }]
    );
}

#[test]
fn validation_stream_accepts_a_final_line_without_newline() {
    let mut stream = ValidationStream::default();

    let events = stream
        .push(br#"{"kind":"finished","result":{"kind":"valid","statementCount":3}}"#)
        .unwrap();
    assert!(events.is_empty());

    let events = stream.finish().unwrap();

    assert_eq!(
        events,
        vec![JsonValidationEvent::Finished {
            result: JsonValidationResponse::Valid { statement_count: 3 },
        }]
    );
}

#[test]
fn validation_stream_skips_blank_lines() {
    let mut stream = ValidationStream::default();

    let events = stream.push(b"\n\r\n").unwrap();

    assert!(events.is_empty());
}

#[test]
fn validation_stream_rejects_malformed_lines() {
    let mut stream = ValidationStream::default();

    let error = stream.push(b"not an event\n").unwrap_err();

    assert!(matches!(error, Error::Protocol(_)));
}

#[test]
fn validation_events_report_progress_and_finish() {
    let events = vec![
        JsonValidationEvent::Progress {
            validated: 0,
            total: 4,
        },
        JsonValidationEvent::Progress {
            validated: 4,
            total: 4,
        },
        JsonValidationEvent::Finished {
            result: JsonValidationResponse::Valid { statement_count: 4 },
        },
    ];
    let mut finished = None;
    let mut progress = Vec::new();

    apply_validation_events(events, &mut finished, &mut |validated, total| {
        progress.push((validated, total));
    });

    assert_eq!(progress, vec![(0, 4), (4, 4)]);
    assert_eq!(
        require_finished(finished).unwrap(),
        JsonValidationResponse::Valid { statement_count: 4 }
    );
}

#[test]
fn validation_without_a_finished_event_is_a_protocol_error() {
    let mut finished = None;
    let mut progress = Vec::new();

    apply_validation_events(
        vec![JsonValidationEvent::Progress {
            validated: 1,
            total: 2,
        }],
        &mut finished,
        &mut |validated, total| progress.push((validated, total)),
    );

    let error = require_finished(finished).unwrap_err();

    assert!(matches!(error, Error::Protocol(_)));
}
