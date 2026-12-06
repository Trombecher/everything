# The Everything Project

_Everything_ is a database for storing arbitrary knowledge. It uses a highly flexible and reflective data meta-model paired with a functional computation system.

Instead of starting from tables, rows, and a fixed schema, Everything starts from **objects** and **statements about them**. What a statement means is not hard-coded into the database: properties can carry constraints written in the same language, and those constraints are evaluated against the knowledge itself.

## Core ideas

- **Objects are the primitive.** An object is an _atom_ (identified by a 128-bit id), a _composite_ (identified by its members), or a _construction_ (a constructor paired with a value). Atoms carry identity; composites carry structure; constructions give objects a role.
- **Knowledge is a set of statements.** A statement `a is p` says that atom `a` has property `p`. Only atoms can be subjects; composites derive their meaning from their members rather than from knowledge-level statements.
- **Computation is knowledge-relative.** Expressions, functions, and data share one object representation. Evaluation is pure, close to lambda calculus, and may consult the knowledge for atom properties, queries, and atom-defined functions.
- **Validation is part of the model.** A knowledge can declare property constructors and non-constructed properties together with constraints. Validation checks that the knowledge is consistent with its own declarations, rather than imposing a fixed schema.
- **Persistence is a first-class format.** A knowledge base lives in a single versioned file with an append-only change log, commit records, and compaction. A crash leaves at most an uncommitted tail that is discarded on load, and a successful store is synced to disk before it returns.
- **Opaque bytes live beside the knowledge.** Blobs are stored in a sibling directory and referred to by content hash. A statement holds a canonical blob reference; the bytes themselves are not part of the knowledge file.

## A small taste

Objects use a compact textual notation:

```text
@42                      # an atom, identified by its id
⟨@1, @2⟩                 # a composite, identified by its members
@3 ·· @4                 # a construction: constructor @3 with value @4
{@1, @2}                 # a set: sugar for ⟨contains ·· @1, contains ·· @2⟩
```

Knowledge is written as statements:

```text
David is person
David is child_of ·· Anna
Anna is person
```

The computation system uses the same object notation. This expression evaluates to `3`:

```text
⟨
    node_add_first ·· ⟨node_literal ·· 1⟩,
    node_add_second ·· ⟨node_literal ·· 2⟩
⟩
```

Child positions contain nodes, so plain data is wrapped in an explicit literal node. Functions, conditionals, set operations, queries, and type checks are all expressed the same way.

## Project status

Everything is under active development. The workspace currently contains the core object model, the computation system, validation, a persistent file-backed knowledge base, a blob store, the agent text format, an HTTP server plus headless binary for serving a knowledge base, and a command-line client for reading, writing, and uploading blobs. There is no end-user application or stable public API yet; expect interfaces and formats to change.

## Repository layout

| Path                       | Contents                                                                   |
| -------------------------- | -------------------------------------------------------------------------- |
| `crates/everything`        | Object model, knowledge, validation, and the computation system.           |
| `crates/everything_db`     | Persistence of a knowledge base in the versioned single-file format.       |
| `crates/everything_blobs`  | Content-addressed store for opaque bytes kept beside the knowledge base.   |
| `crates/everything_dsl`    | Parser and printer for the Agent Text Format.                              |
| `crates/everything_wire`   | Shared JSON wire DTOs for the server API.                                  |
| `crates/everything_client` | Command-line client and HTTP client library.                               |
| `crates/everything_server` | Tauri-free HTTP server library and the headless `knowledge_server` binary. |
| `crates/generate_ulids`    | Small utility that prints ULIDs for generating globally unique atom ids.   |
| `docs/public`              | The guided documentation and conceptual chapters.                          |
| `docs/spec`                | Normative specifications, including the file format and blob store.        |
| `docs/design`              | Design records explaining decisions and rejected alternatives.             |

## Building

The project uses a nightly Rust toolchain, pinned by `rust-toolchain.toml`.

```sh
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
```

To generate atom ids, run:

```sh
cargo run -p generate_ulids
```

This prints ten ULIDs. Atom ids carry no semantic meaning and should be globally unique, so a combination of time and randomness is strongly recommended.

To serve a knowledge base over HTTP (headless, without the desktop app), run:

```sh
cargo run -p everything_server -- knowledge.everything --create --base --port 3000
# or, with the binary installed
knowledge_server knowledge.everything --create --base --port 3000
```

The binary prints the URL it serves. Replace `--base` with `--base-with-names`
to also declare names and seed name data. The HTTP API is documented in
[Using the Knowledge Server](./docs/agent/README.md); the desktop app in
[Everything Explorer](https://github.com/Trombecher/everything-explorer) is one
client of it.

The server also exposes a blob store for opaque bytes in the sibling
`knowledge.everything.blobs` directory. Blob ids are BLAKE3-256 hashes, and the
storage layout is specified in [Blob Store](./docs/spec/Blob%20Store.md).

### Client

`agent-context` is local and needs no server. With a server running, the other
commands evaluate and write knowledge:

```sh
cargo run -p everything_client -- agent-context
cargo run -p everything_client -- evaluate 'literal 1 + literal 2'
```

Blobs are uploaded and downloaded as raw bytes rather than as text:

```sh
cargo run -p everything_client -- blob put logo.png
cargo run -p everything_client -- blob get 3f0c… -o logo.png
cargo run -p everything_client -- blob list
```

It talks to a running server at `http://127.0.0.1:3000` by default. See
[Using everything_client](./docs/agent/client.md) for installation, the full
command list, input modes, blob commands, and paging.

## Documentation

The documentation is the best place to start:

- [Documentation index](./docs/README.md)
- [Chapter 1 — Objects](./docs/public/1%20-%20Objects.md): the object meta-model, models, equality, and examples.
- [Chapter 2 — Knowledge](./docs/public/2%20-%20Knowledge.md): statements, properties, and property constructors.
- [Chapter 3 — Computation](./docs/public/3%20-%20Computation.md): the evaluation model, node kinds, and implementation strategy.
- [Chapter 4 — Validation](./docs/public/4%20-%20Validation.md): knowledge, object, and property validation.
- [Chapter 5 — Common Models](./docs/public/5%20-%20Common%20Models.md): sets, integers, lists, characters, text, bytes, blobs, and rational numbers.
- [Chapter 6 — Across Knowledges](./docs/public/6%20-%20Across%20Knowledges.md): merging independently developed knowledge bases.
- [Chapter 7 — Design Decisions](./docs/public/7%20-%20Design%20Decisions.md): notable modelling decisions and their rationale.
- [File Format v1](./docs/spec/File%20Format%20v1.md): the byte-level format of a persistent knowledge base.
- [Blob Store](./docs/spec/Blob%20Store.md): the on-disk layout of the content-addressed blob directory.
- [Agent Text Format](./docs/spec/Agent%20Text%20Format.md): the normative text surface for objects and knowledge.
- [Design records](./docs/design/README.md): longer discussions of specific design questions.

## Contributing

Contributions are welcome. For larger changes, please open an issue first so the design can be discussed. The records in `docs/design` show the kind of rationale the project expects for decisions that affect the model or the computation system.

## Mascot

`⟨··⟩`

The Everything mascot. It is not valid object syntax.

## License

This project is [MIT-licensed](./LICENSE.txt).
