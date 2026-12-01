# Agent DSL

This document discusses the design of a small DSL that LLM agents use to read from and write to Everything. A Rust process converts between Everything objects and the DSL; the objects remain the single source of truth. The DSL is the payload of that conversion, not a second data model.

The desktop app (a separate project) is out of scope. The DSL is designed _agents first_: it does not have to be human readable, although adopting the notation that the documentation already uses incidentally makes it quite readable.

> **Status: design note, not implemented.** No DSL crate exists yet. This revision tracks the current model: the open set model (composites versus sets), the rule that every node child is itself a node, open node definitions with annotations, and the optional named base. These changes affect the syntax and the printer, not only the node table.

## Motivation

The whole computation system and all knowledge are built out of Everything objects: atoms, composites, and constructions, with sets as a view over atoms and composites. Writing code or knowledge as these nested structures is cumbersome and token-hungry, both for humans and for LLM agents. Since agents have a limited context and are trained on text, they need a compact, consistent textual surface.

## Goals

- Agents can read, write, and edit knowledge and code through the DSL.
- The language is small: its entire specification fits on about one page, suitable for a system prompt and for a fine-tuning corpus.
- The language is trainable: it reuses notation and concepts that base LLMs already know from pretraining (lambda calculus, `map`/`filter`, infix arithmetic, and the notation already used throughout the Everything docs).
- Round-trips between DSL text and objects are lossless and deterministic. Parsing a node preserves the object it was parsed from (`Node::WithSource`), so annotations and unknown properties survive a parse/print cycle.

## Non-Goals

- Human-first ergonomics (the desktop app covers humans).
- Types, modules, imports, I/O, exceptions, pattern matching (see "Deliberate Omissions").
- Replacing the object model.

## Principles

### 1. Design the loop, not just the format

An agent does not just write code; it lives in a cycle: discover names, read statements, write/edit, receive errors, repair, evaluate, read the result. The DSL is only the payload of that cycle. The protocol around it must be specified as carefully as the language itself, as one small surface (see "Tool Protocol").

The rule of thumb: errors, results, and reads come back _in the same language the agent writes_. Agents self-repair best when the error is phrased in the language they just used.

### 2. Two tiers: a bijective core and lossless sugar

The language is strictly layered:

- **Core tier**: one-to-one with objects, written in the notation the public documentation already uses: atoms as aliases or `@<u128>`, composites `⟨...⟩`, constructions `c ·· v`, the canonical set form `{...}`, and the literal wrapper `quote(e)` for node positions. The core is bijective at the object level: every object has a canonical core text, and parsing that text yields exactly that object, so `parse(print(o)) == o` is a property test, not a hope.
- **Sugar tier**: pure desugaring. Decimal integers, characters, text, lists, dynamic construction (`NewConstruction`, `NewSet`, `NewComposite`), lambdas, `let`, infix operators, calls, and property lookup. Each sugar has a single desugaring, and the printer re-recognizes the canonical pattern and re-sugars it.

The core has to distinguish an object from a node that evaluates to it. A construction object is written `c ·· v`; the `NewConstruction` node that builds one at runtime is written `c v`. Both are lossless, and the printer can tell them apart because they are different objects.

This keeps the converter small and correct: `Node::new` already parses an object into a node and preserves its source, and `into_object` turns a node back into an object. The parser and printer slot in next to that boundary. Because `Node::WithSource` keeps the original object, the printer can print the exact object a node was parsed from, including annotations that are not part of the node kind.

### 3. Adopt the documentation notation

The docs now write `David is person`, `David is born ·· ⟨date_time ·· 10234823948⟩`, `⟨successor_of ·· zero⟩`, `{1, 2}` as `⟨contains ·· 1, contains ·· 2⟩`, and `%...%` for metavariables. If the DSL _is_ that notation (formalized), then:

- the existing documentation is seed training data,
- the desktop app can render the exact same canonical text (shared printer crate),
- every agent trajectory log, error message, and example becomes more data in the same language.

Everything compounds into one language instead of three. This is the main argument against S-expressions or JSON, even though both parse more easily: they would fork the artifacts. (S-expressions remain the fallback if the juxtaposition decision in principle 6 turns out to be painful.)

The notation has also become more precise since the first draft of this document. A construction is `%c% ·· %v%`, a composite is `⟨...⟩`, `{...}` is sugar for a composite of `contains` members, and a bare construction is data, not a node. The DSL has to preserve those distinctions rather than flatten them.

### 4. Named binders, never exposed De Bruijn indices

Internally, parameter references and function self-references use depths (`node_parameter ·· <depth>`, `node_function_self ·· <depth>`), i.e. De Bruijn-style indices. Depths are non-negative integers that fit into a `u32` (the base knowledge enforces this). LLMs are reliably bad at counting indices across nesting; one off-by-one silently changes meaning. Therefore:

- The surface syntax uses `λx. body` with a named parameter. Functions are unary anyway, which makes names trivially unambiguous.
- Names are lexically scoped. A name bound by an enclosing `λ` or `let` is a parameter reference; the name of the enclosing `def` is a self-reference; every other name is a free atom alias. The converter resolves the scope and computes depths; the model never sees or writes an index.
- The **printer** regenerates canonical names from position, never echoing whatever name an author used, so round-trips are stable and training pairs are consistent.
- The optional named base (`BASE_WITH_NAMES`) declares `name` and `parameter_name`, both with a text-only constraint, and gives every built-in atom a `name`. `parameter_name` is stored on the function object that binds the parameter, not on `node_parameter` references. These annotations are ignored by evaluation, and the printer still uses canonical positional names.
- Recursion names the function at the definition site: inside `def length = λl. ... length(l.list_tail) ...`, the inner `length` desugars to `node_function_self ·· 0`. Recursion by name is the most pretraining-anchored form of recursion there is.

### 5. Aliases are the namespace, and they live in the knowledge

Agents cannot memorize `u128` atom ids, so the DSL speaks aliases. The alias registry is part of the knowledge, not a side channel: an alias is a statement such as `david is name ·· "david"`. Resolution is therefore derived from the knowledge the converter already has, renaming is a data edit, and aliases are shared by every agent and the desktop app. Printing falls back to `@<id>` for anonymous atoms, so round-trips never lose information.

`name` is a property constructor declared by the optional named base; its value must be text, and an atom may have several names. The same base names every built-in atom from `Atom::KNOWN_ATOMS`, which is the single source of truth for built-in names. Names are labels, not identity: renaming an atom must not change its meaning, and consumers must handle collisions and missing names. Unique visible aliases and collision handling are a DSL/editor policy, not a validation rule.

Two policies prevent the worst agent foot-guns:

1. **No silent atom creation.** An unresolvable alias in a reference position is a positioned error with edit-distance suggestions. Creation is explicit: `new david` (or the `prop`/`ctor`/`def` sugars, which imply it). Otherwise typos silently fork the ontology, and the model assumption (well-founded bijection between things and objects) dies by a thousand typos.
2. **Unique aliases per knowledge**, with deterministic disambiguation (e.g. `person#2`) when a collision is introduced.

### 6. Juxtaposition is construction; calls are parenthesized

The object model's `c ·· v` means _construction_, but expression intuition says `f x` means _call_. Both readings must not coexist on the same syntax. The resolution adopted here keeps construction-like juxtaposition for building constructions and always parenthesizes calls:

- `c ·· v` is the construction object itself, right-associative as in the object model. It is data.
- `c v` juxtaposition is the `NewConstruction` node: it evaluates both sides and constructs. It is code, and it is right-associative. The two spellings are distinct, so printing is unambiguous.
- Calls are always parenthesized: `f(x)`, curried as `f(x)(y)`. Builtin node forms use the same shape (`map(s, f)`, `values(o, c)`) or infix (`if c then a else b`).
- Parens directly following an expression are a call, **whitespace-insensitively**; parens elsewhere are grouping. Right-associativity covers the common grouped-value case (`f (g x)`), and left-nesting is writable as `((a b) c)`.
- One postfix sugar corrects the biggest intuition trap: `p.prop` desugars to `unwrap(values(p, prop))`. Agents will want to write `p.born` and mean "p's birth timestamp"; bare juxtaposition `p born` would construct a `NewConstruction` node instead. The postfix form gives the intuition the right semantics, and it chains: `p.born.date_time`.

The grammar stays LL(1)-ish with one standard precedence ladder, no significant whitespace, and a line-oriented top level. Models handle that world well; they handle indentation-sensitive and context-sensitive grammars poorly.

### 7. Data is quoted; code is a node

Two resolved model decisions shape the surface language: every child position of a node is itself a node ([Children Are Nodes](./Children%20Are%20Nodes.md)), and node definitions are open ([Open Node Definitions](./Open%20Node%20Definitions.md)).

- Plain data never appears directly in a child position. The parser inserts a literal node, written `quote(e)`, which is `⟨node_literal ·· <object of e>⟩`. Quoted code is inert, and capture stops at literals.
- Data forms are atoms, integers, characters, text, bytes, `⟨...⟩` composites, `c ·· v` constructions, `{...}` sets, `[...]` lists, and free aliases. In a child position each becomes `quote(<object>)`.
- Bound names are code: a name bound by an enclosing `λ`, `let`, or `def` becomes a parameter or self-reference. A free alias is a value reference; in a child position it becomes `quote(<atom>)`. Calling it still works because a call evaluates its callee and then parses the result as a node. This is also how atom aliases are passed to `has_property`, `values`, and the query nodes.
- Dynamic data is built with `c v` (`NewConstruction`), `set(e1, ..., en)` (`NewSet`), and `composite(e1, ..., en)` (`NewComposite`). Quotation is for static data; the New* nodes are its dynamic counterpart.

The desugaring depends only on syntax, never on node recognition or the knowledge. Adding knowledge can therefore never reinterpret a valid program's data as code. Data that is node-shaped must be quoted explicitly; `quote` is the only way to use code as data.

This is also where the DSL differs from the original "everything is juxtaposition" sketch: `c ·· v` is the construction datum, `c v` is the `NewConstruction` node, and a set literal `{...}` is a canonical set object, not a `NewSet` node.

### 8. Token economy: compress the frequent, do not APL-ize the rest

- **Literals are the biggest win by far.** Peano numerals are O(n) tokens per number. Decimal integers, `"text"`, characters, `[a, b, c]` lists, and byte sugar are non-negotiable.
- Short node names (`map`, `filter`, `fold`, `unwrap`) instead of `node_call_callee`-style names, from one table that is the single source of truth for parser, printer, docs, and the grammar card. Built-in names already live in `Atom::KNOWN_ATOMS`; the sugar table should be generated from `NodeKind`/`NodeProperty` and that list, not maintained by hand.
- Infix for exactly the classics (`=`, `<`, `>`, `+`, `*`, `and`/`or`/`not`, plus `in`): maximal pretraining anchorage per token. Set algebra uses named forms (`union`, `intersection`, `difference`) rather than a second family of sigils.
- **Stop there.** A symbol the base model has never seen used that way costs more in fine-tuning data than it saves in tokens. "A small pure functional language plus set literals" is the sweet spot; the model transfers lambda calculus, `map`/`filter`, infix arithmetic, and SQL-ish thinking for free.

### 9. Deliberate omissions

- **Comments** cannot survive a round-trip through objects, so there are none. Intent annotations are knowledge: after declaring `note`, write `length is note ·· "computes list length"`. Documentation becomes data, which is very much in the spirit of Everything.
- No types, modules, imports, pattern matching, string interpolation, or exceptions (`undefined` already exists as a value).
- No I/O. The language is pure, so agent-written code is sandboxed by construction, which is a genuinely valuable property.
- No multiple spellings in the **printer**. The parser may accept legacy variants (the old `c : v` construction spelling and the old `x |-> e` function spelling that early docs used), but output is always one canonical form. Canonical output enables self-verification (agent writes, tool prints back, mismatch is an error), meaningful diffs, and consistent fine-tuning targets.

### 10. Canonical printing

- Every document starts with the version marker `!ev1`.
- One statement per line, no wrapping. Models do not care about line length, only token count.
- Print the object a node was parsed from, via `Node::WithSource` / `into_object`, so annotations and unknown properties survive. Nodes print in fixed field order (`if c then a else b`, not set-sorted order). Non-node composites print in the structural `Ord` order of objects (already implemented).
- Canonical forms: `⟨...⟩` composites, `c ·· v` constructions, the canonical set form `{...}`, `@<id>` atoms, canonical integers (the sign rules from Common Models), minimal text escaping, and canonical alias choice.
- **Re-sugar only canonical node objects.** Because node definitions are open, an add node with an extra `summary` property is still an add node. Printing it as `a + b` would silently drop the annotation, so the printer only applies a sugar when the source object is the minimal canonical form for that kind. Otherwise it prints the core object form with the extra properties.
- Same object, same text, forever. Annotations make annotated and bare nodes different objects, and the printer keeps them different. This one property powers the verification loop, diff-based edits, and corpus consistency.

### 11. Versioning constitution

- The `!ev1` marker (one token) on line 1 of every document. Training corpora live forever; a mixed corpus of two dialects is poison. The marker lets multiple language versions be trained on and served cleanly. It versions the DSL, not the persistent knowledge file, which has its own format version.
- **Additive-only evolution**: new node types are new keywords; existing spellings never change meaning. This should be written down as a constitution now.

## Proposed Syntax

The following is a proposal, not a fixed decision; the open points below call out where alternatives remain. The reference grammar ultimately lives with the parser.

### Lexical

```
!ev1                                  version marker (first line)
alias      := [a-z][a-z0-9_]*         alias, resolved against the knowledge
atom       := "@" <u128>              raw atom (escape hatch, never loses info)
integer    := -?[0-9]+                arbitrary precision
text       := "..."                   with \" \\ \n \u{...} escapes
character  := 'c'                     one character, text escapes plus \'
byte       := 0x[0-9a-fA-F]{2}        one byte
```

Characters use the documentation's `'A'` spelling. The quotation form is therefore `quote(e)` rather than a `'e` prefix: a bare `'` is already taken by character literals, and context-sensitive disambiguation would break the LL(1)-ish goal.

Keywords and built-in node-form names are reserved and may not be aliases: `new prop ctor def is let in λ if then else and or xor not true false undefined invalid_object quote set composite`. The names of built-in atoms (`zero`, `list_item`, …) and the short node names (`map`, `count`, …) are reserved as well, because they resolve to fixed atoms or node forms.

### Statements (one per line)

```
new david
prop  person   = λ s. true
ctor  born     = λ s v. s is person
ctor  child_of = λ s v. s is person and v is person
def   double   = λ x. x + x
david is person
```

Desugaring:

- `new a` creates a fresh atom (a ULID from `generate_ulids` is the recommended id source) and registers the alias.
- `prop a = f` is `new a` plus `a is non_constructed_property ·· <f>`, where `<f>` is the whole constraint function object.
- `ctor a = f` is `new a` plus `a is property_constructor ·· <f>`, again with the whole constraint function object.
- `def a = f` is `new a` plus `a is node_function ·· <body of f>`, where `f` is a lambda. The atom itself becomes the function, so its `node_function` value is the lambda's *body*, not the function object. The name `a` is in scope in the body as a self-reference. Node recognition consults the knowledge for `node_function`, and `BASE` declares it as a property constructor whose value must be a node. Evaluating `a` produces a minimal closure with `function_origin ·· a`; other statements about `a`, including annotations, remain on the atom and are not copied into that closure.
- `a is e` is the plain statement with `e`'s object. A statement is a data position: the expression is elaborated with `into_object()` and is not wrapped in a literal node.
- `a is name ·· "..."` registers an alias in the named profile. Only atoms can be subjects.
- When the named profile is attached, a binder may also record its parameter names as `parameter_name` annotations on the function object that binds them. Evaluation ignores these annotations, and the printer still uses canonical positional names.

### Expressions (sketch)

```
expr       := "λ" params "." expr            function; multiple params = curried
            | "let" binding { ";" binding } "in" expr   sequential scope
            | "if" expr "then" expr "else" expr
            | cons_expr

binding    := alias "=" expr

cons_expr  := or_expr { "··" cons_expr }     construction data, right-assoc, lowest
or_expr    := and_expr { ("or" | "xor") and_expr }
and_expr   := { "not" } cmp_expr { "and" cmp_expr }
cmp_expr   := add_expr { ("=" | "<" | ">" | "is" | "in") add_expr }
add_expr   := mul_expr { "+" mul_expr }
mul_expr   := app_expr { "*" app_expr }
app_expr   := postfix [ app_expr ]           NewConstruction node, right-assoc
postfix    := primary { "(" expr ")" | "." alias }   call, property lookup
primary    := alias | atom | integer | character | text | byte
            | "true" | "false" | "undefined" | "invalid_object"
            | "{" [ expr { "," expr } ] "}"   canonical set data
            | "[" [ expr { "," expr } ] "]"   list data
            | "⟨" [ expr { "," expr } ] "⟩"   composite data
            | "quote" "(" expr ")"            literal node
            | "set" "(" [ expr { "," expr } ] ")"        NewSet node
            | "composite" "(" [ expr { "," expr } ] ")"  NewComposite node
            | "(" expr ")"                    grouping
```

`let` is pure sugar: `let a = e1; b = e2 in body` is `(λa. (λb. body) e2) e1`, with sequential scope. References to the current binding inside its own function value become `node_function_self`, as with `def`. The [Local Bindings and Mutual Recursion](./Local%20Bindings%20and%20Mutual%20Recursion.md) note recommends exactly this and keeps local mutual recursion out of the core; top-level `def` atoms already provide it.

Built-in node names (`map`, `filter`, `count`, …) are parsed from the node sugar table, not resolved as user aliases; that is why they are reserved.

### Core data notation

These forms denote objects. In a child position they are wrapped in `quote`: an expression consisting of a data form is a `Literal` node whose payload is the object, and `into_object` recovers the datum again.

| text                         | object                                      |
| ---------------------------- | ------------------------------------------- |
| `@<u128>`                    | atom                                        |
| `alias`                      | atom resolved through the knowledge         |
| `⟨a, b⟩`                     | composite                                   |
| `c ·· v`                     | construction                                |
| `{a, b}`                     | canonical set: `⟨contains ·· a, contains ·· b⟩` |
| `[a, b]`                     | list: `⟨list_item ·· a, list_tail ·· …⟩`     |
| `42` / `-7`                  | integer                                     |
| `"text"`                     | text                                        |
| `'A'`                        | character                                   |
| `0xA5`                       | byte                                        |
| `true` / `false` / `undefined` / `invalid_object` | atoms                |

Data literals contain data. When an item must be computed, use the corresponding New* node instead: `set(e1, e2)` for a set, `composite(e1, e2)` for a composite, `c v` for a construction.

### Node sugar table

This table must stay one-to-one with the `Node` enum. It is the spec.

| sugar                        | node                                        |
| ---------------------------- | ------------------------------------------- |
| `λx. b`                      | Function                                    |
| `quote(e)`                   | Literal                                     |
| `f(x)`                       | Call                                        |
| `a b`                        | NewConstruction                             |
| `set(a, b)`                  | NewSet                                      |
| `composite(a, b)`            | NewComposite                                |
| `a and b` / `a or b` / `a xor b` / `not a` | And / Or / Xor / Not            |
| `a = b` / `a < b`            | Equal / Less                                |
| `a + b` / `a * b`            | Add / Multiply                              |
| `union(a, b)`                | SetUnion                                    |
| `intersection(a, b)`         | SetIntersection                             |
| `difference(a, b)`           | SetDifference                               |
| `a in s`                     | SetContains                                 |
| `count(s)` / `unwrap(s)`     | SetCount / SetUnwrap                        |
| `properties_of(x)`           | PropertiesOf                                |
| `composite_from_set(s)`      | CompositeFromSet                            |
| `has_a_set_item(x)`          | HasASetItem                                 |
| `has_property(s, p)` / `s is p` | HasProperty                              |
| `map(s, f)`                  | SetMap                                      |
| `filter(s, f)`               | SetFilter                                   |
| `every(s, p)` / `any(s, p)`  | SetEvery / SetAny                           |
| `fold(s, f, i)`              | SetFold                                     |
| `if c then a else b`         | If                                          |
| `atoms_with(p)`              | QueryAtomsWithProperty                      |
| `atoms_with_ctor(c)`         | QueryAtomsWithConstructor                   |
| `values(o, c)`               | QueryConstructionValues                     |
| `constructions(c)`           | QueryConstructions                          |
| `is_atom(x)` / `is_composite(x)` / `is_construction(x)` / `is_node(x)` | IsAtom / IsComposite / IsConstruction / IsNode |
| `is_integer(x)` / `is_character(x)` / `is_text(x)` / `is_byte(x)` | IsInteger / IsCharacter / IsText / IsByte |
| `ctor_of(c)` / `val_of(c)`   | ConstructionConstructor / ConstructionValue |

`Parameter` and `FunctionSelf` are derived from binders and are never written directly. `WithSource` and `Thunk` are runtime-only and have no surface form. Every other variant appears exactly once above. One additional sugar is not a node: `x.p` desugars to `unwrap(values(x, p))` and chains, as in `p.born.date_time`. `a > b` is `b < a`; the printer emits only `<`.

Set-taking builtins (`count`, `unwrap`, `map`, `filter`, …) accept any atom or composite, because the set model is open; a construction yields `undefined`. They need no canonical `{...}` argument: a set's items are its `contains` properties. `count` counts items, not properties, and `has_a_set_item` tests the set view, not the properties; a composite without a `contains` member is false even if it has other members. Use `properties_of(x)` to make an object's properties explicit as items, and `composite_from_set(s)` to turn such a set back into a composite. `values(o, c)` is a query rather than a set operation: it accepts any object, resolving atoms through the knowledge and composites through their members, and yields `undefined` for constructions. `set` and `composite` require at least one child, because `NewSet` and `NewComposite` need at least one repeatable property. Empty collections are data: the empty set is the empty composite, written `{}` or `⟨⟩`.

### Samples

A knowledge transaction an agent might write:

```
!ev1

prop  person    = λ s. true
ctor  date_time = λ s v. true
ctor  born      = λ s v. s is person
ctor  child_of  = λ s v. s is person and v is person

new david
david is person
david is born ·· ⟨date_time ·· 1700000000⟩

new anna
anna is person
anna is born ·· ⟨date_time ·· 4700000000⟩
anna is child_of ·· david

def adults = λ people.
    filter(people, λ p. p.born.date_time > 2000)

def length = λ l.
    if l = {} then 0
    else 1 + length(l.list_tail)
```

Note `λ s v. body` (curried unary functions) and `s is person` as an expression (see open point 2; the proposed desugaring is `has_property(s, person)`). `david is born ·· ⟨date_time ·· 1700000000⟩` is a construction datum, not a `NewConstruction` node. `p.born` is the single `born` value of `p` (a composite `⟨date_time ·· N⟩`), and `.date_time` unwraps the timestamp out of it.

The sample assumes the named profile: `BASE_WITH_NAMES`, which is `BASE` plus `name`, `parameter_name`, and the built-in names. Without the base, even `prop person = ...` fails validation, because `non_constructed_property` and `property_constructor` must be pinned property constructors in every non-empty knowledge.

The core tier underneath: the canonical object for `λx. x + 1`, printed when no sugar pattern matches. This is exactly the docs' notation:

```
⟨node_function ·· ⟨
    node_add_first ·· ⟨node_parameter ·· 0⟩,
    node_add_second ·· ⟨node_literal ·· ⟨successor_of ·· zero⟩⟩
⟩⟩
```

The `node_literal` is required: every child position is a node, and the integer `1` is data. The parameter reference needs no wrapper because `node_parameter ·· 0` is itself a node; its value is a depth, not a child position.

An error exchange (in-language, positioned, repairable):

```
> write:
  david is persn
error 8:10: unknown alias 'persn'
  8 | david is persn
  |          ^^^^^ did you mean 'person'?
```

## Tool Protocol

The agent-facing surface includes the tool protocol as well as the language. Machine framing is JSON envelopes with DSL text payloads; the DSL stays the legible core.

- `names(pattern)` — search the alias registry (`name` statements in the named base and in the target knowledge, plus built-in names from `Atom::KNOWN_ATOMS`). Without this, agents hallucinate aliases constantly.
- `read(alias | id | range)` — fetch specific statements, never "dump the DB".
- `write(document)` — transactional: all-or-nothing, validated, with positioned errors (line:col, offending fragment re-printed canonically, plus a suggestion). Validation uses `Knowledge::is_valid_with_progress`, which reports statement progress and still stops at the first invalid statement; large writes should surface that progress. The target knowledge must contain the pinned `property_constructor` and `non_constructed_property` declarations, so the tool attaches the base profile instead of validating against an empty knowledge. Commits map to `everything_db::Database::store` with `StatementChange::Add`/`Remove`.
- `eval(expr)` — with a **fuel/step budget and timeout**. The evaluator already supports a step limit: `Evaluator::new(&node, &knowledge).run(steps)` returns `Finished` or a resumable `Paused`, and `steps()` reports the count. Budget exhaustion is therefore a clean outcome, not a hang. A wall-clock timeout is an additional policy on top; the step budget is the deterministic one.
- Truncated printing for huge results (`{a, b, ... +9_997 more}`) with a cursor to fetch more. Context is the scarcest resource.

## Training and Fine-tuning Pipeline

1. **Property-based round-trip tests first**: `parse ∘ print = id` on random objects, `print ∘ parse = canonicalize` on random texts. These double as corpus-quality guarantees.
2. **Unlimited synthetic data**: sample random `Node` trees and objects, print them, and get (text, object) pairs. Because the core tier is bijective, label correctness is automatic.
3. **Trajectory data over static data**: log real agent sessions including rejected writes and their repairs. Failed-then-fixed pairs are the most valuable fine-tuning examples that exist.
4. **Grammar card in every example** (instruction-tuning format): the ~one-page spec, generated from the same table that drives the parser. Single source of truth.
5. **Frozen vocabulary once training starts**, additive-only afterwards, `!ev1` markers throughout.

## Integration Notes

- New crate (`everything_dsl`?) providing `parse` and `print` beside `Node::new` / `into_object`. Tests live in separate `tests.rs` files under the module, per the repository conventions.
- `def name = ...` desugars to the statement `name is node_function ·· <body>`, where `<body>` is the lambda's body, not the lambda object; otherwise the atom would be a function returning a function. This now validates without evaluator changes: `BASE` declares `node_function` as a property constructor whose constraint requires the value to be a node, and the depth constructors (`node_parameter`, `node_function_self`) require non-negative integers that fit into a `u32`. The earlier concern that only `non_constructed_property` (then called `property`), `property_constructor`, `successor_of`, and `predecessor_of` were registered is obsolete.
- The alias registry needs the optional named base (`BASE_WITH_NAMES`), not `BASE`: only the named profile declares `name` and `parameter_name` and names the built-in atoms. `BASE` is the validity minimum for non-empty knowledge; `Knowledge::empty()` is the default and an empty knowledge is valid. New databases therefore start empty, and the tool must attach the base (and decide whether it always attaches the named profile) on write.
- Knowledge validation pins the constraints of `property_constructor` and `non_constructed_property` for every non-empty knowledge. A write document cannot be validated in isolation; it must be merged into (or validated against) the target knowledge that already carries the base.
- The node sugar is implementable now: `SetContains`, `NewConstruction`, `NewSet`, `NewComposite`, `IsComposite`, `PropertiesOf`, `CompositeFromSet`, `HasProperty`, set intersection, set difference, and the query nodes all exist. The earlier note that only contains and new-construction were implemented no longer applies.
- Open node definitions and annotations interact with printing: `Node::new` preserves the source object, and `into_object` returns it, so the printer can reproduce annotations exactly. Re-sugar only minimal canonical node objects, or the annotation is lost.
- Persistence lives in `everything_db`: a knowledge base is a single versioned file with an append-only change log, exposed through `Database::load`, `Database::store`, and `Database::compact`. The DSL write tool should commit through that API rather than mutate a `Knowledge` in place.

## Open Points

These decisions are open and should be settled before implementation:

1. **Juxtaposition = construction with `f(x)` calls, or an S-expression core?** The proposal above bets on the docs' notation with parenthesized calls. The public documentation has since committed to that notation (`⟨...⟩`, `··`, `{...}`, `a is p`), so the fallback is now more expensive than it was. A Lisp-style core would still parse more simply, but it would fork the artifacts.
2. **`is` inside expressions** (needed for constraint functions like `child_of` above). Proposal: desugar to `has_property(s, p)`, which is implemented, works for atoms and composites, and matches how the validation chapter writes constraints. `s in atoms_with(p)` is the atom-only alternative and disagrees for composite subjects; it should not be the default. The property operand must be passed as a literal, which the free-alias rule already provides.
3. **Declaration forms**: are `prop`/`ctor`/`def` the only way to declare, or do raw statements (`x is non_constructed_property ·· ...`) remain first-class? Proposal: the parser accepts both, the printer emits only the sugar where the object is canonical. Note that the base declarations themselves are raw statements and must remain writable.
4. **Alias uniqueness policy**: `name` is a text-valued property constructor used as `x is name ·· "x"`. The named base gives every built-in atom a name. How should the DSL enforce unique visible aliases and disambiguate collisions (`person#2`), and how are collisions across merged knowledges handled?
5. **Anonymous atoms in print**: raw `@<id>`, or short deterministic derived names (e.g. `a1234`) to save tokens? Built-in atoms should always print their documented name (`Atom::known_name`).
6. **`new` semantics within one document**: multiple `new`s with the same alias (error?), id generation strategy (ULID vs counter), and whether `new` can reference the just-created atom in the same transaction.
7. **Printer aggressiveness**: how eagerly the printer re-sugars, and the tie-breaking rules when multiple patterns match. Open nodes make this stricter: an annotated add node must not print as `a + b`. The empty composite is matched by `⟨⟩`, `{}`, and `[]`, so the printer needs one canonical choice; `let` chains and `x.p` folding have the same problem.
8. **`.` lookup on multi-valued properties**: `x.p` uses `unwrap`, so multiple values collapse to `undefined`. Is an `x.p*` (or similar) form wanted for the whole value set? `unwrap` has no default branch, so a missing value is indistinguishable from a multi-valued one.
9. **Fuel/step budget size** and the granularity of budget-exceeded error reporting. The resumable evaluator makes the mechanism available; the policy is still open.
10. **Quotation spelling**: `quote(e)` is proposed because `'e` collides with the docs' `'A'` character literal. Alternatives are a different character syntax (freeing `'e` for quotation) or a keyword such as `lit(e)`. Whichever wins must be fixed before training data exists.
11. **Surface forms for the New* nodes**: `set(e1, e2)` for `NewSet`, `composite(e1, e2)` for `NewComposite`, and `c v` for `NewConstruction`, while `{...}`, `⟨...⟩`, and `c ·· v` stay data. An alternative is to let `[...]` denote `NewComposite` and add a separate list literal. The current proposal treats `[...]` as list data, because the docs already use `[1, 2, 3]` as list shorthand.
12. **Does the DSL always attach the named profile?** Aliases live in `name` statements, which only `BASE_WITH_NAMES` declares. A knowledge without names is valid but has no aliases, so the DSL must fall back to `@<id>` for every atom. The tool could attach the profile on every write, require it on read, or accept the fallback.

## Verdict

The DSL should be a two-tier language: a bijective core that mirrors the documentation's object notation — `⟨...⟩` composites, `c ·· v` constructions, the canonical set form `{...}` — plus a small, closed set of desugaring sugars chosen for pretraining anchorage and token economy. Data in code is quoted with literal nodes; dynamic data uses the New* nodes; a construction datum and a `NewConstruction` node have distinct spellings. Binders are named and depths are never exposed. Aliases are knowledge, creation is explicit, printing is canonical and preserves annotations, and the language is versioned additively. Around it sits an equally small tool protocol with positioned errors, a resumable step budget, and name discovery — because the loop, not the format, is what agents actually operate.
