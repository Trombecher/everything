use std::sync::LazyLock;

use crate::{
    knowledge::{Knowledge, Statement},
    model::{Atom, Composite, Construction, Object},
};

use super::{BASE, accepts_only_text, declare_property_constructor};

#[cfg(test)]
mod tests;

/// Returns the text object for `value`.
fn text(value: &str) -> Object {
    Composite::from(value).into()
}

/// Builds the optional, opinionated base knowledge with names.
fn build() -> Knowledge {
    let mut base = BASE.clone();

    // Names and parameter names are text.
    let text_only = accepts_only_text();

    declare_property_constructor(&mut base.map, Atom::NAME, text_only.clone());
    declare_property_constructor(&mut base.map, Atom::PARAMETER_NAME, text_only);

    for known in Atom::KNOWN_ATOMS {
        base.add_statement(Statement {
            atom: known.atom,
            object: Construction::new(Atom::NAME.into(), text(known.name)).into(),
        });
    }

    base
}

/// The optional, opinionated base knowledge that names all built-in atoms.
///
/// This is a superset of [`BASE`] that is not required for validity. It also
/// declares `name` and `parameter_name` so that names and parameter display
/// names can be stored as knowledge.
///
/// A name is data, not an alias: it records a text for an atom and does not
/// participate in alias resolution or printing. An atom may have several
/// names. The base is opt-in; it is not the default for new knowledge.
pub static BASE_WITH_NAMES: LazyLock<Knowledge> = LazyLock::new(build);
