//! Resolution of bindings and aliases.

use everything::model::{Atom, Object};

use crate::error::{Error, Position};

use super::{Parser, helpers::parameter_object, suggest::closest};

impl Parser<'_> {
    pub(super) fn resolve_binding(&self, name: &str, position: Position) -> Result<Object, Error> {
        for (depth, binder) in self.bindings.iter().rev().enumerate() {
            if binder.as_deref() == Some(name) {
                return Ok(parameter_object(u32::try_from(depth).unwrap_or(u32::MAX)));
            }
        }

        Err(Error::new(position, format!("unknown binding `${name}`")))
    }

    pub(super) fn resolve_alias(&self, name: &str, position: Position) -> Result<Object, Error> {
        if let Some(object) = self.definitions.get(name) {
            return Ok(object.clone());
        }

        if let Some(object) = self.aliases.get(name) {
            return Ok(object.clone());
        }

        let mut error = Error::new(position, format!("unknown alias `{name}`"));

        if let Some(suggestion) = self.suggest_alias(name) {
            error = error.with_suggestion(format!("did you mean `{suggestion}`?"));
        }

        Err(error)
    }

    fn suggest_alias(&self, name: &str) -> Option<String> {
        let mut candidates: Vec<&str> = self.definitions.keys().map(String::as_str).collect();

        candidates.extend(self.aliases.iter().map(|(name, _)| name));
        candidates.extend(Atom::KNOWN_ATOMS.iter().map(|known| known.name));
        candidates.extend(
            crate::construct::MULTI
                .iter()
                .map(|construct| construct.name),
        );
        candidates.extend(
            crate::construct::UNARY
                .iter()
                .map(|construct| construct.name),
        );

        closest(name, candidates)
    }
}
