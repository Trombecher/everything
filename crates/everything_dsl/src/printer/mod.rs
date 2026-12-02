//! Back transformation: objects and statements to text (`§8`).

use std::collections::BTreeMap;

use everything::{knowledge::Statement, model::Object};

use crate::{
    alias::Aliases,
    knowledge::{ChangeKind, KnowledgeDocument},
};

mod data;
mod form;
mod list;
mod members;
mod recognize;
#[cfg(test)]
mod tests;
mod write;

const PREC_BINDER: u8 = 1;
const PREC_CONSTRUCTION: u8 = 2;
const PREC_NOT: u8 = 5;
const PREC_CALL: u8 = 9;
const PREC_PRIMARY: u8 = 10;

/// The text of `object`.
///
/// The alias table is the only source of names. An object that the table maps
/// is written as that alias; an atom that is not in the table is written
/// `@%id%`.
#[must_use]
pub fn print_object(object: &Object, aliases: &Aliases) -> String {
    let mut printer = Printer::new(aliases);
    printer.write(object, 0);
    printer.out
}

/// The text of a statement to add, i.e. `add %atom% is %object%`.
#[must_use]
pub fn print_statement(statement: &Statement, aliases: &Aliases) -> String {
    print_change(ChangeKind::Add, statement, aliases)
}

/// The text of a statement with an explicit change kind.
#[must_use]
pub fn print_change(kind: ChangeKind, statement: &Statement, aliases: &Aliases) -> String {
    let mut printer = Printer::new(aliases);
    printer.write_statement(kind, statement);
    printer.out
}

/// The text of a knowledge document.
///
/// Removals are written first, then additions, because removals are applied
/// before additions.
#[must_use]
pub fn print_knowledge(document: &KnowledgeDocument, aliases: &Aliases) -> String {
    let mut printer = Printer::new(aliases);
    let mut lines: Vec<String> = Vec::new();

    for (kind, statement) in document.changes() {
        printer.out.clear();
        printer.write_statement(kind, statement);
        lines.push(printer.out.clone());
    }

    if lines.is_empty() {
        String::new()
    } else {
        let mut text = lines.join("\n");
        text.push('\n');
        text
    }
}

struct Printer<'a> {
    out: String,
    by_object: BTreeMap<Object, &'a str>,
    bindings: Vec<Binding>,
}

enum Binding {
    Named(String),
    Anonymous,
}

impl<'a> Printer<'a> {
    fn new(aliases: &'a Aliases) -> Self {
        let mut by_object = BTreeMap::new();

        // Built-in names are canonical: they are seeded first so a definition
        // that gives a built-in atom another name cannot change its printing.
        // Within each source, the ascending name order picks the first name.
        for (name, object) in aliases.builtins() {
            by_object.entry(object.clone()).or_insert(name);
        }

        for (name, object) in aliases.definitions() {
            by_object.entry(object.clone()).or_insert(name);
        }

        Self {
            out: String::new(),
            by_object,
            bindings: Vec::new(),
        }
    }
}
