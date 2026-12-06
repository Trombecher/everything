#[allow(non_snake_case)]
mod Object {
    use super::super::*;

    #[test]
    pub fn good_size() {
        assert!(size_of::<Object>() <= 32);
    }

    #[test]
    pub fn new_integer() {
        assert_eq!(Object::new_integer(BigInt::ZERO), Object::Atom(Atom::ZERO));

        assert_eq!(
            Object::new_integer(BigInt::ONE),
            Object::Composite(Composite::from([Construction::new(
                Atom::SUCCESSOR_OF.into(),
                Atom::ZERO.into()
            )
            .into()]))
        );

        assert_eq!(
            Object::new_integer(BigInt::NEG_ONE),
            Object::Composite(Composite::from([Construction::new(
                Atom::PREDECESSOR_OF.into(),
                Atom::ZERO.into()
            )
            .into()]))
        );
    }

    #[test]
    pub fn integer() {
        for integer in [
            BigInt::ZERO,
            BigInt::ONE,
            BigInt::ONE + BigInt::ONE,
            BigInt::NEG_ONE,
        ] {
            assert_eq!(
                Object::new_integer(integer.clone()).integer(),
                Some(integer)
            );
        }

        assert_eq!(Object::Composite(Composite::empty()).integer(), None);
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    pub fn is_canonical_list() {
        let empty = Object::Composite(Composite::empty());
        let list = |item: Object, tail: Object| {
            Object::Composite(Composite::from([
                Construction::new(Atom::LIST_ITEM.into(), item).into(),
                Construction::new(Atom::LIST_TAIL.into(), tail).into(),
            ]))
        };

        assert!(empty.is_canonical_list());
        assert!(Object::Composite(Composite::from("text")).is_canonical_list());
        assert!(Object::Composite(Composite::from([0x00, 0xFF].as_slice())).is_canonical_list());

        assert!(list(Object::Atom(Atom::TRUE), empty.clone()).is_canonical_list());

        let nested = list(
            BigInt::from(1).into(),
            list(BigInt::from(2).into(), empty.clone()),
        );
        assert!(nested.is_canonical_list());

        // A missing property.
        let missing = Object::Composite(Composite::from([Construction::new(
            Atom::LIST_ITEM.into(),
            Atom::TRUE.into(),
        )
        .into()]));
        assert!(!missing.is_canonical_list());

        // An additional property.
        let open = |properties: Vec<Object>| {
            let mut properties = properties;
            Object::Composite(Composite::from(properties.as_mut_slice()))
        };
        let additional = open(vec![
            Construction::new(Atom::LIST_ITEM.into(), Atom::TRUE.into()).into(),
            Construction::new(Atom::LIST_TAIL.into(), empty.clone()).into(),
            Atom::TRUE.into(),
        ]);
        assert!(!additional.is_canonical_list());

        // A non-list tail.
        assert!(!list(Atom::TRUE.into(), Atom::ZERO.into()).is_canonical_list());

        // Atoms and constructions are not canonical lists.
        assert!(!Object::Atom(Atom::LIST_ITEM).is_canonical_list());
        assert!(
            !Object::Construction(Construction::new(Atom::LIST_ITEM.into(), Atom::TRUE.into()))
                .is_canonical_list()
        );
    }
}
