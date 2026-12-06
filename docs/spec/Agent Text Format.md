# Everything Agent Text Format

**Status:** Draft, normative.

**Reference implementation:** `crates/everything_dsl`.

**Related documents:** [Chapter 1 - Objects](../public/1%20-%20Objects.md),
[Chapter 2 - Knowledge](../public/2%20-%20Knowledge.md),
[Chapter 3 - Computation](../public/3%20-%20Computation.md),
[Agent Text Is Ephemeral](../design/Agent%20Text%20Is%20Ephemeral.md),
[Using the Knowledge Server](../agent/README.md),
[Computation in Agent Text Format](../agent/computation.md),
[Grammar card](../agent/grammar.md).

**Notation.** `%name%` denotes a metavariable: text of the named kind.
Metavariables never appear in a document.

**Contents:** [1 Scope](#1-scope) · [2 Documents](#2-documents) ·
[3 Lexical structure](#3-lexical-structure) · [4 Aliases](#4-aliases) ·
[5 Bindings](#5-bindings) · [6 Knowledge documents](#6-knowledge-documents) ·
[7 Expressions](#7-expressions) · [8 Back transformation](#8-back-transformation) ·
[9 Errors](#9-errors) · [Appendix A](#appendix-a-design-notes)

## 1. Scope

This document specifies a text surface over Everything objects and statements.
It is ephemeral: it is compiled to objects before anything is stored or
evaluated, and objects are the only thing that exists. There is no text format on
disk (see [File Format v1](./File%20Format%20v1.md)), no version marker, and no
second data model.

Two transformations are specified:

- **Compilation** — text to objects and statements.
- **Back transformation** — objects and statements to text.

Both are total on their domain: every document compiles or is rejected with an
error, and every value has text.

There is exactly one syntactic category. **Every expression denotes an object.**
A *node* is an object that satisfies one of the node definitions in
[Chapter 3](../public/3%20-%20Computation.md); it is not a separate syntactic
category. Consequently every spelling has one meaning, wherever it appears.

The document is not a language with independent semantics. The meaning of a
program is the meaning of the objects it compiles to. This document only
specifies the text and the correspondence.

## 2. Documents

A document is one of three kinds, differing only in its root:

| kind | root | compiles to |
| --- | --- | --- |
| node | optional alias definitions, then an object that must be a node | a node, ready to evaluate |
| object | optional alias definitions, then any object | an object |
| knowledge | a sequence of lines (§6) | statements to add and to remove |

An object or node document may start with zero or more alias-definition lines
(§4, §6), one per line, before exactly one expression. The definitions are local
to the document and take effect for subsequent definitions and for the final
expression. A document with one logical line is always that expression: `x = 1`
is an equality, not a definition. A definition therefore needs at least one
further line.

The grammar is otherwise identical for node and object documents. The only
difference is that a node document requires its root object to be a node; an
object document does not.

## 3. Lexical structure

```
%alias%      ::= [A-Za-z_][A-Za-z0-9_]*      but not `_`, not a reserved word
%binding%    ::= "$" [A-Za-z0-9_]+
%depth%      ::= "$^" [0-9]+                parameter at depth
%self%       ::= "$~" [0-9]+                enclosing function at depth
%atom%       ::= "@" [0-9]+                 decimal u128
%integer%    ::= "-"? [0-9]+                canonical: no leading zeros, no "+"
%text%       ::= '"' ... '"'                \" \\ \n \r \t \u{...}
%character%  ::= "'" ... "'"
%byte%       ::= "0x" [0-9A-Fa-f]{2}
```

- Whitespace separates tokens and is otherwise insignificant.
- A newline ends a line only at bracket depth zero. Inside `(...)`, `⟨...⟩`,
  `{...}`, and `[...]`, a newline is ordinary whitespace. This is the only way to
  span lines in an expression.
- Unicode is canonical. `⟨`, `⟩`, `··`, and `|->` have no ASCII alternatives.
- Reserved words may not be aliases: `add`, `remove`, `new`, `is`, `let`, `in`,
  `if`, `then`, `else`, `literal`, `build`, `and`, `or`, `xor`, `not`, `union`,
  `intersection`, `difference`, the names of all language constructs (§7.2), and
  every built-in atom name (`zero`, `node_function`, `true`, `false`, `undefined`,
  `invalid_object`, …). `true`, `false`, `undefined`, and `invalid_object` are
  built-in atoms of the same names.

## 4. Aliases

An %alias% is a name for an object. Aliases exist only in text and are compiled
away before the objects are used; they never appear inside an object.

Two alias sources exist:

1. **Document definitions** (§6): `%alias% = new` and `%alias% = %object%`,
   defined in the request document itself.
2. **An alias table** supplied to the transformation, which maps names to
   objects. The server supplies only the built-in atom names (`zero`,
   `node_function`, `true`, …) in this table.

A knowledge-level `name ·· %text%` statement is ordinary data. It is not an alias
and does not make its text available as a name in a later document.

A document definition shadows a non-built-in entry of the supplied table with the
same name. Built-in names are reserved: they cannot be defined or shadowed by a
document definition. Two definitions of the same name in one document are an
error. An alias that is neither defined in the document nor in the table is an
error with a suggestion. Definitions are local to the request that contains them.

A definition binds the object its right-hand side denotes:

- `f = $x |-> $x + $x` binds a function object;
- `s = {1, 2}` binds a canonical set;
- `d = new` binds a freshly generated atom.

Bindings inside a definition are resolved within the definition, so a definition
cannot capture or be captured by a use site. Because every expression denotes an
object, a definition needs no further qualification.

For the back transformation, a built-in name takes precedence over a document
definition, and a definition takes precedence over the generic form. An atom
that neither source names is written `@%id%`. Defining another name for a
built-in atom therefore does not change how that atom prints.

## 5. Bindings

A %binding% is a local name for a function parameter. Bindings are lexical and
are compiled to depth references; like aliases, they never survive compilation.

- `$name` refers to the parameter of the nearest enclosing `|->` that binds
  `$name`.
- `$^n` refers to the parameter of the n-th enclosing function, counting the
  innermost as `0`. It needs no `|->` binder and is how a function body is
  written without names. Out of range at evaluation time is `undefined`.
- `$~n` refers to the n-th enclosing function itself (a self-reference), with the
  same depth counting and the innermost as `0`.
- The name of a binding is stored on the function that binds it as
  `parameter_name`; the stored value omits the `$` and is text.
- `_` in binder position means "no name"; `$^0` still reads the parameter.

Names and depths are two spellings of the same reference. What exists in the
object is the depth: `$^0` and `$x` under `$x |->` both compile to
`node_parameter ·· 0`.

## 6. Knowledge documents

A knowledge document is a sequence of lines. Each line is one of:

```
add    %atom% is %object%
remove %atom% is %object%
%alias% = new
%alias% = %object%
```

- In `add` and `remove`, `%atom%` is an expression that must denote an atom.
- `%object%` is any expression.
- `add` of a statement that is already present does nothing. `remove` of a
  statement that is absent does nothing. Both are idempotent.
- `%alias% = new` binds a freshly generated atom. It does not modify any
  knowledge. Generation is a tooling concern; the identifier must be a `u128`
  that is unique among what the tool considers fresh.
- Definitions are local to the document and take effect for subsequent lines.
  Use before definition is an error.

A document compiles to two sets, statements to remove and statements to add. All
removals are applied before all additions, regardless of line order, so
`remove a is b` and `add a is b` for the same statement yield a present
statement.

Example:

```
person = new
date_time = new
born = new
david = new

add person is non_constructed_property ·· ($s |-> literal true)
add date_time is property_constructor ·· ($s |-> $v |-> is_integer($v))
add born is property_constructor ·· ($s |-> $v |-> has_property(subject = $s, property = literal person))

add david is person
add david is born ·· ⟨date_time ·· 1700000000⟩
```

`non_constructed_property` and `property_constructor` are built-in atom names and
need no definition; `person`, `date_time`, `born`, and `david` are aliases for
fresh atoms. `add david is person` stores the atom `person` as a value of `david`.

A definition is local to its document. To add a statement about an atom created
by an earlier document, spell the atom as `@%id%` or define an alias for that id
in this document. A `name ·· %text%` statement in the knowledge is data: it does
not provide an alias for a later request and is never used to resolve text. A
document never renumbers atoms.

## 7. Expressions

### 7.1 Precedence

Lowest first. Operators of one level associate left unless stated otherwise.

| level | forms |
| --- | --- |
| 1 | `%binding% \|-> %expr%`, `let %binding% = %value% in %body%` (bodies extend to the end) |
| 2 | `%a% ·· %b%` (right) |
| 3 | `%a% or %b%`, `%a% xor %b%` |
| 4 | `%a% and %b%` |
| 5 | `not %a%` |
| 6 | `%a% = %b%`, `%a% < %b%` (non-associative) |
| 7 | `%a% + %b%`, `%a% union %b%`, `%a% intersection %b%`, `%a% difference %b%` |
| 8 | `%a% * %b%` |
| 9 | `%a% %b%` (call, left) |
| 10 | grouping `( %expr% )`, `if …`, `literal …`, `build …`, primaries |

A leading `-` belongs to an integer only where an operand is expected; otherwise
it is not a token of the language (there is no subtraction operator).

### 7.2 Language constructs

Every form compiles to the object in the `object` column. A *node slot* is a
child position whose object must be a node. Every construct in this section
except `literal` has only node slots; `literal` takes a single object slot.

**Binders and calls**

| syntax | object |
| --- | --- |
| `%binding% \|-> %expr%`, `_ \|-> %expr%` | `⟨node_function ·· %body%, parameter_name ·· "%name%"⟩` when named, `⟨node_function ·· %body%⟩` when not |
| `$%name%` | `⟨node_parameter ·· %n%⟩` |
| `$^%n%` | `⟨node_parameter ·· %n%⟩` |
| `$~%n%` | `⟨node_function_self ·· %n%⟩` |
| `%a% %b%` | `⟨node_call_callee ·· %a%, node_call_with ·· %b%⟩` |
| `let %binding% = %value% in %body%` | `⟨node_call_callee ·· ⟨node_function ·· %body%, parameter_name ·· "%name%"⟩, node_call_with ·· %value%⟩` |
| `literal %object%` | `⟨node_literal ·· %object%⟩` |

**Operators**

| syntax | object |
| --- | --- |
| `%a% = %b%` | `⟨node_equal_first ·· %a%, node_equal_second ·· %b%⟩` |
| `%a% < %b%` | `⟨node_less_first ·· %a%, node_less_second ·· %b%⟩` |
| `%a% and %b%` | `⟨node_and_first ·· %a%, node_and_second ·· %b%⟩` |
| `%a% or %b%` | `⟨node_or_first ·· %a%, node_or_second ·· %b%⟩` |
| `%a% xor %b%` | `⟨node_xor_first ·· %a%, node_xor_second ·· %b%⟩` |
| `not %a%` | `⟨node_not ·· %a%⟩` |
| `%a% + %b%` | `⟨node_add_first ·· %a%, node_add_second ·· %b%⟩` |
| `%a% * %b%` | `⟨node_multiply_first ·· %a%, node_multiply_second ·· %b%⟩` |
| `%a% union %b%` | `⟨node_set_union_first ·· %a%, node_set_union_second ·· %b%⟩` |
| `%a% intersection %b%` | `⟨node_set_intersection_first ·· %a%, node_set_intersection_second ·· %b%⟩` |
| `%a% difference %b%` | `⟨node_set_difference_first ·· %a%, node_set_difference_second ·· %b%⟩` |

**Multi-child forms**

`if %c% then %a% else %b%` is
`⟨node_if_condition ·· %c%, node_if_then ·· %a%, node_if_else ·· %b%⟩`.
The remaining forms take labels (`%construct%(%label% = %expr%, …)`):

| syntax | object |
| --- | --- |
| `has_property(subject = %a%, property = %b%)` | `⟨node_has_property_subject ·· %a%, node_has_property_property ·· %b%⟩` |
| `contains(element = %a%, set = %b%)` | `⟨node_set_contains_element ·· %a%, node_set_contains_set ·· %b%⟩` |
| `values(object = %a%, constructor = %b%)` | `⟨node_construction_values_object ·· %a%, node_construction_values_property_constructor ·· %b%⟩` |
| `map(set = %a%, mapper = %b%)` | `⟨node_set_map_set ·· %a%, node_set_map_mapper ·· %b%⟩` |
| `filter(set = %a%, predicate = %b%)` | `⟨node_set_filter_set ·· %a%, node_set_filter_filter ·· %b%⟩` |
| `every(set = %a%, predicate = %b%)` | `⟨node_set_every_set ·· %a%, node_set_every_predicate ·· %b%⟩` |
| `any(set = %a%, predicate = %b%)` | `⟨node_set_any_set ·· %a%, node_set_any_predicate ·· %b%⟩` |
| `fold_set(set = %a%, folder = %b%, initial = %c%)` | `⟨node_set_fold_set ·· %a%, node_set_fold_folder ·· %b%, node_set_fold_initial ·· %c%⟩` |

**Unary forms** `%construct%(%expr%)` — the label is omitted, and no other arity
exists.

`count`, `list_length`, `unwrap`, `properties_of`, `composite_from_set`,
`has_a_set_item`, `atoms_with_property`, `atoms_with_constructor`,
`constructions`, `constructor_of`, `value_of`, `is_atom`, `is_composite`,
`is_construction`, `is_integer`, `is_character`, `is_text`, `is_byte`,
`is_bytes`, `is_node`, `is_canonical_list`.

`count(%x%)` is `⟨node_set_count ·· %x%⟩` and `list_length(%x%)` is
`⟨node_list_length ·· %x%⟩`; the others follow the same pattern with
`node_set_unwrap_set`, `node_properties_of`, `node_composite_from_set`,
`node_has_a_set_item`, `node_atoms_with_property`, `node_atoms_with_constructor`,
`node_query_constructions`, `node_constructor_of_construction`,
`node_value_of_construction`, `node_is_atom`, `node_is_composite`,
`node_is_construction`, `node_is_integer`, `node_is_character`, `node_is_text`,
`node_is_byte`, `node_is_bytes`, `node_is_node`, and `node_is_canonical_list`.

**Dynamic construction** (see §7.3)

| syntax | object |
| --- | --- |
| `build {%a%, %b%}` | `⟨node_new_set_item ·· %a%, node_new_set_item ·· %b%⟩` |
| `build ⟨%a%, %b%⟩` | `⟨node_new_composite_property ·· %a%, node_new_composite_property ·· %b%⟩` |
| `build (%c% ·· %v%)` | `⟨node_new_construction_constructor ·· %c%, node_new_construction_value ·· %v%⟩` |
| `build [%a%, %b%, …]` | the recursive lowering of §7.3.1 |

#### 7.2.1 Labels

Named forms label their children by role. Labels are not reserved words; they
are only recognised directly after a construct name and `(`.

A form with more than one child requires labels for all children. A form with
exactly one child is written without a label. The back transformation emits
exactly these shapes.

### 7.3 Dynamic construction

`{…}`, `⟨…⟩`, `··`, and `[…]` always denote objects. None of them changes
meaning with context, and none of them builds anything at evaluation time. To
build a set, a composite, a construction, or a list from values, use `build`:

| form | node |
| --- | --- |
| `build {%a%, %b%}` | new set |
| `build ⟨%a%, %b%⟩` | new composite |
| `build (%c% ·· %v%)` | new construction |
| `build [%a%, %b%, …]` | the lowering of §7.3.1 |

- `build` builds exactly one layer. To build a nested construction, write
  `build ⟨build (literal name ·· $x)⟩`: the inner `build` is not implied.
- The children of a `build` form are node slots, so values need `literal`:
  `build {literal david, literal anna}`.
- A build form needs at least one child. `build {}` and `build ⟨⟩` are not
  well-formed, because the node kinds require at least one property. The list
  shorthand `build []` is the one exception and lowers to a literal (§7.3.1).

#### 7.3.1 Lists

`build [%a%, …]` is shorthand for the recursive composite that a list is. It
lowers completely at compile time, and it is the only form that does not build a
single layer:

```
build []              ⇒  literal ⟨⟩
build [%a%]           ⇒  build ⟨
                            build (literal list_item ·· %a%),
                            build (literal list_tail ·· literal ⟨⟩)
                          ⟩
build [%a%, %b%, …]   ⇒  build ⟨
                            build (literal list_item ·· %a%),
                            build (literal list_tail ·· build [%b%, …])
                          ⟩
```

The result is the composite that `[%a%, %b%, …]` denotes, built from evaluated
elements. Elements are node slots, like the children of any `build` form:
`build [literal 1, literal 2]`.

`build []` lowers to `literal ⟨⟩` rather than to a build node, because no build
node takes zero children.

`build [%a%, …]` is **canonical**, so the shorthand round-trips. A new-composite
node is a *built list* iff it has exactly two members, both of the form
`node_new_composite_property ·· …`, one of which is

```
⟨node_new_construction_constructor ·· ⟨node_literal ·· list_item⟩,
 node_new_construction_value ·· %a%⟩
```

and the other is

```
⟨node_new_construction_constructor ·· ⟨node_literal ·· list_tail⟩,
 node_new_construction_value ·· %tail%⟩
```

where `%tail%` is either `⟨node_literal ·· ⟨⟩⟩` or another built list. The members
are a set, so which comes first in the object does not matter. A built list is
written `build [%a%, …]`; any other new-composite node is written `build ⟨…⟩`
(§8).

Recognition is exact. A new-composite node that is not a built list — including a
list whose tail is not a list — keeps the general `build ⟨…⟩` form, so it stays
faithful.

`build []` is the one spelling that does not round-trip: it compiles to
`literal ⟨⟩`, which the back transformation writes as `literal ⟨⟩`, because an
empty list and an empty composite are the same object.

### 7.4 Literals and node slots

Every construct except `literal` has node slots for all of its children: the
operands of an operator, the callee and argument of a call, the value and body of
`let`, the body of `|->`, the children of a named or unary form, the children of a
`build` form, and the root of a node document. Where a node is required and the
author wants to write a plain value, the value is quoted:

```
literal %object%        ⟨node_literal ·· %object%⟩
```

**Nothing is quoted implicitly.** `1 + 2` is rejected, because `1` denotes an
integer and an integer is not a node. The expression is `literal 1 + literal 2`.
This is deliberate: it is the price of every spelling having exactly one
meaning.

The check is local and mechanical. For a construct with node slots, the compiler
compiles each child to an object and requires that object to be a node. If it is
not, the diagnostic names the child and suggests `literal`. Where the child is an
atom whose node-ness depends on the knowledge, the same check applies, and the
diagnostic says why.

`literal` takes one object expression. To quote a compound expression, group it:
`literal (1 + 2)` is a literal holding the add node object, which is a different
object from `literal 1 + literal 2`.

### 7.5 Data

Data forms denote objects. Their children are objects, so a data form can hold
any expression, including a node object. Because a data form never changes
meaning, `⟨literal 1 + literal 2⟩` is simply a composite whose only member is the
add node object.

| text | object |
| --- | --- |
| `@%id%`, `%alias%` | atom |
| `%integer%` | integer |
| `%text%` | text |
| `%character%` | character |
| `%byte%` | byte (a `bit_slot_0` … `bit_slot_7` composite) |
| `⟨%a%, %b%⟩` | composite |
| `%a% ·· %b%` | construction |
| `{%a%, %b%}` | canonical set: `⟨contains ·· %a%, contains ·· %b%⟩` |
| `[%a%, %b%]` | list: `⟨list_item ·· %a%, list_tail ·· …⟩` |
| `{}`, `⟨⟩`, `[]` | the empty composite |

Two composite shapes have a dedicated text:

- A composite is a *canonical set* iff every one of its members is a construction
  `contains ·· %x%`. It is written `{%x%, …}`.
- A non-empty composite is written as a list iff it has exactly one member
  `list_item ·· %a%` and one member `list_tail ·· %t%`, where `%t%` is `⟨⟩` or a
  list. It is written `[%a%, …]`.

The empty composite is at once the empty set, the empty list, and the empty
composite. It has one text: `⟨⟩`.

A blob reference is an ordinary value: `⟨blob_reference ·· %id%⟩` is a composite
with exactly one property whose value `%id%` is canonical bytes of exactly the
32 BLAKE3-256 id bytes in hash order. A raw id list such as
`[0x01, …, 0xef]` without the `blob_reference` marker is ordinary data, not a
reference.

## 8. Back transformation

The back transformation takes objects, statements, or a knowledge, together with
the aliases supplied to it — the built-in names plus the definitions of the
request — and produces text. It is deterministic, and it needs no context: every
object has exactly one text.

1. A built-in atom is written with its built-in name. Otherwise, an object that a
   definition of the request maps is written as that alias. Otherwise an atom is
   written as `@%id%`.
2. A node object is written with a construct form only if it is exactly the
   object that construct compiles to, with no extra properties. A node with an
   annotation is written as its object, because the construct form would drop the
   annotation. Among new-composite nodes with no extra properties, a built list
   (§7.3.1) is written `build [%a%, …]` and any other is written `build ⟨…⟩`.
3. `⟨node_literal ·· %object%⟩` is written as `literal`, followed by the text of
   `%object%`.
4. A parameter reference is written as `$%name%` when the function at that depth
   has a `parameter_name` that is a valid `$`-binding name and no nearer function
   of the same name shadows it; otherwise as `$^%n%`. A self-reference is written
   as `$~%n%`. A function without a usable `parameter_name` is written as
   `_ |-> %body%`.
5. `⟨node_call_callee ·· ⟨node_function ·· %body%⟩, node_call_with ·· %value%⟩` is
   written as `let … = %value% in %body%`, so a direct application of a function
   value has one canonical spelling.
6. A knowledge document's definitions are written first, in the order they were
   defined, as `%alias% = %object%`. Statements follow, one per line as
   `add %atom% is %object%`, or `remove` for statements that are to be removed.
7. A composite is written as a canonical set or a list when it has one of those
   shapes (§7.5), and as `⟨%a%, …⟩` otherwise. A construction is written
   `%c% ·· %v%`. Atoms, integers, text, characters, and bytes use their
   literals.

Because every construct form compiles back to exactly the object it came from,
the text of a value compiles to that value again. The text of text is canonical,
not identical: compiling an arbitrary document and transforming the result back
yields the canonical spelling of the same objects.

## 9. Errors

Compilation reports errors as a position (line and column), a message, and
optionally a suggestion. Errors are reported in the language the author used,
since that is what the author has to repair.

- An unknown alias is an error, never a new atom.
- A statement subject that does not denote an atom is an error.
- A child in a node slot whose object is not a node is an error, with a
  suggestion to wrap it in `literal`.
- The root of a node document must be a node.

A malformed document yields no partial result: knowledge documents are
all-or-nothing.

## Appendix A: Design notes

Decisions that are not forced by the object model, recorded so they are not
re-litigated by accident.

- **One category: objects.** A node is an object that satisfies a node
  definition, not a syntactic mode. Therefore no spelling is context-dependent,
  and the back transformation needs no position. The only thing that changes
  between a node document and an object document is a check on the root.
- **Nothing is quoted implicitly.** `literal 1 + literal 2`, not `1 + 2`. This
  costs tokens and buys the property that a mistake is a local error rather than
  a valid object with a different meaning. An implicit quote is indistinguishable
  from a deliberate literal, so it cannot be diagnosed.
- **Collections never build.** `{…}`, `⟨…⟩`, `··`, `[…]` are objects in every
  context; `build` is the only dynamic form. This removes the one place where
  the same text meant a value in one context and a computation in another.
- **`build` is one layer.** Nesting is explicit. The list shorthand (§7.3.1) is
  the single exception: it is a fixed, recursive lowering, not a mode, and it is
  spelled out in the specification rather than inferred from context.
- **No version marker.** The text is ephemeral and is compiled by the same
  process that produced it. Versioning belongs to the process, not to the text.
- **Juxtaposition is a call.** `%a% %b%` is the call object. Construction is
  `··`, a distinct token, so a call and a construction are never confused. A node
  is a language construct, not something that is "called".
- **Aliases are macros, not knowledge.** They are compiled away and therefore
  cannot be queried, versioned, or collide at runtime. The tool supplies the
  built-in atom names, and each document supplies its own definitions. A `name`
  statement is ordinary knowledge and does not participate in alias resolution
  or printing.
- **No declaration forms.** Knowledge changes are `add` and `remove` only.
  Adding a statement that is already present is a no-op, so publishing a new
  value is `remove` plus `add`, and a mistake is repaired with a single `remove`.
  There is no sugar that hides which statements are written.
- **Function atoms are written with anonymous references.** A function atom
  stores its body, not a function object, so the value of `node_function` is the
  body and there is no binder to name. The body uses `$^%n%`:

  ```
  double = new
  add double is node_function ·· ($^0 + $^0)
  add double is parameter_name ·· "x"
  ```

  `add double is node_function ·· ($x |-> $x + $x)` is the different object
  "function returning a function", and it is written that way on purpose.
  Evaluating `double` produces a closure containing its captured body and
  `function_origin ·· double`; the `parameter_name` statement remains on the
  defining atom and is not copied into the closure.
- **No property-access sugar.** `values(object = literal p, constructor = literal born)`
  is explicit about returning a set, and `unwrap` is explicit about demanding
  one value. Hiding the difference behind `.p` is how multi-valued properties
  turn into silent `undefined`.
