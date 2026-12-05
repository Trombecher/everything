mod common;

use std::{
    fs::FileTimes,
    process::{Output, Stdio},
    time::{Duration, SystemTime},
};

use common::TestServer;
use tokio::{io::AsyncWriteExt, process::Command, time::timeout};

const BIN: &str = env!("CARGO_BIN_EXE_everything_client");
const CLI_TIMEOUT: Duration = Duration::from_secs(30);

/// The result of running the client binary.
struct RunOutput {
    output: Output,
    stdout: String,
    stderr: String,
}

impl RunOutput {
    fn success(&self) -> bool {
        self.output.status.success()
    }

    fn code(&self) -> Option<i32> {
        self.output.status.code()
    }
}

/// Runs the client binary with the given arguments and optional standard input.
async fn run_raw(args: &[String], stdin: Option<&str>) -> RunOutput {
    run_raw_with_env(args, stdin, &[]).await
}

/// Runs the client binary with extra environment variables.
async fn run_raw_with_env(
    args: &[String],
    stdin: Option<&str>,
    environment: &[(&str, &str)],
) -> RunOutput {
    let mut command = Command::new(BIN);

    command
        .kill_on_drop(true)
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    for (key, value) in environment {
        command.env(key, value);
    }

    let mut child = command.spawn().expect("the client binary starts");

    if let Some(input) = stdin {
        let mut handle = child.stdin.take().expect("standard input is piped");
        handle
            .write_all(input.as_bytes())
            .await
            .expect("the input is written");
        drop(handle);
    }

    let output = timeout(CLI_TIMEOUT, child.wait_with_output())
        .await
        .expect("the client does not hang")
        .expect("the client output is readable");

    RunOutput {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8(output.stderr.clone()).expect("stderr is UTF-8"),
        output,
    }
}

/// Runs the client binary with `--server` before the subcommand.
async fn run(server: &str, args: &[&str], stdin: Option<&str>) -> RunOutput {
    let mut full = vec!["--server".to_owned(), server.to_owned()];
    full.extend(args.iter().map(|argument| (*argument).to_owned()));

    run_raw(&full, stdin).await
}

#[tokio::test(flavor = "current_thread")]
async fn agent_context_works_without_a_server() {
    let run = run_raw(&["agent-context".to_owned()], None).await;

    assert!(run.success());
    assert!(run.stdout.contains('#'), "the stdout is {}", run.stdout);
    assert!(
        run.stdout.contains("evaluate"),
        "the stdout is {}",
        run.stdout
    );
}

#[tokio::test(flavor = "current_thread")]
async fn agent_context_full_contains_the_card_and_computation_section() {
    let run = run_raw(&["agent-context".to_owned(), "--full".to_owned()], None).await;

    assert!(run.success());
    assert!(
        run.stdout.contains("Agent Context Card"),
        "the stdout is {}",
        run.stdout
    );
    assert!(
        run.stdout.contains("# Computation"),
        "the stdout is {}",
        run.stdout
    );
}

#[tokio::test(flavor = "current_thread")]
async fn agent_context_tolerates_a_closed_stdout() {
    let mut command = Command::new(BIN);

    command
        .kill_on_drop(true)
        .args(["agent-context", "--full"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let mut child = command.spawn().expect("the client binary starts");
    drop(child.stdout.take());

    let status = timeout(CLI_TIMEOUT, child.wait())
        .await
        .expect("the client does not hang")
        .expect("the client output is readable");

    assert!(status.success(), "the client exited with {status}");
}

#[tokio::test(flavor = "current_thread")]
async fn evaluate_prints_the_object() {
    let server = TestServer::start().await;

    let run = run(&server.url(), &["evaluate", "literal 1 + literal 2"], None).await;

    assert!(run.success());
    assert_eq!(run.stdout, "3\n");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn evaluate_prints_with_the_request_local_alias() {
    let server = TestServer::start().await;

    let aliased = run(&server.url(), &["evaluate", "x = @7\nliteral x"], None).await;

    assert!(aliased.success(), "the stderr is {}", aliased.stderr);
    assert_eq!(aliased.stdout, "x\n");

    // A single-line expression without definitions still prints the atom id.
    let plain = run(&server.url(), &["evaluate", "literal @7"], None).await;

    assert!(plain.success(), "the stderr is {}", plain.stderr);
    assert_eq!(plain.stdout, "@7\n");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn change_statements_reads_standard_input() {
    let server = TestServer::start().await;

    let change = run(
        &server.url(),
        &["change-statements"],
        Some("add @1 is 1\nadd @1 is 2\n"),
    )
    .await;
    assert!(change.success(), "the stderr is {}", change.stderr);

    let values = run(&server.url(), &["values-of", "@1"], None).await;
    assert!(values.success(), "the stderr is {}", values.stderr);
    assert_eq!(values.stdout, "{1, 2}\n");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn evaluate_reports_a_dsl_error() {
    let server = TestServer::start().await;

    let run = run(&server.url(), &["evaluate", "literal 1 +"], None).await;

    assert_eq!(run.code(), Some(1));
    assert!(run.stdout.is_empty(), "the stdout is {}", run.stdout);
    assert!(run.stderr.contains("422"), "the stderr is {}", run.stderr);
    assert!(run.stderr.contains("1:"), "the stderr is {}", run.stderr);
    assert!(run.stderr.contains('^'), "the stderr is {}", run.stderr);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn json_format_prints_the_values_array() {
    let server = TestServer::start().await;

    let change = run(
        &server.url(),
        &["--format", "json", "change-statements"],
        Some(r#"{"atom":"1","add":[{"type":"integer","value":"7"}],"remove":[]}"#),
    )
    .await;
    assert!(change.success(), "the stderr is {}", change.stderr);

    let values = run(
        &server.url(),
        &["--format", "json", "values-of"],
        Some(r#"{"type":"atom","value":"1"}"#),
    )
    .await;
    assert!(values.success(), "the stderr is {}", values.stderr);
    assert!(values.stdout.contains("\"type\": \"integer\""));
    assert!(values.stdout.contains("\"value\": \"7\""));

    let parsed: serde_json::Value =
        serde_json::from_str(&values.stdout).expect("the stdout is JSON");
    assert_eq!(
        parsed,
        serde_json::json!([{"type": "integer", "value": "7"}])
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn iterates_a_lazy_set_until_it_is_exhausted() {
    let server = TestServer::start_with_base().await;

    let change = run(
        &server.url(),
        &["change-statements"],
        Some("add @1 is 1\nadd @1 is 2\n"),
    )
    .await;
    assert!(change.success(), "the stderr is {}", change.stderr);

    let evaluate = run(
        &server.url(),
        &["evaluate", "properties_of(literal @1)"],
        None,
    )
    .await;
    assert!(evaluate.success(), "the stderr is {}", evaluate.stderr);
    let token = evaluate
        .stdout
        .trim()
        .strip_prefix("iterator ")
        .unwrap_or_else(|| panic!("the stdout is {}", evaluate.stdout))
        .parse::<u64>()
        .expect("the token is a number");

    let token_arg = token.to_string();
    let page = run(
        &server.url(),
        &["iterator-values", token_arg.as_str(), "--limit", "10"],
        None,
    )
    .await;
    assert!(page.success(), "the stderr is {}", page.stderr);
    assert_eq!(page.stdout, "{1, 2}\nexhausted: true\n");

    let reused = run(
        &server.url(),
        &["iterator-values", token_arg.as_str(), "--limit", "10"],
        None,
    )
    .await;
    assert_eq!(reused.code(), Some(1));
    assert!(
        reused.stderr.contains("404"),
        "the stderr is {}",
        reused.stderr
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn iterator_values_all_reads_every_page() {
    let server = TestServer::start_with_base().await;

    let change = run(
        &server.url(),
        &["change-statements"],
        Some("add @1 is 1\nadd @1 is 2\nadd @1 is 3\n"),
    )
    .await;
    assert!(change.success(), "the stderr is {}", change.stderr);

    let evaluate = run(
        &server.url(),
        &["evaluate", "properties_of(literal @1)"],
        None,
    )
    .await;
    assert!(evaluate.success(), "the stderr is {}", evaluate.stderr);
    let token = evaluate
        .stdout
        .trim()
        .strip_prefix("iterator ")
        .unwrap_or_else(|| panic!("the stdout is {}", evaluate.stdout))
        .to_owned();

    let pages = run(
        &server.url(),
        &["iterator-values", token.as_str(), "--all", "--limit", "1"],
        None,
    )
    .await;

    assert!(pages.success(), "the stderr is {}", pages.stderr);
    for value in ["{1}", "{2}", "{3}"] {
        assert!(
            pages.stdout.contains(value),
            "the stdout is {}",
            pages.stdout
        );
    }
    assert!(
        pages.stdout.contains("exhausted: true"),
        "the stdout is {}",
        pages.stdout
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn known_atoms_reports_truncation() {
    let server = TestServer::start().await;

    let change = run(
        &server.url(),
        &["change-statements"],
        Some("add @1 is 1\nadd @2 is 2\n"),
    )
    .await;
    assert!(change.success(), "the stderr is {}", change.stderr);

    let atoms = run(&server.url(), &["known-atoms", "--limit", "1"], None).await;

    assert!(atoms.success(), "the stderr is {}", atoms.stderr);
    assert_eq!(atoms.stdout.lines().count(), 1);
    assert!(
        atoms.stdout.starts_with('@'),
        "the stdout is {}",
        atoms.stdout
    );
    assert!(
        atoms.stderr.contains("note: showing first 1 atoms"),
        "the stderr is {}",
        atoms.stderr
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn known_atoms_json_mode_reports_truncation() {
    let server = TestServer::start().await;

    let change = run(
        &server.url(),
        &["change-statements"],
        Some("add @1 is 1\nadd @2 is 2\n"),
    )
    .await;
    assert!(change.success(), "the stderr is {}", change.stderr);

    let atoms = run(
        &server.url(),
        &["--format", "json", "known-atoms", "--limit", "1"],
        None,
    )
    .await;

    assert!(atoms.success(), "the stderr is {}", atoms.stderr);

    let parsed: serde_json::Value =
        serde_json::from_str(&atoms.stdout).expect("the stdout is JSON");
    let parsed = parsed.as_array().expect("the stdout is a JSON array");
    assert_eq!(parsed.len(), 1);
    assert!(
        atoms.stderr.contains("note: showing first 1 atoms"),
        "the stderr is {}",
        atoms.stderr
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn serving_path_prints_the_served_knowledge_base() {
    let server = TestServer::start().await;

    let run = run(&server.url(), &["serving-path"], None).await;

    assert!(run.success(), "the stderr is {}", run.stderr);
    assert_eq!(
        run.stdout.trim_end(),
        server.path().to_string_lossy().as_ref()
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn everything_server_environment_variable_selects_the_server() {
    let server = TestServer::start().await;
    let url = server.url();

    let change = run(&url, &["change-statements"], Some("add @1 is 1\n")).await;
    assert!(change.success(), "the stderr is {}", change.stderr);

    let run = run_raw_with_env(
        &["values-of".to_owned(), "@1".to_owned()],
        None,
        &[("EVERYTHING_SERVER", url.as_str())],
    )
    .await;

    assert!(run.success(), "the stderr is {}", run.stderr);
    assert_eq!(run.stdout, "{1}\n");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn validate_reports_an_empty_knowledge() {
    let server = TestServer::start().await;

    let run = run(&server.url(), &["validate"], None).await;

    assert!(run.success(), "the stderr is {}", run.stderr);
    assert_eq!(run.stdout, "valid: 0 statements\n");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn an_unreachable_server_is_reported() {
    let run = run("http://127.0.0.1:1", &["serving-path"], None).await;

    assert_eq!(run.code(), Some(1));
    assert!(run.stdout.is_empty(), "the stdout is {}", run.stdout);
    assert!(
        run.stderr.contains("transport error"),
        "the stderr is {}",
        run.stderr
    );
}

#[tokio::test(flavor = "current_thread")]
async fn raw_prints_the_backend_json() {
    let server = TestServer::start().await;

    let run = run(&server.url(), &["--raw", "evaluate", "literal 1"], None).await;

    assert!(run.success(), "the stderr is {}", run.stderr);
    assert!(
        run.stdout.contains("\"kind\""),
        "the stdout is {}",
        run.stdout
    );
    assert!(
        run.stdout.contains("\"object\""),
        "the stdout is {}",
        run.stdout
    );

    let parsed: serde_json::Value = serde_json::from_str(&run.stdout).expect("the stdout is JSON");
    assert_eq!(parsed, serde_json::json!({"kind": "object", "object": "1"}));

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn global_flags_are_accepted_after_the_subcommand() {
    let server = TestServer::start().await;

    let change = run(&server.url(), &["change-statements"], Some("add @1 is 1\n")).await;
    assert!(change.success(), "the stderr is {}", change.stderr);

    let run = run_raw(
        &[
            "values-of".to_owned(),
            "@1".to_owned(),
            "--server".to_owned(),
            server.url(),
            "--format".to_owned(),
            "dsl".to_owned(),
        ],
        None,
    )
    .await;

    assert!(run.success(), "the stderr is {}", run.stderr);
    assert_eq!(run.stdout, "{1}\n");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn rejects_a_zero_limit() {
    let known = run_raw(
        &[
            "known-atoms".to_owned(),
            "--limit".to_owned(),
            "0".to_owned(),
        ],
        None,
    )
    .await;

    assert_eq!(known.code(), Some(2));
    assert!(
        known.stderr.contains("limit must be greater than zero"),
        "the stderr is {}",
        known.stderr
    );

    let iterator = run_raw(
        &[
            "iterator-values".to_owned(),
            "1".to_owned(),
            "--limit".to_owned(),
            "0".to_owned(),
        ],
        None,
    )
    .await;

    assert_eq!(iterator.code(), Some(2));
    assert!(
        iterator.stderr.contains("limit must be greater than zero"),
        "the stderr is {}",
        iterator.stderr
    );
}

#[tokio::test(flavor = "current_thread")]
async fn blobs_round_trip_through_the_cli() {
    let server = TestServer::start().await;
    let directory = tempfile::tempdir().expect("the temporary directory is created");
    let source = directory.path().join("source.bin");
    let bytes = b"\x00binary\xffcontent\n";
    std::fs::write(&source, bytes).expect("the source file is written");

    let put = run(
        &server.url(),
        &["blob", "put", source.to_str().expect("the path is UTF-8")],
        None,
    )
    .await;
    assert!(put.success(), "the stderr is {}", put.stderr);

    let id = put.stdout.trim().to_owned();
    assert_eq!(id, blake3::hash(bytes).to_hex().as_str());
    assert_eq!(put.stdout, format!("{id}\n"));

    let list = run(&server.url(), &["blob", "list"], None).await;
    assert!(list.success(), "the stderr is {}", list.stderr);
    assert_eq!(list.stdout, format!("{id}\n"));

    let json = run(&server.url(), &["--format", "json", "blob", "list"], None).await;
    assert!(json.success(), "the stderr is {}", json.stderr);

    let parsed: serde_json::Value = serde_json::from_str(&json.stdout).expect("the stdout is JSON");
    assert_eq!(parsed, serde_json::json!([id.clone()]));

    let raw = run(&server.url(), &["--raw", "blob", "list"], None).await;
    assert!(raw.success(), "the stderr is {}", raw.stderr);
    assert_eq!(raw.stdout, json.stdout);

    let download = directory.path().join("download.bin");
    let get = run(
        &server.url(),
        &[
            "blob",
            "get",
            &id,
            "-o",
            download.to_str().expect("the path is UTF-8"),
        ],
        None,
    )
    .await;
    assert!(get.success(), "the stderr is {}", get.stderr);
    assert!(get.stdout.is_empty(), "the stdout is {}", get.stdout);
    assert_eq!(
        std::fs::read(&download).expect("the download is readable"),
        bytes
    );

    let stdout = run(&server.url(), &["blob", "get", &id], None).await;
    assert!(stdout.success(), "the stderr is {}", stdout.stderr);
    assert_eq!(stdout.output.stdout, bytes);

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn blob_put_reads_standard_input() {
    let server = TestServer::start().await;
    let input = "\u{0}from stdin\n";

    let put = run(&server.url(), &["blob", "put", "-"], Some(input)).await;

    assert!(put.success(), "the stderr is {}", put.stderr);
    assert_eq!(
        put.stdout.trim(),
        blake3::hash(input.as_bytes()).to_hex().as_str()
    );

    server.shutdown().await;
}

/// Sets the modification time of a stored blob so that garbage collection may
/// remove it. The layout is `<knowledge base>.blobs/<hh>/<hh>/<id>`.
fn backdate_blob(server: &TestServer, id: &str) {
    let mut root = server.path().into_os_string();
    root.push(".blobs");
    let path = std::path::PathBuf::from(root)
        .join(&id[..2])
        .join(&id[2..4])
        .join(id);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap_or_else(|error| panic!("failed to open {}: {error}", path.display()));

    file.set_times(FileTimes::new().set_modified(SystemTime::now() - Duration::from_hours(2)))
        .unwrap_or_else(|error| panic!("failed to set the time of {}: {error}", path.display()));
}

#[tokio::test(flavor = "current_thread")]
async fn collect_garbage_dry_run_then_apply() {
    let server = TestServer::start().await;
    let content = b"garbage";

    let put = run(&server.url(), &["blob", "put", "-"], Some("garbage")).await;
    assert!(put.success(), "the stderr is {}", put.stderr);
    let id = put.stdout.trim().to_owned();
    assert_eq!(id, blake3::hash(content).to_hex().as_str());

    backdate_blob(&server, &id);

    let dry_run = run(&server.url(), &["collect-garbage"], None).await;
    assert!(dry_run.success(), "the stderr is {}", dry_run.stderr);
    for expected in [
        "dry run: true",
        "candidates: 1",
        "removed: 0",
        "bytes freed: 0",
        "skipped recent: 0",
    ] {
        assert!(
            dry_run.stdout.contains(expected),
            "the stdout is {}",
            dry_run.stdout
        );
    }
    assert!(
        dry_run.stdout.contains(&format!("candidate {id}")),
        "the stdout is {}",
        dry_run.stdout
    );

    // A dry run does not delete anything.
    let list = run(&server.url(), &["blob", "list"], None).await;
    assert!(list.success(), "the stderr is {}", list.stderr);
    assert_eq!(list.stdout, format!("{id}\n"));

    let json = run(
        &server.url(),
        &["--format", "json", "collect-garbage"],
        None,
    )
    .await;
    assert!(json.success(), "the stderr is {}", json.stderr);
    let json: serde_json::Value = serde_json::from_str(&json.stdout).expect("the stdout is JSON");
    assert_eq!(json["dryRun"], true);
    assert_eq!(json["candidates"], serde_json::json!([id.clone()]));

    let apply = run(&server.url(), &["collect-garbage", "--apply"], None).await;
    assert!(apply.success(), "the stderr is {}", apply.stderr);
    for expected in [
        "dry run: false",
        "candidates: 1",
        "removed: 1",
        "bytes freed: 7",
    ] {
        assert!(
            apply.stdout.contains(expected),
            "the stdout is {}",
            apply.stdout
        );
    }

    let list = run(&server.url(), &["blob", "list"], None).await;
    assert!(list.success(), "the stderr is {}", list.stderr);
    assert_eq!(list.stdout, "");

    server.shutdown().await;
}

#[tokio::test(flavor = "current_thread")]
async fn malformed_blob_ids_are_usage_errors() {
    let run = run_raw(
        &["blob".to_owned(), "get".to_owned(), "not-a-blob".to_owned()],
        None,
    )
    .await;

    assert_eq!(run.code(), Some(2));
    assert!(
        run.stderr.contains("invalid blob id"),
        "the stderr is {}",
        run.stderr
    );
}
