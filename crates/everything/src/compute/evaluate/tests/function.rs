use crate::{
    base::BASE,
    knowledge::{Knowledge, Statement},
    model::{Atom, Composite, Construction, Object},
};

use super::common::*;
use crate::compute::*;

fn annotated_function(body: &Node, annotation: Object) -> Object {
    Composite::from([
        Construction::new(Atom::NODE_FUNCTION.into(), body.into_object()).into(),
        annotation,
    ])
    .into()
}

fn knowledge_with_property_constructor(atom: Atom) -> Knowledge {
    let mut knowledge = BASE.clone();

    let constraint: Object =
        Node::function(Node::function(Node::Literal(Atom::TRUE.into()))).into_object();
    knowledge.add_statement(Statement {
        atom,
        object: Construction::new(Atom::PROPERTY_CONSTRUCTOR.into(), constraint).into(),
    });

    knowledge
}

fn declare_atom_only_property_constructor(knowledge: &mut Knowledge, atom: Atom) {
    let constraint: Object = Node::function(Node::function(Node::IsAtom(
        Node::Parameter { depth: 1 }.into(),
    )))
    .into_object();
    knowledge.add_statement(Statement {
        atom,
        object: Construction::new(Atom::PROPERTY_CONSTRUCTOR.into(), constraint).into(),
    });
}

fn add_atom_defined_function(
    knowledge: &mut Knowledge,
    atom: Atom,
    body: &Node,
    properties: impl IntoIterator<Item = Object>,
) {
    knowledge.add_statement(Statement {
        atom,
        object: Construction::new(Atom::NODE_FUNCTION.into(), body.into_object()).into(),
    });

    for property in properties {
        knowledge.add_statement(Statement {
            atom,
            object: property,
        });
    }
}

fn atom_defined_closure(atom: Atom, body: &Node) -> Object {
    Composite::from([
        Construction::new(Atom::NODE_FUNCTION.into(), body.into_object()).into(),
        Construction::new(Atom::FUNCTION_ORIGIN.into(), atom.into()).into(),
    ])
    .into()
}

#[test]
fn function_evaluation_preserves_extra_properties() {
    let body = Node::Literal(integer(1));
    let annotation = Construction::new(Atom(42).into(), Atom(7).into()).into();
    let object = annotated_function(&body, annotation);
    let knowledge = knowledge_with_property_constructor(Atom(42));
    let node = Node::new(&object, &knowledge).unwrap();

    assert_eq!(evaluate(&node, &knowledge).into_object(&knowledge), object);
    assert_eq!(
        evaluate(&Node::SetCount(node.into()), &knowledge).into_object(&knowledge),
        integer(0)
    );
}

#[test]
fn function_can_inspect_annotations_in_its_own_body() {
    // The function's body retrieves its own body object through `function_self`
    // and checks whether that object carries an annotation. If capture drops
    // the annotation, the function observes a different body and returns
    // `false`.
    let annotation_constructor = Atom(42);
    let annotation: Object =
        Construction::new(annotation_constructor.into(), Atom(7).into()).into();

    // Query the value of `@42 ·· ...` on the function self and test whether
    // the query result has an item.
    let query = Composite::from([
        Construction::new(
            Atom::NODE_CONSTRUCTION_VALUES_OBJECT.into(),
            Node::FunctionSelf { depth: 0 }.into_object(),
        )
        .into(),
        Construction::new(
            Atom::NODE_CONSTRUCTION_VALUES_PROPERTY_CONSTRUCTOR.into(),
            Node::Literal(annotation_constructor.into()).into_object(),
        )
        .into(),
    ]);

    let body =
        Composite::from([Construction::new(Atom::NODE_HAS_A_SET_ITEM.into(), query.into()).into()])
            .into();

    let function = Composite::from([
        Construction::new(Atom::NODE_FUNCTION.into(), body).into(),
        annotation,
    ])
    .into();
    let knowledge = knowledge_with_property_constructor(annotation_constructor);
    let function = Node::new(&function, &knowledge).unwrap();
    let call = Node::Call {
        callee: function.into(),
        with: Node::Literal(integer(1)).into(),
    };

    assert_eq!(
        evaluate(&call, &knowledge).into_object(&knowledge),
        Atom::TRUE.into()
    );
}

#[test]
fn atom_defined_function_materialises_into_a_minimal_closure() {
    let atom = Atom(99);
    let body = Node::Literal(integer(1));
    let annotation = Construction::new(Atom(42).into(), Atom(7).into()).into();

    let mut knowledge = BASE.clone();
    add_atom_defined_function(&mut knowledge, atom, &body, [annotation]);

    let node = Node::new(&Object::Atom(atom), &knowledge).unwrap();
    let result = evaluate(&node, &knowledge);

    assert!(result.is_composite());
    assert_eq!(
        result.into_object(&knowledge),
        atom_defined_closure(atom, &body)
    );
}

#[test]
fn atom_defined_function_does_not_copy_its_other_statements() {
    let atom = Atom(100);
    let body = Node::Literal(integer(1));

    // An undeclared annotation would make the closure invalid if it were
    // copied. The defining atom may carry it without affecting evaluation.
    let annotation = Construction::new(Atom(42).into(), Atom(7).into()).into();

    let mut knowledge = BASE.clone();
    add_atom_defined_function(&mut knowledge, atom, &body, [annotation]);

    let node = Node::new(&Object::Atom(atom), &knowledge).unwrap();
    let result = evaluate(&node, &knowledge).into_object(&knowledge);

    assert_eq!(result, atom_defined_closure(atom, &body));
    assert!(knowledge.object_is_valid(&result).is_ok());
}

#[test]
fn composite_defined_function_rejected_by_its_property_returns_invalid_object() {
    let property_constructor = Atom(105);
    let body = Node::Literal(integer(1));
    let property: Object = Construction::new(property_constructor.into(), Atom(7).into()).into();
    let function = annotated_function(&body, property);

    let mut knowledge = BASE.clone();
    declare_atom_only_property_constructor(&mut knowledge, property_constructor);

    assert!(knowledge.is_valid().is_ok());
    assert!(knowledge.object_is_valid(&function).is_err());

    let node = Node::new(&function, &knowledge).unwrap();

    assert_eq!(
        evaluate(&node, &knowledge).into_object(&knowledge),
        Atom::INVALID_OBJECT.into()
    );
}

#[test]
fn atom_defined_function_does_not_copy_atom_only_properties() {
    let function_atom = Atom(106);
    let property_constructor = Atom(107);
    let body = Node::Literal(integer(1));
    let property: Object = Construction::new(property_constructor.into(), Atom(7).into()).into();

    let mut knowledge = BASE.clone();
    declare_atom_only_property_constructor(&mut knowledge, property_constructor);
    add_atom_defined_function(&mut knowledge, function_atom, &body, [property]);

    // The atom-only property is valid on the defining atom, so the knowledge is
    // valid as a whole.
    assert!(knowledge.is_valid().is_ok());

    let node = Node::new(&Object::Atom(function_atom), &knowledge).unwrap();
    let expected = atom_defined_closure(function_atom, &body);

    assert_eq!(
        evaluate(&node, &knowledge).into_object(&knowledge),
        expected
    );
    assert!(knowledge.object_is_valid(&expected).is_ok());
}

#[test]
fn atom_defined_function_records_its_function_origin() {
    let atom = Atom(101);
    let body = Node::Literal(integer(1));

    let mut knowledge = BASE.clone();
    add_atom_defined_function(&mut knowledge, atom, &body, []);

    let node = Node::new(&Object::Atom(atom), &knowledge).unwrap();
    let result = evaluate(&node, &knowledge).into_object(&knowledge);

    assert_eq!(
        knowledge
            .query_construction_values(&result, Atom::FUNCTION_ORIGIN.into())
            .and_then(|mut values| values.next()),
        Some(Object::Atom(atom))
    );
}

#[test]
fn identical_atom_definitions_remain_distinct_by_origin() {
    let first = Atom(102);
    let second = Atom(103);
    let body = Node::Literal(integer(1));
    let annotation: Object = Construction::new(Atom(42).into(), Atom(7).into()).into();

    let mut knowledge = BASE.clone();
    add_atom_defined_function(&mut knowledge, first, &body, [annotation.clone()]);
    add_atom_defined_function(&mut knowledge, second, &body, [annotation]);

    let first_result = evaluate(
        &Node::new(&Object::Atom(first), &knowledge).unwrap(),
        &knowledge,
    )
    .into_object(&knowledge);
    let second_result = evaluate(
        &Node::new(&Object::Atom(second), &knowledge).unwrap(),
        &knowledge,
    )
    .into_object(&knowledge);

    assert_ne!(first_result, second_result);
    assert_eq!(first_result, atom_defined_closure(first, &body));
    assert_eq!(second_result, atom_defined_closure(second, &body));
}

#[test]
fn minimal_atom_defined_closures_are_valid() {
    let atom = Atom(104);
    let body = Node::Literal(integer(1));
    let closure = atom_defined_closure(atom, &body);

    assert!(BASE.object_is_valid(&closure).is_ok());
}

#[test]
fn self_reference_preserves_extra_properties() {
    let body = Node::FunctionSelf { depth: 0 };
    let annotation = Construction::new(Atom(42).into(), Atom(7).into()).into();
    let object = annotated_function(&body, annotation);
    let knowledge = knowledge_with_property_constructor(Atom(42));
    let node = Node::new(&object, &knowledge).unwrap();

    let call = Node::Call {
        callee: node.into(),
        with: Node::Literal(integer(1)).into(),
    };

    assert_eq!(evaluate(&call, &knowledge).into_object(&knowledge), object);
}
