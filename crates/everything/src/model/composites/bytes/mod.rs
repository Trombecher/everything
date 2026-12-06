use std::{cmp::Ordering, fmt::Debug, sync::Arc};

use crate::model::{
    Atom, ByteComposite, Composite, CompositeApi, CompositeSpecialization, Construction, Object,
};

use super::fmt_delimited;

#[cfg(test)]
mod tests;

/// The number of bytes stored directly inside a [`BytesComposite`].
///
/// The representation must not be larger than 24 bytes: [`crate::model::Object`]
/// is 32 bytes and adding a larger variant to [`Composite`] would make it grow.
const INLINE_CAPACITY: usize = 22;

/// A specialization for non-empty lists of bytes.
///
/// The virtual composite form is the list model from chapter 5 of the common
/// models:
///
/// ```plain
/// {list_item : <byte>, list_tail : <bytes or empty composite>}
/// ```
///
/// Small byte strings are stored inline. Longer byte strings are stored in an
/// [`Arc`], so cloning a `BytesComposite` shares its bytes allocation.
#[derive(Clone)]
pub struct BytesComposite(BytesCompositeRepr);

#[derive(Clone)]
enum BytesCompositeRepr {
    Inline {
        len: u8,
        bytes: [u8; INLINE_CAPACITY],
    },
    Shared(Arc<[u8]>),
}

impl BytesComposite {
    /// Creates a bytes composite from `bytes`.
    ///
    /// Returns [`None`] if `bytes` is empty, because the empty list is the empty
    /// composite and has no bytes specialization.
    #[must_use]
    pub fn new(bytes: impl Into<Vec<u8>>) -> Option<Self> {
        let bytes = bytes.into();

        if bytes.is_empty() {
            return None;
        }

        if bytes.len() <= INLINE_CAPACITY {
            let mut inline = [0; INLINE_CAPACITY];
            inline[..bytes.len()].copy_from_slice(&bytes);

            Some(Self(BytesCompositeRepr::Inline {
                len: u8::try_from(bytes.len()).ok()?,
                bytes: inline,
            }))
        } else {
            Some(Self(BytesCompositeRepr::Shared(bytes.into())))
        }
    }

    /// The bytes represented by this composite.
    #[must_use]
    pub fn as_slice(&self) -> &[u8] {
        match &self.0 {
            BytesCompositeRepr::Inline { len, bytes } => &bytes[..usize::from(*len)],
            BytesCompositeRepr::Shared(bytes) => bytes,
        }
    }

    /// The number of bytes in this composite.
    #[must_use]
    pub fn len(&self) -> usize {
        self.as_slice().len()
    }

    /// Always returns `false`, because a bytes composite is never empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.as_slice().is_empty()
    }

    #[allow(clippy::missing_panics_doc)]
    #[must_use]
    pub fn list_item(&self) -> u8 {
        *self
            .as_slice()
            .first()
            .expect("a bytes composite is never empty")
    }

    #[must_use]
    pub fn list_item_as_object(&self) -> Object {
        Object::Composite(Composite::Byte(ByteComposite(self.list_item())))
    }

    /// The remaining bytes after the first, or [`None`] if this is the last
    /// element of the list.
    #[must_use]
    pub fn list_tail(&self) -> Option<Self> {
        let bytes = self.as_slice();

        if bytes.len() > 1 {
            Self::new(&bytes[1..])
        } else {
            None
        }
    }

    #[must_use]
    pub fn list_tail_as_object(&self) -> Object {
        self.list_tail()
            .map_or(Composite::empty(), Composite::Bytes)
            .into()
    }

    /// The number of bytes in this composite, i.e. the length of the list it
    /// represents.
    #[must_use]
    pub fn list_length(&self) -> u64 {
        u64::try_from(self.len()).unwrap_or(u64::MAX)
    }
}

impl CompositeSpecialization for BytesComposite {
    fn specialize_from(objects: &[Object]) -> Option<Self> {
        let [first, second] = objects else {
            return None;
        };

        let mut list_item: Option<&Object> = None;
        let mut list_tail: Option<&Object> = None;

        for object in [first, second] {
            let Object::Construction(Construction { constructor, value }) = object else {
                return None;
            };

            let slot = match constructor.as_ref() {
                Object::Atom(Atom::LIST_ITEM) => &mut list_item,
                Object::Atom(Atom::LIST_TAIL) => &mut list_tail,
                _ => return None,
            };

            // Each slot must be occupied by exactly one object.
            if slot.replace(value.as_ref()).is_some() {
                return None;
            }
        }

        // The item must be a (specialized) byte object. Accepting any other
        // representation would break canonicalization, as iterating this
        // composite always yields the specialized form.
        let Object::Composite(Composite::Byte(ByteComposite(item))) = list_item? else {
            return None;
        };

        // The tail must be bytes or the empty composite (the base case of a
        // list). Every byte of the list is itself a byte composite, so this
        // accepts exactly the non-empty canonical lists of bytes.
        let tail = match list_tail? {
            Object::Composite(Composite::Bytes(tail)) => tail.as_slice(),
            Object::Composite(tail) if tail.size() == 0 => &[],
            _ => return None,
        };

        let mut bytes = Vec::with_capacity(1 + tail.len());
        bytes.push(*item);
        bytes.extend_from_slice(tail);

        Self::new(bytes)
    }
}

impl CompositeApi for BytesComposite {
    fn size(&self) -> u64 {
        2
    }

    fn has(&self, object: &Object) -> bool {
        let Object::Construction(Construction { constructor, value }) = object else {
            return false;
        };

        match constructor.as_ref() {
            Object::Atom(Atom::LIST_ITEM) => matches!(
                value.as_ref(),
                Object::Composite(Composite::Byte(ByteComposite(byte)))
                    if *byte == self.list_item()
            ),
            Object::Atom(Atom::LIST_TAIL) => match value.as_ref() {
                Object::Composite(Composite::Bytes(tail)) => {
                    tail.as_slice() == &self.as_slice()[1..]
                }
                Object::Composite(tail) if tail.size() == 0 => self.as_slice().len() == 1,
                _ => false,
            },
            _ => false,
        }
    }

    fn has_item(&self, _item: &Object) -> bool {
        false
    }

    fn item_count(&self) -> u64 {
        0
    }
}

impl Debug for BytesComposite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt_delimited(
            f,
            '[',
            ']',
            self.as_slice().iter().map(|byte| ByteComposite(*byte)),
        )
    }
}

impl PartialEq for BytesComposite {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Eq for BytesComposite {}

impl PartialOrd for BytesComposite {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for BytesComposite {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_slice().cmp(other.as_slice())
    }
}

impl IntoIterator for BytesComposite {
    type Item = Object;
    type IntoIter = BytesCompositeProperties;

    fn into_iter(self) -> Self::IntoIter {
        BytesCompositeProperties {
            bytes: self,
            step: BytesCompositeIteratorStep::YieldItem,
        }
    }
}

#[derive(Clone)]
enum BytesCompositeIteratorStep {
    YieldItem,
    YieldRest,
    Stop,
}

#[derive(Clone)]
pub struct BytesCompositeProperties {
    bytes: BytesComposite,
    step: BytesCompositeIteratorStep,
}

impl Iterator for BytesCompositeProperties {
    type Item = Object;

    fn next(&mut self) -> Option<Self::Item> {
        match self.step {
            BytesCompositeIteratorStep::YieldItem => {
                self.step = BytesCompositeIteratorStep::YieldRest;

                Some(Object::Construction(Construction::new(
                    Atom::LIST_ITEM.into(),
                    self.bytes.list_item_as_object(),
                )))
            }
            BytesCompositeIteratorStep::YieldRest => {
                self.step = BytesCompositeIteratorStep::Stop;

                Some(Object::Construction(Construction::new(
                    Atom::LIST_TAIL.into(),
                    self.bytes.list_tail_as_object(),
                )))
            }
            BytesCompositeIteratorStep::Stop => None,
        }
    }
}
