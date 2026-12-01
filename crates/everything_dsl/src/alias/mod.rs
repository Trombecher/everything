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
/// The table only accepts valid alias names (see `§3`). Built-in atom names
/// such as `true` or `node_function` are reserved and therefore not accepted;
/// the parser resolves them itself. Use [`Aliases::with_known_atoms`] to make
/// the back transformation emit the built-in names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Aliases {
    map: BTreeMap<String, Object>,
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
            aliases.map.insert(known.name.to_owned(), known.atom.into());
        }

        aliases
    }

    /// Inserts `name` as an alias for `object`.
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

        if !is_valid_alias_name(&name) {
            return Err(InvalidAliasName {
                name,
                reason: "alias names must match `[A-Za-z_][A-Za-z0-9_]*`, must not be `_`, and \
                         must not be a reserved word",
            });
        }

        self.map.insert(name, object);

        Ok(())
    }

    /// Returns the object that `name` is an alias for.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Object> {
        self.map.get(name)
    }

    /// Iterates over the aliases in ascending name order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Object)> {
        self.map
            .iter()
            .map(|(name, object)| (name.as_str(), object))
    }

    /// Returns `true` iff the table has no aliases.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// The number of aliases.
    #[must_use]
    pub fn len(&self) -> usize {
        self.map.len()
    }
}
