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

A knowledge base is a single file. Adding blob payloads to it would couple the
file format to arbitrary binary data, and the format deliberately dropped its
binary data variant for that reason (see
[File Format v1](../spec/File%20Format%20v1.md), revision history). Keeping the
payloads in `<knowledge base path>.blobs` follows the existing
`<path>.compacting` convention and lets the file format stay exactly as it is.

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

## Resolved Decisions

- **How a statement refers to a blob.** References use the built-in atom
  `blob ·· "<id>"`. The atom is added in the garbage-collection phase, because
  storage does not need it.
- **Where trashing lives.** In the Explorer, which can move a blob's path to the
  desktop trash itself. The storage crate has no trash dependency and works on a
  headless server.
- **No data over Tauri IPC.** Blob bytes always travel over HTTP, like every
  other knowledge request.

## See Also

- [Blob Store](../spec/Blob%20Store.md) — the normative on-disk layout.
- [Using the Knowledge Server](../agent/README.md) — the blob routes.
- [Using everything_client](../agent/client.md) — the `blob` commands.
