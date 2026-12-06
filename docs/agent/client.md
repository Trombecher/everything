# Using everything_client

`everything_client` is a small command-line client for the Everything knowledge
server. It speaks the same `/api/v1` endpoints as any other client, but it needs
no knowledge of the server internals and no parser of its own. The DSL is the
default output: the client sends raw
[Agent Text Format](../spec/Agent%20Text%20Format.md) for the four document
endpoints and unwraps the JSON response envelope into Agent Text output.
`--format json` exchanges the lossless JSON representation instead.

```
MCP client or agent  →  shell  →  everything_client  →  HTTP  →  knowledge_server
```

The client is a convenience wrapper, not a second protocol. The
[protocol guide](README.md) describes the endpoints; this page describes the
CLI.

## Install

From a checkout of the workspace:

```sh
cargo install --path crates/everything_client
# or
cargo build --release -p everything_client
```

`cargo install` puts `everything_client` on `PATH`. A release build leaves the
binary at `target/release/everything_client`. During development, run it through
Cargo instead of building first:

```sh
cargo run -p everything_client -- agent-context
```

The `--` separates Cargo's arguments from the client's.

## Start the server

The client talks to a running server. The examples below store `name` data, so
they use the named base profile:

```sh
knowledge_server knowledge.everything --create --base-with-names --port 3000
# or, from a fresh checkout where the binary is not installed
cargo run -p everything_server -- knowledge.everything --create --base-with-names --port 3000
```

The optional `--base-with-names` flag declares `name` and `parameter_name` and
seeds `name ·· "…"` data for the built-in atoms. It is not needed for DSL names:
built-in atom names are always available, and the stored `name` statements are
data, not aliases.

The client defaults to `http://127.0.0.1:3000`. Override the address with
`--server URL` or the `EVERYTHING_SERVER` environment variable; the command-line
option wins. A base URL may be an origin such as `http://localhost:8080`, the
API root `http://localhost:8080/api/v1`, or any base path that is prefixed to
the API routes. An empty value falls back to the default.

## Quick start

Print the onboarding card. It is local and needs no server:

```sh
everything_client agent-context
```

Evaluate an expression:

```sh
everything_client evaluate 'literal 1 + literal 2'
```

```text
3
```

Create the property classes and a person. This sends one knowledge document
through a heredoc, which keeps the DSL readable and out of the shell's quoting
rules. The ids are illustrative; a real write uses `new` and lets the server
generate them:

```sh
everything_client change-statements <<'EOF'
person = @8001
age = @8002
david = @8003
add person is name ·· "person"
add age is name ·· "age"
add david is name ·· "david"
add person is non_constructed_property ·· ($s |-> literal true)
add age is property_constructor ·· ($s |-> $v |-> is_integer($v))
add david is person
add david is age ·· 42
EOF
```

```text
ok
```

Read the properties of the new atom. The definitions are local to this request,
which is why the output is readable:

```sh
everything_client values-of <<'EOF'
person = @8001
age = @8002
david = @8003
david
EOF
```

```text
{person, name ·· "david", age ·· 42}
```

Read the values under one constructor. `construction-values` takes the full
`[object, constructor]` pair, so the pair is the final line of the request:

```sh
everything_client construction-values <<'EOF'
person = @8001
age = @8002
david = @8003
[david, age]
EOF
```

```text
{42}
```

The stored `name` statements are data, not aliases. The reads above work because
each request defines `person`, `age`, and `david` before its expression. A
request that omits those definitions can still address the atoms as `@8001`,
`@8002`, and `@8003`; the definitions do not carry over.

## Global options

| option | default | meaning |
| --- | --- | --- |
| `--server URL` | `http://127.0.0.1:3000` | Server base URL; also `EVERYTHING_SERVER`. |
| `--timeout SECS` | `60` | Per-request timeout; must be greater than zero. |
| `--format dsl\|json` | `dsl` | Selects the DSL or JSON endpoint variant where one exists. |
| `--raw` | off | Print the backend JSON response instead of unwrapped DSL output. |

`--format` selects the representation for the commands whose request is an
Agent Text document: `evaluate`, `values-of`, `construction-values`, and
`change-statements`. In DSL mode the client sends the raw Agent Text body and
unwraps the JSON response envelope into Agent Text output; it never receives raw
Agent Text response bodies. JSON mode sends and receives the lossless JSON
representation.

The other endpoint commands have fixed request shapes:

| command | request | `--format` effect |
| --- | --- | --- |
| `iterator-values` | JSON `{token, skip, limit}` | Selects the response payload only. |
| `delete-iterator` | JSON `{token}` | None. |
| `serving-path` | none | None. |
| `known-atoms` | none (`GET`) | Renders the bare JSON array as `@id` lines or JSON. |
| `blob put` | raw bytes (`POST`) | None; binary. |
| `blob get` | none (`GET`) | None; binary. |
| `blob list` | none (`GET`) | Renders the bare JSON array as id lines or JSON. |
| `collect-garbage` | JSON `{dryRun}` | Renders a summary or JSON. |
| `validate` | none (`POST`) | Renders the final NDJSON response as a verdict or JSON. |

None of these sends Agent Text. `known-atoms`, `blob list`, `collect-garbage`,
and `validate` are fixed JSON or NDJSON on the wire, and the CLI only renders
them.

`--raw` changes DSL output only: instead of the rendered result, it prints the
underlying JSON response. That applies to `evaluate`, `values-of`,
`construction-values`, and `iterator-values` (one pretty-printed response per
page), to the bare array of `known-atoms` (ignoring its limits) and of
`blob list`, to `collect-garbage`, and to the final validation response of
`validate` (the NDJSON progress stream is not printed). It has no effect in JSON
mode and no effect on commands that print no DSL rendering.

## Commands

| command | input | DSL output | notes |
| --- | --- | --- | --- |
| `agent-context [--full] [TOPIC]` | none | Markdown | Local; never contacts the server. Topics: `guide`, `grammar`, `computation`, `spec`, `models`. |
| `evaluate [INPUT]` | node or object document | object text, or `iterator N` | A lazy set result returns a token instead of values. |
| `values-of [INPUT]` | object document | canonical set | Write `david`, not `literal david`, after defining `david` in the same document. |
| `construction-values [INPUT]` | `[object, constructor]` | canonical set | Takes the full endpoint body, e.g. `[david, age]`; both names need definitions in that document. |
| `change-statements [INPUT]` | knowledge document | `ok` | Applies removals before additions; the server does not validate on write. |
| `iterator-values TOKEN` | token, `--limit`, `--skip`, `--all` | set, then `exhausted: …` | Sends JSON; `--limit` is required unless `--all`. |
| `delete-iterator TOKEN` | token | `ok` | Always succeeds, even for an unknown token; ignores `--format`. |
| `known-atoms` | `--limit`, `--all` | one `@id` per line | Defaults to the first 200 atoms; `--all` removes the limit. |
| `serving-path` | none | path | The knowledge base the server is serving; ignores `--format`. |
| `blob put FILE` | file, or `-` for standard input | the blob id | Uploads raw bytes; prints one 64-character lowercase hex id. |
| `blob get ID` | id, `-o/--output PATH` | the raw bytes | Writes stdout without a newline; ignores `--format`. |
| `blob list` | none | one id per line | `--format json` or `--raw` prints the JSON array. |
| `collect-garbage` | `--apply` | summary | A dry run unless `--apply` is given; `--format json` or `--raw` prints the response JSON. |
| `validate` | `--progress` | `valid: N statements` or `invalid: …` | `--progress` writes progress events to stderr. |

`construction-values` takes the endpoint body as written, which is the two-item
list `[object, constructor]`. The client does not split two arguments.

Every body-taking command follows the same naming rule: a name is available only
if it is a built-in atom name or if the same document defines it. Names in these
examples are request-local definitions, not stored aliases.

`known-atoms` truncates at 200 atoms by default and writes a note to stderr when
it does. Use `--limit N` for a different bound or `--all` for every atom. The
two options conflict, so `known-atoms --limit N --all` is a usage error. In DSL
mode `--raw` prints the full backend array and ignores both limits; in JSON mode
limits still apply.

## Input modes

The four body-taking commands (`evaluate`, `values-of`,
`construction-values`, `change-statements`) share one input rule:

| form | reads |
| --- | --- |
| `everything_client evaluate 'literal 1'` | the positional argument |
| `everything_client evaluate -` | standard input |
| `everything_client evaluate` | standard input |
| `everything_client evaluate --file query.dsl` | the named file |
| `… < query.dsl`, `… <<'EOF' … EOF` | standard input |

A positional argument and `--file` conflict; passing both is a usage error. A
positional argument of `-` means standard input, not a file named `-`.

Prefer stdin or a heredoc for anything longer than a single expression:

- A knowledge document is multi-line by nature, and a heredoc preserves the
  lines and indentation you can review.
- The DSL uses `⟨`, `⟩`, `··`, `|->`, and `$x`. Single quotes protect them from
  the shell, but nested quotes and `$`-prefixed names make a one-argument
  command error-prone to read and edit.
- Standard input avoids shell history and quoting rules entirely when another
  program generates the document.

```sh
everything_client evaluate <<'EOF'
person = @8001
age = @8002
david = @8003
values(object = literal david, constructor = literal age)
EOF
```

## Workflow

The protocol is read, decide, write:

1. **Read.** Use `evaluate`, `values-of`, or `construction-values`.
2. **Decide.** Evaluate each computation you cannot do reliably in your head.
3. **Write.** Send one knowledge document to `change-statements`.

Then read again. No command reads and writes in one step, and a write is a
batch rather than a transaction with reads. Query the server instead of
fetching everything and filtering locally:

```sh
everything_client evaluate <<'EOF'
person = @8001
age = @8002
david = @8003
values(object = literal david, constructor = literal age)
EOF
everything_client evaluate <<'EOF'
person = @8001
age = @8002
david = @8003
atoms_with_property(literal (name ·· "david"))
EOF
```

The first returns the lazy set of ages (`42`); page it to see `{42}`. The second
returns an iterator over the atoms whose properties include exactly the property
object `name ·· "david"`. Its pages contain `{david}` because this request defines
`david`; without that definition they would contain `{@8003}`.
`atoms_with_property` takes a property, not a constructor: `literal name` would
ask for atoms that have the bare atom `name` as a property and find none.

`evaluate` may return an object or an iterator. A materialised result prints as
object text; a lazily computed set prints `iterator N`. See the
[protocol guide](README.md#paging-and-cost) for the cost rules behind that
distinction.

## Iterators

When `evaluate` prints `iterator N`, `N` is a server-side token, not a result.
Tokens on this page are illustrative; a real token is the number returned by
your own `evaluate` response.

```sh
everything_client evaluate <<'EOF'
person = @8001
age = @8002
david = @8003
values(object = literal david, constructor = literal age)
EOF
```

```text
iterator 1
```

Page it with `iterator-values`:

```sh
everything_client iterator-values 1 --limit 100
```

```text
{42}
exhausted: true
```

- `--limit` is required unless `--all` is given.
- Every page prints the canonical set and then `exhausted: true` or
  `exhausted: false`.
- `exhausted: true` means the page was the last one and the server has already
  deleted the iterator. Calling `iterator-values` again is a `404`.
- If you stop early, call `delete-iterator N` so the server can release the
  snapshot.
- `--all` fetches every page before writing anything, so a later failure leaves
  no partial output. Without `--limit` its pages hold 100 values. In DSL mode
  each page is printed in turn; in JSON mode the pages are one array.
- `--skip N` discards values before the first page and applies only to the
  first page. With `--all`, later pages continue after the first.
- If a page is empty but not exhausted, the client reports a protocol error.

`--all` is bounded to 10,000 pages. That is a safety net, not a paging
strategy: a large set is still a large result.

## Blobs

The server stores opaque bytes beside the knowledge base. A blob id is the
BLAKE3-256 hash of the content as exactly 64 lowercase hexadecimal characters.
The commands read and write binary data; they do not go through the DSL or JSON
object format.

Upload a file and print its id:

```sh
everything_client blob put logo.png
```

```text
3f0c…
```

`-` reads standard input as bytes, not as UTF-8 text:

```sh
tar -czf - src | everything_client blob put -
```

Download to a file with `-o`. Existing parent directories are required; the
client does not create them:

```sh
everything_client blob get 3f0c… -o downloads/logo.png
```

Without `-o`, the raw bytes go to standard output and no newline is appended.
Redirect or pipe them when the content is not text:

```sh
everything_client blob get 3f0c… > logo.png
```

List the stored ids, one per line:

```sh
everything_client blob list
```

`--format json` or `--raw` prints the JSON array instead. `blob get` ignores
`--format` because its output is always the bytes. Uploads are deduplicated, so
putting the same content twice prints the same id.

The server's default upload limit is 256 MiB; a larger body is rejected with
`413`. The server must be running the knowledge base that owns the blob
directory: blobs live in `<knowledge base path>.blobs`, not in the knowledge
base file, and the client cannot reach them through a server that serves a
different knowledge base.

## Garbage collection

`collect-garbage` removes blobs that no statement refers to. A statement refers
to a blob with a canonical reference object: a composite with exactly one
`blob_reference ·· [x01, x23, …, xef]` property, whose value is canonical bytes
of the 32 id bytes. A blob that is still mentioned anywhere inside a statement's
object is kept. GC also recognizes the `blob_reference` marker itself, so a bare
marker with a canonical id is marked conservatively; raw byte lists and open,
non-canonical lists are not references.

Without `--apply` the command is a dry run. It lists candidates but deletes
nothing:

```sh
everything_client collect-garbage
```

```text
dry run: true
candidates: 1
removed: 0
bytes freed: 0
skipped recent: 0
candidate 3f0c…
```

`--apply` deletes the candidates and reports what was removed:

```sh
everything_client collect-garbage --apply
```

```text
dry run: false
candidates: 1
removed: 1
bytes freed: 1234
skipped recent: 0
candidate 3f0c…
```

Unreferenced blobs younger than one hour are listed as
`skipped recent: N` and are not removed. The grace period protects an upload
that is not yet referenced. `--format json` or `--raw` prints the full response
instead:

```json
{
  "dryRun": false,
  "candidates": ["<id>"],
  "removed": ["<id>"],
  "bytesFreed": 1234,
  "skippedRecent": []
}
```

Deletion through this command is permanent. Move a blob aside before collecting
if you need reversible removal.

## JSON mode

Use `--format json` when another program consumes the output or when you need
the typed representation. In this mode `INPUT` is a JSON body:

| command | request body |
| --- | --- |
| `evaluate` | a `JsonObject` |
| `values-of` | a `JsonObject` |
| `construction-values` | `{"object": …, "constructor": …}` |
| `change-statements` | `{"atom": "<id>", "remove": […], "add": […]}` |

A `JsonObject` is tagged by `"type"`: `atom`, `integer`, `character`, `byte`,
`bytes`, `text`, `construction`, `composite`, or `set`. Atom ids and integers
travel as decimal strings so no precision is lost:

```json
{"type": "atom", "value": "123"}
```

A non-empty list of bytes is `{"type": "bytes", "bytes": [1, 2, 3]}`.

Here is a complete call. `<id>` stands for a decimal atom id, such as one
printed by `known-atoms`; JSON does not accept a DSL alias in its place:

```sh
everything_client --format json values-of '{"type": "atom", "value": "<id>"}'
```

```json
[{"type": "atom", "value": "…"}]
```

The response is an array of `JsonObject` properties; the placeholder result is
one bare atom property.

Three differences from DSL mode matter:

- **Ids, not names.** Aliases are a DSL feature: the built-in names and the
  definitions of the document being compiled. JSON bodies are not compiled, so
  they never resolve aliases; use the decimal id in every `JsonAtom`.
- **One atom per write.** A `change-statements` request names a single `atom`
  and lists the `remove` and `add` values for it. The DSL knowledge document can
  change several atoms at once; in JSON mode send one request per atom.
- **Only nodes compute.** Evaluating a plain data object such as
  `{"type": "integer", "value": "2"}` returns `undefined`. Wrap data in an
  explicit `node_literal` construction (or use DSL `literal`) before evaluating
  it.

Responses are the typed shapes from `everything_wire`:

| command | response |
| --- | --- |
| `evaluate` | `{"kind": "object", "object": …}` or `{"kind": "iterator", "token": …}` |
| `values-of`, `construction-values` | an array of `JsonObject` |
| `iterator-values` | `{"objects": […], "exhausted": …}`, or an array of pages with `--all` |
| `validate` | a `JsonValidationResponse` |

Output is pretty-printed JSON on stdout. `--raw` has no additional effect in
JSON mode. `change-statements` and `delete-iterator` still print `ok`, and
`serving-path` still prints the path.

The DSL remains the recommendation for agents: it is compact, canonical, and
does not require constructing tagged JSON trees. JSON mode is for typed
consumers and scripts.

## Errors and exit codes

| code | meaning |
| --- | --- |
| `0` | Success, including `undefined` and `invalid_object` results. |
| `1` | Input, transport, protocol, or server error. |
| `2` | Command-line usage error, such as an unknown option, a missing required argument, or a zero limit. |

Diagnostics go to stderr; stdout carries only data. A failed command prints one
`error: …` line to stderr:

```text
error: transport error: error sending request for url (http://127.0.0.1:3000/api/v1/servingPath)
```

That usually means no server is listening at the configured address. A document
that does not compile is a `422` whose body is the error, the offending source
line, and a caret:

```text
1:12: expected an expression
literal 1 +
           ^
```

The client forwards that body as part of its error message. `undefined` and
`invalid_object` are ordinary `200` results, not errors.

## Agent workflow

Start with the local card before making any HTTP request:

```sh
everything_client agent-context
```

It fits into a context window and lists the commands, the text essentials, and
the write rules. When you need more, request one topic or append everything:

```sh
everything_client agent-context guide
everything_client agent-context grammar
everything_client agent-context computation
everything_client agent-context spec
everything_client agent-context models
everything_client agent-context --full
```

`--full` prints the card first, then the guide, grammar, computation,
specification, and common models. `--full` and a topic are mutually exclusive;
passing both is a usage error.

`agent-context` is local Markdown embedded in the binary. It ignores `--server`,
`--timeout`, and `--format`; the output does not change when the server does.

## Library usage

The crate is also a library. `EverythingClient` carries the base URL and
timeout, and its `dsl()` and `json()` methods select the representation:

```rust
use everything_client::EverythingClient;
use everything_wire::{JsonAtom, JsonObject};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), everything_client::Error> {
    let client = EverythingClient::new("http://127.0.0.1:3000")?;

    let response = client.dsl().evaluate("literal 1 + literal 2").await?;
    println!("{response:?}");

    let values = client
        .json()
        .values_of(&JsonObject::Atom { value: JsonAtom(1) })
        .await?;
    println!("{values:?}");

    Ok(())
}
```

The `DslApi` methods take and return printed text; the `JsonApi` methods take
and return the `everything_wire` types. Validation progress is delivered through
a callback. The full surface is in the
[crate source](../../crates/everything_client/src/lib.rs) and the
[client module](../../crates/everything_client/src/client/mod.rs).

## Limitations

- **Plain HTTP only.** This build enables no TLS feature, so `https://` URLs do
  not work. Use a local server or a trusted network.
- **No authentication.** The server has no authentication layer; do not expose
  it to an untrusted network through this client.
- **The server must be running** for every command except `agent-context`.
- **`known-atoms` can be large.** It prints 200 atoms by default, but `--all` on
  a big knowledge base is a big result.
- **The documentation is embedded at build time.** The crate reads `docs/`
  through `include_str!`, which is outside the package directory, so it is a
  workspace-only crate for now (`publish = false`). Rebuild after changing the
  docs it embeds.

## See also

- [Agent Text Format](../spec/Agent%20Text%20Format.md) — the normative text
  grammar and the objects it denotes.
- [Blob Store](../spec/Blob%20Store.md) — the on-disk layout of the blob
  directory that the `blob` commands use.
- [Using the Knowledge Server](README.md) — the protocol: endpoints, paging,
  errors, and a worked transaction.
- [Grammar card](grammar.md) — a one-page construct reference.
- [Computation in Agent Text Format](computation.md) — how objects evaluate.
