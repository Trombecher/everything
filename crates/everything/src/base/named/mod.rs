use std::sync::LazyLock;

use crate::{
    knowledge::{Knowledge, Statement},
    model::{Atom, Composite, Construction, Object},
};

use super::{BASE, accepts_everything, declare_property_constructor};

#[cfg(test)]
mod tests;

/// Returns the text object for `value`.
fn text(value: &str) -> Object {
    Composite::from(value).into()
}

/// Builds the optional, opinionated base knowledge with names.
fn build() -> Knowledge {
    let mut base = BASE.clone();

    // Names are text and parameter names are text in the intended model, but
    // the computation system has no text type check yet. The constraints stay
    // permissive like the other untyped constructors in the base.
    let any_value = accepts_everything();

    declare_property_constructor(&mut base.map, Atom::NAME, any_value.clone());
    declare_property_constructor(&mut base.map, Atom::PARAMETER_NAME, any_value);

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
/// declares `name` and `parameter_name` so that aliases and parameter display
/// names can be stored as knowledge.
///
/// Names are aliases: an atom may have multiple names, and consumers must
/// handle collisions and missing names. The base is opt-in; it is not the
/// default for new knowledge.
pub static BASE_WITH_NAMES: LazyLock<Knowledge> = LazyLock::new(build);
