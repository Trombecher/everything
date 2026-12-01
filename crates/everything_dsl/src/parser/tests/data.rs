use everything::model::{Atom, ByteComposite, CharacterComposite, Composite, Construction, Object};

use super::{composite, integer, literal, object, property, text};

#[test]
fn parses_data() {
    assert_eq!(object("1"), integer(1));
    assert_eq!(object("-7"), integer(-7));
    assert_eq!(object("@42"), Object::Atom(Atom(42)));
    assert_eq!(object(r#""hello""#), text("hello"));
    assert_eq!(
        object("'a'"),
        Object::Composite(Composite::Character(CharacterComposite {
            representing: 'a'
        }))
    );
    assert_eq!(
        object("0xA5"),
        Object::Composite(Composite::Byte(ByteComposite(0xA5)))
    );
    assert_eq!(object("true"), Object::Atom(Atom::TRUE));
    assert_eq!(object("zero"), Object::Atom(Atom::ZERO));
}

#[test]
fn parses_empty_collections() {
    assert_eq!(object("⟨⟩"), Object::Composite(Composite::empty()));
    assert_eq!(object("{}"), Object::Composite(Composite::empty()));
    assert_eq!(object("[]"), Object::Composite(Composite::empty()));
}

#[test]
fn parses_composite_set_and_list() {
    assert_eq!(object("⟨1, 2⟩"), composite(vec![integer(1), integer(2)]));

    assert_eq!(
        object("{1, 2}"),
        Object::Composite(Composite::from_set_items(&[integer(1), integer(2)]))
    );

    assert_eq!(
        object("[1, 2]"),
        composite(vec![
            property(Atom::LIST_ITEM, integer(1)),
            property(
                Atom::LIST_TAIL,
                composite(vec![
                    property(Atom::LIST_ITEM, integer(2)),
                    property(Atom::LIST_TAIL, Object::Composite(Composite::empty())),
                ]),
            ),
        ])
    );
}

#[test]
fn parses_construction_right_associatively() {
    assert_eq!(
        object("@97 ·· @98 ·· @99"),
        Object::Construction(Construction::new(
            Object::Atom(Atom(97)),
            Object::Construction(Construction::new(
                Object::Atom(Atom(98)),
                Object::Atom(Atom(99))
            ))
        ))
    );
}

#[test]
fn literal_quotes_an_object_expression() {
    assert_eq!(
        object("literal (1 + 2)"),
        literal(composite(vec![
            property(Atom::NODE_ADD_FIRST, integer(1)),
            property(Atom::NODE_ADD_SECOND, integer(2)),
        ]))
    );
}
