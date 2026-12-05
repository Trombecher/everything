# Everything Blob Store

**Status:** Draft, normative.

**Reference implementation:** `crates/everything_blobs`, served by
`crates/everything_server`.

**Related documents:** [File Format v1](File%20Format%20v1.md),
[Using the Knowledge Server](../agent/README.md).

A knowledge base is a single file. The blob store holds opaque byte sequences
that statements refer to, in a sibling directory. This document specifies the
store's on-disk layout so that it is as stable as the knowledge base file
format. The store is **not** part of [File Format v1](File%20Format%20v1.md),
and a reader of the knowledge base file never needs it.

**Contents:** [Conformance language](#1-conformance-language) ·
[Terminology](#2-terminology) · [Location](#3-location) ·
[Blob ids](#4-blob-ids) · [Directory layout](#5-directory-layout) ·
[Temporary files](#6-temporary-files) · [Writing a blob](#7-writing-a-blob) ·
[Reading a blob](#8-reading-a-blob) · [Lifecycle](#9-lifecycle) ·
[Conformance](#10-conformance)

## 1. Conformance language

The key words **MUST**, **MUST NOT**, **REQUIRED**, **SHOULD**, **SHOULD NOT**,
**MAY**, and **OPTIONAL** are to be interpreted as described in RFC 2119.

A *reader* lists or opens blobs. A *writer* adds one.

## 2. Terminology

- **Blob**: an opaque, finite byte sequence.
- **Blob id**: the BLAKE3-256 hash of the blob's bytes.
- **Root**: the blob store's top-level directory.
- **Store file**: a file below the root whose name is a blob id and whose
  directory prefixes match that id.
- **Temporary directory**: `.tmp` directly below the root.

## 3. Location

The root is the path of the knowledge base file with `.blobs` appended to the
**full file name**, not to the file stem. For the knowledge base
`/data/knowledge.everything` the root is `/data/knowledge.everything.blobs`,
following the existing `<path>.compacting` convention.

The root is created on the first upload. Its absence means the knowledge base
has no blobs. The knowledge base file contains no pointer to the root.

Deleting, renaming, or moving the knowledge base file does **not** delete,
rename, or move the root. The two are independent directory entries; removing
one in a file manager leaves the other behind.

## 4. Blob ids

A blob id is exactly **64 lowercase hexadecimal characters**: `0`–`9` and
`a`–`f`. It is the BLAKE3-256 hash of the blob's content, in the usual
most-significant-byte-first order. Uppercase letters, other lengths, prefixes,
extensions, and surrounding whitespace are invalid.

A store file has no extension and no prefix: its entire name is the 64
characters of the id.

## 5. Directory layout

A blob is stored at

```text
<root>/<hh>/<hh>/<id>
```

where:

- the first `<hh>` is the first byte of the id as two lowercase hexadecimal
  characters;
- the second `<hh>` is the second byte of the id as two lowercase hexadecimal
  characters;
- `<id>` is the full 64-character id.

For example, the id starting with `0123` is stored at
`<root>/01/23/0123…`, where the file name repeats the complete id. There are
exactly two prefix directory levels; further bytes are not split out.

A reader MUST ignore everything that is not a store file:

- the `.tmp` directory;
- files directly below the root;
- directories whose names are not exactly two lowercase hexadecimal characters;
- files that are not regular files;
- file names that are not exactly 64 lowercase hexadecimal characters;
- a file whose first four name characters do not match its two directory
  prefixes.

## 6. Temporary files

`.tmp` directly below the root holds files that are still being written. Its
file names are unspecified. A reader MUST NOT list, open, count, or measure
anything in `.tmp`; it is not part of the stored content.

A writer SHOULD delete its temporary file when a write fails. A crashed or
interrupted write may leave one behind. A cleanup operation MAY remove files
from `.tmp`; it MUST NOT remove anything outside it.

## 7. Writing a blob

A writer adds a blob as follows:

1. Read the content and compute its BLAKE3-256 hash; the hash is the id. The
   id is derived from the content, not chosen independently.
2. Write the content to a new file in `.tmp`.
3. Synchronize the file to stable storage before it becomes visible under its
   final name, so that a crash cannot leave a truncated store file.
4. If a store file with that id already exists, discard the temporary file and
   keep the existing file. Blobs are deduplicated by name.
5. Otherwise create the two prefix directories and rename the temporary file
   to its final path. The rename happens within the store and is atomic.
6. Delete the temporary file on every error path.

## 8. Reading a blob

A reader MUST parse a string into a valid blob id before building a path from
it; it MUST NOT join arbitrary client input to the root. A missing store file
is an absent blob. The content of a store file is returned unchanged; the store
does not interpret it.

## 9. Lifecycle

- The root is created on first upload and otherwise left untouched.
- Blobs may exist without any statement referring to them. Uploading a blob and
  storing the statement that refers to it are separate requests.
- Compacting or clearing the knowledge base never touches the root. Blobs are
  never removed automatically; garbage collection is an explicit operation.
- Deleting the knowledge base file leaves the blob store directory in place.

## 10. Conformance

A conforming reader:

1. locates the root of §3;
2. reads only store files as defined by §5;
3. parses ids strictly as in §4 and treats `.tmp` as absent.

A conforming writer:

1. names content by its BLAKE3-256 hash;
2. stores it at the path of §5;
3. stages writes in `.tmp` and installs them atomically as in §7;
4. deduplicates identical content by name.
