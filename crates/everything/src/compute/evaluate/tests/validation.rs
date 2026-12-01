use crate::{
    base::BASE,
    model::{Atom, Composite, Construction, Object},
};

use super::common::*;
use crate::compute::*;

#[test]
fn base_validation_and_function_evaluation_terminate() {
    // Constraint evaluation is stratified, so validating the base does not
    // recursively validate the constraint programs it materialises.
    assert!(BASE.is_valid().is_ok());

    // Ordinary function evaluation still validates newly materialised
    // functions. Materialising the inner function invokes the `node_function`
    // constraint, which must terminate as well.
    let nested_function = Node::function(Node::function(Node::Literal(integer(1))));
    let call = Node::Call {
        callee: nested_function.into(),
        with: Node::Literal(integer(0)).into(),
    };

    assert_eq!(
        evaluate(&call, &BASE).into_object(&BASE),
        Node::function(Node::Literal(integer(1))).into_object()
    );
}

#[test]
fn an_invalid_runtime_composite_yields_invalid_object() {
    // The integer is a valid object, but it is not a valid property of a new
    // composite because it declares no non-constructed property constraint.
    let node = Node::NewComposite {
        properties: vec![Node::Literal(integer(1)).into()],
    };

    assert_eq!(
        evaluate(&node, &BASE).into_object(&BASE),
        Atom::INVALID_OBJECT.into()
    );
}

#[test]
fn invalid_object_is_an_ordinary_atom() {
    let construction = Node::NewConstruction {
        constructor: Node::Literal(Atom::ATOM.into()).into(),
        value: Node::Literal(Atom::INVALID_OBJECT.into()).into(),
    };

    assert_eq!(
        evaluate(&construction, &BASE).into_object(&BASE),
        Construction::new(Atom::ATOM.into(), Atom::INVALID_OBJECT.into()).into()
    );
}

#[test]
fn invalid_deferred_sets_are_validated_when_they_are_created() {
    let invalid_item: Object = Construction::new(Atom(9999).into(), Atom(1).into()).into();
    let invalid_set = set_of([invalid_item]);

    let union = Node::SetUnion {
        first: Node::Literal(invalid_set).into(),
        second: Node::Literal(Composite::empty().into()).into(),
    };

    // The union is invalid as soon as it is created, even though its result
    // would otherwise be a deferred set.
    assert_eq!(
        evaluate(&union, &BASE).into_object(&BASE),
        Atom::INVALID_OBJECT.into()
    );

    // Consumers do not see the invalid canonical set. They see the ordinary
    // `invalid_object` atom, so the count is zero and there is no set item.
    let count = Node::SetCount(union.clone().into());
    assert_eq!(evaluate(&count, &BASE).into_object(&BASE), integer(0));

    let has_a_set_item = Node::HasASetItem(union.into());
    assert_eq!(
        evaluate(&has_a_set_item, &BASE).into_object(&BASE),
        Atom::FALSE.into()
    );
}
