//! The Everything Agent Text Format.
//!
//! This crate implements the two transformations specified in
//! `docs/spec/Agent Text Format.md`:
//!
//! - **Compilation** ([`parse_object`], [`parse_node`], [`parse_knowledge`]):
//!   text to objects and statements.
//! - **Back transformation** ([`print_object`], [`print_statement`],
//!   [`print_knowledge`]): objects and statements to text.
//!
//! Both are available for every value in their domain. Text is ephemeral: it is
//! compiled to objects before anything is stored or evaluated, and objects are
//! the only thing that exists.
//!
//! # Example
//!
//! ```
//! use everything::{knowledge::Knowledge, model::Atom};
//! use everything_dsl::{Aliases, parse_object, print_object};
//!
//! let aliases = Aliases::with_known_atoms();
//! let knowledge = Knowledge::empty();
//!
//! let parsed = parse_object("literal 1 + literal 2", &aliases, &knowledge, || Atom(0)).unwrap();
//!
//! assert_eq!(
//!     print_object(&parsed.value, &aliases),
//!     "literal 1 + literal 2"
//! );
//! ```
//!
//! # Quotation
//!
//! The operand of `literal` is an object slot, not a node slot. It is compiled
//! as data, so constructs inside it are not subject to node-slot checks. This
//! is what makes `literal (1 + 2)` the literal holding the add object, while
//! `literal 1 + literal 2` is the add node with two literal children. The two
//! are different objects.
//!
//! Because the operand of `literal` is a primary, a compound expression is
//! grouped: `literal (1 + 2)`, never `literal 1 + 2`.

#![forbid(unsafe_code)]
#![deny(clippy::pedantic)]

pub mod alias;
mod construct;
mod error;
mod knowledge;
mod lexer;
pub mod parser;
pub mod printer;

pub use alias::Aliases;
pub use error::{Error, InvalidAliasName, Position};
pub use knowledge::{ChangeKind, KnowledgeDocument};
pub use parser::{Parsed, parse_knowledge, parse_node, parse_object};
pub use printer::{print_change, print_knowledge, print_object, print_statement};
