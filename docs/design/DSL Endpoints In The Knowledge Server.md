# DSL Endpoints In The Knowledge Server

**Status: resolved.** The knowledge server keeps the `?format=dsl` variants of
its endpoints. The question was whether the server should carry Agent Text at
all, given that the transport is JSON in both modes and the desktop app never
asks for DSL. This document records the arguments on both sides, the findings
that decided it, and what removal would require if the question is ever reopened.

The *DSL endpoints* are the `?format=dsl` request variants of the five routes
`/api/v1/evaluate`, `/api/v1/valuesOf`, `/api/v1/constructionValues`,
`/api/v1/changeStatements`, and `/api/v1/iteratorValues` in
[`crates/everything_server/src/routes_v1.rs`](../../crates/everything_server/src/routes_v1.rs).
The four document endpoints take Agent Text bodies instead of JSON;
`iteratorValues` keeps its JSON body, because it carries only a token, and
prints its page as Agent Text. The format is specified in
[`docs/spec/Agent Text Format.md`](../spec/Agent%20Text%20Format.md) and
implemented in [`crates/everything_dsl`](../../crates/everything_dsl). Both
modes are JSON on the transport; only the payload encoding differs: objects in
their lossless wire representation, or printed text inside the
`DslValues` / `DslEvaluateResponse` / `DslIteratorPage` envelopes of
[`crates/everything_wire`](../../crates/everything_wire).

## The Question

There are two clients today. The command-line client
([`crates/everything_client`](../../crates/everything_client)) defaults to
`--format dsl` and its agent card builds the read-decide-write loop on it; the
desktop app embeds the same server crate for local knowledge bases, but its
frontend speaks JSON only and never mentions DSL. The DSL variants therefore
serve exactly one first-class client, plus whatever agent talks plain HTTP.

Since every response is a JSON envelope either way, the proposal was to delete
the variants and let clients convert: the server would speak one payload
encoding, and the format would live only where text is authored and read.

## The Case For Deletion

- **One dependency fewer for the server.** Real, but marginal:
  `everything_dsl` is a small in-repo crate, the server already depends on the
  `everything` core, and the CLI already links that core transitively through
  `everything_wire`. Moving conversion into the clients would not make any
  binary lighter.
- **Parsing and printing are server work.** True, but the work is linear in
  the input, the same order as the JSON branch it parallels, and there is no
  authentication yet, so every client is trusted equally anyway.
- **Diagnostics are one round trip away.** True, but the CLI is a one-shot
  tool: a rejected document costs one request whether the parser is local or
  remote. There is no interactive surface today that re-parses on every edit;
  when one exists, it wants local compilation (see below), not endpoint
  removal.
- **Complexity.** Real and bounded: format branches in five handlers, three
  envelope types, and the two-element list that `constructionValues` uses as a
  request pair because Agent Text has no structured body. The duplication is
  visible and stable, not accreting.

None of these is wrong; together they are not enough, because the next two
sections are about what the endpoints *do*, not what they cost.

## Why Compilation Cannot Move To The Client

Agent Text compilation is knowledge-dependent. `parse_object` and
`parse_knowledge` take the served knowledge, and the parser consults it for
node-slot checks: an operand must be a node *in this knowledge*, which is not a
property of the text or of the built-ins. The parser tests demonstrate both
directions: `@1 literal 2` is accepted when the knowledge declares `@1` a node
and rejected against `Knowledge::empty()`.

A remote client therefore cannot compile correctly on its own. With an empty
knowledge it rejects valid documents. With a lenient mode that assumes atoms
are nodes it accepts invalid ones, and the error surfaces later, at evaluation,
without the position and without the "wrap the value in `literal`" repair
suggestion. Errors are supposed to be in the author's language — design rule 5
of [Agent Text Is Ephemeral](Agent%20Text%20Is%20Ephemeral.md) — and the
author's language is compiled where the knowledge lives.

The asymmetry is instructive: the *back transformation* is knowledge-independent
(the printer recognizes against the empty knowledge by design), so printing
could move to a client freely. Compilation could not. A split design — clients
print, the server parses — saves half the work and forfeits the half that
matters.

## What Server-Side Conversion Also Buys

- **Alias-preserving paging across processes.** A lazy set iterator stores the
  aliases of the request that created it, because paging is a separate request
  that does not carry them. `everything_client iterator-values TOKEN` is a new
  process, yet it still prints the document's names rather than bare atom ids.
  Client-side printing would need CLI-side state keyed by token, or new wire
  fields.
- **Atomic multi-atom changes.** A DSL knowledge document names several atoms
  and is applied as one batch. The JSON variant of `changeStatements` changes
  one atom per request. Removing the DSL variant would require generalizing the
  JSON request just to preserve atomicity that already exists.
- **Agent Text over plain HTTP.** The endpoints are what let a curl command, a
  script, or a future non-Rust client speak the format without reimplementing
  the parser. Without them, the format is available only inside binaries that
  link the crate. This is also a documented property of the CLI:
  [`docs/agent/client.md`](../agent/client.md) describes it as a convenience
  wrapper that "needs no knowledge of the server internals and no parser of its
  own." Deleting the endpoints reverses that sentence.

## Arguments That Do Not Decide It

- **WASM.** Compiling `everything_dsl` to WASM concerns where the crate runs,
  not whether the server exposes the format. It is the path for a future
  in-browser editor with local diagnostics; it neither requires nor forbids the
  endpoints, so it is not a reason to keep them.
- **The web frontend cannot convert.** True, but the frontend does not author
  text today; it renders widgets and speaks JSON. An agent working against the
  frontend's local server can use the CLI or the DSL endpoints directly. The
  gap matters only when a browser client *wants* Agent Text, which is the WASM
  case above.

## The Resolution

Keep the endpoints. The transport is already JSON in both modes, the
duplication is bounded, and the cost is one in-repo dependency that the CLI
would need anyway if the variants were removed. Deleting them today would
trade two agent-visible regressions (compile-time node diagnostics,
alias-preserving paging), one wire redesign (batched JSON changes), and the
CLI's parser-free property for no user-visible gain.

## What Removal Would Require

If the question is reopened, deletion is a deliberate wire revision, not a
cleanup. The order that keeps parity at every step:

1. Generalize `changeStatements` in JSON mode to multi-atom batches.
2. Decide the alias story for iterator pages: a wire field, or client state
   keyed by token.
3. Add a lenient compilation mode to `everything_dsl` — or a node-check
   endpoint — so the CLI can parse without the knowledge.
4. Move printing, then compilation, into the CLI.
5. Delete the format branches, the `Dsl*` envelope types, and the
   two-element list encoding of `constructionValues`.

## Conditions That Reopen The Question

- **A second server implementation**, or the stabilization of the wire protocol
  as a multi-client contract: a JSON-only surface is then the simpler
  specification.
- **Authentication and untrusted clients**, if per-request server work has to
  shrink. (Compilation cost is unlikely to be the bottleneck, but the surface
  area is worth re-measuring then.)
- **A web client that authors Agent Text** through a WASM build of
  `everything_dsl`: server-side conversion becomes less necessary for
  browser-based agents, and the endpoints can be reweighed.

## Open Points

None. The variants are implemented and tested in
[`crates/everything_server`](../../crates/everything_server) and exercised end
to end by [`crates/everything_client`](../../crates/everything_client); this
record settles whether they stay.
