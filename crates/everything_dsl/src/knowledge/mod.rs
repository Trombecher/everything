use everything::knowledge::{Knowledge, Statement};

use crate::alias::Aliases;

#[cfg(test)]
mod tests;

/// The result of compiling a knowledge document (`§6`).
///
/// A knowledge document compiles to two sets, statements to remove and
/// statements to add. All removals are applied before all additions,
/// regardless of line order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KnowledgeDocument {
    /// The statements to remove, in the order they were written.
    pub removals: Vec<Statement>,
    /// The statements to add, in the order they were written.
    pub additions: Vec<Statement>,
    /// The aliases used to print the document: the supplied table plus the
    /// definitions of this document.
    ///
    /// Aliases are text, not knowledge. They do not affect [`Self::apply`],
    /// [`Self::changes`], or [`Self::is_empty`].
    pub aliases: Aliases,
    /// The names of the definitions in the order they were written.
    ///
    /// Definitions are sequential: a definition may only refer to names that
    /// were defined before it. The order is therefore not recoverable from the
    /// alias table, which sorts its definitions by name.
    pub definition_order: Vec<String>,
}

impl KnowledgeDocument {
    /// Applies the document to `knowledge`.
    ///
    /// Removals are applied first, then additions. Both operations are
    /// idempotent.
    pub fn apply(&self, knowledge: &mut Knowledge) {
        for statement in &self.removals {
            knowledge.remove_statement(statement);
        }

        for statement in &self.additions {
            knowledge.add_statement(statement.clone());
        }
    }

    /// Returns `true` iff the document changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.removals.is_empty() && self.additions.is_empty()
    }

    /// Iterates over the removals, then the additions.
    pub fn changes(&self) -> impl Iterator<Item = (ChangeKind, &Statement)> {
        self.removals
            .iter()
            .map(|statement| (ChangeKind::Remove, statement))
            .chain(
                self.additions
                    .iter()
                    .map(|statement| (ChangeKind::Add, statement)),
            )
    }
}

/// Whether a statement is to be added or removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    /// The statement is to be added.
    Add,
    /// The statement is to be removed.
    Remove,
}

impl ChangeKind {
    /// The keyword that introduces a line of this kind.
    #[must_use]
    pub const fn keyword(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Remove => "remove",
        }
    }
}
