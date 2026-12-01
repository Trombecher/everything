use crate::{
    base::BASE,
    knowledge::{Knowledge, Statement},
    model::{Atom, Composite, Construction, Object},
};

use super::common::*;
use crate::compute::*;

const PROPERTY: Atom = Atom(1);

fn property(value: impl Into<Object>) -> Object {
    Construction::new(PROPERTY.into(), value.into()).into()
}

fn accept_everything() -> Object {
    Node::function(Node::function(Node::Literal(Atom::TRUE.into()))).into_object()
}

fn knowledge() -> Knowledge {
    let mut knowledge = BASE.clone();
    knowledge.add_statement(Statement {
        atom: PROPERTY,
        object: Construction::new(Atom::PROPERTY_CONSTRUCTOR.into(), accept_everything()).into(),
    });

    knowledge
}

fn composite_from_set(set: Node) -> Node {
    Node::CompositeFromSet(set.into())
}

fn evaluate_composite_from_set(set: Node) -> Object {
    let knowledge = knowledge();

    evaluate(&composite_from_set(set), &knowledge).into_object(&knowledge)
}

fn property_node(value: Node) -> Node {
    Node::NewConstruction {
        constructor: Node::Literal(PROPERTY.into()).into(),
        value: value.into(),
    }
}

#[test]
fn composite_from_set_builds_a_composite_from_items() {
    assert_eq!(
        evaluate_composite_from_set(Node::Literal(set_of([
            property(integer(1)),
            property(integer(2)),
        ]))),
        composite_of([property(integer(1)), property(integer(2))])
    );
}

#[test]
fn composite_from_set_of_the_empty_set_is_the_empty_composite() {
    assert_eq!(
        evaluate_composite_from_set(Node::Literal(Composite::empty().into())),
        Object::Composite(Composite::empty())
    );
}

#[test]
fn composite_from_set_rejects_a_construction() {
    let construction = Construction::new(Atom(1).into(), Atom(2).into());

    assert_eq!(
        evaluate_composite_from_set(Node::Literal(construction.into())),
        Atom::UNDEFINED.into()
    );
}

#[test]
fn undefined_items_become_members() {
    assert_eq!(
        evaluate_composite_from_set(Node::Literal(set_of([
            property(integer(1)),
            property(Atom::UNDEFINED),
        ]))),
        composite_of([property(integer(1)), property(Atom::UNDEFINED)])
    );
}

#[test]
fn duplicate_items_are_merged() {
    let items = [
        Node::Literal(property(integer(1))),
        property_node(Node::Add {
            first: Node::Literal(integer(0)).into(),
            second: Node::Literal(integer(1)).into(),
        }),
    ];

    assert_eq!(
        evaluate_composite_from_set(Node::NewSet {
            items: items.into_iter().map(Into::into).collect(),
        }),
        composite_of([property(integer(1))])
    );
}

#[test]
fn deferred_sets_are_materialized() {
    let union = Node::SetUnion {
        first: Node::Literal(set_of([property(integer(1))])).into(),
        second: Node::Literal(set_of([property(integer(2))])).into(),
    };

    assert_eq!(
        evaluate_composite_from_set(union),
        composite_of([property(integer(1)), property(integer(2))])
    );
}

#[test]
fn composite_from_set_of_properties_of_is_the_original_composite() {
    let contains = Construction::new(Atom::CONTAINS.into(), integer(2)).into();

    let composite = composite_of([property(integer(1)), contains, property(Atom(42))]);

    let node = composite_from_set(Node::PropertiesOf(Node::Literal(composite.clone()).into()));

    let knowledge = knowledge();

    assert_eq!(
        evaluate(&node, &knowledge).into_object(&knowledge),
        composite
    );
}

#[test]
fn properties_of_composite_from_set_is_the_original_set() {
    let set = set_of([property(integer(1)), property(Atom(42))]);

    let node = Node::PropertiesOf(composite_from_set(Node::Literal(set.clone())).into());

    let knowledge = knowledge();

    assert_eq!(evaluate(&node, &knowledge).into_object(&knowledge), set);
}

#[test]
fn composite_from_set_uses_the_items_of_an_atom() {
    let atom = Atom(4242);
    let item = property(integer(7));

    let mut knowledge = knowledge();
    knowledge.add_statement(Statement {
        atom,
        object: Construction::new(Atom::CONTAINS.into(), item.clone()).into(),
    });

    assert_eq!(
        evaluate(&composite_from_set(Node::Literal(atom.into())), &knowledge)
            .into_object(&knowledge),
        composite_of([item])
    );
}

#[test]
fn composite_from_set_of_a_deferred_properties_of_canonicalizes_the_set() {
    let deferred = Node::SetUnion {
        first: Node::Literal(set_of([property(integer(1))])).into(),
        second: Node::Literal(set_of([property(integer(2))])).into(),
    };

    // `properties_of` of a deferred set yields the `contains` constructions
    // that encode its items, so the reverse node rebuilds the canonical set.
    let node = composite_from_set(Node::PropertiesOf(deferred.into()));

    let knowledge = knowledge();

    assert_eq!(
        evaluate(&node, &knowledge).into_object(&knowledge),
        set_of([property(integer(1)), property(integer(2))])
    );
}

#[test]
fn the_result_is_not_a_canonical_set() {
    let knowledge = knowledge();
    let result = evaluate(
        &composite_from_set(Node::Literal(set_of([
            property(integer(1)),
            property(integer(2)),
        ]))),
        &knowledge,
    );

    assert_eq!(set(&result).item_count(&knowledge), 0);
    assert_eq!(
        result.into_object(&knowledge),
        composite_of([property(integer(1)), property(integer(2))])
    );
}

#[test]
fn composite_from_set_evaluates_in_the_evaluation_context() {
    let body = composite_from_set(Node::NewSet {
        items: [
            property_node(Node::Parameter { depth: 0 }),
            property_node(Node::Add {
                first: Node::Parameter { depth: 0 }.into(),
                second: Node::Literal(integer(1)).into(),
            }),
        ]
        .into_iter()
        .map(Into::into)
        .collect(),
    });

    let node = Node::Call {
        callee: Node::function(body).into(),
        with: Node::Literal(integer(5)).into(),
    };

    let knowledge = knowledge();

    assert_eq!(
        evaluate(&node, &knowledge).into_object(&knowledge),
        composite_of([property(integer(5)), property(integer(6))])
    );
}

#[test]
fn composite_from_set_captures_the_evaluation_context() {
    // `x |-> from_set({y |-> x})`; the inner function escapes the call and
    // must capture the parameter of the outer function.
    let escaped_function = Node::function(Node::Parameter { depth: 1 });

    let outer_function = Node::function(composite_from_set(Node::NewSet {
        items: [property_node(escaped_function)]
            .into_iter()
            .map(Into::into)
            .collect(),
    }));

    let node = Node::Call {
        callee: outer_function.into(),
        with: Node::Literal(integer(5)).into(),
    };

    let knowledge = knowledge();

    assert_eq!(
        evaluate(&node, &knowledge).into_object(&knowledge),
        composite_of([property(
            Node::function(Node::Literal(integer(5))).into_object()
        )])
    );
}

#[test]
fn invalid_composite_from_set_returns_invalid_object() {
    assert_eq!(
        evaluate_composite_from_set(Node::Literal(set_of([integer(1)]))),
        Atom::INVALID_OBJECT.into()
    );
}
