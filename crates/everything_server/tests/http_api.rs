use std::{
    fs::FileTimes,
    net::SocketAddr,
    path::PathBuf,
    time::{Duration, SystemTime},
};

use everything::{
    knowledge::Statement,
    model::{Atom, Composite, Construction, Object},
};
use everything_blobs::BlobId;
use everything_db::{PersistentKnowledge, StatementChange};
use everything_server::{
    BLOB_GARBAGE_GRACE_PERIOD, BaseKnowledge, DEFAULT_MAX_BLOB_SIZE, KnowledgeServer,
    ServerOptions, seed_base_knowledge,
};
use reqwest::{
    Client, Method, Response, StatusCode,
    header::{
        ACCEPT_RANGES, ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_ORIGIN, CACHE_CONTROL,
        CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, ETAG, HeaderMap, ORIGIN,
    },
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

    /// Starts a server with the given maximum blob size.
    async fn start_with_max_blob_size(max_blob_size: u64) -> Self {
        Self::start_with_cors_and_max_blob_size(|_| {}, CorsLayer::new(), max_blob_size).await
    }

    /// Starts a server after `seed` has been applied to the freshly created
    /// knowledge base, with the given cross-origin policy.
    async fn start_with_cors(seed: impl FnOnce(&mut PersistentKnowledge), cors: CorsLayer) -> Self {
        Self::start_with_cors_and_max_blob_size(seed, cors, DEFAULT_MAX_BLOB_SIZE).await
    }

    async fn start_with_cors_and_max_blob_size(
        seed: impl FnOnce(&mut PersistentKnowledge),
        cors: CorsLayer,
        max_blob_size: u64,
    ) -> Self {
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
                max_blob_size,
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

    /// The blob directory that belongs to the served knowledge base.
    fn blob_directory(&self) -> PathBuf {
        let mut path = self.path.clone().into_os_string();
        path.push(".blobs");

        PathBuf::from(path)
    }

    /// The file path of a stored blob below the blob directory.
    fn blob_path(&self, id: &str) -> PathBuf {
        self.blob_directory()
            .join(&id[..2])
            .join(&id[2..4])
            .join(id)
    }

    /// Sets the modification time of a stored blob to `age` ago.
    fn backdate_blob(&self, id: &str, age: Duration) {
        let path = self.blob_path(id);
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap_or_else(|error| panic!("failed to open {}: {error}", path.display()));

        file.set_times(FileTimes::new().set_modified(SystemTime::now() - age))
            .unwrap_or_else(|error| {
                panic!("failed to set the time of {}: {error}", path.display())
            });
    }

    async fn upload(&self, bytes: &[u8]) -> Response {
        self.client
            .post(self.url("/api/v1/blobs"))
            .body(bytes.to_vec())
            .send()
            .await
            .expect("the request succeeds")
    }

    /// Uploads `bytes` and returns the id that the server computed.
    async fn upload_id(&self, bytes: &[u8]) -> String {
        let response = self.upload(bytes).await;

        assert_eq!(response.status(), StatusCode::CREATED);

        let json = response
            .json::<Value>()
            .await
            .expect("the upload response is JSON");

        json["id"]
            .as_str()
            .expect("the upload response carries a string id")
            .to_owned()
    }

    async fn blob_ids(&self) -> Vec<String> {
        let response = self.get("/api/v1/blobs").await;

        assert_eq!(response.status(), StatusCode::OK);

        response
            .json::<Vec<String>>()
            .await
            .expect("the blob list is a JSON array of strings")
    }

    async fn get_range(&self, id: &str, range: &str) -> Response {
        self.client
            .get(self.url(&format!("/api/v1/blobs/{id}")))
            .header("range", range)
            .send()
            .await
            .expect("the request succeeds")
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

    /// Runs garbage collection and returns the response body.
    async fn collect_garbage(&self, body: &Value) -> Value {
        let response = self.post("/api/v1/collectGarbage", body).await;

        assert_eq!(response.status(), StatusCode::OK);

        response
            .json::<Value>()
            .await
            .expect("the garbage collection response is JSON")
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

/// Builds a canonical reference object: a composite with exactly one
/// `blob_reference ·· <32 id bytes>` property.
fn blob_reference(id: &str) -> Object {
    let id = id.parse::<BlobId>().expect("the test uses a valid blob id");
    let property = Construction::new(
        Atom::BLOB_REFERENCE.into(),
        Composite::from(id.0.as_slice()).into(),
    )
    .into();

    Composite::from([property]).into()
}

/// A valid statement object that is a canonical blob reference.
fn blob_statement_object(id: &str) -> Object {
    blob_reference(id)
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
async fn adds_the_minimal_base_knowledge_to_an_empty_knowledge() {
    let server = TestServer::start().await;

    let expected_atoms = BaseKnowledge::Base
        .knowledge()
        .clone()
        .known_atoms()
        .count();
    assert!(expected_atoms > 0);

    let response = server
        .post("/api/v1/addBaseKnowledge", &json!({"withNames": false}))
        .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let atoms = server
        .get("/api/v1/knownAtoms")
        .await
        .json::<Vec<String>>()
        .await
        .expect("the known atoms are a JSON array of strings");
    assert_eq!(atoms.len(), expected_atoms);

    // The minimal base does not name the built-in atoms.
    let names = server
        .post("/api/v1/valuesOf", &atom_object(Atom::NAME))
        .await
        .json::<Value>()
        .await
        .expect("the response is JSON");
    assert_eq!(names, json!([]));

    // Applying the base again must not duplicate its statements.
    let response = server.post("/api/v1/addBaseKnowledge", &json!({})).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let atoms_again = server
        .get("/api/v1/knownAtoms")
        .await
        .json::<Vec<String>>()
        .await
        .expect("the known atoms are a JSON array of strings");
    assert_eq!(atoms_again, atoms);

    server.shutdown().await;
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
        .post("/api/v1/addBaseKnowledge", &json!({"withNames": true}))
        .await;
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
        .post("/api/v1/addBaseKnowledge", &json!({"withNames": true}))
        .await;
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

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_else(|| panic!("missing header {name}"))
}

fn assert_cache_headers(headers: &HeaderMap, id: &str) {
    assert_eq!(header_str(headers, ETAG.as_str()), format!("\"{id}\""));
    assert_eq!(header_str(headers, CACHE_CONTROL.as_str()), "immutable");
    assert_eq!(header_str(headers, ACCEPT_RANGES.as_str()), "bytes");
    assert_eq!(
        header_str(headers, CONTENT_TYPE.as_str()),
        "application/octet-stream"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn uploads_and_serves_blobs_with_the_hash_as_id() {
    let server = TestServer::start().await;
    let content = b"hello blob";

    let id = server.upload_id(content).await;
    assert_eq!(id, blake3::hash(content).to_hex().to_string());

    let response = server.get(&format!("/api/v1/blobs/{id}")).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_cache_headers(response.headers(), &id);
    assert_eq!(
        header_str(response.headers(), CONTENT_LENGTH.as_str()),
        "10"
    );

    let bytes = response.bytes().await.expect("the body is readable");
    assert_eq!(bytes.as_ref(), content);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn head_reports_the_size_without_a_body() {
    let server = TestServer::start().await;
    let content = b"hello blob";
    let id = server.upload_id(content).await;

    let response = server
        .client
        .head(server.url(&format!("/api/v1/blobs/{id}")))
        .send()
        .await
        .expect("the request succeeds");

    assert_eq!(response.status(), StatusCode::OK);
    assert_cache_headers(response.headers(), &id);
    assert_eq!(
        header_str(response.headers(), CONTENT_LENGTH.as_str()),
        content.len().to_string()
    );
    assert!(
        response
            .bytes()
            .await
            .expect("the body is readable")
            .is_empty()
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn serves_single_byte_ranges() {
    let server = TestServer::start().await;
    let content = b"hello blob";
    let id = server.upload_id(content).await;
    let path = format!("/api/v1/blobs/{id}");

    let response = server.get_range(&id, "bytes=0-2").await;
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    assert_cache_headers(response.headers(), &id);
    assert_eq!(
        header_str(response.headers(), CONTENT_RANGE.as_str()),
        "bytes 0-2/10"
    );
    assert_eq!(header_str(response.headers(), CONTENT_LENGTH.as_str()), "3");
    assert_eq!(
        response
            .bytes()
            .await
            .expect("the body is readable")
            .as_ref(),
        b"hel"
    );

    let response = server.get_range(&id, "bytes=2-").await;
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        header_str(response.headers(), CONTENT_RANGE.as_str()),
        "bytes 2-9/10"
    );
    assert_eq!(
        response
            .bytes()
            .await
            .expect("the body is readable")
            .as_ref(),
        b"llo blob"
    );

    let response = server.get_range(&id, "bytes=-3").await;
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        header_str(response.headers(), CONTENT_RANGE.as_str()),
        "bytes 7-9/10"
    );
    assert_eq!(
        response
            .bytes()
            .await
            .expect("the body is readable")
            .as_ref(),
        b"lob"
    );

    let response = server.get_range(&id, "bytes=100-").await;
    assert_eq!(response.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(
        header_str(response.headers(), CONTENT_RANGE.as_str()),
        "bytes */10"
    );

    // An ignored (malformed) range still serves the whole blob.
    let response = server.get_range(&id, "bytes=0-1,3-4").await;
    assert_eq!(response.status(), StatusCode::OK);

    // A plain GET is unaffected.
    let response = server.get(&path).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .bytes()
            .await
            .expect("the body is readable")
            .as_ref(),
        content
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn lists_uploaded_blobs_and_ignores_temporary_files() {
    let server = TestServer::start().await;

    let first = server.upload_id(b"first").await;
    let second = server.upload_id(b"second").await;

    let mut expected = vec![first, second];
    expected.sort();
    assert_eq!(server.blob_ids().await, expected);

    let temporary = server.blob_directory().join(".tmp");
    std::fs::create_dir_all(&temporary).expect("the temporary directory is created");
    std::fs::write(temporary.join("incomplete"), b"not a blob")
        .expect("the temporary file is written");

    // The garbage file is not a blob, and the store still lists both blobs.
    assert_eq!(server.blob_ids().await, expected);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn deduplicates_identical_uploads() {
    let server = TestServer::start().await;
    let content = b"the same bytes";

    let first = server.upload_id(content).await;
    let second = server.upload_id(content).await;

    assert_eq!(first, second);
    assert_eq!(server.blob_ids().await, vec![first]);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn rejects_oversized_uploads_without_storing_them() {
    let server = TestServer::start_with_max_blob_size(4).await;

    let response = server.upload(b"too large").await;
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);

    assert!(server.blob_ids().await.is_empty());

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn rejects_malformed_ids_and_reports_absent_ones() {
    let server = TestServer::start().await;

    let response = server.get("/api/v1/blobs/not-a-blob").await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let uppercase = "A".repeat(64);
    let response = server.get(&format!("/api/v1/blobs/{uppercase}")).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let absent = "0".repeat(64);
    let response = server.get(&format!("/api/v1/blobs/{absent}")).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    let response = server
        .client
        .head(server.url(&format!("/api/v1/blobs/{absent}")))
        .send()
        .await
        .expect("the request succeeds");
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn garbage_collection_removes_only_unreferenced_blobs_on_apply() {
    let referenced_content = b"referenced blob";
    let unreferenced_content = b"unreferenced blob";
    let referenced = blake3::hash(referenced_content).to_hex().to_string();
    let unreferenced = blake3::hash(unreferenced_content).to_hex().to_string();
    let statement = Statement {
        atom: Atom(1),
        object: blob_statement_object(&referenced),
    };

    let server = TestServer::start_with(|knowledge| {
        knowledge
            .store(std::iter::once(StatementChange::Add(&statement)))
            .expect("the referencing statement is stored");
    })
    .await;

    assert_eq!(server.upload_id(referenced_content).await, referenced);
    assert_eq!(server.upload_id(unreferenced_content).await, unreferenced);

    // Only the unreferenced blob is old enough to collect.
    server.backdate_blob(&unreferenced, 2 * BLOB_GARBAGE_GRACE_PERIOD);

    // An empty JSON object is a dry run.
    let dry_run = server.collect_garbage(&json!({})).await;

    assert_eq!(dry_run["dryRun"], true);
    assert_eq!(dry_run["candidates"], json!([unreferenced.clone()]));
    assert_eq!(dry_run["removed"], json!([]));
    assert_eq!(dry_run["bytesFreed"], 0);
    assert_eq!(dry_run["skippedRecent"], json!([]));

    let mut expected = vec![referenced.clone(), unreferenced.clone()];
    expected.sort();
    assert_eq!(server.blob_ids().await, expected);

    let applied = server.collect_garbage(&json!({"dryRun": false})).await;

    assert_eq!(applied["dryRun"], false);
    assert_eq!(applied["candidates"], json!([unreferenced.clone()]));
    assert_eq!(applied["removed"], json!([unreferenced.clone()]));
    assert_eq!(applied["bytesFreed"], unreferenced_content.len() as u64);
    assert_eq!(applied["skippedRecent"], json!([]));

    assert_eq!(server.blob_ids().await, vec![referenced.clone()]);

    let response = server.get(&format!("/api/v1/blobs/{referenced}")).await;
    assert_eq!(response.status(), StatusCode::OK);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn garbage_collection_skips_a_fresh_unreferenced_blob() {
    let server = TestServer::start().await;
    let content = b"fresh blob";
    let id = server.upload_id(content).await;

    let result = server.collect_garbage(&json!({"dryRun": false})).await;

    assert_eq!(result["candidates"], json!([]));
    assert_eq!(result["removed"], json!([]));
    assert_eq!(result["bytesFreed"], 0);
    assert_eq!(result["skippedRecent"], json!([id.clone()]));

    assert_eq!(server.blob_ids().await, vec![id]);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn garbage_collection_keeps_a_nested_reference() {
    let content = b"nested blob";
    let id = blake3::hash(content).to_hex().to_string();

    // The canonical reference object is the value of a `contains` construction,
    // which itself sits inside the statement object.
    let nested: Object = Construction::new(Atom::CONTAINS.into(), blob_reference(&id)).into();
    let statement = Statement {
        atom: Atom(2),
        object: nested,
    };

    let server = TestServer::start_with(|knowledge| {
        knowledge
            .store(std::iter::once(StatementChange::Add(&statement)))
            .expect("the nested statement is stored");
    })
    .await;

    assert_eq!(server.upload_id(content).await, id);
    server.backdate_blob(&id, 2 * BLOB_GARBAGE_GRACE_PERIOD);

    let result = server.collect_garbage(&json!({"dryRun": false})).await;

    assert_eq!(result["candidates"], json!([]));
    assert_eq!(result["removed"], json!([]));
    assert_eq!(server.blob_ids().await, vec![id]);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn garbage_collection_rejects_invalid_json() {
    let server = TestServer::start().await;

    let response = server
        .client
        .post(server.url("/api/v1/collectGarbage"))
        .body("{ not json")
        .send()
        .await
        .expect("the request succeeds");

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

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
