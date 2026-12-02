# Everything Client: Agent Context Card

Everything is a database for arbitrary knowledge. A knowledge base is a set of
statements pairing an atom with a value object, and reading is computation over
those statements. The server defaults to `http://127.0.0.1:3000`; override it
with `--server` or the `EVERYTHING_SERVER` environment variable.

This card is the primary onboarding text. `everything_client --help` lists every
option. `agent-context --full` prints this card first and then appends the full
guide, grammar, computation, specification, and common models;
`agent-context guide|grammar|computation|spec|models` prints a single topic
instead.

## Commands

Every command talks to the server except `agent-context`, which is local and
prints Markdown.

| command | purpose |
| --- | --- |
| `agent-context [--full] [topic]` | print this card or more documentation |
| `evaluate [INPUT] [--file PATH]` | evaluate one node or object document |
| `values-of [INPUT] [--file PATH]` | properties of one object |
| `construction-values [INPUT] [--file PATH]` | values under a constructor: `[object, constructor]` |
| `change-statements [INPUT] [--file PATH]` | apply a knowledge document |
| `iterator-values TOKEN [--limit N] [--skip N] [--all]` | page a lazy set; `--limit` is required unless `--all` |
| `delete-iterator TOKEN` | release a lazy set |
| `known-atoms [--limit N] [--all]` | list known atom ids; first 200 by default |
| `serving-path` | print the path of the served knowledge base |
| `validate [--progress]` | validate the whole knowledge |

Global options are `--server URL`, `--timeout SECS` (default 60), `--format dsl`
or `--format json` (default `dsl`), and `--raw`. `--raw` prints the backend JSON
envelope for `evaluate`, `values-of`, `construction-values`, and
`iterator-values`, the full atom array for `known-atoms`, and the final
validation response for `validate`; it has no effect in JSON mode.

The client speaks plain HTTP only; HTTPS is not supported in this build.

`INPUT` is inline text. Without `INPUT`, or with `-`, the command reads all of
stdin as UTF-8. `--file PATH` reads a file instead and conflicts with `INPUT`.

```sh
everything_client evaluate 'literal 1 + literal 2'
printf 'literal 1 + literal 2' | everything_client evaluate
everything_client evaluate - <<'EOF'
literal 1 + literal 2
EOF
everything_client change-statements --file changes.everything
```

The DSL is the default because it is compact and readable. Response data goes
to stdout; progress and diagnostics go to stderr.

## The loop

1. **Read.** `evaluate`, `values-of`, or `construction-values` return objects
   or sets of objects.
2. **Decide.** Evaluate each computation you cannot do in your head.
3. **Write.** Send one knowledge document to `change-statements`.

Then read again. No command reads and writes in one step, and writes are
batches rather than transactions.

## Agent Text essentials

Atoms are written `@<id>`, by a built-in name (`true`, `undefined`), or by a
definition in the same request (`david = @8003` then `david`). Integers are
`42`, text is `"person"`, characters are `'a'`, and bytes are `0x41`.
Composites are `⟨…⟩`, canonical sets are `{…}`, and lists are `[…]`. A
construction is `constructor ·· value`.

`literal` wraps plain data where a node is expected: write
`literal 1 + literal 2`, never `1 + 2`. Do not add `literal` in data positions
such as `{1, 2}`, `⟨1, 2⟩`, or `@8002 ·· 42`, where it would change the object.

Functions are `$x |-> body` or `_ |-> body`. Aliases are a text-only feature:
built-in atom names are always available, and a document may define its own with
`alias = new` or `alias = object`. Definitions are local to that request and are
compiled away; they never create knowledge. A `name ·· "text"` statement is
ordinary data: it does not create an alias and does not change printing. An atom
without a built-in name or a request definition prints as `@<id>`.

## Knowledge documents

One document may change several atoms because every `add` and `remove` line
names its atom:

```text
person = new
david = new
add person is name ·· "person"
add david is name ·· "david"
add person is non_constructed_property ·· ($s |-> literal true)
add david is person
```

- Definitions must precede their use.
- All removals happen before all additions, whatever the line order. A
  statement in both `remove` and `add` therefore remains present.
- Writes are idempotent: adding a present statement or removing an absent one
  does nothing, so re-sending a document is safe.
- Writes are **not** validated. Use `validate` if the model must be checked.
- A document that does not compile is rejected whole (`422`) and nothing is
  written.
- In a real write, let the server generate ids with `new`. The explicit `@id`
  values in the reading examples are illustrative.

## Reading

- `evaluate` takes a node or object document, for example
  `literal 1 + literal 2` or
  `values(object = literal @8003, constructor = literal @8002)`.
- `values-of` takes an **object** document, not a node: write `@8003`, not
  `literal @8003`. The literal would query the properties of the literal node.
- `construction-values` takes the full endpoint body `[object, constructor]`,
  for example `[@8003, @8002]`.

The ids `@8001`, `@8002`, and `@8003` are illustrative. A request may define
`person = @8001`, `age = @8002`, and `david = @8003` before its final expression
to print those names instead.

## Iterators

`evaluate` prints `iterator N` when the result is a lazily computed set. Page it
with `iterator-values N --limit 100`. `--limit` is required unless `--all` is
given; with `--all` it defaults to 100 values per page. `--skip` discards values
before the first page and, with `--all`, only before the first page.

Each page prints the canonical set and then `exhausted: true` or
`exhausted: false`. `--all` fetches every page before writing anything; in JSON
mode it prints one array of page responses. If a page is empty but not
exhausted, the command reports a protocol error.

When a page reports `exhausted: true` the server has deleted the iterator. If
you stop early, call `delete-iterator N` so the server can release the snapshot.

## Cost

- Filter server-side with `values(...)`, `atoms_with_property(...)`,
  `atoms_with_constructor(...)`, and `constructions(...)`. Do not fetch
  everything and filter in your context.
- Page with a `limit` you can consume. Prefer a larger `limit` over repeated
  `--skip`, and expect `--all` to be large.
- Use request-local definitions when you want readable output; every other atom
  prints as `@id`. A stored `name` statement does not shorten output.
- `known-atoms` can be very large. It shows the first 200 atoms unless you pass
  `--all` or an explicit `--limit`. JSON mode also respects the limit, while
  `--raw` in DSL mode prints the full array.

## Errors

A client, API, network, or input failure exits nonzero and prints
`error: …` to stderr. A document that does not compile comes back as `422`
with the offending source line and a caret:

```text
1:12: expected an expression
literal 1 +
           ^
```

`undefined` and `invalid_object` are ordinary results, not errors; they arrive
with exit code zero.

## JSON mode

`--format json` exchanges the lossless typed representation and pretty-prints
the backend JSON response. It is meant for scripts; the DSL is the default and
the better choice for reading. `change-statements` and `delete-iterator` still
print `ok`, and `serving-path` still prints the path. `known-atoms` prints the
limited array, and `validate --raw` prints the final validation response JSON,
not the NDJSON progress stream.

In JSON mode `INPUT` is a JSON body: a `JsonObject` for `evaluate` and
`values-of`, the `{object, constructor}` request for `construction-values`, and
the `{atom, remove, add}` request for `change-statements`. `--raw` only changes
DSL output; it has no effect in JSON mode.

## Pointers

- `everything_client --help` — all commands and options.
- `everything_client agent-context --full` — print this card and all long-form
  documentation.
- `everything_client agent-context guide|grammar|computation|spec|models` —
  print one topic.
