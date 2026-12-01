use std::{net::SocketAddr, path::PathBuf};

use everything::model::Atom;
use everything_db::PersistentKnowledge;
use everything_server::{BaseKnowledge, KnowledgeServer, ServerOptions, seed_base_knowledge};
use reqwest::{Client, Response, StatusCode, header::CONTENT_TYPE};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower_http::cors::CorsLayer;

const TEXT_CONTENT_TYPE: &str = "text/plain; charset=utf-8";
const KIND_HEADER: &str = "x-everything-kind";
const TOKEN_HEADER: &str = "x-everything-token";
const EXHAUSTED_HEADER: &str = "x-everything-exhausted";

/// An isolated knowledge server with its own temporary knowledge base.
struct TestServer {
    /// Kept alive so that the knowledge base file outlives the server.
    _directory: TempDir,
    server: KnowledgeServer,
    client: Client,
}

impl TestServer {
    async fn start() -> Self {
        Self::start_with(|_| {}).await
    }

    async fn start_with(seed: impl FnOnce(&mut PersistentKnowledge)) -> Self {
        let directory = tempfile::tempdir().expect("the temporary directory is created");
        let path: PathBuf = directory.path().join("knowledge.everything");

        let mut knowledge =
            PersistentKnowledge::load(&path, true).expect("the knowledge base is created");
        seed(&mut knowledge);

        let server = KnowledgeServer::serve(
            knowledge,
            ServerOptions {
                bind_address: SocketAddr::from(([127, 0, 0, 1], 0)),
                cors: CorsLayer::new(),
            },
        )
        .await
        .expect("the server starts");

        Self {
            _directory: directory,
            server,
            client: Client::new(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.server.port())
    }

    async fn get(&self, path: &str) -> Response {
        self.client
            .get(self.url(path))
            .send()
            .await
            .expect("the request succeeds")
    }

    async fn post_json(&self, path: &str, body: &Value) -> Response {
        self.client
            .post(self.url(path))
            .json(body)
            .send()
            .await
            .expect("the request succeeds")
    }

    async fn post_text(&self, path: &str, body: &str) -> Response {
        self.client
            .post(self.url(path))
            .header(CONTENT_TYPE, TEXT_CONTENT_TYPE)
            .body(body.to_owned())
            .send()
            .await
            .expect("the request succeeds")
    }

    async fn shutdown(self) {
        let Self {
            _directory,
            server,
            client: _,
        } = self;

        server.shutdown().await.expect("the server shuts down");
    }
}

fn atom_object(atom: Atom) -> Value {
    json!({"type": "atom", "value": atom.0.to_string()})
}

fn integer_object(value: i64) -> Value {
    json!({"type": "integer", "value": value.to_string()})
}

/// Adds integers to `atom` through the JSON endpoint.
async fn add_integers(server: &TestServer, atom: Atom, values: &[i64]) {
    let response = server
        .post_json(
            "/api/v1/changeStatements",
            &json!({
                "atom": atom.0.to_string(),
                "add": values.iter().map(|value| integer_object(*value)).collect::<Vec<_>>(),
                "remove": [],
            }),
        )
        .await;

    assert_eq!(response.status(), StatusCode::NO_CONTENT);
}

fn content_type(response: &Response) -> String {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .expect("the response has a content type")
        .to_owned()
}

fn header(response: &Response, name: &str) -> String {
    response
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_else(|| panic!("the response has the `{name}` header"))
        .to_owned()
}

fn sorted_integer_values(response: &Value) -> Vec<String> {
    let mut values = response
        .as_array()
        .expect("the response is an array")
        .iter()
        .map(|value| {
            assert_eq!(value["type"], "integer");
            value["value"]
                .as_str()
                .expect("an integer value is a string")
                .to_owned()
        })
        .collect::<Vec<_>>();

    values.sort();
    values
}

#[tokio::test(flavor = "current_thread")]
async fn evaluates_an_object_document() {
    let server = TestServer::start().await;

    let response = server
        .post_text("/api/v1/evaluate?format=dsl", "literal 1 + literal 2")
        .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(content_type(&response), TEXT_CONTENT_TYPE);
    assert_eq!(header(&response, KIND_HEADER), "object");
    assert_eq!(response.text().await.expect("the body is readable"), "3");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn reads_values_and_writes_a_knowledge_document() {
    let server = TestServer::start().await;

    let response = server
        .post_text(
            "/api/v1/changeStatements?format=dsl",
            "add @1 is 1\nadd @1 is 2\n",
        )
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = server.post_text("/api/v1/valuesOf?format=dsl", "@1").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(content_type(&response), TEXT_CONTENT_TYPE);
    assert_eq!(
        response.text().await.expect("the body is readable"),
        "{1, 2}"
    );

    // The same document is idempotent.
    let response = server
        .post_text(
            "/api/v1/changeStatements?format=dsl",
            "add @1 is 1\nadd @1 is 2\n",
        )
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = server
        .post_json("/api/v1/valuesOf", &atom_object(Atom(1)))
        .await
        .json::<Value>()
        .await
        .expect("the response is JSON");
    assert_eq!(sorted_integer_values(&response), ["1", "2"]);

    let response = server
        .post_text("/api/v1/changeStatements?format=dsl", "remove @1 is 1\n")
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = server.post_text("/api/v1/valuesOf?format=dsl", "@1").await;
    assert_eq!(response.text().await.expect("the body is readable"), "{2}");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn generates_atoms_for_definitions() {
    let server = TestServer::start().await;

    let response = server
        .post_text(
            "/api/v1/changeStatements?format=dsl",
            "person = new\nadd person is 1\n",
        )
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let atoms = server
        .get("/api/v1/knownAtoms")
        .await
        .json::<Value>()
        .await
        .expect("the response is JSON");

    let atoms = atoms.as_array().expect("the response is an array");
    assert_eq!(atoms.len(), 1);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn uses_names_from_the_knowledge_as_aliases() {
    let server = TestServer::start().await;

    let response = server
        .post_json(
            "/api/v1/changeStatements",
            &json!({
                "atom": Atom(1).0.to_string(),
                "add": [
                    {
                        "type": "construction",
                        "constructor": atom_object(Atom::NAME),
                        "value": {"type": "text", "text": "person"},
                    },
                    integer_object(7),
                ],
                "remove": [],
            }),
        )
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = server
        .post_text("/api/v1/valuesOf?format=dsl", "person")
        .await;
    let body = response.text().await.expect("the body is readable");

    assert!(body.contains('7'), "the body is {body}");
    assert!(body.contains("person"), "the body is {body}");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn reads_construction_values_from_a_list() {
    let server = TestServer::start().await;

    let response = server
        .post_json(
            "/api/v1/changeStatements",
            &json!({
                "atom": Atom(1).0.to_string(),
                "add": [{
                    "type": "construction",
                    "constructor": atom_object(Atom::NAME),
                    "value": {"type": "text", "text": "a"},
                }],
                "remove": [],
            }),
        )
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = server
        .post_text("/api/v1/constructionValues?format=dsl", "[@1, name]")
        .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.text().await.expect("the body is readable"),
        r#"{"a"}"#
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn pages_a_lazy_iterator_in_dsl() {
    let server = TestServer::start_with(|knowledge| {
        seed_base_knowledge(knowledge, BaseKnowledge::Base).expect("the base knowledge is seeded");
    })
    .await;

    add_integers(&server, Atom(1), &[1, 2]).await;

    let response = server
        .post_text("/api/v1/evaluate?format=dsl", "properties_of(literal @1)")
        .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(header(&response, KIND_HEADER), "iterator");
    let token = header(&response, TOKEN_HEADER);
    assert!(
        response
            .text()
            .await
            .expect("the body is readable")
            .is_empty()
    );

    let response = server
        .post_json(
            "/api/v1/iteratorValues?format=dsl",
            &json!({"token": token.parse::<u64>().expect("the token is a number"), "limit": 10}),
        )
        .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(content_type(&response), TEXT_CONTENT_TYPE);
    assert_eq!(header(&response, EXHAUSTED_HEADER), "true");
    assert_eq!(
        response.text().await.expect("the body is readable"),
        "{1, 2}"
    );

    // The iterator is deleted when the exhausted page is returned.
    let response = server
        .post_json(
            "/api/v1/iteratorValues?format=dsl",
            &json!({"token": token.parse::<u64>().expect("the token is a number"), "limit": 10}),
        )
        .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn rejects_unknown_formats() {
    let server = TestServer::start().await;

    let response = server
        .post_text("/api/v1/evaluate?format=haskell", "literal 1")
        .await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert!(
        response
            .text()
            .await
            .expect("the body is readable")
            .contains("unknown format")
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn reports_a_dsl_error_with_its_position() {
    let server = TestServer::start().await;

    let response = server
        .post_text("/api/v1/evaluate?format=dsl", "literal 1 +")
        .await;

    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let body = response.text().await.expect("the body is readable");
    assert!(body.contains("1:"), "the body is {body}");
    assert!(body.contains('^'), "the body is {body}");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn rejects_a_request_that_is_not_a_pair() {
    let server = TestServer::start().await;

    let response = server
        .post_text("/api/v1/constructionValues?format=dsl", "[@1]")
        .await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert!(
        response
            .text()
            .await
            .expect("the body is readable")
            .contains("two-element list")
    );

    server.shutdown().await;
}
