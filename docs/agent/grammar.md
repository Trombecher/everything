# Agent Text Format: Grammar Card

One page, no examples. The normative grammar is
[Agent Text Format](../spec/Agent%20Text%20Format.md); `%name%` marks a
metavariable and never appears in a document. The tables below mirror the
construct table in `crates/everything_dsl/src/construct/mod.rs`; that module is
the implementation source of truth, and a test compares the two.

## Documents

| kind | root | compiles to |
| --- | --- | --- |
| node | optional alias definitions, then an object that must be a node | a node |
| object | optional alias definitions, then any object | an object |
| knowledge | a sequence of lines | statements to remove and to add |

A single-line node or object document is always the expression, so a document
with definitions has at least two logical lines. Definitions are local to the
request. Built-in names are reserved and always available; a knowledge
`name ·· %text%` statement is data, not an alias.

A knowledge line is one of:

```
add    %atom% is %object%
remove %atom% is %object%
%alias% = new
%alias% = %object%
```

## Lexical

```
%alias%      ::= [A-Za-z_][A-Za-z0-9_]*      not `_`, not reserved
%binding%    ::= "$" [A-Za-z0-9_]+
%depth%      ::= "$^" [0-9]+                parameter at depth
%self%       ::= "$~" [0-9]+                enclosing function at depth
%atom%       ::= "@" [0-9]+                 decimal u128
%integer%    ::= "-"? [0-9]+                no leading zeros, no "+"
%text%       ::= '"' ... '"'                \" \\ \n \r \t \u{...}
%character%  ::= "'" ... "'"
%byte%       ::= "0x" [0-9A-Fa-f]{2}
```

A newline ends a line only at bracket depth zero. Inside `(…)`, `⟨…⟩`, `{…}`,
and `[…]` it is ordinary whitespace. `⟨`, `⟩`, `··`, and `|->` have no ASCII
alternatives.

Reserved words (never aliases): `add`, `remove`, `new`, `is`, `let`, `in`, `if`,
`then`, `else`, `literal`, `build`, `and`, `or`, `xor`, `not`, `union`,
`intersection`, `difference`, every construct name below, and every built-in
atom name.

## Precedence

Lowest first; levels associate left unless stated.

| level | forms |
| --- | --- |
| 1 | `%binding% \|-> %expr%`, `let %binding% = %value% in %body%` (extend right) |
| 2 | `%a% ·· %b%` (right) |
| 3 | `%a% or %b%`, `%a% xor %b%` |
| 4 | `%a% and %b%` |
| 5 | `not %a%` |
| 6 | `%a% = %b%`, `%a% < %b%` (non-associative) |
| 7 | `%a% + %b%`, `%a% union %b%`, `%a% intersection %b%`, `%a% difference %b%` |
| 8 | `%a% * %b%` |
| 9 | `%a% %b%` (call, left) |
| 10 | `( %expr% )`, `if …`, `literal …`, `build …`, primaries |

There is no subtraction, division, or unary minus; a leading `-` belongs to an
integer literal only where an operand is expected.

## Binders, calls, literals

| syntax | object |
| --- | --- |
| `%binding% \|-> %body%`, `_ \|-> %body%` | `⟨node_function ·· %body%, parameter_name ·· %text%⟩` (name omitted when `_`) |
| `$%name%`, `$^%n%` | `node_parameter ·· %n%` |
| `$~%n%` | `node_function_self ·· %n%` |
| `%callee% %argument%` | `⟨node_call_callee ·· %callee%, node_call_with ·· %argument%⟩` |
| `let %binding% = %value% in %body%` | `⟨node_call_callee ·· ⟨node_function ·· %body%, parameter_name ·· %text%⟩, node_call_with ·· %value%⟩` |
| `literal %object%` | `node_literal ·· %object%` |

## Operators

| syntax | object |
| --- | --- |
| `%a% = %b%` | `⟨node_equal_first ·· %a%, node_equal_second ·· %b%⟩` |
| `%a% < %b%` | `⟨node_less_first ·· %a%, node_less_second ·· %b%⟩` |
| `%a% and %b%` | `⟨node_and_first ·· %a%, node_and_second ·· %b%⟩` |
| `%a% or %b%` | `⟨node_or_first ·· %a%, node_or_second ·· %b%⟩` |
| `%a% xor %b%` | `⟨node_xor_first ·· %a%, node_xor_second ·· %b%⟩` |
| `not %a%` | `node_not ·· %a%` |
| `%a% + %b%` | `⟨node_add_first ·· %a%, node_add_second ·· %b%⟩` |
| `%a% * %b%` | `⟨node_multiply_first ·· %a%, node_multiply_second ·· %b%⟩` |
| `%a% union %b%` | `⟨node_set_union_first ·· %a%, node_set_union_second ·· %b%⟩` |
| `%a% intersection %b%` | `⟨node_set_intersection_first ·· %a%, node_set_intersection_second ·· %b%⟩` |
| `%a% difference %b%` | `⟨node_set_difference_first ·· %a%, node_set_difference_second ·· %b%⟩` |

## Labelled constructs

`%construct%(%label% = %expr%, …)`. All children are labelled; labels are only
recognised directly after a construct name and `(`.

| syntax | properties |
| --- | --- |
| `has_property(subject, property)` | `node_has_property_subject`, `node_has_property_property` |
| `contains(element, set)` | `node_set_contains_element`, `node_set_contains_set` |
| `values(object, constructor)` | `node_construction_values_object`, `node_construction_values_property_constructor` |
| `map(set, mapper)` | `node_set_map_set`, `node_set_map_mapper` |
| `filter(set, predicate)` | `node_set_filter_set`, `node_set_filter_filter` |
| `every(set, predicate)` | `node_set_every_set`, `node_set_every_predicate` |
| `any(set, predicate)` | `node_set_any_set`, `node_set_any_predicate` |
| `fold_set(set, folder, initial)` | `node_set_fold_set`, `node_set_fold_folder`, `node_set_fold_initial` |

## Unary constructs

`%construct%(%expr%)` — no label, no other arity.

| syntax | property |
| --- | --- |
| `count(%x%)` | `node_set_count` |
| `list_length(%x%)` | `node_list_length` |
| `unwrap(%x%)` | `node_set_unwrap_set` |
| `properties_of(%x%)` | `node_properties_of` |
| `composite_from_set(%x%)` | `node_composite_from_set` |
| `has_a_set_item(%x%)` | `node_has_a_set_item` |
| `atoms_with_property(%x%)` | `node_atoms_with_property` |
| `atoms_with_constructor(%x%)` | `node_atoms_with_constructor` |
| `constructions(%x%)` | `node_query_constructions` |
| `constructor_of(%x%)` | `node_constructor_of_construction` |
| `value_of(%x%)` | `node_value_of_construction` |
| `is_atom(%x%)` | `node_is_atom` |
| `is_composite(%x%)` | `node_is_composite` |
| `is_construction(%x%)` | `node_is_construction` |
| `is_integer(%x%)` | `node_is_integer` |
| `is_character(%x%)` | `node_is_character` |
| `is_text(%x%)` | `node_is_text` |
| `is_byte(%x%)` | `node_is_byte` |
| `is_bytes(%x%)` | `node_is_bytes` |
| `is_node(%x%)` | `node_is_node` |
| `is_canonical_list(%x%)` | `node_is_canonical_list` |

## Conditional

`if %condition% then %then% else %else%` is
`⟨node_if_condition ·· %condition%, node_if_then ·· %then%, node_if_else ·· %else%⟩`.

## Dynamic construction

The children of a `build` form are node slots, so plain values need `literal`.
`build` builds exactly one layer.

| syntax | object |
| --- | --- |
| `build {%a%, %b%}` | `node_new_set_item ·· %a%`, `node_new_set_item ·· %b%` |
| `build ⟨%a%, %b%⟩` | `node_new_composite_property ·· %a%`, `node_new_composite_property ·· %b%` |
| `build (%c% ·· %v%)` | `node_new_construction_constructor ·· %c%`, `node_new_construction_value ·· %v%` |
| `build [%a%, …]` | recursive built composite, below |

```
build []              ⇒  literal ⟨⟩
build [%a%, %b%, …]   ⇒  build ⟨
                          build (literal list_item ·· %a%),
                          build (literal list_tail ·· build [%b%, …])
                        ⟩
```

`build {}`, `build ⟨⟩`, and a `build` construction with no children are not
well-formed; the repeatable properties need at least one value. `build []` is
the one `build` form that does not build a layer.

## Data

Data forms denote objects; their children are objects, so any expression may
appear inside them.

| text | object |
| --- | --- |
| `@%id%`, `%alias%` | atom |
| `%integer%` | integer |
| `%text%` | text |
| `%character%` | character |
| `%byte%` | byte composite (`bit_slot_0` … `bit_slot_7`) |
| `⟨%a%, %b%⟩` | composite |
| `%constructor% ·· %value%` | construction |
| `{%a%, %b%}` | canonical set: `⟨contains ·· %a%, contains ·· %b%⟩` |
| `[%a%, %b%]` | list: `⟨list_item ·· %a%, list_tail ·· …⟩` |
| `{}`, `⟨⟩`, `[]` | the empty composite |

A composite is a **canonical set** iff every member is `contains ·· %x%`; it is
written `{%x%, …}`. It is a **list** iff it has exactly one `list_item ·· %a%`
and one `list_tail ·· %t%`, where `%t%` is `⟨⟩` or a list; it is written
`[%a%, …]`. The empty composite is all three empty forms and is written `⟨⟩`.

A new-composite node is a **built list** iff it has exactly two
`node_new_composite_property` members, one holding a `list_item` construction and
the other a `list_tail` construction whose value is `⟨⟩` or another built list.
It is written `build [%a%, …]`.

## Back transformation

1. A built-in atom prints with its built-in name first, then by a definition of
   the request; any other atom prints `@%id%`.
2. A node prints as a construct form only if it is exactly the object that form
   compiles to. Annotated nodes print structurally as objects.
3. `⟨node_literal ·· %object%⟩` prints `literal %object%`.
4. Parameters print `$%name%` when the binding function has a usable
   `parameter_name` and no nearer function shadows it, otherwise `$^%n%`.
   Self-references print `$~%n%`. Unnamed functions print `_ |-> %body%`.
5. `⟨node_call_callee ·· ⟨node_function ·· %body%⟩, node_call_with ·· %value%⟩`
   prints `let %binding% = %value% in %body%` (or `_` for a binder without a
   usable name).
6. Statements print `add %atom% is %object%` / `remove %atom% is %object%`.
7. Sets and lists print in their canonical shapes; other composites print
   `⟨…⟩`; constructions print `%constructor% ·· %value%`; atoms, integers, text,
   characters, and bytes print as literals.

Text is canonical, not identical: compiling arbitrary text and printing the
result yields the canonical spelling of the same objects.
