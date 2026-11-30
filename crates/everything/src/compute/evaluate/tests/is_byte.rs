use crate::{
    base::BASE,
    model::{Atom, ByteComposite, CharacterComposite, Composite, Construction, Object},
};

use super::common::*;
use crate::compute::*;

fn is_byte(object: Object) -> Object {
    evaluate(&Node::IsByte(Node::Literal(object).into()), &BASE).into_object(&BASE)
}

fn byte_object(bits: [Atom; 8]) -> Object {
    let slots = [
        Atom::BIT_SLOT_0,
        Atom::BIT_SLOT_1,
        Atom::BIT_SLOT_2,
        Atom::BIT_SLOT_3,
        Atom::BIT_SLOT_4,
        Atom::BIT_SLOT_5,
        Atom::BIT_SLOT_6,
        Atom::BIT_SLOT_7,
    ];

    let mut properties = slots
        .into_iter()
        .zip(bits)
        .map(|(slot, bit)| Construction::new(slot.into(), bit.into()).into())
        .collect::<Vec<Object>>();

    Composite::from(properties.as_mut_slice()).into()
}

fn bit(slot: Atom, value: Atom) -> Object {
    Construction::new(slot.into(), value.into()).into()
}

#[test]
fn canonical_bytes_are_bytes() {
    for byte in [0x00, 0x01, 0x7F, 0x80, 0xA5, 0xFF] {
        assert_eq!(
            is_byte(Composite::Byte(ByteComposite(byte)).into()),
            Atom::TRUE.into()
        );
    }

    assert_eq!(
        is_byte(byte_object([
            Atom::BIT_ON,
            Atom::BIT_OFF,
            Atom::BIT_ON,
            Atom::BIT_OFF,
            Atom::BIT_OFF,
            Atom::BIT_ON,
            Atom::BIT_OFF,
            Atom::BIT_ON,
        ])),
        Atom::TRUE.into()
    );
}

#[test]
fn invalid_byte_shapes_are_not_bytes() {
    for object in [
        // A byte needs all eight bit slots.
        Composite::from([bit(Atom::BIT_SLOT_0, Atom::BIT_ON)]).into(),
        // A byte must not have additional properties.
        Composite::from([
            bit(Atom::BIT_SLOT_0, Atom::BIT_ON),
            bit(Atom::BIT_SLOT_1, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_2, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_3, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_4, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_5, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_6, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_7, Atom::BIT_OFF),
            Atom::TRUE.into(),
        ])
        .into(),
        // A bit value must be `bit_on` or `bit_off`.
        Composite::from([
            bit(Atom::BIT_SLOT_0, Atom::TRUE),
            bit(Atom::BIT_SLOT_1, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_2, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_3, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_4, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_5, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_6, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_7, Atom::BIT_OFF),
        ])
        .into(),
        // Each bit slot must occur at most once.
        Composite::from([
            bit(Atom::BIT_SLOT_0, Atom::BIT_ON),
            bit(Atom::BIT_SLOT_0, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_2, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_3, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_4, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_5, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_6, Atom::BIT_OFF),
            bit(Atom::BIT_SLOT_7, Atom::BIT_OFF),
        ])
        .into(),
    ] {
        assert_eq!(is_byte(object), Atom::FALSE.into());
    }
}

#[test]
fn other_values_are_not_bytes() {
    for object in [
        Atom::ZERO.into(),
        Atom::UNDEFINED.into(),
        integer(1),
        Composite::empty().into(),
        Composite::from("A").into(),
        Composite::Character(CharacterComposite { representing: 'A' }).into(),
        Construction::new(Atom::BIT_SLOT_0.into(), Atom::BIT_ON.into()).into(),
    ] {
        assert_eq!(is_byte(object), Atom::FALSE.into());
    }
}

#[test]
fn deferred_sets_are_not_bytes() {
    let set = Node::SetUnion {
        first: Node::Literal(Composite::empty().into()).into(),
        second: Node::Literal(Composite::empty().into()).into(),
    };

    assert_eq!(
        evaluate(&Node::IsByte(set.into()), &BASE).into_object(&BASE),
        Atom::FALSE.into()
    );
}
