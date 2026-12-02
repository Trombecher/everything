mod common;

use common::TestServer;
use everything::model::{Atom, Composite, Construction, Object};
use everything::num_bigint::BigInt;
use everything_client::{
    DslEvaluateResponse, DslIteratorPage, DslValues, Error, EverythingClient, JsonAtom,
    JsonEvaluateResponse, JsonObject, JsonValidationResponse,
};
use everything_wire::{JsonChangeStatementsRequest, JsonInteger};

#[tokio::test(flavor = "current_thread")]
async fn serving_path_is_the_temporary_knowledge_base() {
    let server = TestServer::start().await;
    let client = EverythingClient::new(server.url()).expect("the URL is valid");

    assert_eq!(
        client.serving_path().await.expect("the path is returned"),
        server.path().to_string_lossy()
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn known_atoms_is_empty_until_values_are_added() {
    let server = TestServer::start().await;
    let client = EverythingClient::new(server.url()).expect("the URL is valid");

    assert!(
        client
            .known_atoms()
            .await
            .expect("the atoms are returned")
            .is_empty()
    );

    client
        .dsl()
        .change_statements("add @1 is 1\n")
        .await
        .expect("the document is applied");

    assert_eq!(
        client.known_atoms().await.expect("the atoms are returned"),
        vec![JsonAtom(1)]
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn dsl_endpoints_read_and_write_values() {
    let server = TestServer::start_with_base().await;
    let client = EverythingClient::new(server.url()).expect("the URL is valid");

    client
        .dsl()
        .change_statements("add @1 is 1\nadd @1 is 2\n")
        .await
        .expect("the document is applied");

    assert_eq!(
        client
            .dsl()
            .values_of("@1")
            .await
            .expect("the values are returned"),
        DslValues {
            values: "{1, 2}".to_owned(),
        }
    );

    assert_eq!(
        client
            .dsl()
            .evaluate("literal 1 + literal 2")
            .await
            .expect("the expression is evaluated"),
        DslEvaluateResponse::Object {
            object: "3".to_owned(),
        }
    );

    let token = match client
        .dsl()
        .evaluate("properties_of(literal @1)")
        .await
        .expect("the expression is evaluated")
    {
        DslEvaluateResponse::Iterator { token } => token,
        other => panic!("expected an iterator, got {other:?}"),
    };

    assert_eq!(
        client
            .dsl()
            .iterator_values(token, 0, 10)
            .await
            .expect("the page is returned"),
        DslIteratorPage {
            objects: "{1, 2}".to_owned(),
            exhausted: true,
        }
    );

    let error = client
        .dsl()
        .iterator_values(token, 0, 10)
        .await
        .expect_err("the exhausted iterator is deleted");

    assert!(
        matches!(error, Error::Status { status, .. } if status.as_u16() == 404),
        "expected a 404 status, got {error:?}"
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn deleting_an_iterator_makes_it_unavailable() {
    let server = TestServer::start_with_base().await;
    let client = EverythingClient::new(server.url()).expect("the URL is valid");

    client
        .dsl()
        .change_statements("add @1 is 1\n")
        .await
        .expect("the document is applied");

    let token = match client
        .dsl()
        .evaluate("properties_of(literal @1)")
        .await
        .expect("the expression is evaluated")
    {
        DslEvaluateResponse::Iterator { token } => token,
        other => panic!("expected an iterator, got {other:?}"),
    };

    client
        .delete_iterator(token)
        .await
        .expect("the iterator is deleted");

    let error = client
        .dsl()
        .iterator_values(token, 0, 10)
        .await
        .expect_err("the deleted iterator is unavailable");

    assert!(
        matches!(error, Error::Status { status, .. } if status.as_u16() == 404),
        "expected a 404 status, got {error:?}"
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn paging_an_empty_iterator_is_exhausted_without_an_error() {
    let server = TestServer::start_with_base().await;
    let client = EverythingClient::new(server.url()).expect("the URL is valid");

    client
        .dsl()
        .change_statements("add @1 is 1\n")
        .await
        .expect("the value is added");
    client
        .dsl()
        .change_statements("remove @1 is 1\n")
        .await
        .expect("the value is removed");

    let token = match client
        .dsl()
        .evaluate("properties_of(literal @1)")
        .await
        .expect("the expression is evaluated")
    {
        DslEvaluateResponse::Iterator { token } => token,
        other => panic!("expected an iterator, got {other:?}"),
    };

    assert_eq!(
        client
            .dsl()
            .iterator_values(token, 0, 10)
            .await
            .expect("the empty page is returned"),
        DslIteratorPage {
            objects: "⟨⟩".to_owned(),
            exhausted: true,
        }
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn json_endpoints_read_and_write_values() {
    let server = TestServer::start_with_base().await;
    let client = EverythingClient::new(server.url()).expect("the URL is valid");

    client
        .json()
        .change_statements(&JsonChangeStatementsRequest {
            atom: JsonAtom(1),
            remove: Vec::new(),
            add: vec![JsonObject::Integer {
                value: JsonInteger(BigInt::from(7)),
            }],
        })
        .await
        .expect("the request is applied");

    assert_eq!(
        client
            .json()
            .values_of(&JsonObject::Atom { value: JsonAtom(1) })
            .await
            .expect("the values are returned"),
        vec![JsonObject::Integer {
            value: JsonInteger(BigInt::from(7)),
        }]
    );

    let literal = Object::Composite(Composite::from([Construction::new(
        Atom::NODE_LITERAL.into(),
        Object::new_integer(BigInt::from(1)),
    )
    .into()]));
    let response = client
        .json()
        .evaluate(&JsonObject::from(literal))
        .await
        .expect("the node is evaluated");

    assert_eq!(
        response,
        JsonEvaluateResponse::Object {
            object: JsonObject::Integer {
                value: JsonInteger(BigInt::from(1)),
            },
        }
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn validate_reports_an_empty_knowledge_and_progress() {
    let server = TestServer::start().await;
    let client = EverythingClient::new(server.url()).expect("the URL is valid");
    let mut progress_events = 0;

    let response = client
        .validate(|_, _| progress_events += 1)
        .await
        .expect("the knowledge is validated");

    assert_eq!(
        response,
        JsonValidationResponse::Valid { statement_count: 0 }
    );
    assert!(progress_events > 0, "expected at least one progress event");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn dsl_errors_preserve_the_server_body() {
    let server = TestServer::start().await;
    let client = EverythingClient::new(server.url()).expect("the URL is valid");

    let error = client
        .dsl()
        .evaluate("literal 1 +")
        .await
        .expect_err("the expression is invalid");

    match error {
        Error::Status { status, body } => {
            assert_eq!(status.as_u16(), 422);
            assert!(body.contains("1:"), "the body is {body}");
            assert!(body.contains('^'), "the body is {body}");
        }
        other => panic!("expected a status error, got {other:?}"),
    }

    server.shutdown().await;
}
