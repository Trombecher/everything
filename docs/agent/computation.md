# Computation in Agent Text Format

**Derived document.** [Chapter 3 - Computation](../public/3%20-%20Computation.md)
is normative. This document translates it into the
[Agent Text Format](../spec/Agent%20Text%20Format.md): same section order, same
meaning, written the way an agent has to write it. Where this document and
chapter 3 disagree, chapter 3 wins. The spelling of every form is in the
[grammar card](grammar.md).

Examples that read existing knowledge name their atoms with request-local
definitions. The illustrative ids are `person = @8001`, `age = @8002`, and
`david = @8003` from the [protocol guide](README.md#worked-transaction), plus
`double = @8004` below. A definition is local to one request, so repeat it
wherever you use the name, or write the atom as `@id`. A knowledge `name`
statement is data, not an alias.

## Node Objects and Recognition

An **object** is an atom, a composite, or a construction. A **node** is an object
that matches exactly one node kind. Matching is shallow and structural: the
object must have exactly one value for every required property, except the
repeatable `node_new_set_item` and `node_new_composite_property`, which need at
least one. Children must themselves be nodes, recursively.

A construct form is the minimal object of its kind. `literal 1 + literal 2` is
exactly

```
⟨node_add_first ·· ⟨node_literal ·· 1⟩, node_add_second ·· ⟨node_literal ·· 2⟩⟩
```

Both spellings denote the same object, and either may be evaluated.

Node kinds are **open**: extra properties are ignored, so annotations do not
stop an object from being a node. They do change how it prints. An annotated add
node is still an add node, but the back transformation writes it structurally
because the construct form would drop the annotation.

```
⟨node_add_first ·· ⟨node_literal ·· 1⟩, node_add_second ·· ⟨node_literal ·· 2⟩, name ·· "one plus two"⟩
```

Text is canonical, not identical. Compiling text and printing the result gives
the canonical spelling of the same objects, which is not always the spelling you
sent.

An atom from the knowledge can be a node when its statements make it one. This
is how atom-defined functions work (see [Functions](#functions)). A construction
can never be a node.

### Children Are Nodes

Every child position of a node is a node slot. There is no implicit quotation:

- `literal 1 + literal 2` is the add node over two literals;
- `1 + 2` is rejected, because `1` is not a node;
- `literal (1 + 2)` is one literal holding the add object, whose children are
  raw integers. It is a different object from `literal 1 + literal 2`.

The compiler checks each node slot and suggests `literal` when the object is not
a node. Data positions are the opposite: `{1, 2}`, `⟨1, 2⟩`, `age ·· 42`, and
`build …`'s siblings in data are already objects, and wrapping them in `literal`
would change the object.

## Reference Evaluation

Evaluation is knowledge-relative: recognition, property lookup, queries, and
atom-defined functions all read the supplied knowledge. The meaning of a program
is defined by the reference evaluation; the server's demand-driven strategy only
changes how much work is done.

- Data is strict: evaluating a canonical set evaluates all of its items.
- Function application is non-strict: the argument is bound unevaluated.
- Control nodes short-circuit as described below.
- `undefined` (invalid input to a node) and `invalid_object` (a node tried to
  materialise an object that is invalid in the knowledge) are ordinary results,
  not failures of the request.

A program is **well-formed** iff it terminates for every iteration order and
gives the same result for every iteration order. Only then is its result
specified. A well-formed program may contain subterms that do not terminate, as
long as they are never demanded.

Whenever evaluation materialises an object, it validates that object. On
failure the result is `invalid_object`, never the invalid object. Reading an
existing object, for example from a literal, does not trigger this check.

## Truthiness

Truthiness is narrow:

- truthy means **exactly** `true`;
- falsy means **exactly** `false`;
- everything else — sets, constructions, `undefined`, `invalid_object` — has
  *undefined truthiness*.

There is no "non-empty means true". A boolean operation therefore produces only
`true`, `false`, or `undefined`, and `if` on a non-boolean does not take the
`else` branch; it returns `undefined`.

```
if literal {} then literal 1 else literal 2     ⇒  undefined
literal {} and literal true                     ⇒  undefined
```

## Functions

An object is a **function** iff it has `node_function ·· %body%`. A function has
exactly one parameter; multiple arguments are curried.

```
$x |-> $x + $x                     the function object
$x |-> $y |-> $x + $y              curried, two parameters
($x |-> $x + $x) (literal 3)       ⇒  6
```

Evaluating a function does not evaluate its body. It produces a closure in which
free references to enclosing functions are captured. The body runs only when the
function is called. Properties of nodes inside the body, including annotations,
are preserved.

An **atom-defined function** stores its body as a statement. The value of
`node_function` is the body, so there is no binder object to name the parameter
and the body uses depths:

```
double = @8004
add double is name ·· "double"
add double is node_function ·· ($^0 + $^0)
add double is parameter_name ·· "x"
```

The `name` statement stores text; it does not create an alias. A later request
that uses `double` repeats `double = @8004` or writes `@8004`.

Evaluating `double` produces the minimal closure

```
⟨node_function ·· %captured_body%, function_origin ·· double⟩
```

The other statements about `double`, including `parameter_name`, stay on the
defining atom. They are reachable through `function_origin` and are not copied
into the closure.

## Parameter References

An object is a **parameter reference** iff it has `node_parameter ·· %depth%`.
Depth `0` is the innermost enclosing function, `1` the next, and so on.

```
$x |-> $x          parameter at depth 0, named
_ |-> $^0          the same object without a name
$^1                parameter of the next enclosing function
```

- `$name` resolves to the nearest enclosing `|->` that binds `name`.
- `$^n` needs no binder and is how bodies without names are written.
- `_` in binder position means "no name"; `$^0` still reads the parameter.
- Out of range at evaluation time is `undefined`.
- The binding function stores the name as `parameter_name ·· %text%`; the
  stored text omits the `$`.

Names and depths are two spellings of one reference. `$x` under `$x |->` and
`$^0` compile to the same object, `node_parameter ·· 0`.

## Function Self-References

An object is a **function self-reference** iff it has
`node_function_self ·· %depth%`. The depth is counted like a parameter depth.
`$~0` is the enclosing function itself, not a call of it; call it with a normal
call node. Out of range is `undefined`.

```
$f |-> if literal true then $~0 else $f
```

This is how recursion is written without a fix-point operator.

## Captures

Functions are closures. When a function is evaluated inside an enclosing call,
every free parameter and self-reference in its body is replaced by the binding
of the enclosing call; references bound inside the function stay unchanged.

- A binding that already holds an evaluated value is escaped into a **literal**,
  so a value that looks like a node is not reinterpreted as code.
- A binding that holds an unevaluated argument is substituted as a shared thunk.
  It is still not evaluated at capture time, and all references share one
  evaluation.
- An already evaluated thunk is escaped like a value.

Capturing transforms the body object: references are replaced in place, while
annotations and unknown properties survive. Capturing an atom-defined function
produces the minimal closure with `function_origin`; it does not expand the
atom's statements.

Because values are escaped into literals, a captured set or construction is
data, not code. Do not expect a captured object containing node-shaped
properties to be evaluated again.

## Function Application (Call)

A **call** has `node_call_callee ·· %callee%` and `node_call_with ·· %argument%`.

```
%callee% %argument%
```

The callee is evaluated, the argument is not. The callee result is parsed as a
node in the current knowledge and must be a function. Otherwise the call is
`undefined` and the argument is never evaluated. The body then runs with the
argument bound as a thunk; the argument is evaluated at most once, when the
parameter is first referenced, and the result is cached (call-by-need).

An arbitrary expression is not a callee by itself. To call an atom-defined
function, evaluate the atom and let the call parse it:

```
double = @8004
(literal double) (literal 21)     ⇒  42
```

`literal double` evaluates to the atom; the call parses that atom as a function
node in the knowledge. Writing `double` alone would ask for the atom as a node
value, which is not what a callee needs. The definition `double = @8004` is
local to this request.

`let` is the canonical spelling for applying a function object directly:

```
let $x = literal 1 in $x + literal 2     ⇒  3
```

It compiles to the call of `⟨node_function ·· %body%, parameter_name ·· %text%⟩`
with `%value%`. The back transformation uses `let` for exactly that shape, so a
direct application of a function value has one spelling.

## Literals

An object is a **literal** iff it has `node_literal ·· %object%`. A literal
evaluates to `%object%` without interpreting or evaluating it. This is both the
way to put data into a node slot and the boundary that capture uses when it
inserts runtime values into code.

```
literal 42          the literal holding the integer 42
literal (1 + 2)     the literal holding the add object
```

## Logical And

`%left% and %right%` is
`⟨node_and_first ·· %left%, node_and_second ·· %right%⟩`.

It evaluates the left child. `false` gives `false`; undefined truthiness gives
`undefined`; `true` evaluates the right child and returns its truthiness coerced
to a boolean. The value of the right child is never returned.

## Logical Or

`%left% or %right%` is
`⟨node_or_first ·· %left%, node_or_second ·· %right%⟩`.

It evaluates the left child. `true` gives `true`; undefined truthiness gives
`undefined`; `false` evaluates the right child and returns its truthiness
coerced to a boolean.

## Logical XOr

`%left% xor %right%` is
`⟨node_xor_first ·· %left%, node_xor_second ·· %right%⟩`.

Both children are evaluated. The result is `true` iff exactly one is truthy,
`false` iff both are truthy or both are falsy, and `undefined` if either has
undefined truthiness.

## Logical Not

`not %inner%` is `node_not ·· %inner%`. It returns the opposite boolean, or
`undefined` when the inner result has undefined truthiness.

## Equality

`%left% = %right%` is
`⟨node_equal_first ·· %left%, node_equal_second ·· %right%⟩`.

Both children are evaluated. The result is `true` iff the two results are
structurally equal as objects. There is no coercion and no ordering by identity.

## Less Than

`%left% < %right%` is
`⟨node_less_first ·· %left%, node_less_second ·· %right%⟩`.

Both children are evaluated. If both results are integers, the result compares
them. If either is not an integer, the result is `undefined`. There is no
ordering for sets, constructions, or other atoms.

## Addition

`%left% + %right%` is
`⟨node_add_first ·· %left%, node_add_second ·· %right%⟩`.

Both children are evaluated. If both are integers, the result is their sum;
otherwise `undefined`. Integers are arbitrary precision, so addition cannot
overflow. There is no subtraction.

```
literal 1 + literal 2     ⇒  3
literal 1 + literal "x"   ⇒  undefined
```

## Multiplication

`%left% * %right%` is
`⟨node_multiply_first ·· %left%, node_multiply_second ·· %right%⟩`.

Both children are evaluated. If both are integers, the result is their product;
otherwise `undefined`. There is no division.

## Sets

The set model is **open**: every atom and every composite is a set. The *items*
of a set are the objects `%item%` for which it has `contains ·· %item%`:

- for an atom, its `contains` statements in the knowledge;
- for a composite, its `contains` members.

A **construction is not a set**. `{…}` is the canonical set composite whose
members are `contains` constructions:

```
{1, 2, 3}     ⇒  ⟨contains ·· 1, contains ·· 2, contains ·· 3⟩
{}            the empty composite
```

Every node that produces a set produces a canonical set. Other properties of an
operand are not items; `properties_of` makes an object's properties explicit as
items, and `composite_from_set` turns such a set back into a composite.

Set results are validated at their creation boundary. A canonical set that is
invalid in the knowledge yields `invalid_object`, even when it is represented
lazily; consumers cannot bypass that by inspecting it.

Note the split between data and computation:

- `{literal 1, literal 2}` is a set object whose items are literal nodes;
- `build {literal 1, literal 2}` is a **new-set node** that evaluates to the
  set `{1, 2}`;
- `literal {1, 2}` is a literal holding the set `{1, 2}`.

The same distinction applies to lists: `[literal 1]` is a list whose item is a
literal node, while `build [literal 1]` evaluates to the list `[1]`.

## Set Count

`count(%set%)` is `node_set_count ·· %set%`. It evaluates the child. For an atom
or composite it returns the number of items; for a construction it returns
`undefined`.

To count the **properties** of an object, count the result of `properties_of`:

```
david = @8003
count(properties_of(literal david))
```

## List Length

`list_length(%list%)` is `node_list_length ·· %list%`. It evaluates the child. If
the result is a list, it returns the number of elements; otherwise it returns
`undefined`.

Every atom and composite that has neither a `list_item` nor a `list_tail`
property is the empty list. Text and bytes are lists and count their characters
and bytes. Every other list has exactly one `list_item` and one `list_tail`
whose value is a list. Constructions are not lists. A deferred set materialises
to a set composite without list properties, so it is the empty list. An object
with only one of the two list properties, or with repeated list properties, is
not a list and has no list length.

## Properties Of

`properties_of(%object%)` is `node_properties_of ·· %object%`. It returns the
canonical set whose items are the object's properties:

- for an atom, its statements in the knowledge;
- for a composite, all of its members;
- for a lazily represented set, the `contains` constructions of its items;
- for a construction, `undefined`.

Unlike `count`, this makes the properties explicit as items. An object without
properties gives the empty set. The `valuesOf` endpoint returns exactly this set.

## Composite From Set

`composite_from_set(%set%)` is
`node_composite_from_set ·· %set%`. It forms the canonical composite whose
members are the items of the set. Items become members directly; they are not
wrapped in `contains`. A construction is `undefined`.

When the composite is valid, this is the inverse of `properties_of`. If the
composite is invalid, the result is `invalid_object`, and
`properties_of(composite_from_set(s))` then applies `properties_of` to that atom
instead.

```
composite_from_set(literal {atom ·· 1, value ·· 2})     ⇒  ⟨atom ·· 1, value ·· 2⟩
```

## Has a Set Item

`has_a_set_item(%object%)` is `node_has_a_set_item ·· %object%`. It is `true`
iff the result has at least one item. Atoms and composites are both sets, so the
check is uniform. A construction gives `undefined`.

This tests **items**, not properties. A composite without a `contains` member is
`false` even when it has other members; use `properties_of` first to test for
properties.

## Has Property

`has_property(subject = %a%, property = %b%)` is
`⟨node_has_property_subject ·· %a%, node_has_property_property ·· %b%⟩`.

It evaluates `%a%` first. If the subject is a construction, the result is
`undefined` and `%b%` is not evaluated. Otherwise it evaluates `%b%` and returns
`true` iff it is a property of the subject: a member of a composite, or a
statement about an atom.

```
age = @8002
david = @8003
has_property(subject = literal david, property = literal (age ·· 42))     ⇒  true
```

## Set Union

`%a% union %b%` is
`⟨node_set_union_first ·· %a%, node_set_union_second ·· %b%⟩`.

Both children are evaluated. A construction on either side gives `undefined`.
Otherwise the result is the canonical set of the items of both results.

```
literal {1, 2} union literal {2, 3}     ⇒  {1, 2, 3}
```

## Set Intersection

`%a% intersection %b%` is
`⟨node_set_intersection_first ·· %a%, node_set_intersection_second ·· %b%⟩`.

The result is the canonical set of items present in both results. A
construction on either side gives `undefined`.

## Set Difference

`%a% difference %b%` is
`⟨node_set_difference_first ·· %a%, node_set_difference_second ·· %b%⟩`.

It evaluates the left child. A construction gives `undefined`. If the left has
no items, the result is the empty set and the right child is not evaluated.
Otherwise the right child is evaluated and the result is the canonical set of
left items that are not right items.

```
literal {} difference literal @1     ⇒  ⟨⟩
```

The empty composite prints `⟨⟩`, because the empty set, the empty list, and the
empty composite are the same object.

## Set Filter

`filter(set = %set%, predicate = %predicate%)` is
`⟨node_set_filter_set ·· %set%, node_set_filter_filter ·· %predicate%⟩`.

If the set is a construction, or the predicate is not a function, the result is
`undefined`. Otherwise each item is passed to the predicate as a literal
argument; the result keeps exactly the items for which the call returns
`true`. `false` and undefined truthiness are excluded.

```
filter(set = literal {1, 2, 3}, predicate = $x |-> $x < literal 3)     ⇒  {1, 2}
```

## Set Map

`map(set = %set%, mapper = %mapper%)` is
`⟨node_set_map_set ·· %set%, node_set_map_mapper ·· %mapper%⟩`.

The offset is the same as `filter`: a construction or a non-function gives
`undefined`. Otherwise the result is the set of call results, one per item.
Because the result is a set, equal mapped values collapse.

```
map(set = literal {1, 2, 3}, mapper = $x |-> $x + literal 1)     ⇒  {2, 3, 4}
```

## Set Every

`every(set = %set%, predicate = %predicate%)` is
`⟨node_set_every_set ·· %set%, node_set_every_predicate ·· %predicate%⟩`.

1. A construction gives `undefined`.
2. An empty set gives `true`; the predicate is not used.
3. A predicate that is not a function gives `undefined`.
4. Otherwise the items are visited in iteration order. The first result that is
   not `true` decides: `false` gives `false`, anything else gives `undefined`.
5. If every call returns `true`, the result is `true`.

```
every(set = literal {1, 2, 3}, predicate = $x |-> $x < literal 4)     ⇒  true
```

## Set Any

`any(set = %set%, predicate = %predicate%)` is
`⟨node_set_any_set ·· %set%, node_set_any_predicate ·· %predicate%⟩`.

It mirrors `every`: an empty set gives `false`, the first result that is not
`false` decides (`true` gives `true`, anything else gives `undefined`), and all
`false` gives `false`.

```
any(set = literal {1, 2, 3}, predicate = $x |-> $x = literal 2)     ⇒  true
```

## Set Fold

`fold_set(set = %set%, folder = %folder%, initial = %initial%)` is

```
⟨node_set_fold_set ·· %set%,
 node_set_fold_folder ·· %folder%,
 node_set_fold_initial ·· %initial%⟩
```

- A construction gives `undefined`.
- An empty set gives the initial value; the folder is not used.
- A folder that is not a function gives `undefined`.
- Otherwise the accumulator starts as the initial value. For each item the
  folder is applied pairwise: first to the accumulator, then to the item.
- If a folder application does not return a function, the result is `undefined`.

```
fold_set(set = literal {1, 2, 3},
         folder = $acc |-> $x |-> $acc + $x,
         initial = literal 0)                                    ⇒  6
```

Unlike `map` and `filter`, a fold returns the final accumulator, not a set. The
accumulator may itself be a set.

### Correctness and Associativity

A fold is well-formed only if its result is independent of the iteration order.
Associativity of the folder is sufficient: `(x ⊕ y) ⊕ z = x ⊕ (y ⊕ z)`.

`and` is not associative when undefined truthiness is involved:

```
literal false and literal undefined     ⇒  false
literal undefined and literal false     =>  undefined
```

Whether a folder is associative is undecidable in general. Correctness is the
author's responsibility; if order-independence cannot be established, the fold
is not well-formed and the result is not specified.

## Set Contains

`contains(element = %a%, set = %b%)` is
`⟨node_set_contains_element ·· %a%, node_set_contains_set ·· %b%⟩`.

The set is evaluated first. A construction gives `undefined` and the element is
not evaluated. Otherwise the element is evaluated and the result is `true` iff
it is an item of the set.

```
contains(element = literal 2, set = literal {1, 2, 3})     ⇒  true
```

Note that `contains ·· %x%` is also the atom used to encode set items; the
construct is recognised only in the labelled form `contains(element = …, set = …)`.

## Conditional Nodes

`if %c% then %a% else %b%` is
`⟨node_if_condition ·· %c%, node_if_then ·· %a%, node_if_else ·· %b%⟩`.

The condition is evaluated. Truthy returns the then branch, falsy the else
branch, and undefined truthiness returns `undefined` without evaluating either
branch.

```
if literal true then literal 1 else literal 2     ⇒  1
if literal "x" then literal 1 else literal 2      ⇒  undefined
```

## Set Unwrap

`unwrap(%set%)` is `node_set_unwrap_set ·· %set%`. A construction gives
`undefined`. Otherwise the single item is returned when the set has exactly one
item; zero or several items give `undefined`.

```
unwrap(literal {42})       ⇒  42
unwrap(literal {1, 2})     ⇒  undefined
```

`values` returns a set; `unwrap` demands exactly one value. The difference is
never hidden. Use `count` or `has_a_set_item` to check before unwrapping when the
cardinality is not known.

## Is Atom

`is_atom(%x%)` is `node_is_atom ·· %x%`. It evaluates the child and returns
`true` iff the result is an atom. Composites and constructions give `false`.

## Is Construction

`is_construction(%x%)` is `node_is_construction ·· %x%`. Returns `true` iff the
result is a construction.

## Is Composite

`is_composite(%x%)` is `node_is_composite ·· %x%`. Returns `true` iff the result
is a composite.

## Is Integer

`is_integer(%x%)` is `node_is_integer ·· %x%`. Integers are closed: only the atom
`zero` and canonical integer composites match. A composite with `successor_of` or
`predecessor_of` and additional properties is not an integer.

## Is Character

`is_character(%x%)` is `node_is_character ·· %x%`. Character composites are
closed: a `code_point` property plus anything else is not a character.

## Is Text

`is_text(%x%)` is `node_is_text ·· %x%`. Text is a list of characters, and the
list model is open: a text object may carry additional properties. The check
accepts canonical text composites, every atom or composite without list
properties as empty text, and any object with exactly one `list_item` whose value
is a character and one `list_tail` whose value is text.

## Is Byte

`is_byte(%x%)` is `node_is_byte ·· %x%`. A byte is closed: only a canonical byte
composite with exactly the eight bit slots matches.

## Is Bytes

`is_bytes(%x%)` is `node_is_bytes ·· %x%`. Bytes are a list of bytes, and the
list model is open: a bytes object may carry additional properties. The check
accepts canonical bytes composites, every atom or composite without list
properties as empty bytes, and any object with exactly one `list_item` whose
value is a byte and one `list_tail` whose value is bytes.

## Is Node

`is_node(%x%)` is `node_is_node ·· %x%`. It returns `true` iff the result is a
valid node in the current knowledge. The check is recursive: a node whose child
is not a node is not a node. A construction, `undefined`, or an object matching
no kind gives `false`.

```
is_node(literal (literal 1 + literal 2))     ⇒  true
is_node(literal 1)                           ⇒  false
```

The inner child is evaluated first, so `is_node` sees the **result** of that
evaluation. To ask whether an object is a node without evaluating it, hold it in
a literal: `is_node(literal (literal 1 + literal 2))` checks the add node, while
`is_node(literal 1 + literal 2)` checks the integer `3` and is `false`.

## Is Canonical List

`is_canonical_list(%x%)` is `node_is_canonical_list ·· %x%`. It returns `true`
iff the result is a canonical list. Canonical text and canonical bytes are
canonical lists, and the empty composite is the empty canonical list. Any other
canonical list is a composite with exactly one `list_item` and one `list_tail`
property, no other properties, and a tail that is itself a canonical list. The
`list_item` value is not constrained.

The check is strict, unlike `is_text` and `is_bytes`: an open list with any
additional property is not canonical. Atoms and constructions are never
canonical lists.

```
is_canonical_list(literal build [literal 1, literal 2])     ⇒  true
is_canonical_list(literal "text")                           ⇒  true
is_canonical_list(literal 1)                                ⇒  false
```

An empty deferred set is a canonical list, because its materialized form is the
empty composite. A non-empty deferred set is not. A function value is checked
through its object form.

## Construction Constructor and Value

`constructor_of(%c%)` is `node_constructor_of_construction ·· %c%`; it returns
the constructor of the construction, or `undefined` if the result is not a
construction.

`value_of(%c%)` is `node_value_of_construction ·· %c%`; it returns the value, or
`undefined` if the result is not a construction.

```
age = @8002
constructor_of(literal (age ·· 42))     ⇒  age
```

```
age = @8002
value_of(literal (age ·· 42))           ⇒  42
```

## New Construction

`build (%c% ·· %v%)` is

```
⟨node_new_construction_constructor ·· %c%,
 node_new_construction_value ·· %v%⟩
```

Both children are evaluated and form the construction `%c% ·· %v%`. The result is
validated: both objects must be valid and the constructor must be a property
constructor in the knowledge, otherwise the result is `invalid_object`. The
constructor's property constraint is not run here, because there is no subject;
it runs when the construction is used as a property.

```
age = @8002
build (literal age ·· literal 42)     ⇒  age ·· 42
```

## New Set

`build {%a%, %b%}` has at least one `node_new_set_item ·· %i%` property. It
evaluates every child exactly once and forms the canonical set of their results.
Equal results collapse; a child that evaluates to `undefined` contributes the
atom `undefined` as an ordinary item. The set is validated, so an invalid item
makes the result `invalid_object`.

```
build {literal 1, literal 2}     ⇒  {1, 2}
build {literal 1, literal 1}     ⇒  {1}
```

`build {}` is not a new-set node; the property is repeatable but needs at least
one value.

## New Composite

`build ⟨%a%, %b%⟩` has at least one `node_new_composite_property ·· %i%`
property. It evaluates every child exactly once and forms the canonical composite
whose members are the results. Members are inserted directly, not wrapped in
`contains`. The composite is validated with itself as the subject of every
member; an invalid member makes the result `invalid_object`.

```
build ⟨literal (atom ·· 1), literal (value ·· 2)⟩     ⇒  ⟨atom ·· 1, value ·· 2⟩
```

Because `build` builds one layer, a nested construction is explicit:

```
build ⟨build (literal name ·· literal "x")⟩
```

## Query Atoms With Property

`atoms_with_property(%p%)` is `node_atoms_with_property ·· %p%`. It evaluates
the child and returns the set of all atoms that have that result as a property in
the knowledge.

```
age = @8002
david = @8003
atoms_with_property(literal (age ·· 42))     ⇒  {david}
```

## Query Atoms With Constructor

`atoms_with_constructor(%c%)` is `node_atoms_with_constructor ·· %c%`. It
returns the set of atoms with at least one property whose constructor equals the
result. Each atom appears once, however many matching properties it has.

```
age = @8002
david = @8003
atoms_with_constructor(literal age)     ⇒  {david}
```

## Query Construction Values

`values(object = %o%, constructor = %c%)` is

```
⟨node_construction_values_object ·· %o%,
 node_construction_values_property_constructor ·· %c%⟩
```

The object may be an atom or a composite; a construction gives `undefined`. The
result is the set of values `%v%` for which the object has a construction
`%c% ·· %v%` with that constructor.

```
age = @8002
david = @8003
values(object = literal david, constructor = literal age)     ⇒  {42}
```

This is the constructor-filtered counterpart of `properties_of`. The `valuesOf`
endpoint does **not** do this filter; it returns all properties.

## Query Constructions

`constructions(%c%)` is `node_query_constructions ·· %c%`. It returns the set of
pairs `(%a%, %v%)` for every statement `%a% is %c% ·· %v%` in the knowledge.
Each pair is the object `⟨atom ·· %a%, value ·· %v%⟩`, where `atom` and `value`
are property constructors.

```
age = @8002
david = @8003
constructions(literal age)     ⇒  {⟨atom ·· david, value ·· 42⟩}
```

## Worked Examples

Addition:

```
literal 1 + literal 2
⇒ 3
```

The identity function and a call:

```
$x |-> $x
($x |-> $x) (literal 42)
⇒ 42
```

Map over a set:

```
map(set = literal {1, 2, 3}, mapper = $x |-> $x + literal 1)
⇒ {2, 3, 4}
```

Build a set from computed values:

```
build {literal 1, literal 2}
⇒ {1, 2}
```

Build a composite from two constructions:

```
build ⟨literal (atom ·· 1), literal (value ·· 2)⟩
⇒ ⟨atom ·· 1, value ·· 2⟩
```

Reconstruct a composite from a set:

```
composite_from_set(literal {atom ·· 1, value ·· 2})
⇒ ⟨atom ·· 1, value ·· 2⟩
```

Choose a branch:

```
if literal false then literal 1 else literal 2
⇒ 2
```

## Evaluation Strategy

The server is demand-driven. This does not change the result of a well-formed
program; it changes how much work is done and matters for programs that are not
well-formed.

- A call does not evaluate its argument; the argument is shared and evaluated at
  most once, on first reference, and cached.
- `union`, `intersection`, `difference`, `map`, `filter`, `properties_of`, and
  the queries build a lazy description of a set and validate it immediately at
  the creation boundary. Validation forces the items; the description avoids
  eagerly allocating the canonical composite.
- `has_a_set_item` stops as soon as the answer is known, but does not avoid the
  earlier creation-time validation of a lazy operand.
- `has_property`, `contains`, `and`, `or`, and `if` evaluate their first
  deciding child only.
- `new set`, `new composite`, and `composite_from_set` are eager.
- A captured function is cached as a parsed node after its object form is
  validated. Atom-defined functions retain only the captured body and
  `function_origin`.
- Capturing an unevaluated argument shares its thunk, so a function object stays
  finite even when it captures divergent code.

A lazy set result is not materialised by the HTTP API: `evaluate` returns an
iterator token instead. See [Paging and cost](README.md#paging-and-cost).

## Implementation Status

Every node kind in [Chapter 3](../public/3%20-%20Computation.md) is implemented,
and every kind is reachable from the text format. The construct names for each
are in [the grammar card](grammar.md); the object encoding for forms without a
construct name is listed in
[§7.2 of the specification](../spec/Agent%20Text%20Format.md#72-language-constructs).
