use num_bigint::BigInt;

use crate::{
    base::BASE,
    model::{Atom, ByteComposite, CharacterComposite, Composite, Construction, Object},
};

use super::common::*;
use crate::compute::*;

fn is_character(object: Object) -> Object {
    evaluate(&Node::IsCharacter(Node::Literal(object).into()), &BASE).into_object(&BASE)
}

fn code_point(value: impl Into<BigInt>) -> Object {
    Composite::from([
        Construction::new(Atom::CODE_POINT.into(), Object::new_integer(value.into())).into(),
    ])
    .into()
}

#[test]
fn canonical_characters_are_characters() {
    for character in ['A', 'é', '\u{E000}', '\u{10FFFF}'] {
        assert_eq!(
            is_character(
                Composite::Character(CharacterComposite {
                    representing: character
                })
                .into()
            ),
            Atom::TRUE.into()
        );
    }

    assert_eq!(is_character(code_point(65)), Atom::TRUE.into());
}

#[test]
fn invalid_character_shapes_are_not_characters() {
    for object in [
        // Negative code point.
        code_point(-1),
        // Surrogate code points are not Unicode scalar values.
        code_point(0xD800),
        code_point(0xDFFF),
        // Beyond the Unicode range.
        code_point(0x11_0000),
        // The value is not an integer.
        Composite::from([
            Construction::new(Atom::CODE_POINT.into(), Composite::empty().into()).into(),
        ])
        .into(),
        // Characters are closed: an additional property disqualifies the object.
        Composite::from([
            Construction::new(Atom::CODE_POINT.into(), integer(65)).into(),
            Construction::new(Atom::CONTAINS.into(), Atom::ZERO.into()).into(),
        ])
        .into(),
    ] {
        assert_eq!(is_character(object), Atom::FALSE.into());
    }
}

#[test]
fn other_values_are_not_characters() {
    for object in [
        Atom::ZERO.into(),
        Atom::UNDEFINED.into(),
        integer(65),
        Composite::empty().into(),
        Composite::from("A").into(),
        Composite::Byte(ByteComposite(0x41)).into(),
        Construction::new(Atom::CODE_POINT.into(), integer(65)).into(),
    ] {
        assert_eq!(is_character(object), Atom::FALSE.into());
    }
}

#[test]
fn deferred_sets_are_not_characters() {
    let set = Node::SetUnion {
        first: Node::Literal(Composite::empty().into()).into(),
        second: Node::Literal(Composite::empty().into()).into(),
    };

    assert_eq!(
        evaluate(&Node::IsCharacter(set.into()), &BASE).into_object(&BASE),
        Atom::FALSE.into()
    );
}
