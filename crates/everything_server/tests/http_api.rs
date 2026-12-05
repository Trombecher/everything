use std::{net::SocketAddr, path::PathBuf};

use everything::{
    knowledge::Statement,
    model::{Atom, Composite, Construction, Object},
};
use everything_db::{PersistentKnowledge, StatementChange};
use everything_server::{BaseKnowledge, KnowledgeServer, ServerOptions, seed_base_knowledge};
use reqwest::{
    Client, Method, Response, StatusCode,
    header::{ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_ORIGIN, ORIGIN},
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower_http::cors::CorsLayer;

/// An isolated knowledge server with its own temporary knowledge base.
struct TestServer {
    /// Kept alive so that the knowledge base file outlives the server.
    _directory: TempDir,
    path: PathBuf,
    server: KnowledgeServer,
    client: Client,
}

impl TestServer {
    async fn start() -> Self {
        Self::start_with(|_| {}).await
    }

    /// Starts a server after `seed` has been applied to the freshly created
    /// knowledge base.
    async fn start_with(seed: impl FnOnce(&mut PersistentKnowledge)) -> Self {
        Self::start_with_cors(seed, CorsLayer::new()).await
    }

    /// Starts a server after `seed` has been applied to the freshly created
    /// knowledge base, with the given cross-origin policy.
    async fn start_with_cors(seed: impl FnOnce(&mut PersistentKnowledge), cors: CorsLayer) -> Self {
        let directory = tempfile::tempdir().expect("the temporary directory is created");
        let path = directory.path().join("knowledge.everything");

        let mut knowledge =
            PersistentKnowledge::load(&path, true).expect("the knowledge base is created");
        seed(&mut knowledge);

        let server = KnowledgeServer::serve(
            knowledge,
            ServerOptions {
                bind_address: SocketAddr::from(([127, 0, 0, 1], 0)),
                cors,
            },
        )
        .await
        .expect("the server starts");

        let client = Client::new();

        Self {
            _directory: directory,
            path,
            server,
            client,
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

    async fn post(&self, path: &str, body: &Value) -> Response {
        self.client
            .post(self.url(path))
            .json(body)
            .send()
            .await
            .expect("the request succeeds")
    }

    async fn shutdown(self) {
        let Self {
            _directory,
            server,
            client: _,
            path: _,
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

fn object_json(object: &Object) -> Value {
    match object {
        Object::Atom(atom) => atom_object(*atom),
        Object::Construction(construction) => json!({
            "type": "construction",
            "constructor": object_json(construction.constructor.as_ref()),
            "value": object_json(construction.value.as_ref()),
        }),
        Object::Composite(composite) => json!({
            "type": "composite",
            "properties": composite
                .clone()
                .into_iter()
                .map(|object| object_json(&object))
                .collect::<Vec<_>>(),
        }),
    }
}

/// Builds a node, i.e. a composite containing one property construction.
fn node(constructor: Atom, value: Object) -> Object {
    Composite::from([Construction::new(constructor.into(), value).into()]).into()
}

/// The property values of `atom`, as documented by the wire format.
fn properties_of_node(atom: Atom) -> Value {
    let literal = node(Atom::NODE_LITERAL, Object::Atom(atom));
    let properties = node(Atom::NODE_PROPERTIES_OF, literal);

    object_json(&properties)
}

/// Reads a streamed validation response into its newline-delimited events.
async fn validation_events(response: Response) -> Vec<Value> {
    assert_eq!(response.status(), StatusCode::OK);

    response
        .text()
        .await
        .expect("the body is readable")
        .lines()
        .map(|line| serde_json::from_str(line).expect("every line is a JSON event"))
        .collect()
}

/// Returns the finished validation result of a streamed response.
fn finished_result(events: &[Value]) -> &Value {
    let finished = events.last().expect("the validation stream is not empty");

    assert_eq!(finished["kind"], "finished");

    &finished["result"]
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
async fn serves_the_configured_path_and_known_atoms() {
    let server = TestServer::start().await;

    let response = server.get("/api/v1/servingPath").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.text().await.expect("the body is readable"),
        server.path.to_str().expect("the path is UTF-8")
    );

    let response = server.get("/api/v1/knownAtoms").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .json::<Value>()
            .await
            .expect("the response is JSON"),
        json!([])
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn changes_statements_and_reads_the_values_back() {
    let server = TestServer::start().await;
    let atom = Atom(1);

    let response = server
        .post(
            "/api/v1/changeStatements",
            &json!({
                "atom": atom.0.to_string(),
                "add": [integer_object(1), integer_object(2)],
                "remove": [],
            }),
        )
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = server
        .post("/api/v1/valuesOf", &atom_object(atom))
        .await
        .json::<Value>()
        .await
        .expect("the response is JSON");
    assert_eq!(sorted_integer_values(&response), ["1", "2"]);

    let response = server
        .post(
            "/api/v1/changeStatements",
            &json!({
                "atom": atom.0.to_string(),
                "add": [],
                "remove": [integer_object(1)],
            }),
        )
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = server
        .post("/api/v1/valuesOf", &atom_object(atom))
        .await
        .json::<Value>()
        .await
        .expect("the response is JSON");
    assert_eq!(sorted_integer_values(&response), ["2"]);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn clears_all_statements() {
    let server = TestServer::start().await;
    let atom = Atom(1);

    let response = server
        .post(
            "/api/v1/changeStatements",
            &json!({
                "atom": atom.0.to_string(),
                "add": [integer_object(1), integer_object(2)],
                "remove": [],
            }),
        )
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = server.post("/api/v1/clear", &json!({})).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = server.get("/api/v1/knownAtoms").await;
    assert_eq!(
        response
            .json::<Value>()
            .await
            .expect("the response is JSON"),
        json!([])
    );

    let response = server
        .post("/api/v1/valuesOf", &atom_object(atom))
        .await
        .json::<Value>()
        .await
        .expect("the response is JSON");
    assert_eq!(response, json!([]));

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn evaluates_non_nodes_to_undefined() {
    let server = TestServer::start().await;

    let response = server
        .post("/api/v1/evaluate", &integer_object(7))
        .await
        .json::<Value>()
        .await
        .expect("the response is JSON");

    assert_eq!(response["kind"], "object");
    assert_eq!(response["object"], atom_object(Atom::UNDEFINED));

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn pages_lazy_iterators_and_deletes_them() {
    let server = TestServer::start_with(|knowledge| {
        seed_base_knowledge(knowledge, BaseKnowledge::Base).expect("the base knowledge is seeded");
    })
    .await;
    let atom = Atom(1);

    let response = server
        .post(
            "/api/v1/changeStatements",
            &json!({
                "atom": atom.0.to_string(),
                "add": [integer_object(1), integer_object(2)],
                "remove": [],
            }),
        )
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = server
        .post("/api/v1/evaluate", &properties_of_node(atom))
        .await
        .json::<Value>()
        .await
        .expect("the response is JSON");
    assert_eq!(response["kind"], "iterator");
    let token = response["token"]
        .as_u64()
        .expect("an iterator response has a token");

    let mut values = Vec::new();
    loop {
        let page = server
            .post(
                "/api/v1/iteratorValues",
                &json!({"token": token, "limit": 1}),
            )
            .await
            .json::<Value>()
            .await
            .expect("the response is JSON");

        for object in page["objects"].as_array().expect("a page has objects") {
            assert_eq!(object["type"], "integer");
            values.push(
                object["value"]
                    .as_str()
                    .expect("an integer value is a string")
                    .to_owned(),
            );
        }

        if page["exhausted"].as_bool().expect("a page has exhausted") {
            break;
        }
    }

    values.sort();
    assert_eq!(values, ["1", "2"]);

    // The iterator is removed when the exhausted page is returned.
    let response = server
        .post(
            "/api/v1/iteratorValues",
            &json!({"token": token, "limit": 1}),
        )
        .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    let response = server
        .post("/api/v1/deleteIterator", &json!({"token": 987_654_321u64}))
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn validates_empty_knowledge() {
    let server = TestServer::start().await;

    let events = validation_events(server.post("/api/v1/validate", &json!({})).await).await;
    let result = finished_result(&events);

    assert_eq!(result["kind"], "valid");
    assert_eq!(result["statementCount"], 0);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn reports_invalid_knowledge() {
    let statement = Statement {
        atom: Atom(1),
        object: Object::Atom(Atom(2)),
    };

    let server = TestServer::start_with(|knowledge| {
        knowledge
            .store(std::iter::once(StatementChange::Add(&statement)))
            .expect("the invalid statement is stored");
    })
    .await;

    let events = validation_events(server.post("/api/v1/validate", &json!({})).await).await;
    let result = finished_result(&events);

    assert_eq!(result["kind"], "invalid");
    assert_eq!(result["statementCount"], 1);
    assert_eq!(result["error"]["kind"], "baseAtomNotPropertyConstructor");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn streams_validation_progress_before_the_result() {
    let base = everything::base::BASE.clone();
    let statement_count = base.statement_count();

    let server = TestServer::start_with(|knowledge| {
        let statements = base
            .clone()
            .known_atoms()
            .flat_map(|atom| {
                base.properties_of_atom(&atom)
                    .into_iter()
                    .map(move |object| Statement { atom, object })
            })
            .collect::<Vec<_>>();

        knowledge
            .store(statements.iter().map(StatementChange::Add))
            .expect("the base knowledge is stored");
    })
    .await;

    let events = validation_events(server.post("/api/v1/validate", &json!({})).await).await;

    assert!(events.len() >= 2);

    let progress = events
        .iter()
        .filter(|event| event["kind"] == "progress")
        .collect::<Vec<_>>();

    assert_eq!(
        progress.first().expect("progress is streamed")["validated"],
        0
    );
    assert_eq!(
        progress.first().expect("progress is streamed")["total"],
        statement_count
    );
    assert_eq!(finished_result(&events)["statementCount"], statement_count);

    let mut previous = 0;
    for event in &progress {
        let validated = event["validated"]
            .as_u64()
            .expect("the validated count is a number");

        assert!(validated >= previous);
        assert!(validated <= statement_count);
        previous = validated;
    }

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn compaction_keeps_the_knowledge_and_the_path() {
    let server = TestServer::start().await;
    let atom = Atom(1);
    let value = integer_object(1);

    let response = server
        .post(
            "/api/v1/changeStatements",
            &json!({
                "atom": atom.0.to_string(),
                "add": [value.clone()],
                "remove": [],
            }),
        )
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let path_before = server
        .get("/api/v1/servingPath")
        .await
        .text()
        .await
        .unwrap();

    let response = server.post("/api/v1/compact", &json!({})).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = server
        .post("/api/v1/valuesOf", &atom_object(atom))
        .await
        .json::<Value>()
        .await
        .expect("the response is JSON");
    assert_eq!(response, json!([value]));

    let path_after = server
        .get("/api/v1/servingPath")
        .await
        .text()
        .await
        .unwrap();
    assert_eq!(path_after, path_before);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn applies_the_given_cors_policy() {
    use axum::http::{Method as HttpMethod, header as http_header};
    use tower_http::cors::Any;

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([HttpMethod::GET, HttpMethod::POST])
        .allow_headers([http_header::CONTENT_TYPE]);
    let server = TestServer::start_with_cors(|_| {}, cors).await;

    let response = server
        .client
        .get(server.url("/api/v1/knownAtoms"))
        .header(ORIGIN, "https://example.test")
        .send()
        .await
        .expect("the request succeeds");
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get(ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|value| value.to_str().ok()),
        Some("*")
    );

    let response = server
        .client
        .request(Method::OPTIONS, server.url("/api/v1/changeStatements"))
        .header(ORIGIN, "https://example.test")
        .header("access-control-request-method", "POST")
        .send()
        .await
        .expect("the request succeeds");
    assert!(
        response.status().is_success(),
        "the preflight returned {}",
        response.status()
    );
    assert_eq!(
        response
            .headers()
            .get(ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|value| value.to_str().ok()),
        Some("*")
    );
    assert!(
        response
            .headers()
            .get(ACCESS_CONTROL_ALLOW_METHODS)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|methods| methods.contains("POST")),
        "the preflight does not allow POST"
    );

    server.shutdown().await;
}

#[test]
fn seeding_the_base_knowledge_is_idempotent() {
    let directory = tempfile::tempdir().expect("the temporary directory is created");
    let path = directory.path().join("knowledge.everything");
    let mut knowledge =
        PersistentKnowledge::load(&path, true).expect("the knowledge base is created");

    assert_eq!(knowledge.knowledge().clone().known_atoms().count(), 0);

    seed_base_knowledge(&mut knowledge, BaseKnowledge::Base).expect("the base knowledge is seeded");
    let atoms_after_first = knowledge.knowledge().clone().known_atoms().count();
    let statements_after_first = statement_count(&knowledge);

    assert!(atoms_after_first > 0);
    assert!(statements_after_first > 0);

    seed_base_knowledge(&mut knowledge, BaseKnowledge::Base).expect("seeding again succeeds");

    assert_eq!(
        knowledge.knowledge().clone().known_atoms().count(),
        atoms_after_first
    );
    assert_eq!(statement_count(&knowledge), statements_after_first);
}

#[tokio::test(flavor = "current_thread")]
async fn adds_base_knowledge_with_names_to_a_non_empty_knowledge() {
    let server = TestServer::start_with(|knowledge| {
        seed_base_knowledge(knowledge, BaseKnowledge::Base).expect("the base knowledge is seeded");

        let extra = Statement {
            atom: Atom(1),
            object: Object::Atom(Atom(2)),
        };
        knowledge
            .store(std::iter::once(StatementChange::Add(&extra)))
            .expect("the extra statement is stored");
    })
    .await;

    let expected_name_values = usize::try_from(
        BaseKnowledge::WithNames
            .knowledge()
            .properties_of_atom(&Atom::NAME)
            .size(),
    )
    .expect("the property count fits into usize");

    let response = server
        .client
        .post(server.url("/api/v1/addBaseKnowledgeWithNames"))
        .send()
        .await
        .expect("the request succeeds");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let names = server
        .post("/api/v1/valuesOf", &atom_object(Atom::NAME))
        .await
        .json::<Value>()
        .await
        .expect("the response is JSON");
    assert_eq!(
        names.as_array().expect("the values are an array").len(),
        expected_name_values
    );

    // Applying the base again must not duplicate its statements.
    let response = server
        .client
        .post(server.url("/api/v1/addBaseKnowledgeWithNames"))
        .send()
        .await
        .expect("the request succeeds");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let names_again = server
        .post("/api/v1/valuesOf", &atom_object(Atom::NAME))
        .await
        .json::<Value>()
        .await
        .expect("the response is JSON");
    assert_eq!(names_again, names);

    // The endpoint must keep existing statements.
    let extra_values = server
        .post("/api/v1/valuesOf", &atom_object(Atom(1)))
        .await
        .json::<Value>()
        .await
        .expect("the response is JSON");
    assert_eq!(extra_values, json!([atom_object(Atom(2))]));

    server.shutdown().await;
}

fn statement_count(knowledge: &PersistentKnowledge) -> u64 {
    let knowledge = knowledge.knowledge();

    knowledge
        .clone()
        .known_atoms()
        .map(|atom| knowledge.properties_of_atom(&atom).size())
        .sum()
}
