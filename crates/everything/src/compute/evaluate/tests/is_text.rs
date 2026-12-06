use crate::{
    base::BASE,
    knowledge::{Knowledge, Statement},
    model::{Atom, ByteComposite, CharacterComposite, Composite, Construction, Object},
};

use super::common::*;
use crate::compute::*;

fn is_text(object: Object) -> Object {
    evaluate(&Node::IsText(Node::Literal(object).into()), &BASE).into_object(&BASE)
}

fn is_text_in(object: Object, knowledge: &Knowledge) -> Object {
    evaluate(&Node::IsText(Node::Literal(object).into()), knowledge).into_object(knowledge)
}

fn character(character: char) -> Object {
    Composite::Character(CharacterComposite {
        representing: character,
    })
    .into()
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
fn canonical_text_is_text() {
    for object in [
        Composite::empty().into(),
        Composite::from("a").into(),
        Composite::from("hello").into(),
        Composite::from("🦀").into(),
    ] {
        assert_eq!(is_text(object), Atom::TRUE.into());
    }
}

#[test]
fn objects_without_list_properties_are_text() {
    for object in [
        Atom::ZERO.into(),
        Atom::UNDEFINED.into(),
        integer(1),
        Composite::Character(CharacterComposite { representing: 'A' }).into(),
        Composite::Byte(ByteComposite(0xA5)).into(),
        open_list([Composite::empty().into()]),
        set_of([Atom::ZERO.into()]),
    ] {
        assert_eq!(is_text(object), Atom::TRUE.into());
    }
}

#[test]
fn open_text_with_additional_properties_is_text() {
    let object = open_list([
        Construction::new(Atom::LIST_ITEM.into(), character('a')).into(),
        Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
        Atom::TRUE.into(),
    ]);

    assert_eq!(is_text(object), Atom::TRUE.into());
}

#[test]
fn open_text_with_a_contains_property_is_text() {
    let object = open_list([
        Construction::new(Atom::LIST_ITEM.into(), character('a')).into(),
        Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
        Construction::new(Atom::CONTAINS.into(), Atom::ZERO.into()).into(),
    ]);

    assert_eq!(is_text(object), Atom::TRUE.into());
}

#[test]
fn nested_open_text_is_text() {
    let tail = open_list([
        Construction::new(Atom::LIST_ITEM.into(), character('b')).into(),
        Construction::new(Atom::LIST_TAIL.into(), Composite::from("c").into()).into(),
        Atom::FALSE.into(),
    ]);

    let object = open_list([
        Construction::new(Atom::LIST_ITEM.into(), character('a')).into(),
        Construction::new(Atom::LIST_TAIL.into(), tail).into(),
        Atom::TRUE.into(),
    ]);

    assert_eq!(is_text(object), Atom::TRUE.into());
}

#[test]
fn text_with_a_canonical_text_tail_is_text() {
    assert_eq!(
        is_text(list(character('a'), Composite::from("bc").into())),
        Atom::TRUE.into()
    );
}

#[test]
fn atoms_with_list_properties_are_text() {
    let atom = Atom(10_001);
    let mut knowledge = BASE.clone();

    knowledge.add_statement(Statement {
        atom,
        object: Construction::new(Atom::LIST_ITEM.into(), character('a')).into(),
    });
    knowledge.add_statement(Statement {
        atom,
        object: Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
    });

    assert_eq!(
        is_text_in(Object::Atom(atom), &knowledge),
        Atom::TRUE.into()
    );
}

#[test]
fn invalid_list_shapes_are_not_text() {
    for object in [
        // The item is not a character.
        list(integer(97), Composite::empty().into()),
        // The tail is a construction, which is not text.
        list(
            character('a'),
            Construction::new(Atom::TRUE.into(), integer(1)).into(),
        ),
        // The list has two items.
        open_list([
            Construction::new(Atom::LIST_ITEM.into(), character('a')).into(),
            Construction::new(Atom::LIST_ITEM.into(), character('b')).into(),
            Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
        ]),
        // The list has two tails.
        open_list([
            Construction::new(Atom::LIST_ITEM.into(), character('a')).into(),
            Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
            Construction::new(Atom::LIST_TAIL.into(), Composite::from("b").into()).into(),
        ]),
        // The list has no tail.
        open_list([
            Construction::new(Atom::LIST_ITEM.into(), character('a')).into(),
            Atom::TRUE.into(),
        ]),
        // The list has no item.
        open_list([
            Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
            Atom::TRUE.into(),
        ]),
    ] {
        assert_eq!(is_text(object), Atom::FALSE.into());
    }
}

#[test]
fn constructions_are_not_text() {
    let object = Construction::new(Atom::LIST_ITEM.into(), character('a')).into();

    assert_eq!(is_text(object), Atom::FALSE.into());
}

#[test]
fn function_values_are_checked_through_their_object_form() {
    // An ordinary function object has no list properties, so it is empty text.
    assert_eq!(
        evaluate(&Node::IsText(identity_function().into()), &BASE).into_object(&BASE),
        Atom::TRUE.into()
    );

    let function_object: Object = Composite::from([
        Construction::new(
            Atom::NODE_FUNCTION.into(),
            Node::Literal(Atom::TRUE.into()).into_object(),
        )
        .into(),
        Construction::new(Atom::LIST_ITEM.into(), character('a')).into(),
        Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
    ])
    .into();

    let function = Node::new(&function_object, &BASE).expect("the object is a function node");

    assert_eq!(
        evaluate(&Node::IsText(function.into()), &BASE).into_object(&BASE),
        Atom::TRUE.into()
    );
}

#[test]
fn deferred_sets_are_text() {
    let empty = Node::SetUnion {
        first: Node::Literal(Composite::empty().into()).into(),
        second: Node::Literal(Composite::empty().into()).into(),
    };

    assert_eq!(
        evaluate(&Node::IsText(empty.into()), &BASE).into_object(&BASE),
        Atom::TRUE.into()
    );

    let non_empty = Node::SetUnion {
        first: Node::Literal(Composite::empty().into()).into(),
        second: Node::Literal(set_of([Atom::ZERO.into()])).into(),
    };

    // A deferred set materialises to a set composite without list properties,
    // so it is empty text even if it has set items.
    assert_eq!(
        evaluate(&Node::IsText(non_empty.into()), &BASE).into_object(&BASE),
        Atom::TRUE.into()
    );
}
