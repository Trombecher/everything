use crate::{
    base::BASE,
    compute::*,
    knowledge::{Knowledge, Statement},
    model::{Atom, ByteComposite, CharacterComposite, Composite, Construction, Object},
};

use super::common::*;

fn list_length(object: Object) -> Object {
    evaluate(&Node::ListLength(Node::Literal(object).into()), &BASE).into_object(&BASE)
}

fn list_length_in(object: Object, knowledge: &Knowledge) -> Object {
    evaluate(&Node::ListLength(Node::Literal(object).into()), knowledge).into_object(knowledge)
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

#[test]
fn empty_composite_is_the_empty_list() {
    assert_eq!(list_length(Composite::empty().into()), integer(0));
}

#[test]
fn a_composite_containing_an_empty_composite_is_the_empty_list() {
    let object = open_list([Composite::empty().into()]);

    assert_eq!(list_length(object), integer(0));
}

#[test]
fn objects_without_list_properties_are_empty_lists() {
    for object in [
        Object::Atom(Atom::ZERO),
        Atom::UNDEFINED.into(),
        integer(1),
        character('a'),
        byte(0xA5),
        open_list([Atom::TRUE.into()]),
        set_of([Atom::ZERO.into()]),
    ] {
        assert_eq!(list_length(object), integer(0));
    }
}

#[test]
fn text_counts_characters() {
    for (text, length) in [("a", 1), ("hello", 5), ("🦀", 1), ("a🦀b", 3)] {
        assert_eq!(list_length(Composite::from(text).into()), integer(length));
    }
}

#[test]
fn bytes_count_bytes() {
    let bytes: Object = Composite::from(&[0x00_u8, 0xA5, 0xFF][..]).into();

    assert_eq!(list_length(bytes), integer(3));
}

#[test]
fn lists_of_arbitrary_elements_are_counted() {
    let object = list(
        integer(1),
        list(
            character('a'),
            list(Atom::TRUE.into(), Composite::empty().into()),
        ),
    );

    assert_eq!(list_length(object), integer(3));
}

#[test]
fn open_lists_with_additional_properties_are_counted() {
    let object = open_list([
        Construction::new(Atom::LIST_ITEM.into(), Atom::ZERO.into()).into(),
        Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
        Atom::TRUE.into(),
    ]);

    assert_eq!(list_length(object), integer(1));
}

#[test]
fn atom_defined_lists_are_counted() {
    let first = Atom(10_001);
    let second = Atom(10_002);
    let mut knowledge = BASE.clone();

    knowledge.add_statement(Statement {
        atom: first,
        object: Construction::new(Atom::LIST_ITEM.into(), Atom::ZERO.into()).into(),
    });
    knowledge.add_statement(Statement {
        atom: first,
        object: Construction::new(Atom::LIST_TAIL.into(), Object::Atom(second)).into(),
    });
    knowledge.add_statement(Statement {
        atom: second,
        object: Construction::new(Atom::LIST_ITEM.into(), Atom::TRUE.into()).into(),
    });
    knowledge.add_statement(Statement {
        atom: second,
        object: Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
    });

    assert_eq!(list_length_in(Object::Atom(first), &knowledge), integer(2));
}

#[test]
fn malformed_lists_are_undefined() {
    for object in [
        // The tail is a construction, which is not a list.
        list(
            integer(1),
            Construction::new(Atom::TRUE.into(), integer(2)).into(),
        ),
        // The list has two items.
        open_list([
            Construction::new(Atom::LIST_ITEM.into(), Atom::ZERO.into()).into(),
            Construction::new(Atom::LIST_ITEM.into(), Atom::TRUE.into()).into(),
            Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
        ]),
        // The list has two tails.
        open_list([
            Construction::new(Atom::LIST_ITEM.into(), Atom::ZERO.into()).into(),
            Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
            Construction::new(
                Atom::LIST_TAIL.into(),
                list(Atom::ZERO.into(), Composite::empty().into()),
            )
            .into(),
        ]),
        // The list has no item.
        open_list([Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into()]),
        // The list has no tail.
        open_list([Construction::new(Atom::LIST_ITEM.into(), Atom::ZERO.into()).into()]),
    ] {
        assert_eq!(list_length(object), Atom::UNDEFINED.into());
    }
}

#[test]
fn constructions_are_undefined() {
    // A construction is never a list.
    let object = Construction::new(Atom::LIST_ITEM.into(), character('a')).into();

    assert_eq!(list_length(object), Atom::UNDEFINED.into());
}

#[test]
fn deferred_sets_are_empty_lists() {
    let empty = Node::SetUnion {
        first: Node::Literal(Composite::empty().into()).into(),
        second: Node::Literal(Composite::empty().into()).into(),
    };

    assert_eq!(
        evaluate(&Node::ListLength(empty.into()), &BASE).into_object(&BASE),
        integer(0)
    );

    let non_empty = Node::SetUnion {
        first: Node::Literal(Composite::empty().into()).into(),
        second: Node::Literal(set_of([Atom::ZERO.into()])).into(),
    };

    // A deferred set materialises to a set composite without list properties,
    // so it is the empty list even if it has set items.
    assert_eq!(
        evaluate(&Node::ListLength(non_empty.into()), &BASE).into_object(&BASE),
        integer(0)
    );
}

#[test]
fn function_values_are_checked_through_their_object_form() {
    // An ordinary function object has no list properties and is therefore the
    // empty list.
    assert_eq!(
        evaluate(&Node::ListLength(identity_function().into()), &BASE).into_object(&BASE),
        integer(0)
    );

    let function_object: Object = Composite::from([
        Construction::new(
            Atom::NODE_FUNCTION.into(),
            Node::Literal(Atom::TRUE.into()).into_object(),
        )
        .into(),
        Construction::new(Atom::LIST_ITEM.into(), Atom::ZERO.into()).into(),
        Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
    ])
    .into();
    let function = Node::new(&function_object, &BASE).expect("the object is a function node");

    assert_eq!(
        evaluate(&Node::ListLength(function.into()), &BASE).into_object(&BASE),
        integer(1)
    );
}

#[test]
fn the_child_is_captured_inside_a_function() {
    let function = Node::function(Node::ListLength(Node::Parameter { depth: 0 }.into()));
    let call = Node::Call {
        callee: function.into(),
        with: Node::Literal(Composite::from("abc").into()).into(),
    };

    assert_eq!(evaluate(&call, &BASE).into_object(&BASE), integer(3));
}
