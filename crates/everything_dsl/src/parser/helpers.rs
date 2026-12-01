//! Constructors for the objects the parser produces.

use everything::{
    model::{Atom, Composite, Construction, Object},
    num_bigint::BigInt,
};

use crate::error::Position;

/// An object together with the position where its text started.
pub(super) type Spanned = (Position, Object);

pub(super) fn integer_object(value: BigInt) -> Object {
    Object::new_integer(value)
}

pub(super) fn text_object(text: &str) -> Object {
    Object::Composite(Composite::from(text))
}

pub(super) fn property(atom: Atom, value: Object) -> Object {
    Construction::new(atom.into(), value).into()
}

pub(super) fn composite(mut members: Vec<Object>) -> Object {
    Object::Composite(Composite::from(members.as_mut_slice()))
}

pub(super) fn unary_node(atom: Atom, value: Object) -> Object {
    composite(vec![property(atom, value)])
}

pub(super) fn empty_composite() -> Object {
    Object::Composite(Composite::empty())
}

pub(super) fn parameter_object(depth: u32) -> Object {
    unary_node(Atom::NODE_PARAMETER, integer_object(BigInt::from(depth)))
}

pub(super) fn function_object(body: Object, name: Option<String>) -> Object {
    let mut members = vec![property(Atom::NODE_FUNCTION, body)];

    if let Some(name) = name {
        members.push(property(Atom::PARAMETER_NAME, text_object(&name)));
    }

    composite(members)
}

pub(super) fn list_object(items: Vec<Object>) -> Object {
    let mut list = empty_composite();

    for item in items.into_iter().rev() {
        list = composite(vec![
            property(Atom::LIST_ITEM, item),
            property(Atom::LIST_TAIL, list),
        ]);
    }

    list
}
