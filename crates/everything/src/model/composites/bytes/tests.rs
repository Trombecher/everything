use crate::model::Composite;

use super::*;

fn construction(constructor: Object, value: Object) -> Object {
    Construction::new(constructor, value).into()
}

fn byte_object(byte: u8) -> Object {
    Object::Composite(Composite::Byte(ByteComposite(byte)))
}

fn bytes_object(bytes: &[u8]) -> Object {
    BytesComposite::new(bytes)
        .map_or(Composite::empty(), Composite::Bytes)
        .into()
}

fn bytes_properties(bytes: &[u8]) -> [Object; 2] {
    let (item, tail) = bytes.split_first().expect("the bytes are not empty");

    [
        construction(Atom::LIST_ITEM.into(), byte_object(*item)),
        construction(Atom::LIST_TAIL.into(), bytes_object(tail)),
    ]
}

#[test]
fn list_length_counts_bytes() {
    assert_eq!(
        BytesComposite::new([0xA5, 0x00, 0xFF])
            .unwrap()
            .list_length(),
        3
    );
}

#[test]
fn specializes_non_empty_byte_lists() {
    for bytes in [
        &[0x00][..],
        &[0xA5, 0x00][..],
        &[0xFF; INLINE_CAPACITY + 4][..],
    ] {
        let properties = bytes_properties(bytes);
        let composite = Composite::from(properties.clone());

        assert_eq!(
            composite,
            Composite::Bytes(BytesComposite::new(bytes).expect("the bytes are not empty"))
        );
        assert_eq!(composite.size(), 2);
        assert!(composite.has(&properties[0]));
        assert!(composite.has(&properties[1]));
        assert_eq!(composite.item_count(), 0);

        // Re-specializing the properties must give back the same composite.
        // `add_object` and `remove_object` rely on this.
        let mut rebuilt: Vec<_> = composite.clone().properties().collect();
        assert_eq!(Composite::from(rebuilt.as_mut_slice()), composite);
    }
}

#[test]
fn empty_bytes_are_the_empty_composite() {
    assert_eq!(Composite::from([]), Composite::empty(),);
    assert!(BytesComposite::new(Vec::<u8>::new()).is_none());
}

#[test]
fn does_not_specialize_non_byte_lists() {
    let character_item = construction(
        Atom::LIST_ITEM.into(),
        Composite::Character(crate::model::CharacterComposite { representing: 'a' }).into(),
    );
    let empty_tail = construction(Atom::LIST_TAIL.into(), Composite::empty().into());

    assert!(!matches!(
        Composite::from([character_item, empty_tail.clone()]),
        Composite::Bytes(_)
    ));

    // The item is a raw construction, not a specialized byte.
    let raw_item = construction(Atom::BIT_SLOT_0.into(), Atom::BIT_ON.into());
    assert!(!matches!(
        Composite::from([raw_item, empty_tail.clone()]),
        Composite::Bytes(_)
    ));

    // The tail is not a list.
    let byte_item = construction(Atom::LIST_ITEM.into(), byte_object(0xA5));
    let non_list_tail = construction(Atom::LIST_TAIL.into(), Atom::ZERO.into());
    assert!(!matches!(
        Composite::from([byte_item, non_list_tail]),
        Composite::Bytes(_)
    ));
}

#[test]
fn does_not_specialize_ill_formed_lists() {
    let item = construction(Atom::LIST_ITEM.into(), byte_object(0xA5));
    let tail = construction(Atom::LIST_TAIL.into(), Composite::empty().into());

    // Both slots are `list_item`; there is no `list_tail`.
    let second_item = construction(Atom::LIST_ITEM.into(), byte_object(0x00));
    assert!(matches!(
        Composite::from([item.clone(), second_item]),
        Composite::Any(_)
    ));

    // A composite with more than two properties is never a list cell.
    assert!(matches!(
        Composite::from([item, tail, Atom::ZERO.into()]),
        Composite::Any(_)
    ));
}

#[test]
fn exposes_the_list_cell() {
    let composite = BytesComposite::new([0xA5, 0x00, 0xFF]).expect("the bytes are not empty");

    assert_eq!(composite.as_slice(), &[0xA5, 0x00, 0xFF]);
    assert_eq!(composite.len(), 3);
    assert_eq!(composite.list_item(), 0xA5);
    assert_eq!(composite.list_item_as_object(), byte_object(0xA5));
    assert_eq!(
        composite.list_tail(),
        Some(BytesComposite::new([0x00, 0xFF]).expect("the tail is not empty"))
    );
    assert_eq!(composite.list_tail_as_object(), bytes_object(&[0x00, 0xFF]));

    let single = BytesComposite::new([0xA5]).expect("the byte string is not empty");
    assert_eq!(single.list_tail(), None);
    assert_eq!(single.list_tail_as_object(), Composite::empty().into());
}

#[test]
fn iterations_are_in_ascending_order() {
    let composite = BytesComposite::new([0xA5, 0x00, 0xFF]).expect("the bytes are not empty");

    let properties: Vec<_> = composite.properties().collect();

    assert!(
        properties.windows(2).all(|pair| pair[0] < pair[1]),
        "properties are not ascending: {properties:?}"
    );
}

#[test]
fn representation_stays_small_enough_for_the_object_enum() {
    assert!(std::mem::size_of::<BytesComposite>() <= 24);
}

#[test]
fn clones_share_a_long_bytes_allocation() {
    let composite =
        BytesComposite::new(vec![0x5A; INLINE_CAPACITY + 1]).expect("the byte string is not empty");
    let clone = composite.clone();

    assert_eq!(composite, clone);
    assert_eq!(composite.as_slice().as_ptr(), clone.as_slice().as_ptr());
}

#[test]
fn debug_fmt_uses_list_syntax() {
    let composite = BytesComposite::new([0xA5, 0x00]).expect("the bytes are not empty");

    assert_eq!(format!("{composite:?}"), "[xA5, x00]");
    assert_eq!(format!("{composite:#?}"), "[\n    xA5,\n    x00,\n]");
}
