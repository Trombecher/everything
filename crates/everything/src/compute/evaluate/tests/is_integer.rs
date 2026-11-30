use num_bigint::BigInt;

use crate::{
    base::BASE,
    model::{Atom, Composite, Construction, Object},
};

use crate::compute::*;

fn is_integer(object: Object) -> Object {
    evaluate(&Node::IsInteger(Node::Literal(object).into()), &BASE).into_object(&BASE)
}

#[test]
fn integers_are_integers() {
    for value in [
        BigInt::ZERO,
        BigInt::ONE,
        BigInt::from(-1),
        BigInt::from(123_456_789),
        BigInt::parse_bytes(b"99999999999999999999999999999999999999", 10).unwrap(),
        BigInt::parse_bytes(b"-123456789012345678901234567890123456789", 10).unwrap(),
    ] {
        assert_eq!(is_integer(Object::new_integer(value)), Atom::TRUE.into());
    }
}

#[test]
fn non_canonical_integer_shapes_are_not_integers() {
    for object in [
        // `successor_of` requires a non-negative value.
        Composite::from([Construction::new(
            Atom::SUCCESSOR_OF.into(),
            Object::new_integer(BigInt::NEG_ONE),
        )
        .into()])
        .into(),
        // `predecessor_of` requires a non-positive value.
        Composite::from([Construction::new(
            Atom::PREDECESSOR_OF.into(),
            Object::new_integer(BigInt::ONE),
        )
        .into()])
        .into(),
        // The value is not an integer.
        Composite::from([
            Construction::new(Atom::SUCCESSOR_OF.into(), Composite::empty().into()).into(),
        ])
        .into(),
        // Integers are closed: an additional property disqualifies the object.
        Composite::from([
            Construction::new(Atom::SUCCESSOR_OF.into(), Atom::ZERO.into()).into(),
            Construction::new(Atom::CONTAINS.into(), Atom::ZERO.into()).into(),
        ])
        .into(),
    ] {
        assert_eq!(is_integer(object), Atom::FALSE.into());
    }
}

#[test]
fn other_values_are_not_integers() {
    for object in [
        Atom::TRUE.into(),
        Atom::FALSE.into(),
        Atom::UNDEFINED.into(),
        Atom(42).into(),
        Composite::empty().into(),
        Composite::from("text").into(),
        Composite::Character(crate::model::CharacterComposite { representing: 'A' }).into(),
        Composite::Byte(crate::model::ByteComposite(0xA5)).into(),
        Composite::from([Atom(1).into()]).into(),
        Construction::new(Atom(1).into(), Atom(2).into()).into(),
    ] {
        assert_eq!(is_integer(object), Atom::FALSE.into());
    }
}

#[test]
fn deferred_sets_are_not_integers() {
    let set = Node::SetUnion {
        first: Node::Literal(Composite::empty().into()).into(),
        second: Node::Literal(Composite::empty().into()).into(),
    };

    assert_eq!(
        evaluate(&Node::IsInteger(set.into()), &BASE).into_object(&BASE),
        Atom::FALSE.into()
    );
}
