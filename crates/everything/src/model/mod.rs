use std::fmt::Debug;

mod atoms;
mod composites;
mod constructions;
mod non_zero_bigint;
#[cfg(test)]
mod tests;

pub use atoms::*;
pub use composites::*;
pub use constructions::*;
pub use non_zero_bigint::*;
use num_bigint::BigInt;

use crate::compute::Node;

/// An object that represents a thing.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Object {
    Atom(Atom),
    Construction(Construction),
    Composite(Composite),
}

impl Default for Object {
    fn default() -> Self {
        Self::dummy()
    }
}

impl Object {
    /// Returns an object that may be used as a dummy value.
    /// The output of this function should not be relied upon
    /// besides the fact that this function will not allocate.
    #[must_use]
    pub const fn dummy() -> Self {
        Self::Atom(Atom(0))
    }

    #[must_use]
    pub fn new_integer(integer: BigInt) -> Self {
        if let Some(non_zero_integer) = NonZeroBigInt::new(integer) {
            Self::Composite(Composite::Integer(IntegerComposite {
                representing: non_zero_integer,
            }))
        } else {
            Self::Atom(Atom::ZERO)
        }
    }

    #[must_use]
    pub fn integer(&self) -> Option<BigInt> {
        match self {
            Self::Atom(Atom::ZERO) => Some(BigInt::ZERO),
            Self::Composite(Composite::Integer(integer)) => {
                Some(integer.representing.get_as_ref().clone())
            }
            _ => None,
        }
    }

    /// Returns `true` iff this object is an integer.
    ///
    /// Unlike [`Self::integer`], this does not clone the integer.
    #[must_use]
    pub fn is_integer(&self) -> bool {
        matches!(
            self,
            Self::Atom(Atom::ZERO) | Self::Composite(Composite::Integer(_))
        )
    }

    /// Returns `true` iff this object is a canonical character.
    #[must_use]
    pub fn is_character(&self) -> bool {
        matches!(self, Self::Composite(Composite::Character(_)))
    }

    /// Returns `true` iff this object is a canonical byte.
    #[must_use]
    pub fn is_byte(&self) -> bool {
        matches!(self, Self::Composite(Composite::Byte(_)))
    }

    /// Returns `true` iff this object is a canonical text object.
    ///
    /// The empty composite is the empty text and is therefore canonical text
    /// as well. Non-canonical text, which is an open list of characters with
    /// additional properties, is not detected by this fast check.
    #[must_use]
    pub fn is_canonical_text(&self) -> bool {
        match self {
            Self::Composite(Composite::Text(_)) => true,
            Self::Composite(composite) => composite.size() == 0,
            _ => false,
        }
    }

    /// Returns `true` iff this object is a canonical bytes object.
    ///
    /// The empty composite is the empty bytes list and is therefore canonical
    /// bytes as well. Non-canonical bytes, which are an open list of bytes with
    /// additional properties, are not detected by this fast check.
    #[must_use]
    pub fn is_canonical_bytes(&self) -> bool {
        match self {
            Self::Composite(Composite::Bytes(_)) => true,
            Self::Composite(composite) => composite.size() == 0,
            _ => false,
        }
    }

    /// Returns `true` iff this object is a canonical list.
    ///
    /// Canonical text and canonical bytes are canonical lists, and the empty
    /// composite is the empty canonical list. Every other canonical list is a
    /// composite with exactly one `list_item` property and exactly one
    /// `list_tail` property, no other properties, and a tail that is itself a
    /// canonical list. The item value is not constrained.
    ///
    /// Atoms and constructions are never canonical lists. Note that this is
    /// stricter than the open list model: a list with any additional property
    /// is not canonical.
    #[must_use]
    pub fn is_canonical_list(&self) -> bool {
        if self.is_canonical_text() || self.is_canonical_bytes() {
            return true;
        }

        let Self::Composite(composite) = self else {
            return false;
        };

        let mut item = None;
        let mut tail = None;

        for member in composite.clone() {
            let Self::Construction(Construction { constructor, value }) = member else {
                return false;
            };

            match constructor.as_ref() {
                Self::Atom(Atom::LIST_ITEM) if item.is_none() => item = Some(*value),
                Self::Atom(Atom::LIST_TAIL) if tail.is_none() => tail = Some(*value),
                _ => return false,
            }
        }

        match (item, tail) {
            (Some(_), Some(tail)) => tail.is_canonical_list(),
            _ => false,
        }
    }

    #[must_use]
    pub fn truthy(&self) -> Option<bool> {
        match self {
            Self::Atom(atom) => bool::try_from(*atom).ok(),
            _ => None,
        }
    }

    /// Destructures the [`Self::Construction`] variant
    /// into an [`Option`].
    #[must_use]
    pub fn destructure_construction(self) -> Option<Construction> {
        match self {
            Object::Construction(construction) => Some(construction),
            _ => None,
        }
    }

    #[must_use]
    pub fn new_node(node: Node) -> Self {
        node.into()
    }
}

impl Debug for Object {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Atom(atom) => Debug::fmt(&atom, f),
            Self::Construction(construction) => Debug::fmt(&construction, f),
            Self::Composite(composite) => Debug::fmt(&composite, f),
        }
    }
}

impl From<Atom> for Object {
    fn from(value: Atom) -> Self {
        Self::Atom(value)
    }
}

impl From<Construction> for Object {
    fn from(value: Construction) -> Self {
        Self::Construction(value)
    }
}

impl From<Composite> for Object {
    fn from(value: Composite) -> Self {
        Self::Composite(value)
    }
}

impl From<BigInt> for Object {
    fn from(value: BigInt) -> Self {
        Self::new_integer(value)
    }
}

impl From<bool> for Object {
    fn from(truth: bool) -> Self {
        Atom::from(truth).into()
    }
}

/// An [`Object`] that is not a construction.
///
/// Atoms and composites have properties and are sets; constructions have
/// neither. APIs that query properties or set items take this type instead of
/// [`Object`], so that passing a construction is rejected at compile time.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AtomOrComposite {
    Atom(Atom),
    Composite(Composite),
}

impl TryFrom<Object> for AtomOrComposite {
    type Error = Construction;

    fn try_from(object: Object) -> Result<Self, Self::Error> {
        match object {
            Object::Atom(atom) => Ok(Self::Atom(atom)),
            Object::Composite(composite) => Ok(Self::Composite(composite)),
            Object::Construction(construction) => Err(construction),
        }
    }
}

impl TryFrom<&Object> for AtomOrComposite {
    type Error = Construction;

    fn try_from(object: &Object) -> Result<Self, Self::Error> {
        match object {
            Object::Atom(atom) => Ok(Self::Atom(*atom)),
            Object::Composite(composite) => Ok(Self::Composite(composite.clone())),
            Object::Construction(construction) => Err(construction.clone()),
        }
    }
}

impl From<AtomOrComposite> for Object {
    fn from(value: AtomOrComposite) -> Self {
        match value {
            AtomOrComposite::Atom(atom) => Self::Atom(atom),
            AtomOrComposite::Composite(composite) => Self::Composite(composite),
        }
    }
}

impl From<Atom> for AtomOrComposite {
    fn from(atom: Atom) -> Self {
        Self::Atom(atom)
    }
}

impl From<Composite> for AtomOrComposite {
    fn from(composite: Composite) -> Self {
        Self::Composite(composite)
    }
}
