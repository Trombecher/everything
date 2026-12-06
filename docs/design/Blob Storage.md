# Blob Storage

**Status: resolved.** Every knowledge base has a content-addressed blob store in
a sibling directory. The storage implementation is the `everything_blobs` crate,
the directory is `<knowledge base path>.blobs`, and the knowledge base file
format is unchanged. Blobs are served by the knowledge server on separate routes
on the same server; the Explorer and `everything_client` reach them over HTTP
like all other knowledge data.

This note records the decisions behind that arrangement. The normative on-disk
layout is in [Blob Store](../spec/Blob%20Store.md).

## Why A Sibling Directory

A knowledge base is a single file. Blob payloads belong in a separate store:
they are opaque, potentially large, and are fetched and streamed independently
of object statements. The file format can encode bytes as an object value
(tag 9), but it does not store blob payloads. Keeping the payloads in
`<knowledge base path>.blobs` follows the existing `<path>.compacting`
convention and keeps the knowledge base file focused on statements.

The store is created on first upload. It is always available; there is no flag,
no format marker, and no separate setup step.

Deleting the knowledge base file in a file manager does not delete the blob
directory. The two are ordinary sibling entries with no pointer between them, so
a removed knowledge base can leave its `.blobs` directory behind.

## Recommendations

| Question | Decision |
| --- | --- |
| Always have blob storage? | Yes. Created on first upload as a sibling directory of the knowledge base file. No flag and no format change. |
| Separate connections? | No. Blob URLs derive from the connection's base URL. |
| Separate API? | Separate routes on the same server (`/api/v1/blobs/...`). Blobs never appear in `evaluate` or `valuesOf`. |
| Separate server, or several? | Not now. Splitting is reconsidered only if uploads slow down knowledge requests. |
| Blobs without references? | Allowed. Uploading a blob and storing the statement that refers to it are separate requests, so every blob is unreferenced in between. |
| Garbage collection or automatic removal? | Garbage collection on explicit request only; never automatic removal. |

Automatic removal is not possible without reference counts. A reference can sit
anywhere inside a statement's object, so noticing that the last one disappeared
means scanning every statement on each removal. It would also race with a client
that has uploaded a blob but not yet stored its reference. Unreferenced blobs
are therefore kept.

## Garbage Collection

Garbage collection runs only on an explicit `POST /api/v1/collectGarbage`; the
server never removes blobs by itself. An empty body or `{}` is a dry run that
reports candidates without deleting them. `{"dryRun": false}` applies the
collection.

The server marks every blob id reachable from a statement. A reference is a
canonical reference object: a composite with exactly one
`blob_reference ·· [0x01, 0x23, …, 0xef]` property whose value is canonical
bytes of exactly the 32 id bytes. Reference objects may appear anywhere inside a
statement's object, including nested inside other constructions and composites.
A raw id list without the marker is data, not a reference, and an open byte
list, text, or a value of the wrong length is malformed. GC marks by the
`blob_reference` marker: it also recognizes a bare marker construction with a
canonical id and marks it conservatively, even though base validation rejects
that construction as an object. The sweep then considers every stored id that is
not marked. Knowledge written against the old open `blob` relation must be
migrated first; see [Migration](Blob%20References.md#migration).

Fresh uploads are protected by a **one-hour grace period**
(`BLOB_GARBAGE_GRACE_PERIOD`). Uploading a blob and storing the statement that
refers to it are separate requests, so a blob that is younger than the grace
period is reported as recently skipped and kept, even when it is unreferenced.

Removal through this endpoint is permanent. The Explorer, not the server, owns
trashing if it wants reversible removal: it can move a blob's path to the
desktop trash itself. The server does not call `BlobStore::cleanup` during
garbage collection, because that could delete a concurrent upload's temporary
file.

## Resolved Decisions

- **How a statement refers to a blob.** The reference is the canonical object
  `⟨blob_reference ·· %id%⟩`: a composite with exactly one `blob_reference`
  property whose value is the canonical list of the 32 BLAKE3-256 id bytes in
  hash order. Host objects stay open and associate through ordinary properties
  whose values are reference objects. The atom and its base constraint are
  implemented; the design rationale is in [Blob References](Blob%20References.md).
- **Where trashing lives.** In the Explorer, which can move a blob's path to the
  desktop trash itself. The storage crate has no trash dependency and works on a
  headless server.
- **No data over Tauri IPC.** Blob bytes never cross the Tauri IPC boundary.
  Remote connections use HTTP, like every other knowledge request; for a local
  knowledge base the Explorer's backend operates on the store directly.

## Local Blob Actions

The Explorer does not route blob bytes through the webview. For a local
knowledge base it copies a blob out of the store, moves one out of the store,
and moves files into the store with `everything_blobs` (`copy_to`,
`remove_blob` with `RemoveBlobMode::MoveTo`, and `put_file_move`). Trashing a
blob uses the desktop trash from the Explorer backend. Only remote connections
need HTTP, where the backend fetches or uploads the bytes itself so that they do
not travel over Tauri IPC.

Move-out falls back to a copy followed by a removal when the destination and the
store are on different filesystems.

## See Also

- [Blob Store](../spec/Blob%20Store.md) — the normative on-disk layout.
- [Blob References](Blob%20References.md) — the reference value and how GC recognizes it.
- [Using the Knowledge Server](../agent/README.md) — the blob routes.
- [Using everything_client](../agent/client.md) — the `blob` commands.
