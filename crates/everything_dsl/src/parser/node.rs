//! Checking that objects can be used in node slots.

use everything::{compute::Node, model::Object};

use crate::error::{Error, Position};

use super::{Parser, helpers::Spanned};

impl Parser<'_> {
    pub(super) fn require_node(
        &self,
        object: &Object,
        position: Position,
        role: &str,
    ) -> Result<(), Error> {
        if self.quoted {
            return Ok(());
        }

        let Err(source) = Node::new(object, self.knowledge) else {
            return Ok(());
        };

        let message = match object {
            Object::Atom(atom) => format!(
                "{role} must be a node, but the atom `{atom:?}` is not a node in this knowledge: \
                 {source}"
            ),
            _ => format!("{role} must be a node: {source}"),
        };

        Err(Error::new(position, message).with_suggestion("wrap the value in `literal`"))
    }

    pub(super) fn require_nodes(&self, objects: &[Spanned], role: &str) -> Result<(), Error> {
        for (position, object) in objects {
            self.require_node(object, *position, role)?;
        }

        Ok(())
    }
}
