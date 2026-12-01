use crate::{
    base::BASE,
    model::{Atom, Construction, Object},
};

use super::common::*;
use crate::compute::*;

fn construct(constructor: Node, value: Node) -> Object {
    evaluate(
        &Node::NewConstruction {
            constructor: constructor.into(),
            value: value.into(),
        },
        &BASE,
    )
    .into_object(&BASE)
}

#[test]
fn new_construction() {
    assert_eq!(
        construct(
            Node::Literal(Atom::ATOM.into()),
            Node::Literal(Atom(2).into())
        ),
        Construction::new(Atom::ATOM.into(), Atom(2).into()).into()
    );
}

#[test]
fn children_are_evaluated() {
    let constructor = Node::ConstructionConstructor {
        construction: Node::Literal(
            Construction::new(Atom::ATOM.into(), Atom::VALUE.into()).into(),
        )
        .into(),
    };
    let value = Node::Add {
        first: Node::Literal(integer(2)).into(),
        second: Node::Literal(integer(3)).into(),
    };

    assert_eq!(
        construct(constructor, value),
        Construction::new(Atom::ATOM.into(), integer(5)).into()
    );
}

#[test]
fn nested_constructions() {
    let inner = Node::NewConstruction {
        constructor: Node::Literal(Atom::VALUE.into()).into(),
        value: Node::Literal(Atom(2).into()).into(),
    };

    assert_eq!(
        construct(Node::Literal(Atom::ATOM.into()), inner),
        Construction::new(
            Atom::ATOM.into(),
            Construction::new(Atom::VALUE.into(), Atom(2).into()).into()
        )
        .into()
    );
}

#[test]
fn undefined_is_not_special() {
    assert_eq!(
        construct(
            Node::Literal(Atom::ATOM.into()),
            Node::Literal(Atom::UNDEFINED.into()),
        ),
        Construction::new(Atom::ATOM.into(), Atom::UNDEFINED.into()).into()
    );
    assert_eq!(
        construct(
            Node::Literal(Atom::NODE_LITERAL.into()),
            Node::Literal(Atom::UNDEFINED.into()),
        ),
        Construction::new(Atom::NODE_LITERAL.into(), Atom::UNDEFINED.into()).into()
    );
}

#[test]
fn deferred_children_are_materialized() {
    let union = Node::SetUnion {
        first: Node::Literal(set_of([integer(1)])).into(),
        second: Node::Literal(set_of([integer(2)])).into(),
    };

    assert_eq!(
        construct(Node::Literal(Atom::ATOM.into()), union),
        Construction::new(Atom::ATOM.into(), set_of([integer(1), integer(2)])).into()
    );
}

#[test]
fn invalid_new_construction_returns_invalid_object() {
    assert_eq!(
        construct(Node::Literal(Atom(1).into()), Node::Literal(Atom(2).into())),
        Atom::INVALID_OBJECT.into()
    );
}

#[test]
fn new_construction_with_an_invalid_value_returns_invalid_object() {
    let invalid_value: Object = Construction::new(Atom(1).into(), Atom(2).into()).into();

    assert_eq!(
        construct(
            Node::Literal(Atom::ATOM.into()),
            Node::Literal(invalid_value)
        ),
        Atom::INVALID_OBJECT.into()
    );
}
