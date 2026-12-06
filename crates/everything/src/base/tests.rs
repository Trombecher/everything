use num_bigint::BigInt;

use crate::{
    base::BASE,
    compute::Node,
    knowledge::{Knowledge, Statement},
    model::{Atom, AtomOrComposite, CharacterComposite, Composite, Construction, Object},
};

fn with_statement(atom: Atom, property: Object) -> Knowledge {
    let mut knowledge = BASE.clone();
    knowledge.add_statement(Statement {
        atom,
        object: property,
    });

    knowledge
}

fn integer(value: impl Into<BigInt>) -> Object {
    Object::new_integer(value.into())
}

fn property_value_is_valid(atom: Atom, value: Object) -> bool {
    let subject = AtomOrComposite::Atom(Atom(3100));
    let property: Object = Construction::new(atom.into(), value).into();
    let knowledge = with_statement(Atom(3100), property.clone());

    knowledge
        .object_has_valid_property(&subject, &property)
        .is_ok()
}

#[test]
fn base_knowledge_is_valid() {
    assert!(BASE.is_valid().is_ok());
}

#[test]
fn base_knowledge_accepts_integers() {
    assert!(BASE.object_is_valid(&Atom::ZERO.into()).is_ok());
    assert!(
        BASE.object_is_valid(&Object::new_integer(BigInt::ONE))
            .is_ok()
    );
    assert!(
        BASE.object_is_valid(&Object::new_integer(BigInt::NEG_ONE))
            .is_ok()
    );
}

#[test]
fn integer_constructors_restrict_their_values() {
    for value in [integer(0), integer(1), integer(123_456)] {
        assert!(property_value_is_valid(Atom::SUCCESSOR_OF, value));
    }

    for value in [
        integer(-1),
        Composite::empty().into(),
        Composite::from("text").into(),
        Atom::TRUE.into(),
    ] {
        assert!(!property_value_is_valid(Atom::SUCCESSOR_OF, value));
    }

    for value in [integer(0), integer(-1), integer(-123_456)] {
        assert!(property_value_is_valid(Atom::PREDECESSOR_OF, value));
    }

    for value in [
        integer(1),
        Composite::empty().into(),
        Composite::from("text").into(),
        Atom::TRUE.into(),
    ] {
        assert!(!property_value_is_valid(Atom::PREDECESSOR_OF, value));
    }
}

fn code_point_property_is_valid(character: char, value: Object) -> bool {
    let subject = AtomOrComposite::Composite(Composite::Character(CharacterComposite {
        representing: character,
    }));
    let property: Object = Construction::new(Atom::CODE_POINT.into(), value).into();

    BASE.object_has_valid_property(&subject, &property).is_ok()
}

#[test]
fn code_points_must_be_unicode_scalar_values() {
    for (value, character) in [
        (0, '\0'),
        (65, 'A'),
        (0xD7FF, char::from_u32(0xD7FF).unwrap()),
        (0xE000, char::from_u32(0xE000).unwrap()),
        (0x0010_FFFF, char::from_u32(0x0010_FFFF).unwrap()),
    ] {
        assert!(code_point_property_is_valid(character, integer(value)));
    }

    for value in [
        integer(-1),
        integer(0xD800),
        integer(0xDFFF),
        integer(0x11_0000),
        Composite::empty().into(),
        Composite::from("A").into(),
    ] {
        assert!(!code_point_property_is_valid('A', value));
    }
}

#[test]
fn code_point_subjects_must_be_characters() {
    let property: Object = Construction::new(Atom::CODE_POINT.into(), integer(65)).into();

    let atom = AtomOrComposite::Atom(Atom(3100));
    let knowledge = with_statement(Atom(3100), property.clone());

    assert!(
        knowledge
            .object_has_valid_property(&atom, &property)
            .is_err()
    );

    let composite: Object = Composite::from([
        Construction::new(Atom::CODE_POINT.into(), integer(65)).into(),
        Construction::new(Atom::CONTAINS.into(), Atom::ZERO.into()).into(),
    ])
    .into();

    assert!(BASE.object_is_valid(&composite).is_err());
}

#[test]
fn fraction_constructors_restrict_their_values() {
    for value in [integer(1), integer(-1), integer(123_456)] {
        assert!(property_value_is_valid(Atom::NUMERATOR, value));
    }

    for value in [
        integer(0),
        Composite::empty().into(),
        Composite::from("text").into(),
    ] {
        assert!(!property_value_is_valid(Atom::NUMERATOR, value));
    }

    for value in [integer(2), integer(3), integer(123_456)] {
        assert!(property_value_is_valid(Atom::DENOMINATOR, value));
    }

    for value in [
        integer(1),
        integer(0),
        integer(-2),
        Composite::empty().into(),
        Composite::from("text").into(),
    ] {
        assert!(!property_value_is_valid(Atom::DENOMINATOR, value));
    }
}

#[test]
fn depth_properties_require_non_negative_32_bit_integers() {
    for atom in [Atom::NODE_PARAMETER, Atom::NODE_FUNCTION_SELF] {
        for value in [integer(0), integer(1), integer(u32::MAX)] {
            assert!(property_value_is_valid(atom, value));
        }

        for value in [
            integer(-1),
            integer(u64::from(u32::MAX) + 1),
            Composite::empty().into(),
            Composite::from("text").into(),
        ] {
            assert!(!property_value_is_valid(atom, value));
        }
    }
}

#[test]
fn base_knowledge_accepts_the_property_constructor_constraint() {
    let constraint = BASE
        .properties_of_atom(&Atom::PROPERTY_CONSTRUCTOR)
        .into_iter()
        .next()
        .expect("property_constructor has a constraint");

    assert!(BASE.object_is_valid(&constraint).is_ok());
}

#[test]
fn function_origin_requires_an_atom_value() {
    for value in [Atom(3008).into(), Atom::UNDEFINED.into()] {
        assert!(property_value_is_valid(Atom::FUNCTION_ORIGIN, value));
    }

    for value in [
        integer(1),
        Composite::empty().into(),
        Composite::from("text").into(),
        Construction::new(Atom::ATOM.into(), Atom(3009).into()).into(),
    ] {
        assert!(!property_value_is_valid(Atom::FUNCTION_ORIGIN, value));
    }
}

#[test]
fn blob_references_require_canonical_32_byte_lists() {
    let id = [0x5A_u8; 32];

    assert!(BASE.object_is_valid(&blob_reference_object(&id)).is_ok());

    for value in [
        // An open byte list is not canonical.
        Composite::from(id.as_slice())
            .add_object(Atom::TRUE.into())
            .into(),
        // Text, including the old 64-character hexadecimal representation.
        Composite::from("0123456789abcdef".repeat(4).as_str()).into(),
        Composite::from("a".repeat(32).as_str()).into(),
        // A byte list of the wrong length.
        Composite::from(&[0_u8; 31][..]).into(),
        Composite::from(&[0_u8; 33][..]).into(),
        Composite::empty().into(),
        integer(1),
        Atom::TRUE.into(),
        Construction::new(Atom::ATOM.into(), Atom(3011).into()).into(),
    ] {
        let reference: Object = Composite::from([blob_reference_property(value)]).into();

        assert!(BASE.object_is_valid(&reference).is_err());
    }
}

#[test]
fn blob_reference_subjects_are_closed_composites() {
    let id = [0x5A_u8; 32];
    let property = blob_reference_property(Composite::from(id.as_slice()).into());

    // An atom subject is not a reference object.
    assert!(!property_value_is_valid(
        Atom::BLOB_REFERENCE,
        Composite::from(id.as_slice()).into()
    ));

    // An extra property makes the reference open.
    let extra: Object = Construction::new(Atom::CONTAINS.into(), Atom::ZERO.into()).into();
    let with_extra: Object = Composite::from([property.clone(), extra]).into();

    assert!(BASE.object_is_valid(&with_extra).is_err());

    // A second blob reference makes the reference ambiguous.
    let second = blob_reference_property(Composite::from([0x33_u8; 32].as_slice()).into());
    let with_second: Object = Composite::from([property, second]).into();

    assert!(BASE.object_is_valid(&with_second).is_err());
}

#[test]
fn a_construction_subject_is_not_a_blob_reference_object() {
    let value: Object = Composite::from([0x5A_u8; 32].as_slice()).into();
    let construction: Object = Construction::new(Atom::BLOB_REFERENCE.into(), value.clone()).into();

    // The helper accepts a correctly shaped reference object.
    assert!(blob_reference_constraint_accepts(
        blob_reference_object(&[0x5A_u8; 32]),
        value.clone(),
    ));
    // A construction is not a composite subject, even when its shape matches.
    assert!(!blob_reference_constraint_accepts(construction, value));
}

fn blob_reference_property(value: Object) -> Object {
    Construction::new(Atom::BLOB_REFERENCE.into(), value).into()
}

fn blob_reference_object(id: &[u8]) -> Object {
    Composite::from([blob_reference_property(Composite::from(id).into())]).into()
}

fn blob_reference_constraint_accepts(subject: Object, value: Object) -> bool {
    let declaration = BASE
        .properties_of_atom(&Atom::BLOB_REFERENCE)
        .into_iter()
        .next()
        .expect("blob_reference has a constraint");
    let Object::Construction(Construction {
        value: constraint, ..
    }) = declaration
    else {
        panic!("the constraint is declared as a property construction");
    };

    let call = Node::Call {
        callee: Node::Call {
            callee: Node::Literal(*constraint).into(),
            with: Node::Literal(subject).into(),
        }
        .into(),
        with: Node::Literal(value).into(),
    };

    crate::compute::evaluate(&call, &BASE).truthy() == crate::compute::MaybeUndefined::Defined(true)
}

#[test]
fn function_origin_accepts_any_subject() {
    let property: Object =
        Construction::new(Atom::FUNCTION_ORIGIN.into(), Atom(3010).into()).into();
    let subject: Object = Composite::from([property]).into();

    assert!(BASE.object_is_valid(&subject).is_ok());
}

#[test]
fn base_constraints_are_nodes() {
    for constraint in [
        super::accepts_everything(),
        super::accepts_only_nodes(),
        super::blob_reference_constraint(),
        super::accepts_only_text(),
        super::accepts_only_atoms(),
        super::property_constraint(Atom::NON_CONSTRUCTED_PROPERTY),
        super::property_constraint(Atom::PROPERTY_CONSTRUCTOR),
        super::property_constraint_with_value(
            Atom::SUCCESSOR_OF,
            super::non_negative_integer_value(),
        ),
        super::property_constraint_with_value(
            Atom::PREDECESSOR_OF,
            super::non_positive_integer_value(),
        ),
        super::code_point_constraint(),
        super::property_constraint_with_value(Atom::NUMERATOR, super::non_zero_integer_value()),
        super::property_constraint_with_value(Atom::DENOMINATOR, super::denominator_value()),
        super::property_constraint_with_value(Atom::NODE_PARAMETER, super::depth_value()),
        super::property_constraint_with_value(Atom::NODE_FUNCTION_SELF, super::depth_value()),
        super::bit_slot_constraint(Atom::BIT_SLOT_0),
    ] {
        let parsed = Node::new(&constraint, &BASE).expect("base constraint is a node");

        assert_eq!(parsed.into_object(), constraint);
    }
}

#[test]
fn node_property_constraints_require_node_values() {
    let subject = AtomOrComposite::Atom(Atom(3000));
    let non_node: Object =
        Construction::new(Atom::NODE_FUNCTION.into(), Object::new_integer(BigInt::ONE)).into();
    let node: Object = Construction::new(
        Atom::NODE_FUNCTION.into(),
        Node::Literal(Object::new_integer(BigInt::ONE)).into_object(),
    )
    .into();

    let knowledge = with_statement(Atom(3000), non_node.clone());

    assert!(
        knowledge
            .object_has_valid_property(&subject, &non_node)
            .is_err()
    );

    let knowledge = with_statement(Atom(3000), node.clone());

    assert!(knowledge.object_has_valid_property(&subject, &node).is_ok());
}

#[test]
fn non_node_properties_still_accept_arbitrary_values() {
    let subject = AtomOrComposite::Atom(Atom(3001));
    let property: Object =
        Construction::new(Atom::NODE_LITERAL.into(), Object::new_integer(BigInt::ONE)).into();

    let knowledge = with_statement(Atom(3001), property.clone());

    assert!(
        knowledge
            .object_has_valid_property(&subject, &property)
            .is_ok()
    );
}

#[test]
fn composite_from_set_property_requires_a_node_value() {
    let subject = AtomOrComposite::Atom(Atom(3006));

    let non_node: Object = Construction::new(
        Atom::NODE_COMPOSITE_FROM_SET.into(),
        Object::new_integer(BigInt::ONE),
    )
    .into();
    let knowledge = with_statement(Atom(3006), non_node.clone());

    assert!(
        knowledge
            .object_has_valid_property(&subject, &non_node)
            .is_err()
    );

    let node: Object = Construction::new(
        Atom::NODE_COMPOSITE_FROM_SET.into(),
        Node::Literal(Object::new_integer(BigInt::ONE)).into_object(),
    )
    .into();
    let knowledge = with_statement(Atom(3006), node.clone());

    assert!(knowledge.object_has_valid_property(&subject, &node).is_ok());
}

#[test]
fn list_length_property_requires_a_node_value() {
    let subject = AtomOrComposite::Atom(Atom(3008));

    let non_node: Object = Construction::new(
        Atom::NODE_LIST_LENGTH.into(),
        Object::new_integer(BigInt::ONE),
    )
    .into();
    let knowledge = with_statement(Atom(3008), non_node.clone());

    assert!(
        knowledge
            .object_has_valid_property(&subject, &non_node)
            .is_err()
    );

    let node: Object = Construction::new(
        Atom::NODE_LIST_LENGTH.into(),
        Node::Literal(Object::new_integer(BigInt::ONE)).into_object(),
    )
    .into();
    let knowledge = with_statement(Atom(3008), node.clone());

    assert!(knowledge.object_has_valid_property(&subject, &node).is_ok());
}

#[test]
fn property_constructor_declarations_require_node_constraints() {
    let subject = AtomOrComposite::Atom(Atom(3002));
    let non_node: Object = Construction::new(
        Atom::PROPERTY_CONSTRUCTOR.into(),
        Object::new_integer(BigInt::ONE),
    )
    .into();
    let constraint = Node::function(Node::function(Node::Literal(true.into()))).into_object();
    let node: Object = Construction::new(Atom::PROPERTY_CONSTRUCTOR.into(), constraint).into();

    let knowledge = with_statement(Atom(3002), non_node.clone());

    assert!(
        knowledge
            .object_has_valid_property(&subject, &non_node)
            .is_err()
    );

    let knowledge = with_statement(Atom(3002), node.clone());

    assert!(knowledge.object_has_valid_property(&subject, &node).is_ok());
}

#[test]
fn base_knowledge_accepts_an_is_node_object() {
    let object = Node::IsNode(Node::Literal(Object::new_integer(BigInt::ONE)).into()).into_object();

    assert!(BASE.object_is_valid(&object).is_ok());
}

#[test]
fn primitive_type_check_properties_require_node_values() {
    let subject = AtomOrComposite::Atom(Atom(3007));

    for atom in [
        Atom::NODE_IS_INTEGER,
        Atom::NODE_IS_CHARACTER,
        Atom::NODE_IS_TEXT,
        Atom::NODE_IS_BYTE,
        Atom::NODE_IS_BYTES,
        Atom::NODE_IS_CANONICAL_LIST,
    ] {
        let non_node: Object =
            Construction::new(atom.into(), Object::new_integer(BigInt::ONE)).into();
        let knowledge = with_statement(Atom(3007), non_node.clone());

        assert!(
            knowledge
                .object_has_valid_property(&subject, &non_node)
                .is_err()
        );

        let node: Object = Construction::new(
            atom.into(),
            Node::Literal(Object::new_integer(BigInt::ONE)).into_object(),
        )
        .into();
        let knowledge = with_statement(Atom(3007), node.clone());

        assert!(knowledge.object_has_valid_property(&subject, &node).is_ok());
    }
}

#[test]
fn bit_slots_accept_only_bit_values() {
    let subject = AtomOrComposite::Atom(Atom(3003));

    for slot in [
        Atom::BIT_SLOT_0,
        Atom::BIT_SLOT_1,
        Atom::BIT_SLOT_2,
        Atom::BIT_SLOT_3,
        Atom::BIT_SLOT_4,
        Atom::BIT_SLOT_5,
        Atom::BIT_SLOT_6,
        Atom::BIT_SLOT_7,
    ] {
        for bit in [Atom::BIT_ON, Atom::BIT_OFF] {
            let property: Object = Construction::new(slot.into(), bit.into()).into();
            let knowledge = with_statement(Atom(3003), property.clone());

            assert!(
                knowledge
                    .object_has_valid_property(&subject, &property)
                    .is_ok()
            );
        }

        let property: Object = Construction::new(slot.into(), Atom(3004).into()).into();
        let knowledge = with_statement(Atom(3003), property.clone());

        assert!(
            knowledge
                .object_has_valid_property(&subject, &property)
                .is_err()
        );
    }
}

#[test]
fn bit_slot_properties_must_be_unique() {
    let subject = Atom(3005);
    let mut knowledge = BASE.clone();

    for bit in [Atom::BIT_ON, Atom::BIT_OFF] {
        knowledge.add_statement(Statement {
            atom: subject,
            object: Construction::new(Atom::BIT_SLOT_0.into(), bit.into()).into(),
        });
    }

    let property: Object = Construction::new(Atom::BIT_SLOT_0.into(), Atom::BIT_ON.into()).into();

    assert!(
        knowledge
            .object_has_valid_property(&AtomOrComposite::Atom(subject), &property)
            .is_err()
    );
}

#[test]
fn bit_slots_accept_any_subject() {
    let property: Object = Construction::new(Atom::BIT_SLOT_0.into(), Atom::BIT_ON.into()).into();
    let subject: Object = Composite::from([property]).into();

    assert!(BASE.object_is_valid(&subject).is_ok());
}
