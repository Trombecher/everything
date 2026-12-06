# Blob References

**Status: resolved.** A blob is referred to by a closed canonical reference
value, `⟨blob_reference ·· %id%⟩`, where `%id%` is the canonical list of exactly
32 id bytes. The reference is an ordinary value inside an open host object; it
is not a role that any 32-byte list plays implicitly. Garbage collection marks
by the `blob_reference` marker.

This note records why. The normative model is in
[Chapter 5 - Common Models](../public/5%20-%20Common%20Models.md#blobs), and the
on-disk layout is in [Blob Store](../spec/Blob%20Store.md).

## The Reference

A blob id is the BLAKE3-256 hash of the content, represented as a canonical list
of exactly 32 bytes in hash order. The 64-character hexadecimal form is a name
for the store and the HTTP API, not an object representation.

A reference is the object

```
⟨blob_reference ·· %id%⟩
```

a composite with exactly one property, `blob_reference ·· %id%`. The property
constructor's constraint requires its subject to be a composite with exactly one
property and its value to be canonical bytes of exactly 32 bytes. The reference
object is therefore closed: it cannot carry metadata, a second id, or any extra
property.

Host objects remain open. An object associates with a blob through an ordinary
property whose value is a reference object:

```
⟨
    content ·· ⟨blob_reference ·· [0x01, 0x23, …, 0xef]⟩,
    media_type ·· "image/png"
⟩
```

Metadata belongs on this wrapper around the reference, not on the reference
itself.

## References Are Values

A reference is a value, not an interpretation that the model applies to any
32-byte list. This matters for sets: a set of references contains reference
objects, never raw ids.

```
{
    ⟨blob_reference ·· [0x01, 0x23, …, 0xef]⟩,
    ⟨blob_reference ·· [0x11, 0x45, …, 0xaa]⟩
}
```

A set of raw id lists is a set of ordinary byte lists. Nothing about it says
"blob":

```
{
    [0x01, 0x23, …, 0xef],
    [0x11, 0x45, …, 0xaa]
}
```

The same distinction holds outside sets. A canonical 32-byte list can appear as
ordinary data; without the `blob_reference` marker it is not a reference.

## Why Not Raw Ids Or A Generic Property

It is tempting to let any canonical 32-byte list stand for a blob, or to declare
a generic `references` or `references_blob` property. Both fail at garbage
collection.

- **Raw ids do not mark intent.** Any 32-byte list would be a reference. A hash,
  a key, a random identifier, or an opaque value of the same shape would keep a
  blob alive. Marking every such list over-retains; recognizing only some
  requires knowledge-wide heuristics about which lists are intended as blobs,
  which are not sound.
- **A generic property does not identify the value.** To know that
  `references ·· %x%` refers to a blob, GC must still inspect `%x%` and decide
  whether it is a canonical 32-byte list. The property name does not make
  arbitrary data a blob id, and a generic property that accepts anything
  reintroduces the same over-marking or heuristics.
- **A marker makes the intent explicit.** `blob_reference` is a property
  constructor with a specific constraint. The reference object and its marker
  say exactly which value is an id, so GC can mark by syntax and need not guess.

## The Canonical List

The id value uses the canonical-list definition from
[Chapter 5](../public/5%20-%20Common%20Models.md#canonical-lists):

- the empty composite is the empty canonical list;
- canonical text and canonical bytes are canonical lists;
- every other canonical list is a composite with exactly one `list_item`
  property and exactly one `list_tail` property and no other properties, and
  the tail is itself a canonical list.

The item value is ordinary data and need not be canonical. A list cell with any
additional property is not canonical, and neither is an atom, a construction, a
non-empty deferred set, or an open list. A deferred set that is empty is
canonical because it materialises to the empty composite; a function value is
checked through its object form.

The reference is closed for the same reason. A reference that allowed extra
properties would have more than one object for the same blob id, and GC would
have to allow metadata on the marker. Keeping the reference object canonical
means the id bytes and the marker are the whole reference; anything else is a
host object or a wrapper.

## Garbage Collection

GC walks the statements and marks every blob id for which it finds a
`blob_reference` construction whose value is canonical bytes of exactly 32
bytes. The marker can occur anywhere in a statement's object, including nested
inside constructions and composites. Reference objects are therefore marked
wherever they appear.

A raw 32-byte list without the marker is never marked. An open byte list, text
(including the 64-character hexadecimal form), and a list of the wrong length
are malformed and ignored.

GC deliberately marks by the marker rather than by the full reference object. A
bare `blob_reference ·· %id%` construction with a canonical id is marked
conservatively, even though base validation rejects a bare construction as an
object. This keeps a blob alive if the marker is stored without its enclosing
reference-object composite; the cost is retention of a blob whose id appears
only in such a malformed construction, not deletion of a referenced blob.

## Migration

**This is an intentional breaking semantic change.** The atom with id
`2171839762326955086048896291912425936` was named `blob`; it is now
`blob_reference`, and its base constraint changed from "a 32-byte list on any
subject" to "a composite with exactly one property, whose value is a canonical
list of exactly 32 bytes". Knowledge written against the old open relation does
not satisfy the new constraint.

Old knowledge used `blob` as an open property constructor, often on a host
object that carried other properties:

```
⟨blob ·· %value%, name ·· "logo.png"⟩
```

Here `%value%` was a 32-byte list or the old 64-character hexadecimal text form,
and the marker could appear on a subject of any shape. Such statements do not
satisfy the new constraint: the subject is not a one-property composite, and a
text value is not canonical bytes. Knowledge that already happens to be exactly
`⟨blob_reference ·· <32 canonical bytes>⟩` is already in the target form. Other
knowledge must be migrated to a canonical reference object

```
⟨blob_reference ·· %id%⟩
```

or discarded if the reference is disposable. Migration must convert the id to
canonical bytes of exactly 32 bytes — the hex text is not a valid value — and
wrap the marker in the closed one-property composite. Host metadata stays on the
open wrapper around that object, not on the reference itself.

Garbage collection after the change recognizes only `blob_reference` markers
with canonical 32-byte values (and the conservative bare-marker case described
above). It does not see old text `blob` references. Do not run garbage
collection against unmigrated knowledge: those references will not keep their
blobs alive unless legacy references are intentionally supported.

The single canonical concept was chosen over keeping a deprecated legacy `blob`
relation alongside a new `BLOB_REFERENCE` atom. Two concepts would leave every
reader, writer, and GC pass deciding which one is authoritative, and would keep
the old open-relation semantics alive indefinitely. The compatibility
alternative was rejected for that reason; the break is explicit and one-time.

## See Also

- [Blob Storage](Blob%20Storage.md) — why blobs live beside the knowledge base
  and how they are served.
- [Blob Store](../spec/Blob%20Store.md) — the normative on-disk layout.
- [Chapter 5 - Common Models](../public/5%20-%20Common%20Models.md#blobs) — the
  reference object and the canonical-list definition.
