//! Persistence for the Everything knowledge model.
//!
//! A knowledge base is stored in a single file whose format is specified in
//! `docs/spec/File Format v1.md`. Changes are appended in batches that end with
//! a commit record, so an interrupted write leaves a recoverable tail instead
//! of making the whole file unreadable.

#![deny(clippy::pedantic)]

pub use db::*;
use everything::knowledge::Statement;

pub mod db;
mod format;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StatementChange<'a> {
    Add(&'a Statement),
    Remove(&'a Statement),
}
