# Agent Text Is Ephemeral

**Status: resolved.** Agents read and write Everything through a text surface that
is compiled to objects before anything is stored or evaluated. The surface is
called the *Agent Text Format*; it is specified in
[`docs/spec/Agent Text Format.md`](../spec/Agent%20Text%20Format.md) and
implemented in [`crates/everything_dsl`](../../crates/everything_dsl).

This document records **why** that surface exists, why it is a new format rather
than an existing one, and why it is ephemeral. The syntax itself is not described
here; the specification is normative, and its Appendix A lists the
syntax-level decisions so they are not re-litigated by accident.

## The Question

Knowledge and computation are objects: atoms, composites, and constructions, with
sets and lists as views over composites. That model is the single source of
truth, and it is the only thing that exists.

The question was what an LLM agent should read and write. Objects in their raw
form are a poor payload:

- A composite is a set of members, not an ordered tree, and every property is a
  construction, so a small program is dozens of nested composites.
- Atoms are `u128` identifiers. A program that mentions ten built-in atoms
  contains ten meaningless large decimals.
- Scalars exist only in encoded form: integers are successor chains, text is a
  list of characters, and characters are bit composites. One sentence of prose
  costs hundreds of tokens and is effectively unreadable.
- Nothing in a raw object says "this is a function" or "this is an add". That is
  recognition against the knowledge, so an agent would have to know the node
  table by heart to write a well-formed program.

The candidates were: extend the wire format, teach agents to write objects as
JSON, design a format from the documentation notation, or do nothing and let
agents compose raw objects.

## Why A Text Surface At All

Everything's value is that arbitrary knowledge and computation live in one
uniform model. Agents are the main producers and consumers of that content, and
they operate on text. Without a text surface, every agent must construct raw
object structures, which means memorizing atom ids, node property names, and
scalar encodings — exactly the information the knowledge base is supposed to
hold.

A text surface does not add a second model. It is a *projection*: text compiles
to objects, objects compile back to text, and the meaning of a program is the
meaning of the objects it compiles to. This is why the format is not called a
language: it has no independent semantics to get out of sync with the evaluator,
and every improvement to evaluation or the object model automatically applies.

The round-trip property is what makes the projection safe. Compilation and back
transformation are total on their domains, so every object has text and every
text either compiles or is rejected with a positioned error. Nothing is
inferred, dropped, or reinterpreted on the way through.

## Why A New Format

### Not The Wire Format

The knowledge server's JSON representation exists for transport. It mirrors the
object variants so that a client can move objects without knowing the node
table, and its shape is chosen for decoding safety and for avoiding quadratic
blow-ups such as expanding text into one composite per character.

It is the wrong shape for authoring:

- JSON has no nodes. To keep it generic over objects, a program is written as raw
  composites with `node_*` properties, which is the token blow-up the format is
  meant to avoid. To avoid that, JSON would need one variant per node kind,
  turning it into a second, verbose language whose schema duplicates the node
  table.
- JSON has no binders. Functions, parameters, and recursion are depth
  references, which is where the raw model is least usable.
- Every node repeats its property keys as quoted strings. There is no infix, no
  juxtaposition, and no identifier for an atom.

Transport and authoring are different jobs. The wire format stays lossless and
generic; the text format stays compact and recognizes nodes.

### Not S-Expressions

An S-expression core would parse more easily than the documentation notation.
It was rejected because it forks the artifacts. The public chapters already
write `⟨…⟩`, `c ·· v`, `{…}`, and `name is value`, so adopting that notation
turns the documentation, the error messages, and the agent's own output into
one language instead of two. The examples become valid input, and the printer's
output is recognizable to a human reading the same chapters.

S-expressions also erase a distinction the model depends on: a construction
datum and the node that builds one are different objects, and a set literal and
the node that builds a set are different objects. An S-expression core needs
markers for that distinction anyway, so it pays the cost of a custom syntax
without the benefit of matching the documentation.

### Not The Documentation Notation Unchanged

The chapters' notation is illustrative, not a grammar. It has metavariables,
ambiguous juxtaposition, unrestricted nesting, no lexical rules, and no error
model. It is also not purely object-valued: `x + 1` reads like code, while
`⟨node_add_first ·· …⟩` is an object.

Formalizing it forced decisions the notation leaves open: one syntactic category
(every expression denotes an object), explicit quoting for values in node
positions, a separate form for building collections, and binders that compile to
depths. Those decisions are what makes the notation implementable, and they are
recorded in the spec's Appendix A. The result is a new format in the sense that
it is fully specified, not in the sense that it invents a different notation.

### Not Nothing

Doing nothing is a real option, and it is what happens when no tool exists: the
desktop app renders objects as widgets, and a user can build knowledge without
ever seeing text. But that surface is visual and client-specific. It cannot be
sent through a prompt, logged, diffed, or repaired by an error message. Agents
need the text form precisely because they cannot use the app.

## Why Ephemeral

The text is never stored. It exists between the agent and the tool: the tool
compiles it, applies the resulting statements, and returns text again. The
persisted representation remains the versioned object file described in
[File Format v1](../spec/File%20Format%20v1.md).

That boundary buys several things:

- **One store, one versioning story.** If text were persisted, the file format
  would have to version the syntax as well as the objects, and every syntax
  change would become a migration. Instead, the file format only versions the
  object model.
- **The text is regenerable.** Back transformation is total, so any stored
  object can be re-printed in a later syntax. Knowledge written under one
  surface survives a syntax change, because the objects are independent of it.
- **No version marker, no dialect zoo.** A marker exists to keep corpora and
  implementations from mixing. The text is produced and consumed by the same
  crate, so the crate version is the version. A training corpus is a snapshot of
  one crate version, not a compatibility promise; when the syntax changes, the
  corpus is old, not wrong.
- **The format can be repaired.** An ambiguity, a bad spelling, or a token
  inefficiency costs a crate release rather than a compatibility layer. The
  only invariant is that every object keeps having text and every text keeps
  having a meaning.
- **Compilation precedes mutation.** Because text is compiled before it reaches
  the knowledge, a document is validated as a whole and applied only if it is
  valid. There is no half-written text state to recover from.

Ephemeral does not mean lossy or informal. The back transformation is canonical:
every object has exactly one text. That is what makes verification possible — an
agent can write, print back, compare, and detect a mismatch — and what makes
diffs meaningful.

## What Ephemeral Does Not Mean

- **Not a human UI.** The desktop app renders objects with widgets; the text is
  for text-only clients, logs, and tool output. Readability is a side effect of
  reusing the documentation notation, not the goal.
- **Not a general-purpose programming language.** It has no modules, imports,
  I/O, exceptions, pattern matching, or comments. There is nothing to sandbox
  because the language is pure. Documentation is knowledge (annotate with
  statements), not comments in text.
- **Not the wire protocol.** Framing, paging, budgets, and status codes belong to
  the transport that carries the text, not to the format.
- **Not a stable external contract.** Changing the syntax is allowed and
  expected; changing the *objects* is what the file format guards.

## Design Rules That Follow

These rules are consequences of the rationale and apply to every future change:

1. **Surface forms may compile away names, but may not add semantics.** Aliases
   and binders are conveniences that disappear during compilation. A feature
   that changes evaluation belongs in the object model as a node kind, not in
   the text.
2. **Every expression denotes an object, in every context.** Node, object, and
   knowledge documents differ only in their root: a node document requires the
   root object to be a node, a knowledge document is a sequence of statements.
   There are no code positions or data positions with different grammars; a node
   is an object that recognition accepts. This is what makes one spelling mean
   one thing.
3. **Nothing is inferred from context.** Explicit `literal` marks values in node
   positions; explicit `build` marks dynamic construction; `··` is a datum and
   juxtaposition is a call. A reader — human or model — never has to guess.
4. **Printing is canonical and recognition is exact.** A construct form is used
   only when it reproduces the object exactly, so annotations and unknown
   properties survive a round-trip and a printed value compiles to itself.
5. **Errors are in the author's language.** Diagnostics name the offending
   fragment, its position, and a repair suggestion, because the author is the one
   who has to fix it.
6. **Every change keeps both transformations total.** Additive evolution of the
   syntax is not required; totality is. If a change would make some object
   unprintable or some text meaningless, it is not ready.

## Open Points

None. Decisions that remain are implementation choices inside the crate (for
example how many node kinds are recognized by a named construct versus printed as
an object), not questions about the format's existence or its ephemerality.
Syntax questions are settled in the specification; new ones should be raised
there, not here.
