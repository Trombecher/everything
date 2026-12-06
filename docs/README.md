# Everything Documentation

Welcome to the documentation for the Everything project. Please read docs in the public directory.

## Specifications

- [File Format v1](spec/File%20Format%20v1.md) - the byte-level format of a persistent knowledge base.
- [Blob Store](spec/Blob%20Store.md) - the on-disk layout of the content-addressed blob directory.
- [Agent Text Format](spec/Agent%20Text%20Format.md) - the text surface over objects (draft, normative).

## Agent documentation

The [agent documentation](agent/README.md) is the surface for programs and models that use the knowledge server over HTTP. It is a separate audience from the public chapters and changes faster.

- [Using the Knowledge Server](agent/README.md) - the protocol: endpoints, paging, errors, and a worked transaction.
- [Computation in Agent Text Format](agent/computation.md) - chapter 3 translated into the text format.
- [Grammar card](agent/grammar.md) - a one-page construct reference.
- [Using everything_client](agent/client.md) - the command-line client: commands, input modes, iterators, and the library.
