//! Content-addressed blob storage on the local filesystem.
//!
//! Blobs are opaque bytes named by the BLAKE3 hash of their content. A
//! [`BlobStore`] keeps them below a root directory in two levels of lowercase
//! hexadecimal prefix directories, and uses a sibling `.tmp` directory for
//! files that are still being written.

#![forbid(unsafe_code)]
#![deny(clippy::pedantic)]

mod conversion;
mod store;

pub use store::*;
