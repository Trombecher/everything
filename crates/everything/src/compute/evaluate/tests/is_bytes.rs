use crate::{
    base::BASE,
    knowledge::{Knowledge, Statement},
    model::{Atom, ByteComposite, CharacterComposite, Composite, Construction, Object},
};

use super::common::*;
use crate::compute::*;

fn is_bytes(object: Object) -> Object {
    evaluate(&Node::IsBytes(Node::Literal(object).into()), &BASE).into_object(&BASE)
}

fn is_bytes_in(object: Object, knowledge: &Knowledge) -> Object {
    evaluate(&Node::IsBytes(Node::Literal(object).into()), knowledge).into_object(knowledge)
}

fn byte(byte: u8) -> Object {
    Composite::Byte(ByteComposite(byte)).into()
}

fn bytes_object(bytes: &[u8]) -> Object {
    Composite::from(bytes).into()
}

fn list(item: Object, tail: Object) -> Object {
    Composite::from([
        Construction::new(Atom::LIST_ITEM.into(), item).into(),
        Construction::new(Atom::LIST_TAIL.into(), tail).into(),
    ])
    .into()
}

fn open_list(properties: impl IntoIterator<Item = Object>) -> Object {
    let mut properties = properties.into_iter().collect::<Vec<_>>();

    Composite::from(properties.as_mut_slice()).into()
}

#[test]
fn canonical_bytes_are_bytes() {
    for object in [
        Composite::empty().into(),
        bytes_object(&[0x00]),
        bytes_object(&[0xA5, 0x00, 0xFF]),
        bytes_object(&[0x42; 100]),
    ] {
        assert_eq!(is_bytes(object), Atom::TRUE.into());
    }
}

#[test]
fn objects_without_list_properties_are_bytes() {
    for object in [
        Atom::ZERO.into(),
        Atom::UNDEFINED.into(),
        integer(1),
        Composite::Character(CharacterComposite { representing: 'A' }).into(),
        byte(0xA5),
        open_list([Composite::empty().into()]),
        set_of([Atom::ZERO.into()]),
    ] {
        assert_eq!(is_bytes(object), Atom::TRUE.into());
    }
}

#[test]
fn open_bytes_with_additional_properties_are_bytes() {
    let object = open_list([
        Construction::new(Atom::LIST_ITEM.into(), byte(0xA5)).into(),
        Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
        Atom::TRUE.into(),
    ]);

    assert_eq!(is_bytes(object), Atom::TRUE.into());
}

#[test]
fn open_bytes_with_a_contains_property_are_bytes() {
    let object = open_list([
        Construction::new(Atom::LIST_ITEM.into(), byte(0xA5)).into(),
        Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
        Construction::new(Atom::CONTAINS.into(), Atom::ZERO.into()).into(),
    ]);

    assert_eq!(is_bytes(object), Atom::TRUE.into());
}

#[test]
fn nested_open_bytes_are_bytes() {
    let tail = open_list([
        Construction::new(Atom::LIST_ITEM.into(), byte(0x00)).into(),
        Construction::new(Atom::LIST_TAIL.into(), bytes_object(&[0xFF])).into(),
        Atom::FALSE.into(),
    ]);

    let object = open_list([
        Construction::new(Atom::LIST_ITEM.into(), byte(0xA5)).into(),
        Construction::new(Atom::LIST_TAIL.into(), tail).into(),
        Atom::TRUE.into(),
    ]);

    assert_eq!(is_bytes(object), Atom::TRUE.into());
}

#[test]
fn bytes_with_a_canonical_bytes_tail_are_bytes() {
    assert_eq!(
        is_bytes(list(byte(0xA5), bytes_object(&[0x00, 0xFF]))),
        Atom::TRUE.into()
    );
}

#[test]
fn atoms_with_list_properties_are_bytes() {
    let atom = Atom(10_001);
    let mut knowledge = BASE.clone();

    knowledge.add_statement(Statement {
        atom,
        object: Construction::new(Atom::LIST_ITEM.into(), byte(0xA5)).into(),
    });
    knowledge.add_statement(Statement {
        atom,
        object: Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
    });

    assert_eq!(
        is_bytes_in(Object::Atom(atom), &knowledge),
        Atom::TRUE.into()
    );
}

#[test]
fn invalid_list_shapes_are_not_bytes() {
    for object in [
        // The item is not a byte.
        list(integer(97), Composite::empty().into()),
        // The tail is a construction, which is not bytes.
        list(
            byte(0xA5),
            Construction::new(Atom::TRUE.into(), integer(1)).into(),
        ),
        // The list has two items.
        open_list([
            Construction::new(Atom::LIST_ITEM.into(), byte(0xA5)).into(),
            Construction::new(Atom::LIST_ITEM.into(), byte(0x00)).into(),
            Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
        ]),
        // The list has two tails.
        open_list([
            Construction::new(Atom::LIST_ITEM.into(), byte(0xA5)).into(),
            Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
            Construction::new(Atom::LIST_TAIL.into(), bytes_object(&[0x00])).into(),
        ]),
        // The list has no tail.
        open_list([
            Construction::new(Atom::LIST_ITEM.into(), byte(0xA5)).into(),
            Atom::TRUE.into(),
        ]),
        // The list has no item.
        open_list([
            Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
            Atom::TRUE.into(),
        ]),
    ] {
        assert_eq!(is_bytes(object), Atom::FALSE.into());
    }
}

#[test]
fn text_and_constructions_are_not_bytes() {
    for object in [
        // Text has list properties, and its item is a character, not a byte.
        Composite::from("a").into(),
        Construction::new(Atom::LIST_ITEM.into(), byte(0xA5)).into(),
    ] {
        assert_eq!(is_bytes(object), Atom::FALSE.into());
    }
}

#[test]
fn function_values_are_checked_through_their_object_form() {
    // An ordinary function object has no list properties, so it is empty bytes.
    assert_eq!(
        evaluate(&Node::IsBytes(identity_function().into()), &BASE).into_object(&BASE),
        Atom::TRUE.into()
    );

    let function_object: Object = Composite::from([
        Construction::new(
            Atom::NODE_FUNCTION.into(),
            Node::Literal(Atom::TRUE.into()).into_object(),
        )
        .into(),
        Construction::new(Atom::LIST_ITEM.into(), byte(0xA5)).into(),
        Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
    ])
    .into();

    let function = Node::new(&function_object, &BASE).expect("the object is a function node");

    assert_eq!(
        evaluate(&Node::IsBytes(function.into()), &BASE).into_object(&BASE),
        Atom::TRUE.into()
    );
}

#[test]
fn deferred_sets_are_bytes() {
    let empty = Node::SetUnion {
        first: Node::Literal(Composite::empty().into()).into(),
        second: Node::Literal(Composite::empty().into()).into(),
    };

    assert_eq!(
        evaluate(&Node::IsBytes(empty.into()), &BASE).into_object(&BASE),
        Atom::TRUE.into()
    );

    let non_empty = Node::SetUnion {
        first: Node::Literal(Composite::empty().into()).into(),
        second: Node::Literal(set_of([Atom::ZERO.into()])).into(),
    };

    // A deferred set materialises to a set composite without list properties,
    // so it is empty bytes even if it has set items.
    assert_eq!(
        evaluate(&Node::IsBytes(non_empty.into()), &BASE).into_object(&BASE),
        Atom::TRUE.into()
    );
}
