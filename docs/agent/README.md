# Using the Knowledge Server

This is the protocol guide for a program or model that reads and writes an
Everything knowledge base. Request and response bodies are written in the
[Agent Text Format](../spec/Agent%20Text%20Format.md). That specification defines
the text and the objects it denotes; this guide defines the exchange around it.

The text is **ephemeral**. The server compiles it to objects, evaluates or stores
the objects, and writes objects back as text. Nothing is stored as text and no
version marker is required.

A knowledge base is a set of statements. A statement is a subject atom together
with a value object. Reading means computing on those statements; writing means
adding and removing them. See [Chapter 2 - Knowledge](../public/2%20-%20Knowledge.md)
for the model.

## The loop

1. **Read.** `evaluate`, `valuesOf`, or `constructionValues` return objects or
   sets of objects.
2. **Decide.** Call `evaluate` for each computation you cannot do in your head.
3. **Write.** Send one knowledge document to `changeStatements`.

Then read again. Writes are batches, not transactions with reads: no endpoint
reads and writes in one step.

## Transport

```
base URL   http://127.0.0.1:3000/api/v1      (knowledge_server <PATH> [--base-with-names])
method     POST unless marked GET
format     ?format=dsl   Agent Text Format
           ?format=json  the lossless JSON wire form (default)
```

- The query parameter selects the format. `Content-Type` is ignored for that
  decision.
- In DSL mode a **request** body is raw `text/plain; charset=utf-8`: one object
  document, one knowledge document, or one list. Do **not** JSON-escape a
  multi-line knowledge document: the escaping costs tokens and is a common
  source of malformed requests.
- In DSL mode a **response** body is JSON, like the JSON format. Only the
  payload differs: object text is a string in `object` or `values` instead of
  the lossless JSON representation. `serde_json` leaves `⟨`, `⟩`, `··`, and
  `|->` unescaped, so only quotes and backslashes of text atoms are escaped.
- There are no custom headers. Everything a client needs is in the body: `kind`
  separates an `object` from an `iterator`, `token` addresses an iterator, and
  `exhausted` marks the last page.
- `format=dsl` is optional per request. The JSON endpoints keep working
  unchanged. The asymmetry is deliberate: requests are raw text because the
  author would have to escape them, responses are JSON because a tool can
  unwrap them before an agent reads them.
- The text is UTF-8 and uses `⟨`, `⟩`, `··`, and `|->`; these have no ASCII
  alternatives.
- The server locks the knowledge base file it serves. A second server on the
  same file fails with a lock error; use another file path instead.

The DSL always knows the built-in atom names, so `--base-with-names` is not
needed to write them. The flag selects the optional named base profile: it
declares `name` and `parameter_name` and seeds `name ·· "…"` data for the
built-in atoms. That data is ordinary knowledge. It does not create aliases and
does not change how the DSL resolves or prints names. The examples that store
`name` statements assume this profile, which is what makes those statements
valid.

Many examples below use the atoms of the worked transaction at the end, with the
illustrative ids `person = @8001`, `age = @8002`, and `david = @8003`. Definitions
are local to a request, so each request repeats the definitions it uses. A real
write normally uses `%alias% = new` and lets the server generate the ids.

The [`everything_client`](client.md) command-line client, documented in
`docs/agent/client.md`, wraps these endpoints; this guide describes the exchange
itself.

## Endpoints

| endpoint | request | response |
| --- | --- | --- |
| `POST evaluate` | one object document | `{"kind":"object","object":…}` or `{"kind":"iterator","token":…}` |
| `POST valuesOf` | one object document | `{"values":…}` |
| `POST constructionValues` | list `[object, constructor]` | `{"values":…}` |
| `POST changeStatements` | knowledge document | `204 No Content` |
| `POST iteratorValues` | JSON `{token, skip?, limit}` | `{"objects":…,"exhausted":…}` |
| `POST deleteIterator` | JSON `{token}` | `204 No Content` |
| `GET knownAtoms` | — | JSON array of decimal atom ids |
| `POST blobs` | raw bytes | `201` with `{"id":"<hex>"}` |
| `GET blobs` | — | JSON array of blob ids |
| `GET blobs/{id}` | — | the blob bytes |
| `HEAD blobs/{id}` | — | size headers, no body |
| `POST collectGarbage` | JSON `{dryRun?}` | collection report |

Administrative endpoints (`GET servingPath`, `POST validate`, `POST compact`,
`POST clear`) are described at the end.

### `evaluate`

Evaluates one object document. The body is compiled with the current knowledge;
a root that is not a node evaluates to `undefined` instead of failing.

```http
POST /api/v1/evaluate?format=dsl
Content-Type: text/plain; charset=utf-8

literal 1 + literal 2
```

```http
200 OK
Content-Type: application/json

{"kind": "object", "object": "3"}
```

A node whose result is a lazily computed set is **not** materialised. The
`object` field is absent and the iterator is returned by token:

```http
200 OK
Content-Type: application/json

{"kind": "iterator", "token": 1}
```

Check `kind` before reading `object`. A set result may arrive either way:
`literal {1, 2}` is fully evaluated and returns as an object, while `map(…)`
returns an iterator.

### `valuesOf`

Returns the **properties** of one object: for an atom its statements in the
knowledge, for a composite its members. This is the endpoint behind
`properties_of`; despite the name it does not take a constructor filter. A
construction has no properties and is rejected.

```http
POST /api/v1/valuesOf?format=dsl

person = @8001
age = @8002
david = @8003
david
```

```http
200 OK
Content-Type: application/json

{"values": "{person, name ·· \"david\", age ·· 42}"}
```

The first three lines are definitions for this request only. The result prints
`person` and `age` because those definitions are in the request; the knowledge's
`name` statements are data and do not provide aliases.

The `values` string is the canonical set. Inside a JSON string the quotes of
text atoms are escaped; everything else passes through unchanged.

The body is an **object** document, not a node document: write `david`, not
`literal david`. The literal would be the object whose properties are queried,
and the answer would be `{node_literal ·· david}`.

The result is always a set, printed canonically as `{…}`. An empty result prints
`⟨⟩`, because the empty set is the empty composite. To read the values of one
constructor only, use `values(object = …, constructor = …)` in `evaluate`.

### `constructionValues`

Takes the ordered list `[object, constructor]` and returns the values that occur
in the object's properties under that constructor. In JSON mode the same request
is an object with `object` and `constructor` fields.

```http
POST /api/v1/constructionValues?format=dsl

person = @8001
age = @8002
david = @8003
[david, age]
```

The definitions are local to this request, as in `valuesOf`. The list holds
objects, so the atoms are written directly. `[literal david, literal age]` would
ask about two literal nodes and return the empty set.

```http
200 OK
Content-Type: application/json

{"values": "{42}"}
```

Only a two-element list is accepted; any other shape is `400 Bad Request`.

### `changeStatements`

Applies one knowledge document. The document may change several atoms, because
every `add` and `remove` line names its atom. The response is `204 No Content`.

```http
POST /api/v1/changeStatements?format=dsl

person = @8001
david = @8003
add person is name ·· "person"
add david is name ·· "david"
add person is non_constructed_property ·· ($s |-> literal true)
add david is person
```

Rules that matter when writing:

- `%alias% = new` binds a freshly generated atom for the rest of the document.
  It creates no statements. The server chooses the id, so a real write uses
  `new`; the explicit ids in this guide are illustrative. `changeStatements`
  returns no body, so a later request that needs a generated atom must obtain
  its id separately or use an id supplied by your own tooling.
- A document definition is local to the request. A `name` statement is data,
  not an alias: it does not let a later request write that text as a name. To
  use the atom in a later request, use its id or define an alias in that
  request.
- All removals are applied before all additions, whatever the line order.
  `remove a is b` together with `add a is b` leaves the statement present.
- Writes are idempotent: adding a present statement or removing an absent one
  does nothing. Re-sending the same document is safe.
- The knowledge is **not validated** before it is stored. Use `validate` if the
  model must be checked. A document that fails to compile is rejected whole
  (`422`) and nothing is written.
- Definitions must precede their use. An object or node document puts its
  definitions before exactly one final expression; a single-line document is
  always the expression.

### `iteratorValues`

Returns one page of a lazy set. The request is JSON in both formats because it
carries no objects.

```http
POST /api/v1/iteratorValues?format=dsl
Content-Type: application/json

{"token": 1, "skip": 0, "limit": 100}
```

```http
200 OK
Content-Type: application/json

{"objects": "{1, 2, 3}", "exhausted": false}
```

- `limit` is required; `skip` defaults to `0`.
- `objects` is a canonical set. Item order is not significant, and an empty page
  prints `⟨⟩`.
- `exhausted: true` means the page was the last one and the server deleted the
  iterator. A later page with the same token is `404`.
- If you stop early, call `deleteIterator` so the server can release the
  snapshot.

### `deleteIterator`

```http
POST /api/v1/deleteIterator
Content-Type: application/json

{"token": 1}
```

Always `204`, even for an unknown token, so cleanup is unconditional.

### `knownAtoms`

```http
GET /api/v1/knownAtoms
```

Returns a JSON array of decimal atom ids. This endpoint is JSON-only; it is the
one place where the text format has no equivalent. Use it to discover whether an
atom exists, then address it as `@<id>`. A `name` statement does not provide a
text alias for the atom.

### Blobs

Blobs are opaque bytes stored next to the knowledge base file. They are
content-addressed: an id is the BLAKE3-256 hash of the content written as
exactly 64 lowercase hexadecimal characters, so the same bytes always have the
same id.

| route | behaviour |
| --- | --- |
| `POST /api/v1/blobs` | Raw body, `Content-Type: application/octet-stream`. Responds `201 Created` with `{"id": "<hex>"}`. |
| `GET /api/v1/blobs` | All ids as a JSON array of hex strings, sorted; unpaged. |
| `GET /api/v1/blobs/{id}` | The bytes, with `ETag`, `Cache-Control: immutable`, `Accept-Ranges: bytes`, and single-range support. |
| `HEAD /api/v1/blobs/{id}` | The same headers and `Content-Length`, without a body. |

Uploading content that is already stored returns the existing id and writes
nothing. A blob may be uploaded before any statement refers to it: uploading and
storing the reference are separate requests, and unreferenced blobs are kept.
Blob ids are not atoms and never appear in `evaluate`, `valuesOf`, or
`constructionValues`; the knowledge base file stores no blob data.

`GET` and `HEAD` answer `400` for a malformed id and `404` for an unknown id. A
range that lies beyond the content is `416`, with a `Content-Range` header of
the form `bytes */<length>`. The server may answer an upload larger than its
configured limit with `413`; the default limit is 256 MiB.

The on-disk layout is specified in [Blob Store](../spec/Blob%20Store.md).

### Garbage collection

`POST /api/v1/collectGarbage` removes blobs that no statement refers to. It is
never automatic. The request body is JSON and `dryRun` defaults to `true`, so an
empty body or `{}` only reports what would be removed. Send
`{"dryRun": false}` to delete.

```http
POST /api/v1/collectGarbage
Content-Type: application/json

{"dryRun": false}
```

```json
{
  "dryRun": false,
  "candidates": ["<id>"],
  "removed": ["<id>"],
  "bytesFreed": 1234,
  "skippedRecent": []
}
```

`candidates` are all unreferenced blobs that are old enough to collect, in a dry
run and in an applying run. `removed` lists the blobs that were actually
deleted, and `bytesFreed` is their total size; both are empty and zero in a dry
run. `skippedRecent` lists unreferenced blobs younger than the one-hour grace
period, which protects an upload before the statement that refers to it is
stored.

A statement refers to a blob through a canonical reference object: a composite
with exactly one `blob_reference ·· [x01, x23, …, xef]` property, anywhere inside
the statement's object. The value must be canonical bytes of exactly the 32 id
bytes. GC also recognizes the `blob_reference` marker itself, so a bare marker
with a canonical id is marked conservatively; raw byte lists and open,
non-canonical lists do not keep a blob alive. Malformed values are ignored.
Deletion is permanent; a client that wants reversible removal must move the blob
itself before collecting. Invalid JSON is `400`.

## Aliases

An alias is a name used in text. Aliases are compiled away before objects are
used or stored, so they never appear inside an object and never become knowledge.

Two sources supply aliases for a request:

1. the built-in atom names (`true`, `undefined`, `non_constructed_property`,
   `node_function`, …), which are always available; and
2. the definitions in the request documents themselves: `%alias% = new` or
   `%alias% = %object%`.

A knowledge-level `name ·· %text%` statement is ordinary data, not an alias. It
does not let a later request write that text as a name, and it does not change
how an atom prints.

Definitions are local to the request that contains them. An object or node
document puts its definitions before exactly one final expression; a single-line
document is always the expression. A knowledge document may put definitions
among its `add` and `remove` lines, and they take effect for later lines.

Built-in names are reserved and cannot be redefined. Printing prefers a built-in
name over a definition, so defining another name for a built-in atom does not
change its printed form. An atom with neither a built-in name nor a definition
in the request prints as `@<id>`.

```http
POST /api/v1/evaluate?format=dsl

person = @8001
age = @8002
david = @8003
values(object = literal david, constructor = literal age)
```

`person`, `age`, and `david` resolve because this document defines them before
the expression. They are not supplied by the `name` statements in the
knowledge, and the definitions do not carry over to another request.

## Paging and cost

- **Nothing is dumped for you.** `evaluate` returns one object or a token, and
  every set endpoint returns exactly the set it computes. Choose expressions
  that compute the set you need rather than reading everything and filtering in
  your context.
- **Page what you need.** Use a `limit` you can consume. `skip` is cheap only
  after the server has walked the skipped values; prefer a higher `limit` over
  repeated `skip`.
- **Filter server-side.** `values(object = …, constructor = …)` returns only the
  matching values. `atoms_with_property`, `atoms_with_constructor`, and
  `constructions` answer queries without enumerating atoms yourself.
- **Definitions and ids, not stored names.** A result prints built-in atom names
  and the definitions of the request that produced it; every other atom prints
  `@<id>`. A `name` statement in the knowledge is data and saves no tokens. To
  keep output short, define an alias in the request; to address an atom in a
  later request, repeat that definition or use its id.
- **Text is canonical, not identical.** Construct forms are only used when a node
  has exactly the object they compile to. A node with extra properties prints
  structurally as `⟨node_… ·· …, annotation ·· …⟩`. Feeding printed text back is
  always valid, but it need not be byte-for-byte what you sent.
- **`literal` costs tokens and is not optional.** A child in a node slot must be
  a node; plain data is written `literal %object%`. The compiler rejects
  `1 + 2`; write `literal 1 + literal 2`. Do not add `literal` in data positions
  (`{1, 2}`, `⟨1, 2⟩`, `age ·· 42`), where it changes the object.

## Errors

| status | cause |
| --- | --- |
| `400` | unknown `format`, a body that is not UTF-8, a JSON body that does not parse, a `constructionValues` request that is not a two-element list, or a malformed blob id |
| `404` | an unknown iterator token or an unknown blob |
| `413` | an upload larger than the configured blob limit |
| `416` | a `Range` that cannot be satisfied |
| `422` | the document does not compile |
| `500` | the knowledge store failed |

A `422` body is not JSON. It is the error, the offending source line, and a
caret:

```
1:12: expected an expression
literal 1 +
           ^
```

`undefined` and `invalid_object` are ordinary results, not errors. They arrive
as `200 OK` with the body `undefined` or `invalid_object`. `undefined` reports
an invalid input to a node; `invalid_object` reports that a node tried to
materialise an object that is invalid in the knowledge.

## Worked transaction

Create three atoms: a property for the class, a property constructor for the age,
and a person. The ids are illustrative so the read requests can repeat the same
definitions. On a real server, write `person = new`, `age = new`, and
`david = new` and let the server generate them; `changeStatements` returns no
body, so a generated id must be obtained separately before a later request can
use it. If the text is unique, query the `name` data you stored, for example
with `atoms_with_property(literal (name ·· "david"))`, and read the returned
`@id`. The `name` statements store data; they are not aliases.

```http
POST /api/v1/changeStatements?format=dsl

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
```

Read the property class back. The definitions are local to this request:

```http
POST /api/v1/valuesOf?format=dsl

person = @8001
age = @8002
david = @8003
david
```

```http
200 OK
Content-Type: application/json

{"values": "{person, name ·· \"david\", age ·· 42}"}
```

Read only the age. `values` is a query, so the result is lazy:

```http
POST /api/v1/evaluate?format=dsl

person = @8001
age = @8002
david = @8003
values(object = literal david, constructor = literal age)
```

```http
200 OK
Content-Type: application/json

{"kind": "iterator", "token": 1}
```

```http
POST /api/v1/iteratorValues?format=dsl
{"token": 1, "limit": 10}
```

```http
200 OK
Content-Type: application/json

{"objects": "{42}", "exhausted": true}
```

`unwrap` demands exactly one value, so it can turn the same query into a single
object (this one is eager and returns an object envelope). The definitions are
repeated for this request:

```http
POST /api/v1/evaluate?format=dsl

person = @8001
age = @8002
david = @8003
unwrap(values(object = literal david, constructor = literal age))
```

```http
200 OK
Content-Type: application/json

{"kind": "object", "object": "42"}
```

Correct the age by replacing the statement. Removals run before additions, so
one document suffices. The definitions refer to the same illustrative ids as the
transaction:

```http
POST /api/v1/changeStatements?format=dsl

age = @8002
david = @8003
remove david is age ·· 42
add david is age ·· 43
```

## Administrative endpoints

- `GET /api/v1/servingPath` returns the path of the served knowledge base as
  plain text.
- `POST /api/v1/validate` returns `application/x-ndjson`: progress events
  followed by a finished event with the verdict. It is a stream and is
  **separate** from `changeStatements`; the JSON representation is unchanged.
- `POST /api/v1/compact` rewrites the knowledge base file.
- `POST /api/v1/clear` removes every statement.
- `POST /api/v1/addBaseKnowledge` adds base knowledge to the served knowledge
  base, also when it is not empty. The JSON request body selects the variant:
  `{"withNames": true}` adds the optional named base (a superset of the
  required base that names every built-in atom), while an absent field or
  `false` adds the minimal base that is required for validity. Existing
  statements are kept and applying it again is a no-op.

## See also

- [Agent Text Format](../spec/Agent%20Text%20Format.md) — the normative grammar.
- [Blob Store](../spec/Blob%20Store.md) — the normative on-disk layout of the
  sibling blob directory.
- [Blob Storage](../design/Blob%20Storage.md) — why blobs are stored beside the
  knowledge base and how they are served.
- [Blob References](../design/Blob%20References.md) — why a blob reference is a
  closed canonical value and how garbage collection recognizes it.
- [Computation in Agent Text Format](computation.md) — how objects evaluate,
  translated from [Chapter 3](../public/3%20-%20Computation.md).
- [Grammar card](grammar.md) — a one-page construct reference.
- [Using everything_client](client.md) — install the CLI, read and write, page
  iterators, and use the library.
