# Chapter 5 - Common Models

Everything gives you the freedom to model anything. However, some models are stored optimally in memory, which may be desirable. This chapter presents common models that are used throughout Everything or that are useful as a starting point.

## Sets

The set model is open: **every atom and every composite is a _set_.** The _items_ of a set `%o%` are the objects `%item%` for which `%o%` has the property `contains ·· %item%`:

- for an atom, the statements `%o% is contains ·· %item%` in the knowledge;
- for a composite, the members `contains ·· %item%` of the composite.

A construction has no properties and is therefore not a set.

Because the model is open, a set may have properties that are not of the form `contains ·· %item%`. Those properties are not items. In particular, many atoms and composites are sets with no items at all.

`{...}` is syntactic sugar for the canonical composite whose members are the corresponding `contains` constructions: `{%a%, %b%, %c%}` stands for `⟨contains ·· %a%, contains ·· %b%, contains ·· %c%⟩`, and `{}` stands for the empty composite. Braces therefore always denote a composite of `contains` members, never a composite with arbitrary members. Composites in this canonical form inherit their structure from composites: they are unordered and contain each item at most once, `{a, b} == {b, a}` and `{a, a} == {a}`.

The constraint of `contains` accepts every value for every subject. The `contains` properties of a set therefore place no demands on their items beyond their own validity, and collecting computed results into the canonical form `{...}` never runs the constraints of the collected objects. The other properties of an open set are ordinary properties and are validated like any other property of the atom or composite (see [Chapter 4](./4%20-%20Validation.md)).

Sets in the canonical form `{...}` are stored optimally in memory.

### Example

```
# {1, 2} is the composite
⟨contains ·· 1, contains ·· 2⟩

# {} is the empty composite
⟨⟩

# 1 and ⟨1, 2, 3⟩ are sets with no items
1
⟨1, 2, 3⟩
```

## Integers

Integers are constructed recursively through object nesting. An object is an _integer_ iff

- it is equal to the atom `zero`, or
- it is a composite with a single property whose constructor is `successor_of` or `predecessor_of` and whose value is an integer.

An integer is _positive_ iff it has a `successor_of` property and _negative_ iff it has a `predecessor_of` property. The atom `zero` is neither positive nor negative. The value of a `successor_of` property must be non-negative and the value of a `predecessor_of` property must be non-positive.

This approach of constructing integers is similar to the Peano axioms definition of natural numbers.

(Non-negative) integers are used in the computation system to denote function parameter- and self-references with De-Brujin-indices.

### Examples

```
# -3
⟨predecessor_of ·· ⟨predecessor_of ·· ⟨predecessor_of ·· zero⟩⟩⟩

# 0
zero

# 1
⟨successor_of ·· zero⟩

# 2
⟨successor_of ·· ⟨successor_of ·· zero⟩⟩

# Not an integer
⟨successor_of ·· ⟨⟩⟩
```

Integers are stored optimally in memory.

## Lists

An atom or composite is a _list_ iff it either

- has no property with the constructor `list_item` and no property with the constructor `list_tail` (it is the empty list; the empty composite `⟨⟩` is one such object); or
- has exactly one property with the constructor `list_item`, exactly one property with the constructor `list_tail`, and the value of the `list_tail` property is a list.

The value of the `list_item` property is the first element of the list and the value of the `list_tail` property is the rest of the list.

### Example

```
# [1, 2, 3]
⟨
    list_item ·· ⟨successor_of ·· zero⟩,
    list_tail ·· ⟨
        list_item ·· ⟨successor_of ·· ⟨successor_of ·· zero⟩⟩,
        list_tail ·· ⟨
            list_item ·· ⟨successor_of ·· ⟨successor_of ·· ⟨successor_of ·· zero⟩⟩⟩,
            list_tail ·· ⟨⟩
        ⟩
    ⟩
⟩
```

### Canonical Lists

A _canonical list_ is a list in the canonical representation:

- the empty composite `⟨⟩` is the empty canonical list;
- canonical text and canonical bytes are canonical lists;
- every other canonical list is a composite with exactly two properties: one `list_item ·· %item%` and one `list_tail ·· %tail%`, where `%tail%` is itself a canonical list.

No list cell may have any additional property, at any depth along the `list_tail` chain. The value of `list_item` is ordinary data and need not itself be canonical.

The definition is stricter than the open list model above. An ordinary list may carry additional properties, and its tail only has to be a list; a canonical list may not. Atoms, constructions, and non-empty deferred sets are not canonical lists. An empty deferred set is a canonical list because its materialised form is the empty composite. A function value is checked through its object form.

## Characters

A Unicode code point can be modelled as `⟨code_point ·· %integer%⟩` where `%integer%` is an integer between 0 and 0x10FFFF that does not represent a surrogate code point (0xD800 to 0xDFFF). Such an object is a _character_.

Characters are stored optimally in memory.

### Example

```
# 'A'
⟨code_point ·· 65⟩
```

## Text

Text can be modelled as a list of characters. Every atom or composite without a `list_item` and without a `list_tail` property is the empty list, and therefore empty text. Text is stored as UTF-8 in memory.

## Byte

A _byte_ can be modelled as

```
⟨
    bit_slot_0 ·· %bit 0%,
    bit_slot_1 ·· %bit 1%,
    bit_slot_2 ·· %bit 2%,
    bit_slot_3 ·· %bit 3%,
    bit_slot_4 ·· %bit 4%,
    bit_slot_5 ·· %bit 5%,
    bit_slot_6 ·· %bit 6%,
    bit_slot_7 ·· %bit 7%
⟩
```

where each `%bit n%` is either the atom `bit_off` or the atom `bit_on`. `bit_slot_0` is the least significant bit and `bit_slot_7` is the most significant bit. A byte must have exactly one property for each bit slot.

Bytes are stored optimally in memory.

### Example

```
# 0xA5
⟨
    bit_slot_0 ·· bit_on,
    bit_slot_1 ·· bit_off,
    bit_slot_2 ·· bit_on,
    bit_slot_3 ·· bit_off,
    bit_slot_4 ·· bit_off,
    bit_slot_5 ·· bit_on,
    bit_slot_6 ·· bit_off,
    bit_slot_7 ·· bit_on
⟩
```

## Bytes

Bytes / binary data can be modelled as a list of bytes. Every atom or composite without a `list_item` and without a `list_tail` property is the empty list, and therefore empty bytes. It is stored as actual bytes in memory.

## Blobs

A _blob_ is an opaque sequence of bytes stored beside the knowledge base file,
not inside it. Its id is the BLAKE3-256 hash of the content. As an object, the id
is a canonical list of exactly 32 bytes in hash order; the same id is written as
exactly 64 lowercase hexadecimal characters in blob store file names and the
HTTP API. The two spellings are not interchangeable: the object id is bytes.
Text, including a 64-character hexadecimal string, an open byte list, and a byte
list of any other length are not valid ids.

A statement refers to a blob with a canonical _blob reference_ object: a
composite with exactly one property, `blob_reference ·· %id%`, whose value
`%id%` is a canonical list of exactly the 32 id bytes.

```
⟨blob_reference ·· [0x01, 0x23, …, 0xef]⟩
```

The reference object is closed: it has exactly one property and no place for
metadata. Host objects stay open and associate with a blob through ordinary
properties whose values are these reference objects. Metadata about a stored
file therefore belongs on a wrapper object around the reference:

```
⟨
    content ·· ⟨blob_reference ·· [0x01, 0x23, …, 0xef]⟩,
    name ·· "logo.png",
    media_type ·· "image/png"
⟩
```

A set of references contains reference objects, never raw ids:

```
{
    ⟨blob_reference ·· [0x01, 0x23, …, 0xef]⟩,
    ⟨blob_reference ·· [0x11, 0x45, …, 0xaa]⟩
}
```

The following is a set of ordinary byte lists, not a set of references:

```
{
    [0x01, 0x23, …, 0xef],
    [0x11, 0x45, …, 0xaa]
}
```

Blobs are not atoms and do not appear in `evaluate` or `valuesOf`; the
reference is ordinary knowledge, while the bytes live in the sibling blob store.
The on-disk layout is specified in [Blob Store](../spec/Blob%20Store.md); the
design rationale is recorded in [Blob References](../design/Blob%20References.md).

## Rational Numbers

A rational number in math is represented by two integers $a$ and $b$: $a/b$. The goal is to model rational numbers in Everything such that **two objects representing rational numbers are equal (and that means _structurally_) iff the rational numbers the objects represent are equal**.

However, $2/1 = 4/2$. So we have to define some kind of normalization. Another requirement is that integers must also be rational numbers ($5 = 5/1$). This leads to this definition:

An object is a _rational number_ iff either

- it is an integer, or
- all of the following hold:
  - it has exactly one property `numerator ·· %n%`,
  - it has exactly one property `denominator ·· %d%`,
  - the object has exactly two properties (that makes the definition closed),
  - `%n%` is an integer which is not equal to `0`,
  - `%d%` is an integer which is greater than `1`, and
  - `%n%` and `%d%` are coprime (i.e. the greatest common divisor of their absolute values is one).

### Example

```
# 1 / 2
⟨
    numerator ·· ⟨successor_of ·· zero⟩,
    denominator ·· ⟨successor_of ·· ⟨successor_of ·· zero⟩⟩
⟩
```
