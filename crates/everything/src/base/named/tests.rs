use num_bigint::BigInt;

use crate::{
    base::BASE,
    compute::Node,
    knowledge::Statement,
    model::{Atom, AtomOrComposite, Composite, Construction, Object},
};

use super::{BASE_WITH_NAMES, text};

#[test]
fn named_base_is_valid() {
    assert!(BASE_WITH_NAMES.is_valid().is_ok());
}

#[test]
fn named_base_contains_the_base() {
    for (atom, properties) in &BASE.map {
        let named_properties = BASE_WITH_NAMES.properties_of_atom(atom);

        for property in properties.clone() {
            assert!(
                named_properties.has(&property),
                "BASE property `{property:?}` of `{atom:?}` is missing from BASE_WITH_NAMES"
            );
        }
    }
}

#[test]
fn every_known_atom_has_its_name() {
    for known in Atom::KNOWN_ATOMS {
        let property: Object = Construction::new(Atom::NAME.into(), text(known.name)).into();

        assert!(
            BASE_WITH_NAMES
                .properties_of_atom(&known.atom)
                .has(&property),
            "`{known:?}` does not have its name `{}`",
            known.name
        );
    }
}

#[test]
fn name_and_parameter_name_are_property_constructors() {
    for atom in [Atom::NAME, Atom::PARAMETER_NAME] {
        let construction: Object = Construction::new(atom.into(), text("value")).into();

        assert!(
            BASE_WITH_NAMES.object_is_valid(&construction).is_ok(),
            "`{atom:?}` is not declared as a property constructor"
        );
    }
}

#[test]
fn names_must_be_text() {
    let subject = AtomOrComposite::Atom(Atom(3001));

    for atom in [Atom::NAME, Atom::PARAMETER_NAME] {
        for value in [
            text("value"),
            Composite::empty().into(),
            Composite::from("some text").into(),
        ] {
            let property: Object = Construction::new(atom.into(), value).into();
            let mut knowledge = BASE_WITH_NAMES.clone();
            knowledge.add_statement(Statement {
                atom: Atom(3001),
                object: property.clone(),
            });

            assert!(
                knowledge
                    .object_has_valid_property(&subject, &property)
                    .is_ok()
            );
        }

        for value in [
            // Constructions are not text.
            Construction::new(Atom::LIST_ITEM.into(), text("a")).into(),
            // A non-empty list whose item is not a character is not text.
            Composite::from([
                Construction::new(Atom::LIST_ITEM.into(), Object::new_integer(BigInt::from(1)))
                    .into(),
                Construction::new(Atom::LIST_TAIL.into(), Composite::empty().into()).into(),
            ])
            .into(),
            // A list without a tail is not text.
            Composite::from([Construction::new(Atom::LIST_ITEM.into(), text("a")).into()]).into(),
        ] {
            let property: Object = Construction::new(atom.into(), value).into();
            let mut knowledge = BASE_WITH_NAMES.clone();
            knowledge.add_statement(Statement {
                atom: Atom(3001),
                object: property.clone(),
            });

            assert!(
                knowledge
                    .object_has_valid_property(&subject, &property)
                    .is_err()
            );
        }
    }
}

#[test]
fn atoms_may_have_multiple_names() {
    let subject = Atom(3000);
    let first: Object = Construction::new(Atom::NAME.into(), text("first")).into();
    let second: Object = Construction::new(Atom::NAME.into(), text("second")).into();

    let mut knowledge = BASE_WITH_NAMES.clone();

    for property in [first.clone(), second.clone()] {
        knowledge.add_statement(Statement {
            atom: subject,
            object: property,
        });
    }

    let subject = AtomOrComposite::Atom(subject);

    assert!(
        knowledge
            .object_has_valid_property(&subject, &first)
            .is_ok()
    );
    assert!(
        knowledge
            .object_has_valid_property(&subject, &second)
            .is_ok()
    );
}

#[test]
fn parameter_names_are_preserved_on_function_objects() {
    let body = Node::Literal(Atom::TRUE.into()).into_object();
    let function: Object = Composite::from([
        Construction::new(Atom::NODE_FUNCTION.into(), body).into(),
        Construction::new(Atom::PARAMETER_NAME.into(), text("x")).into(),
    ])
    .into();

    assert!(BASE_WITH_NAMES.object_is_valid(&function).is_ok());

    let parsed = Node::new(&function, &BASE_WITH_NAMES).expect("the function is a node");

    assert_eq!(parsed.into_object(), function);
}
