use crate::{
    base::BASE,
    knowledge::{Knowledge, Statement},
    model::{Atom, Construction, Object},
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

fn new_composite(properties: impl IntoIterator<Item = Node>) -> Node {
    Node::NewComposite {
        properties: properties.into_iter().map(Into::into).collect(),
    }
}

fn evaluate_new_composite(properties: impl IntoIterator<Item = Node>) -> Object {
    let knowledge = knowledge();

    evaluate(&new_composite(properties), &knowledge).into_object(&knowledge)
}

fn property_node(value: Node) -> Node {
    Node::NewConstruction {
        constructor: Node::Literal(PROPERTY.into()).into(),
        value: value.into(),
    }
}

#[test]
fn new_composite_constructs_a_composite() {
    assert_eq!(
        evaluate_new_composite([
            Node::Literal(property(integer(1))),
            Node::Literal(property(integer(2))),
        ]),
        composite_of([property(integer(1)), property(integer(2))])
    );
}

#[test]
fn new_composite_with_a_single_property_is_still_a_composite() {
    assert_eq!(
        evaluate_new_composite([Node::Literal(property(integer(1)))]),
        composite_of([property(integer(1))])
    );
}

#[test]
fn children_are_evaluated() {
    let properties = [
        property_node(Node::Add {
            first: Node::Literal(integer(1)).into(),
            second: Node::Literal(integer(2)).into(),
        }),
        property_node(Node::Multiply {
            first: Node::Literal(integer(2)).into(),
            second: Node::Literal(integer(3)).into(),
        }),
    ];

    assert_eq!(
        evaluate_new_composite(properties),
        composite_of([property(integer(3)), property(integer(6))])
    );
}

#[test]
fn equal_results_are_merged() {
    let properties = [
        Node::Literal(property(integer(1))),
        property_node(Node::Add {
            first: Node::Literal(integer(0)).into(),
            second: Node::Literal(integer(1)).into(),
        }),
    ];

    assert_eq!(
        evaluate_new_composite(properties),
        composite_of([property(integer(1))])
    );
}

#[test]
fn nested_composites_are_properties() {
    // A composite is a non-constructed property if it carries a suitable
    // `non_constructed_property` constraint of its own.
    let inner = composite_of([
        property(integer(1)),
        property(integer(2)),
        Construction::new(
            Atom::NON_CONSTRUCTED_PROPERTY.into(),
            Node::function(Node::Literal(Atom::TRUE.into())).into_object(),
        )
        .into(),
    ]);

    assert_eq!(
        evaluate_new_composite([
            Node::Literal(inner.clone()),
            Node::Literal(property(integer(3))),
        ]),
        composite_of([inner, property(integer(3))])
    );
}

#[test]
fn deferred_children_are_materialized() {
    let union = Node::SetUnion {
        first: Node::Literal(set_of([property(integer(1))])).into(),
        second: Node::Literal(set_of([property(integer(2))])).into(),
    };

    assert_eq!(
        evaluate_new_composite([property_node(union), Node::Literal(property(integer(3)))]),
        composite_of([
            property(set_of([property(integer(1)), property(integer(2))])),
            property(integer(3)),
        ])
    );
}

#[test]
fn new_composite_includes_undefined_properties() {
    let failing = Node::Add {
        first: Node::Literal(Atom(42).into()).into(),
        second: Node::Literal(Atom(43).into()).into(),
    };

    assert_eq!(
        evaluate_new_composite([Node::Literal(property(integer(1))), property_node(failing),]),
        composite_of([property(integer(1)), property(Atom::UNDEFINED)])
    );
}

#[test]
fn new_composite_does_not_wrap_children_as_set_items() {
    let knowledge = knowledge();
    let result = evaluate(
        &new_composite([
            Node::Literal(property(integer(1))),
            Node::Literal(property(integer(2))),
        ]),
        &knowledge,
    );

    assert_eq!(set(&result).item_count(&knowledge), 0);
    assert_eq!(
        result.into_object(&knowledge),
        composite_of([property(integer(1)), property(integer(2))])
    );
}

#[test]
fn a_contains_child_becomes_a_set_item() {
    let contains = Construction::new(Atom::CONTAINS.into(), integer(1)).into();

    assert_eq!(
        evaluate_new_composite([Node::Literal(contains)]),
        set_of([integer(1)])
    );
}

#[test]
fn new_composite_evaluates_children_in_the_evaluation_context() {
    let body = new_composite([
        property_node(Node::Parameter { depth: 0 }),
        property_node(Node::Add {
            first: Node::Parameter { depth: 0 }.into(),
            second: Node::Literal(integer(1)).into(),
        }),
    ]);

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
fn new_composite_captures_the_evaluation_context() {
    // `x |-> ⟨y |-> x⟩`; the inner function escapes the call and must capture
    // the parameter of the outer function.
    let escaped_function = Node::function(Node::Parameter { depth: 1 });

    let outer_function = Node::function(new_composite([property_node(escaped_function)]));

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
fn new_composite_with_an_atom_only_property_on_a_composite_is_invalid() {
    let atom_only = Atom(2);
    let mut knowledge = knowledge();

    // The constraint accepts every value but only atom subjects.
    let constraint: Object = Node::function(Node::function(Node::IsAtom(
        Node::Parameter { depth: 1 }.into(),
    )))
    .into_object();
    knowledge.add_statement(Statement {
        atom: atom_only,
        object: Construction::new(Atom::PROPERTY_CONSTRUCTOR.into(), constraint).into(),
    });

    let property = Node::NewConstruction {
        constructor: Node::Literal(atom_only.into()).into(),
        value: Node::Literal(Atom(3).into()).into(),
    };
    let node = new_composite([property]);

    assert_eq!(
        evaluate(&node, &knowledge).into_object(&knowledge),
        Atom::INVALID_OBJECT.into()
    );
}
