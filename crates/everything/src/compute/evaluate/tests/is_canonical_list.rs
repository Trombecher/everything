use crate::{
    base::BASE,
    knowledge::{Knowledge, Statement},
    model::{Atom, ByteComposite, CharacterComposite, Composite, Construction, Object},
};

use super::common::*;
use crate::compute::*;

fn is_canonical_list(object: Object) -> Object {
    evaluate(&Node::IsCanonicalList(Node::Literal(object).into()), &BASE).into_object(&BASE)
}

fn is_canonical_list_in(object: Object, knowledge: &Knowledge) -> Object {
    evaluate(
        &Node::IsCanonicalList(Node::Literal(object).into()),
        knowledge,
    )
    .into_object(knowledge)
}

fn character(character: char) -> Object {
    Composite::Character(CharacterComposite {
        representing: character,
    })
    .into()
}

fn byte(byte: u8) -> Object {
    Composite::Byte(ByteComposite(byte)).into()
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

fn empty_list() -> Object {
    Composite::empty().into()
}

#[test]
fn canonical_text_bytes_and_empty_are_canonical_lists() {
    for object in [
        empty_list(),
        Composite::from("a").into(),
        Composite::from("hello").into(),
        Composite::from("🦀").into(),
        Composite::from([0x00].as_slice()).into(),
        Composite::from([0xA5, 0x00, 0xFF].as_slice()).into(),
    ] {
        assert_eq!(is_canonical_list(object), Atom::TRUE.into());
    }
}

#[test]
fn the_list_item_is_not_constrained() {
    for item in [
        integer(1),
        Atom::ZERO.into(),
        character('a'),
        byte(0xA5),
        Construction::new(Atom::CONTAINS.into(), integer(1)).into(),
        Composite::from("item").into(),
    ] {
        assert_eq!(
            is_canonical_list(list(item, empty_list())),
            Atom::TRUE.into()
        );
    }
}

#[test]
fn nested_canonical_lists_are_canonical() {
    let tail = list(integer(2), list(integer(3), empty_list()));

    assert_eq!(is_canonical_list(list(integer(1), tail)), Atom::TRUE.into());
}

#[test]
fn a_canonical_text_or_bytes_tail_is_canonical() {
    assert_eq!(
        is_canonical_list(list(integer(1), Composite::from("bc").into())),
        Atom::TRUE.into()
    );
    assert_eq!(
        is_canonical_list(list(
            integer(1),
            Composite::from([0x00, 0xFF].as_slice()).into()
        )),
        Atom::TRUE.into()
    );
}

#[test]
fn additional_properties_are_not_canonical() {
    let object = open_list([
        Construction::new(Atom::LIST_ITEM.into(), integer(1)).into(),
        Construction::new(Atom::LIST_TAIL.into(), empty_list()).into(),
        Atom::TRUE.into(),
    ]);

    assert_eq!(is_canonical_list(object), Atom::FALSE.into());
}

#[test]
fn a_non_list_member_is_not_canonical() {
    for member in [
        Atom::TRUE.into(),
        Construction::new(Atom::CONTAINS.into(), integer(1)).into(),
        Composite::from("text").into(),
    ] {
        let object = open_list([
            Construction::new(Atom::LIST_ITEM.into(), integer(1)).into(),
            Construction::new(Atom::LIST_TAIL.into(), empty_list()).into(),
            member,
        ]);

        assert_eq!(is_canonical_list(object), Atom::FALSE.into());
    }
}

#[test]
fn missing_properties_are_not_canonical() {
    for object in [
        // No item.
        open_list([Construction::new(Atom::LIST_TAIL.into(), empty_list()).into()]),
        // No tail.
        open_list([Construction::new(Atom::LIST_ITEM.into(), integer(1)).into()]),
    ] {
        assert_eq!(is_canonical_list(object), Atom::FALSE.into());
    }
}

#[test]
fn duplicate_properties_are_not_canonical() {
    for object in [
        open_list([
            Construction::new(Atom::LIST_ITEM.into(), integer(1)).into(),
            Construction::new(Atom::LIST_ITEM.into(), integer(2)).into(),
            Construction::new(Atom::LIST_TAIL.into(), empty_list()).into(),
        ]),
        open_list([
            Construction::new(Atom::LIST_ITEM.into(), integer(1)).into(),
            Construction::new(Atom::LIST_TAIL.into(), empty_list()).into(),
            Construction::new(Atom::LIST_TAIL.into(), Composite::from("b").into()).into(),
        ]),
    ] {
        assert_eq!(is_canonical_list(object), Atom::FALSE.into());
    }
}

#[test]
fn a_non_canonical_tail_is_not_canonical() {
    for tail in [
        integer(1),
        Atom::ZERO.into(),
        open_list([
            Construction::new(Atom::LIST_ITEM.into(), integer(1)).into(),
            Construction::new(Atom::LIST_TAIL.into(), empty_list()).into(),
            Atom::TRUE.into(),
        ]),
    ] {
        assert_eq!(
            is_canonical_list(list(integer(1), tail)),
            Atom::FALSE.into()
        );
    }
}

#[test]
fn atoms_with_list_properties_are_not_canonical() {
    let atom = Atom(10_001);
    let mut knowledge = BASE.clone();

    knowledge.add_statement(Statement {
        atom,
        object: Construction::new(Atom::LIST_ITEM.into(), integer(1)).into(),
    });
    knowledge.add_statement(Statement {
        atom,
        object: Construction::new(Atom::LIST_TAIL.into(), empty_list()).into(),
    });

    assert_eq!(
        is_canonical_list_in(Object::Atom(atom), &knowledge),
        Atom::FALSE.into()
    );
}

#[test]
fn other_values_are_not_canonical_lists() {
    for object in [
        Atom::ZERO.into(),
        Atom::UNDEFINED.into(),
        integer(1),
        Composite::Character(CharacterComposite { representing: 'A' }).into(),
        byte(0xA5),
        Construction::new(Atom::LIST_ITEM.into(), integer(1)).into(),
    ] {
        assert_eq!(is_canonical_list(object), Atom::FALSE.into());
    }
}

#[test]
fn function_values_are_checked_through_their_object_form() {
    assert_eq!(
        evaluate(&Node::IsCanonicalList(identity_function().into()), &BASE).into_object(&BASE),
        Atom::FALSE.into()
    );
}

#[test]
fn deferred_sets_are_canonical_lists_iff_they_are_empty() {
    let empty = Node::SetUnion {
        first: Node::Literal(empty_list()).into(),
        second: Node::Literal(empty_list()).into(),
    };

    assert_eq!(
        evaluate(&Node::IsCanonicalList(empty.into()), &BASE).into_object(&BASE),
        Atom::TRUE.into()
    );

    let non_empty = Node::SetUnion {
        first: Node::Literal(empty_list()).into(),
        second: Node::Literal(set_of([Atom::ZERO.into()])).into(),
    };

    assert_eq!(
        evaluate(&Node::IsCanonicalList(non_empty.into()), &BASE).into_object(&BASE),
        Atom::FALSE.into()
    );
}
