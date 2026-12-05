mod any_composite;
mod byte;
mod bytes;
mod character;
mod integer;
mod one_construction;
mod set;

#[cfg(test)]
mod tests;
mod text;

pub use any_composite::*;
pub use byte::*;
pub use bytes::*;
pub use character::*;
pub use integer::*;
pub use one_construction::*;
pub use set::*;
pub use text::*;

use std::{
    fmt::{Debug, Write as _},
    mem,
};

use crate::model::{Atom, Construction, Object};

use self::set::contains_member;

/// A helper trait.
pub trait CompositeApi: IntoIterator<Item = Object> + Sized + Debug + Clone + Ord
where
    Self::IntoIter: Clone,
{
    /// The number of objects in this composite.
    fn size(&self) -> u64;

    fn has(&self, object: &Object) -> bool;

    /// Returns `true` iff this composite has `item` as a set item, i.e. iff it
    /// has the member `contains ·· item`.
    fn has_item(&self, item: &Object) -> bool;

    /// The number of set items of this composite.
    ///
    /// Only members of the form `contains ·· %item%` contribute an item; all
    /// other members are ignored, as the set model is open.
    fn item_count(&self) -> u64;

    #[doc(alias = "into_iter")]
    fn properties(self) -> Self::IntoIter {
        self.into_iter()
    }
}

pub trait CompositeSpecialization:
    CompositeApi + IntoIterator<Item = Object> + Sized + Debug + Clone + Ord
where
    Self::IntoIter: Clone,
{
    fn specialize_from(objects: &[Object]) -> Option<Self>;
}

/// A composite of objects. Contains specializations for certain composites
/// which are represented optimally in memory.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Composite {
    Integer(IntegerComposite),
    Character(CharacterComposite),
    Byte(ByteComposite),
    Bytes(BytesComposite),
    OneConstruction(OneConstructionComposite),
    Text(TextComposite),
    Set(SetComposite),
    Any(AnyComposite),
}

impl CompositeApi for Composite {
    fn size(&self) -> u64 {
        match self {
            Self::Integer(x) => x.size(),
            Self::Character(x) => x.size(),
            Self::Byte(x) => x.size(),
            Self::Bytes(x) => x.size(),
            Self::OneConstruction(x) => x.size(),
            Self::Any(x) => x.size(),
            Self::Text(x) => x.size(),
            Self::Set(x) => x.size(),
        }
    }

    fn has(&self, object: &Object) -> bool {
        match self {
            Self::Integer(x) => x.has(object),
            Self::Character(x) => x.has(object),
            Self::Byte(x) => x.has(object),
            Self::Bytes(x) => x.has(object),
            Self::OneConstruction(x) => x.has(object),
            Self::Any(x) => x.has(object),
            Self::Text(x) => x.has(object),
            Self::Set(x) => x.has(object),
        }
    }

    fn has_item(&self, item: &Object) -> bool {
        match self {
            Self::Integer(x) => x.has_item(item),
            Self::Character(x) => x.has_item(item),
            Self::Byte(x) => x.has_item(item),
            Self::Bytes(x) => x.has_item(item),
            Self::OneConstruction(x) => x.has_item(item),
            Self::Any(x) => x.has_item(item),
            Self::Text(x) => x.has_item(item),
            Self::Set(x) => x.has_item(item),
        }
    }

    fn item_count(&self) -> u64 {
        match self {
            Self::Integer(x) => x.item_count(),
            Self::Character(x) => x.item_count(),
            Self::Byte(x) => x.item_count(),
            Self::Bytes(x) => x.item_count(),
            Self::OneConstruction(x) => x.item_count(),
            Self::Any(x) => x.item_count(),
            Self::Text(x) => x.item_count(),
            Self::Set(x) => x.item_count(),
        }
    }
}

impl Composite {
    /// Returns the empty [`Composite`].
    #[must_use]
    pub fn empty() -> Self {
        Self::from([])
    }

    /// Creates a composite that is the set with the given `items`, as defined
    /// in chapter 5 of the common models.
    ///
    /// Every item becomes a `contains ·· %item%` member (see [`SetComposite`]),
    /// so the result has set semantics regardless of which specialization
    /// represents it. The items are cloned; use
    /// [`Self::from_set_items_array`] to move them instead.
    #[must_use]
    pub fn from_set_items(items: &[Object]) -> Self {
        let mut items = items.to_vec();

        items.sort_unstable();
        items.dedup();

        let size = items.len();

        Self::from_sorted_set_items(items, size)
    }

    /// Creates a composite that is the set with the given `items`, moving them.
    ///
    /// This is the moving counterpart of [`Self::from_set_items`] for a number
    /// of items that is known at compile time.
    #[must_use]
    pub fn from_set_items_array<const N: usize>(mut items: [Object; N]) -> Self {
        items.sort_unstable();

        let size = items.partition_dedup().0.len();

        Self::from_sorted_set_items(items.into_iter().take(size), size)
    }

    /// Creates the canonical composite for `size` sorted and deduplicated set
    /// items.
    ///
    /// This specializes directly instead of building intermediate `contains`
    /// constructions and running the general specialization chain.
    fn from_sorted_set_items(items: impl IntoIterator<Item = Object>, size: usize) -> Self {
        match size {
            0 => Self::empty(),
            1 => Self::OneConstruction(OneConstructionComposite::new(contains_member(
                items
                    .into_iter()
                    .next()
                    .expect("the set has exactly one item"),
            ))),
            _ => Self::Set(SetComposite::from_sorted_items(items)),
        }
    }

    /// Iterates over the set items of this composite.
    #[must_use]
    pub fn items(&self) -> CompositeItems {
        self.clone().into_items()
    }

    /// Consumes the composite and iterates over its set items.
    #[must_use]
    pub fn into_items(self) -> CompositeItems {
        CompositeItems::new(self)
    }

    /// Tries to create a new [`Composite`] primitive specialization variant from the given list of objects.
    /// If no specialization matches, then this function returns [`None`].
    fn try_new_primitive_specialization(objects: &[Object]) -> Option<Self> {
        IntegerComposite::specialize_from(objects)
            .map(Self::Integer)
            .or_else(|| CharacterComposite::specialize_from(objects).map(Self::Character))
            .or_else(|| ByteComposite::specialize_from(objects).map(Self::Byte))
    }

    /// Creates a composite from objects that are already sorted and deduplicated.
    #[must_use]
    fn from_sorted(objects: &mut [Object]) -> Self {
        debug_assert!(
            objects.windows(2).all(|pair| pair[0] < pair[1]),
            "the properties must be sorted and deduplicated"
        );

        if let Some(composite) = Self::try_new_primitive_specialization(objects) {
            return composite;
        }

        if let Some(composite) = TextComposite::specialize_from(objects) {
            return Self::Text(composite);
        }

        if let Some(composite) = BytesComposite::specialize_from(objects) {
            return Self::Bytes(composite);
        }

        if let Some(composite) = OneConstructionComposite::specialize_from_moving(objects) {
            return Self::OneConstruction(composite);
        }

        if let Some(composite) = SetComposite::specialize_from(objects) {
            return Self::Set(composite);
        }

        Self::Any(AnyComposite::from_sorted(objects.iter_mut().map(mem::take)))
    }

    #[must_use]
    pub fn add_object(self, object: Object) -> Self {
        if self.has(&object) {
            return self;
        }

        let mut properties = self.into_iter().collect::<Vec<_>>();

        if let Err(index) = properties.binary_search(&object) {
            properties.insert(index, object);
        }

        Self::from_sorted(properties.as_mut_slice())
    }

    #[must_use]
    pub fn remove_object(self, object: &Object) -> Self {
        if !self.has(object) {
            return self;
        }

        let mut properties = self.into_iter().collect::<Vec<_>>();

        if let Some(index) = properties.iter().position(|property| property == object) {
            properties.remove(index);
        }

        Self::from_sorted(properties.as_mut_slice())
    }
}

impl<const N: usize> From<[Object; N]> for Composite {
    fn from(mut objects: [Object; N]) -> Self {
        Self::from(objects.as_mut_slice())
    }
}

impl From<&str> for Composite {
    /// Creates the text composite for `text`.
    ///
    /// The empty string is the empty composite, because empty text is the
    /// empty list.
    fn from(text: &str) -> Self {
        TextComposite::new(text.into()).map_or_else(Self::empty, Self::Text)
    }
}

impl From<&[u8]> for Composite {
    /// Creates the bytes composite for `bytes`.
    ///
    /// An empty byte string is the empty composite, because empty bytes are the
    /// empty list.
    fn from(bytes: &[u8]) -> Self {
        BytesComposite::new(bytes).map_or_else(Self::empty, Self::Bytes)
    }
}

impl<'a> From<&'a mut [Object]> for Composite {
    fn from(objects: &'a mut [Object]) -> Self {
        objects.sort_unstable();

        let (unique, _) = objects.partition_dedup();

        Self::from_sorted(unique)
    }
}

impl Debug for Composite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Integer(x) => Debug::fmt(x, f),
            Self::Any(x) => Debug::fmt(x, f),
            Self::Character(x) => Debug::fmt(x, f),
            Self::Byte(x) => Debug::fmt(x, f),
            Self::Bytes(x) => Debug::fmt(x, f),
            Self::OneConstruction(x) => Debug::fmt(x, f),
            Self::Text(x) => Debug::fmt(x, f),
            Self::Set(x) => Debug::fmt(x, f),
        }
    }
}

/// Writes `objects` using the composite syntax from the object model
/// documentation: `⟨a, b, c⟩`.
pub(super) fn fmt_composite<I>(f: &mut std::fmt::Formatter<'_>, objects: I) -> std::fmt::Result
where
    I: IntoIterator,
    I::Item: Debug,
{
    fmt_delimited(f, '⟨', '⟩', objects)
}

/// Writes `objects` between `open` and `close`, using one line normally and
/// one indented entry per line in alternate mode (`{:#?}`).
pub(super) fn fmt_delimited<I>(
    f: &mut std::fmt::Formatter<'_>,
    open: char,
    close: char,
    objects: I,
) -> std::fmt::Result
where
    I: IntoIterator,
    I::Item: Debug,
{
    f.write_char(open)?;

    let mut objects = objects.into_iter();

    if f.alternate() {
        let mut is_first = true;

        for object in objects {
            if is_first {
                f.write_char('\n')?;
                is_first = false;
            }

            fmt_indented(f, &format!("{object:#?}"))?;
            f.write_str(",\n")?;
        }
    } else if let Some(object) = objects.next() {
        Debug::fmt(&object, f)?;

        for object in objects {
            f.write_str(", ")?;
            Debug::fmt(&object, f)?;
        }
    }

    f.write_char(close)
}

/// Writes each line of `value` prefixed with the indentation used by the
/// standard debug builders.
fn fmt_indented(f: &mut std::fmt::Formatter<'_>, value: &str) -> std::fmt::Result {
    let mut lines = value.split('\n');

    if let Some(line) = lines.next() {
        f.write_str("    ")?;
        f.write_str(line)?;

        for line in lines {
            f.write_str("\n    ")?;
            f.write_str(line)?;
        }
    }

    Ok(())
}

impl IntoIterator for Composite {
    type Item = Object;
    type IntoIter = CompositeProperties;

    fn into_iter(self) -> Self::IntoIter {
        match self {
            Self::Integer(x) => CompositeProperties::Integer(x.into_iter()),
            Self::Any(x) => CompositeProperties::Any(x.into_iter()),
            Self::Character(x) => CompositeProperties::Character(x.into_iter()),
            Self::Byte(x) => CompositeProperties::Byte(x.into_iter()),
            Self::Bytes(x) => CompositeProperties::Bytes(x.into_iter()),
            Self::OneConstruction(x) => CompositeProperties::OneConstruction(x.into_iter()),
            Self::Text(x) => CompositeProperties::Text(x.into_iter()),
            Self::Set(x) => CompositeProperties::Set(x.into_iter()),
        }
    }
}

/// An iterator over the properties of a composite object.
#[derive(Clone)]
pub enum CompositeProperties {
    Integer(IntegerCompositeProperties),
    Character(CharacterCompositeProperties),
    Byte(ByteCompositeProperties),
    Bytes(BytesCompositeProperties),
    OneConstruction(OneConstructionCompositeProperties),
    Any(AnyCompositeProperties),
    Text(TextCompositeProperties),
    Set(SetCompositeProperties),
}

impl Iterator for CompositeProperties {
    type Item = Object;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Character(x) => x.next(),
            Self::Integer(x) => x.next(),
            Self::Any(x) => x.next(),
            Self::Byte(x) => x.next(),
            Self::Bytes(x) => x.next(),
            Self::OneConstruction(x) => x.next(),
            Self::Text(x) => x.next(),
            Self::Set(x) => x.next(),
        }
    }
}

/// Iterates the set items of a composite.
///
/// A member contributes an item iff it is a construction `contains ·· %item%`.
/// The other members of an open set are skipped.
#[derive(Clone)]
pub struct CompositeItems {
    members: CompositeProperties,
}

impl CompositeItems {
    fn new(composite: Composite) -> Self {
        Self {
            members: composite.into_iter(),
        }
    }
}

impl Iterator for CompositeItems {
    type Item = Object;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            match self.members.next()? {
                Object::Construction(Construction { constructor, value })
                    if matches!(&*constructor, Object::Atom(Atom::CONTAINS)) =>
                {
                    return Some(*value);
                }
                _ => {}
            }
        }
    }
}
