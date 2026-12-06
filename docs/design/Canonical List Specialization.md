# Canonical List Specialization

**Status: open proposal.** This note records a design discussion, not a landed
decision. The immediate trigger was stack safety of the recursive list walkers
and of `Drop`. The main open choice is Option A versus Option B in
[Options](#options).

## Summary

- `is_canonical_list` and `object_list_length` are recursive and are not
  tail-call optimized in a release build. A long list can exhaust the stack.
  Making the walkers iterative is the direct fix, but it does not make `Drop`
  iterative.
- A canonical-list specialization can provide linear drop and constant-time
  list access. The shape proposed here is a flat **reversed run plus a canonical
  terminal** (`empty`, `Text`, or `Bytes`), stored behind an `Arc` with a
  per-view `run_len`.
- A bare `Arc<[Object]>` is not a good whole-list representation. It either
  loses `Text`/`Bytes` suffix compression or forces every bottom-up
  `Composite::from` cons to copy the tail, making construction quadratic.
- Option A (reversed `Arc<Vec<Object>>` run + terminal) is the recommended
  prototype because it keeps bottom-up construction linear when the tail is
  uniquely owned. Option B (immutable `Arc<[Object]>` run + terminal) is
  simpler but needs list-aware builders in the parser and file reader.

## Current Representation

A canonical list is a chain of composites. Each cell has exactly two
properties:

```text
⟨list_item ·· %item%, list_tail ·· %tail%⟩
```

The tail is recursively a canonical list. Canonical text and canonical bytes
are specializations of the same virtual shape; the empty composite is the empty
list. A generic cell is an `AnyComposite` holding an `Arc<[Object]>` of the two
`Construction`s. Each `Construction` boxes its constructor and value.

The model treats the list as open: an object with additional properties is
still a list, but it is not a *canonical* list. The specialization proposed here
targets canonical lists only.

The relevant walkers are in
`crates/everything/src/model/mod.rs` (`Object::is_canonical_list`) and
`crates/everything/src/compute/lazy/mod.rs` (`object_list_length`).

## Why This Came Up

### The recursive walkers are not stack safe

`object_list_length` is not tail recursive:

```rust
Some(object_list_length(&tail, knowledge)? + 1)
```

The `+ 1` has to happen after the recursive call returns. The release assembly
shows a self-call, then an increment, then drop glue, so every level keeps its
frame.

`is_canonical_list` looks tail recursive:

```rust
match (item, tail) {
    (Some(_), Some(tail)) => tail.is_canonical_list(),
    _ => false,
}
```

But `tail` is an owned `Object` that must be dropped after the call, and the
`Option`s have drop glue too. LLVM therefore emits a real self-call followed by
cleanup rather than a `jmp`. In the release assembly, `Object::is_canonical_list`
uses a frame of about 448 bytes and `object_list_length` about 544 bytes. At
that size, a list in the low tens of thousands of cells can exhaust an 8 MiB
stack.

`LazyObject::is_canonical_list` does contain a `jmp` to
`Object::is_canonical_list`, but that is only a sibling call into the real
recursive function. It does not remove the recursion.

LLVM *can* perform tail-call optimization, but Rust does not guarantee it.
It is inhibited by cleanup or drops after the call, non-tail expressions such
as `+ 1`, debug builds, and changes in optimization level, codegen units,
sanitizers, profiling, or the compiler. Relying on it for stack safety is
fragile.

The explicit loop is the right local fix:

- `is_canonical_list`: keep a `current: &Object`, repeatedly replace it with
  the tail, and return `false` on a malformed cell.
- `object_list_length`: walk the spine with a counter instead of `1 + recurse`.

### Iterative walkers do not fix drop

Making the checks iterative does not fix recursive `Drop` of the deeply nested
list itself. If very long lists are a real input, the representation or an
iterative drop is the deeper issue. That is the motivation for a
specialization: a flat backing store drops in one linear pass instead of one
nested `Composite` frame per cell.

## Goals And Constraints

### Goals

- Linear drop for the list spine.
- Constant-time list length and cell/tail access.
- A representation that can support constant-time indexing into the run if a
  node that indexes lists is added later.
- Preserve canonical `Text` and `Bytes` suffix compression.
- Keep bottom-up construction linear for the file reader, DSL parser, and
  `Composite::from` call sites.
- Keep the in-memory model observationally equivalent to the nested encoding.

### Constraints

- The list model is open. Non-canonical lists with extra properties still use
  the generic composite representation.
- `Text` and `Bytes` are canonical list specializations and must remain ahead
  of the general list specialization.
- `Object` is required to stay at most 32 bytes
  (`crates/everything/src/model/tests.rs`).
- Existing wire and file formats should keep working. A compact list encoding
  is a separate decision.
- Equality, ordering, iteration, printing, and serialization must agree with
  the existing virtual composite shape.

## Proposed Representation

The shape from the discussion is a flat run plus a canonical terminal:

```rust
struct ListComposite {
    repr: Arc<ListRepr>,
    run_len: usize, // number of items in this view's run
}

struct ListRepr {
    run: Vec<Object>, // reversed; may contain stale cells beyond run_len
    terminal: Object, // empty composite, Text, or Bytes
    terminal_len: u64,
}
```

The logical list is:

```text
reverse(run[..run_len]) followed by terminal
```

Examples:

```text
[1, 2, 3]      -> run = [3, 2, 1],    terminal = empty
[1, 'a', 'b']  -> run = [1],          terminal = Text("ab")
[1, 'a', 2]    -> run = [2, 'a', 1],  terminal = empty
```

The terminal is the maximal all-character or all-byte suffix. That is what
keeps `Text` and `Bytes` compression and canonicalization intact.

Storing `terminal` as an `Object` is the minimal sketch from the discussion. A
dedicated `Terminal` enum (`Empty`, `Text`, `Bytes`) would make the invariant
unrepresentable, at the cost of a little more type plumbing.

### Operations

- `list_item` = `run[run_len - 1]`
- `list_tail` = the same `repr` with `run_len - 1`; if `run_len == 1`, the
  terminal itself
- `list_length` = `run_len + terminal_len`
- index `i`:
  - if `i < run_len`, `run[run_len - 1 - i]`
  - otherwise index into the terminal at `i - run_len`
- drop = one `Vec` drop pass over the spine, not one nested `Composite` frame
  per cell

Why reversed? Because the object represents a suffix, not a cons cell. The
item at `run[0]` is the item adjacent to the terminal. It is the boundary item
that prevented the parent cell from specializing as `Text` or `Bytes`, and it
stays in place when the list is shortened from the head. This makes tail views
O(1) and preserves canonicalization: a tail only collapses into its terminal
when the last run item is removed.

### Cons

If the tail List's `repr` is uniquely owned:

```text
run.truncate(run_len);
run.push(item);
run_len += 1;
```

This is amortized O(1), apart from `Vec` reallocation.

If the `repr` is shared:

```text
copy run[..run_len];
push item;
create a new ListRepr;
```

This is O(n) copy-on-write. That is important: the file reader and DSL parser
can stay linear without being rewritten as list-aware decoders, because they
build lists bottom-up and their tails are usually uniquely owned. A bare
immutable `Arc<[Object]>` would force those paths to become list-aware or
accept quadratic building.

### Invariants

A correct implementation needs at least these invariants:

1. A `ListComposite` has `run_len >= 1`. If the run would be empty, the object
   is the terminal itself (`empty`, `Text`, or `Bytes`), not a List.
2. `run_len <= run.len()`. Elements in `run[run_len..]` are stale and are not
   part of the logical list.
3. The terminal is exactly `empty`, `Text`, or `Bytes`.
4. A List is never all text and never all bytes. `Text` and `Bytes` win in the
   specialization order; the List variant only represents lists that are
   neither. Equivalently, if the terminal is `Text`, then `run[0]` is not a
   `Character`; if the terminal is `Bytes`, then `run[0]` is not a `Byte`.
5. The visible view, not the physical `Arc` contents, defines equality,
   ordering, debug output, iteration, and length. A tail view and a copied view
   of the same logical list must be equal.

## CompositeApi Still Presents One Cons Cell

A flat List represents the whole spine internally, but the virtual object is
still the head cons cell. Therefore `CompositeApi` must keep cell semantics:

- `size()` returns `2`, not the list length.
- `into_iter()` yields exactly the two head properties
  `list_item ·· %head%` and `list_tail ·· %tail%`.
- `has`, `has_item`, and `item_count` describe the head cell.
- Whole-list operations (printer, `list_length`, validation, flat iteration)
  use the run and terminal directly and must not go through `into_iter`.

This is a subtle source of bugs: the object has two views, the virtual head
cell and the flat whole-list view. Generic code that iterates a `Composite`
still sees two members and can recurse into the tail view. The fast paths have
to be wired in explicitly wherever the whole list is relevant. As a
consistency check, `Composite::from` applied to the two properties yielded by
`into_iter()` must reconstruct an equal `List`.

## Options

### Option D: no specialization

Keep the nested representation and make `is_canonical_list` and
`object_list_length` iterative. This solves the walker stack overflow with the
smallest model change, but not recursive `Drop`, and it provides no constant
access or allocation improvement. An iterative `Drop` for the generic
representation is possible with a worklist and manual ownership handling, but
it is delicate because the spine is reached through `Arc`s that may be shared.

### Option A: reversed `Arc<Vec<Object>>` run + terminal

This is the shape described above. It keeps bottom-up construction linear when
the tail is unique, at the cost of copy-on-write on shared tails and retention
of the stale prefix while any tail view exists.

### Option B: immutable `Arc<[Object]>` run + terminal

This is simpler and exact-sized: no `Vec` capacity slack and no stale-prefix
retention inside the allocation. But every cons copies the visible run, so the
file reader and DSL parser must become list-aware builders to stay linear.
Option B is attractive only if those builders are acceptable.

### Option C: chunked or persistent vector

A rope of small `Arc<[Object]>` chunks, or a persistent vector such as
`im::Vector`, gives amortized O(1) cons, structural sharing without copying the
whole visible run, and linear drop. Indexing becomes O(log n) or
O(number of chunks), and the implementation is more complex than either A or B.
This is a fallback if Option A's copy-on-write or prefix retention turns out to
matter in practice.

## Tradeoffs

### Original tradeoffs

- **Memory retention.** A tail view shares the parent's `run` `Vec`, so the
  already-dropped prefix remains allocated while the tail exists. This is the
  usual persistent-structure tradeoff. Cons on a unique view can truncate the
  stale prefix and release it.
- **Copy-on-write.** Cons on a shared tail copies the visible run. That is fine
  for a persistent value, but it is not O(1) in all cases. A live tail view is
  itself a second owner of the `repr`, so retaining tails disables in-place
  cons even if the longer list is otherwise unreachable.
- **Text indexing.** Indexing into the run is O(1); indexing into a `Text`
  terminal is still a character scan unless a text index is added. Bytes are
  O(1). If a future index node must be O(1) across text suffixes too, that is a
  separate piece of work.
- **Validation.** Unlike `Text`/`Bytes`, a List cannot simply be fast-pathed as
  valid by construction, because its items are arbitrary objects. It needs an
  iterative branch that validates each run item once. That is still better than
  the current recursive tail validation, but it is extra code and an extra
  error variant.
- **Wire and file format.** The in-memory change alone does not make JSON or
  the file format linear. A JSON list variant could flatten it, but that is a
  client-visible API change. The binary writer can emit the existing nested
  list encoding iteratively; the reader would need an iterative list-aware path
  or a new list tag to avoid recursion on load.

### Additional pros

- **Allocation count and locality.** A generic cons cell is an `AnyComposite`
  with one `Arc<[Object]>` allocation plus four `Box` allocations from its two
  `Construction`s. A flat list stores its items in one `Vec` buffer (plus one
  `Arc<ListRepr>`), and the run is contiguous. For long lists this is a large
  reduction in allocator traffic and pointer chasing.
- **Knowledge-free fast paths.** `object_list_length` currently performs two
  knowledge queries (`list_item` and `list_tail`) per cell.
  `is_canonical_list` scans each cell's composite (through a clone of the
  `Composite`). A List fast path avoids both the knowledge lookups and the
  per-cell composite work.
- **Cached metadata.** `run_len + terminal_len` gives O(1) length,
  and the variant itself gives O(1) canonical-list, text, and bytes checks.
  `list_item` and `list_tail` become direct field or slice accesses.
- **Stack safety beyond drop.** Derived equality and ordering over a deep cons
  list walk the spine recursively, and `Debug`/printing do too. A flat run lets
  those operations walk the spine iteratively. This is an additional benefit
  not covered by making only the two list walkers iterative.
- **Tail canonicalization.** The reversed layout makes the item adjacent to
  the terminal a stable barrier. Shortening the list never accidentally turns
  a mixed list into an all-text or all-byte list that should have been
  specialized; it collapses into the terminal only at `run_len == 1`.
- **Set and list comparison.** Lists inside sets are compared during binary
  search and sorting. A contiguous run and a canonical terminal make those
  comparisons cheaper and more cache-friendly.
- **Future indexing.** The run supports O(1) indexing immediately. The terminal
  is O(1) for bytes and O(n) for text, which keeps the future index work
  localized.

### Additional cons

- **Physical representation is not the logical object.** A `ListRepr` may
  contain stale cells beyond `run_len`, and two different physical reprs can
  represent the same logical list. Derived `PartialEq`, `Ord`, and `Debug` on
  the fields would be wrong. All of them, plus every iterator and accessor,
  must use only `reverse(run[..run_len]) ++ terminal`.
- **Invariant maintenance.** `run_len`, `terminal_len`, and the maximal
  terminal invariant are duplicated facts about the content. Every constructor,
  cons, tail view, and decoder has to preserve them.
- **`terminal_len` construction cost.** For a `Text` terminal, computing the
  length is a character count. It should be propagated from the tail List so
  only the first List wrapping a `Text` pays for it; otherwise repeated cons
  onto the same text can become quadratic. Caching character length in
  `TextComposite` is an alternative.
- **Pure text does not benefit.** An all-text list remains `Text` by invariant.
  Character-by-character construction of a pure text still goes through
  `TextComposite` and its existing copying behavior. The flat list improves
  mixed lists and generic lists, not pure text construction.
- **Open lists remain recursive.** Specialization only covers canonical lists.
  A long open list with an extra property still uses the generic representation
  and still needs iterative walkers and a drop plan. Specialization and
  iterative walkers are complementary, not substitutes.
- **Match surface and public API.** Adding `Composite::List` touches the model,
  `CompositeApi`, validation, evaluation, `is_text`/`is_bytes`, the DSL parser
  and printer, server routes, the file codec, and tests. `Object` and
  `Composite` are public enums, so a new variant is a semver-breaking change
  for downstream exhaustive matches.
- **Object size.** The `Object <= 32` test must be re-checked. An `Arc` plus a
  `usize` payload is probably small enough, but it must not grow `Composite` in
  a way that breaks the inline byte representation.
- **Ordering changes.** Adding a variant changes derived `Composite` ordering.
  If a List replaces what used to be an `Any` canonical list, comparisons with
  other composites can change even when the logical objects are unchanged.
  Implement `Eq`/`Ord` over the logical list and decide whether the old
  ordering must be preserved for deterministic output.
- **Two encodings in inputs.** If both the existing nested encoding and a new
  compact list encoding are accepted, both must normalize to the same `List`
  object. Otherwise equal inputs produce unequal objects.
- **Pathological nesting remains recursive.** A flat spine handles a long list,
  but a deeply nested list of lists of lists still recurses through `Object`
  drop and comparison. The improvement is along the spine, not in arbitrary
  object depth.
- **Append is still O(n).** The reversed run makes prepend/cons cheap. Building
  a list by appending at the logical end remains O(n) per append, exactly as
  with the current cons representation. A queue-like builder would need a
  different representation.
- **Canonical tails must be specialized.** If a canonical list tail can enter
  through an unspecialized `AnyComposite`, the List specialization either has
  to reject it (leaving the parent unspecialized) or canonicalize it, possibly
  walking the tail. The file reader and all construction paths should be
  audited so canonical tails are always specialized.

## Wire And File Format

The in-memory change does not have to change the existing wire or file shape:

- The JSON representation mirrors the composite specializations rather than
  expanding every composite into its properties. A List must therefore either
  be expanded to the existing nested `Composite`/`Construction` shape
  (client-compatible, but O(n) to produce and still recursive on the wire) or
  get a new `JsonObject::List` variant (compact, but client-visible). The DSL
  can continue to print `[...]`.
- The binary writer can expand a List back into the existing nested
  `list_item`/`list_tail` encoding, iteratively.
- The binary reader can keep building cells bottom-up through
  `Composite::from`, which would produce Lists for canonical inputs. However,
  the nested encoding is still recursive on the wire, so a list-aware or
  iterative reader is still needed to avoid recursion on load.
- A compact list tag would reduce file size and make loading linear, but it is
  a format-version decision and should be made separately.

## Implementation Plan

1. Add `Composite::List(ListComposite)` with a reversed run, canonical terminal,
   `run_len`, and `terminal_len`.
2. Add the List branch to `Composite::from_sorted`, after `Text` and `Bytes`,
   and require the tail to be a canonical specialized list.
3. Implement `CompositeApi` with cell semantics, plus whole-list methods for
   length, item access, iteration, and printing.
4. Fast-path `Object::is_canonical_list` and `LazyObject::list_length`, and
   make the text/bytes checks reject a List without walking it. The existing
   `is_canonical_text`/`is_canonical_bytes` already return false for a
   non-empty, non-`Text`/`Bytes` composite; the knowledge-backed
   `LazyObject::is_text`/`is_bytes` paths need the explicit fast path.
5. Add an iterative validation branch for List items. Keep iterative walkers
   for open lists.
6. Let the DSL printer emit `[...]` directly from the run and terminal.
7. Update the serializer and deserializer, keeping the nested format for now.
8. Test canonicalization, equality and ordering against the nested encoding,
   tail views, copy-on-write, stale prefixes, text and bytes boundaries, long
   lists, drop, open lists, wire round-trips, and the `Object` size bound.
9. Benchmark build time, memory per element, drop, length, indexing, and
   printing against the nested representation.

## Open Questions

- **Option A or Option B?** Option A preserves linear bottom-up construction;
  Option B has simpler ownership but needs list-aware builders.
- Should `terminal` be an `Object` or a dedicated `Terminal` enum?
- Where should `Text`'s character length live? In `ListRepr` only, or cached in
  `TextComposite` as well?
- Is `List` a `Composite` specialization or a fourth `Object` variant? The
  former has a smaller surface.
- Can old `Object` ordering be preserved, or is a deterministic ordering
  change acceptable?
- Is a compact file-format list tag part of this change or a later version?
- Is a chunked/persistent Option C worth it if copy-on-write or prefix
  retention turns out to be common?
- Is recursive `Drop` for non-canonical lists a supported concern, or only for
  canonical lists?
- Is a list in the low tens of thousands of cells a real workload? If not, the
  simpler iterative-walker fix may be sufficient and the specialization can be
  deferred.

## Recommendation

If long canonical lists are a real input, prototype Option A. Of the flat
options, it is the simplest one that keeps bottom-up construction linear while
preserving `Text`/`Bytes` canonicalization and providing linear drop and O(1)
cell access. Option C is the fallback if Option A's copy-on-write or prefix
retention turns out to matter. Pair the choice with iterative walkers for open
lists, and decide separately whether the generic representation also needs an
iterative drop.

If long lists are not a supported workload, ship the iterative walkers first
and defer the representation change. They fix the immediate stack risk with a
much smaller change, and they remain necessary for open lists even if the
specialization lands.
