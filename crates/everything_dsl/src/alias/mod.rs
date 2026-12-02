use std::collections::BTreeMap;

use everything::model::{Atom, Object};

use crate::{construct::is_valid_alias_name, error::InvalidAliasName};

#[cfg(test)]
mod tests;

/// A table of aliases: names for objects.
///
/// Aliases exist only in text. They are compiled away before the objects are
/// used and never appear inside an object.
///
/// The table distinguishes built-in aliases from definitions. Both are names
/// for objects, but only built-in aliases are canonical: a built-in atom is
/// always printed with its built-in name, even if a definition gives the same
/// atom another name.
///
/// The table only accepts valid alias names (see `§3`). Built-in atom names
/// such as `true` or `node_function` are reserved and therefore not accepted as
/// definitions; the parser resolves them itself. Use
/// [`Aliases::with_known_atoms`] to make the back transformation emit the
/// built-in names.
///
/// Definitions come from the request that is being compiled and from no other
/// source. Knowledge-level `name` statements do not introduce aliases; they are
/// ordinary knowledge.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Aliases {
    /// The built-in atom names seeded by [`Aliases::with_known_atoms`].
    builtins: BTreeMap<String, Object>,
    /// The names defined by the request's documents.
    definitions: BTreeMap<String, Object>,
}

impl Aliases {
    /// Creates an empty alias table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an alias table that maps every built-in atom name to its atom.
    #[must_use]
    pub fn with_known_atoms() -> Self {
        let mut aliases = Self::new();

        for known in Atom::KNOWN_ATOMS {
            aliases
                .builtins
                .insert(known.name.to_owned(), known.atom.into());
        }

        aliases
    }

    /// Inserts `name` as a definition for `object`.
    ///
    /// Built-in names are reserved and a definition never replaces a built-in
    /// alias.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidAliasName`] if `name` is not a valid alias name.
    pub fn insert(
        &mut self,
        name: impl Into<String>,
        object: Object,
    ) -> Result<(), InvalidAliasName> {
        let name = name.into();

        if !is_valid_alias_name(&name) || self.builtins.contains_key(&name) {
            return Err(InvalidAliasName {
                name,
                reason: "alias names must match `[A-Za-z_][A-Za-z0-9_]*`, must not be `_`, and \
                         must not be a reserved word",
            });
        }

        self.definitions.insert(name, object);

        Ok(())
    }

    /// Adds the built-in aliases of `other` that this table does not have yet.
    ///
    /// Existing built-ins are kept, so the receiver's names stay canonical.
    pub(crate) fn add_builtins_from(&mut self, other: &Self) {
        for (name, object) in &other.builtins {
            self.builtins
                .entry(name.clone())
                .or_insert_with(|| object.clone());
        }
    }

    /// Returns the object that `name` is an alias for.
    ///
    /// Definitions and built-ins have disjoint names, so the lookup order is not
    /// observable.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Object> {
        self.definitions
            .get(name)
            .or_else(|| self.builtins.get(name))
    }

    /// Iterates over the built-in aliases in ascending name order.
    pub fn builtins(&self) -> impl Iterator<Item = (&str, &Object)> {
        self.builtins
            .iter()
            .map(|(name, object)| (name.as_str(), object))
    }

    /// Iterates over the definitions in ascending name order.
    pub fn definitions(&self) -> impl Iterator<Item = (&str, &Object)> {
        self.definitions
            .iter()
            .map(|(name, object)| (name.as_str(), object))
    }

    /// Iterates over all aliases: built-ins first, then definitions.
    ///
    /// Use [`Aliases::builtins`] and [`Aliases::definitions`] when the
    /// distinction matters, such as when printing.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Object)> {
        self.builtins().chain(self.definitions())
    }

    /// Returns `true` iff the table has no aliases.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.builtins.is_empty() && self.definitions.is_empty()
    }

    /// The number of aliases in both maps.
    #[must_use]
    pub fn len(&self) -> usize {
        self.builtins.len() + self.definitions.len()
    }
}
