use everything::model::{Atom, Composite, Construction, Object};

use super::{
    composite, function, integer, literal, object, parameter, parse_error, property, unary,
};

#[test]
fn parses_nodes_and_quotes_children() {
    assert_eq!(
        object("literal 1 + literal 2"),
        composite(vec![
            property(Atom::NODE_ADD_FIRST, literal(integer(1))),
            property(Atom::NODE_ADD_SECOND, literal(integer(2))),
        ])
    );
}

#[test]
fn parses_precedence() {
    assert_eq!(
        object("literal 1 + literal 2 * literal 3"),
        composite(vec![
            property(Atom::NODE_ADD_FIRST, literal(integer(1))),
            property(
                Atom::NODE_ADD_SECOND,
                composite(vec![
                    property(Atom::NODE_MULTIPLY_FIRST, literal(integer(2))),
                    property(Atom::NODE_MULTIPLY_SECOND, literal(integer(3))),
                ])
            ),
        ])
    );
}

#[test]
fn parses_functions_and_bindings() {
    assert_eq!(object("$x |-> $x"), function(parameter(0), Some("x")));

    assert_eq!(object("$^0"), parameter(0));
    assert_eq!(object("$~1"), unary(Atom::NODE_FUNCTION_SELF, integer(1)));

    assert_eq!(object("_ |-> $^0"), function(parameter(0), None));
}

#[test]
fn parses_let_as_a_call() {
    assert_eq!(
        object("let $x = literal 1 in $x"),
        composite(vec![
            property(Atom::NODE_CALL_CALLEE, function(parameter(0), Some("x"))),
            property(Atom::NODE_CALL_WITH, literal(integer(1))),
        ])
    );
}

#[test]
fn parses_contains_as_a_construct_and_as_an_atom() {
    assert_eq!(
        object("contains(element = literal @1, set = literal @2)"),
        composite(vec![
            property(
                Atom::NODE_SET_CONTAINS_ELEMENT,
                literal(Object::Atom(Atom(1)))
            ),
            property(Atom::NODE_SET_CONTAINS_SET, literal(Object::Atom(Atom(2)))),
        ])
    );

    assert_eq!(
        object("contains ·· @1"),
        Object::Construction(Construction::new(
            Object::Atom(Atom::CONTAINS),
            Object::Atom(Atom(1))
        ))
    );
}

#[test]
fn parses_build_forms() {
    assert_eq!(
        object("build {literal 1, literal 2}"),
        composite(vec![
            property(Atom::NODE_NEW_SET_ITEM, literal(integer(1))),
            property(Atom::NODE_NEW_SET_ITEM, literal(integer(2))),
        ])
    );

    assert_eq!(
        object("build (literal @97 ·· literal @98)"),
        composite(vec![
            property(
                Atom::NODE_NEW_CONSTRUCTION_CONSTRUCTOR,
                literal(Object::Atom(Atom(97)))
            ),
            property(
                Atom::NODE_NEW_CONSTRUCTION_VALUE,
                literal(Object::Atom(Atom(98)))
            ),
        ])
    );
}

#[test]
fn parses_build_list() {
    let one = object("build [literal 1]");

    let item = composite(vec![
        property(
            Atom::NODE_NEW_CONSTRUCTION_CONSTRUCTOR,
            literal(Object::Atom(Atom::LIST_ITEM)),
        ),
        property(Atom::NODE_NEW_CONSTRUCTION_VALUE, literal(integer(1))),
    ]);
    let tail = composite(vec![
        property(
            Atom::NODE_NEW_CONSTRUCTION_CONSTRUCTOR,
            literal(Object::Atom(Atom::LIST_TAIL)),
        ),
        property(
            Atom::NODE_NEW_CONSTRUCTION_VALUE,
            literal(Object::Composite(Composite::empty())),
        ),
    ]);

    assert_eq!(
        one,
        composite(vec![
            property(Atom::NODE_NEW_COMPOSITE_PROPERTY, item),
            property(Atom::NODE_NEW_COMPOSITE_PROPERTY, tail),
        ])
    );

    assert_eq!(
        object("build []"),
        literal(Object::Composite(Composite::empty()))
    );
}

#[test]
fn rejects_implicit_quotes() {
    let error = parse_error("1 + 2");
    assert!(error.message.contains("node"), "{error}");
    assert!(error.suggestion.is_some(), "{error}");
}

#[test]
fn rejects_non_associative_comparisons() {
    let error = parse_error("literal 1 = literal 2 = literal 3");

    assert!(error.message.contains("non-associative"), "{error}");
}

#[test]
fn rejects_empty_build_forms() {
    assert!(parse_error("build {}").message.contains("at least one"));
    assert!(parse_error("build ⟨⟩").message.contains("at least one"));
}

#[test]
fn rejects_unknown_labels_and_bindings() {
    assert!(
        parse_error("has_property(subject = literal @1)")
            .message
            .contains("missing")
    );
    assert!(
        parse_error("count(set = literal @1)")
            .message
            .contains("unknown alias")
    );
    assert!(
        parse_error("has_property(subject = literal @1, subject = literal @2)")
            .message
            .contains("duplicate")
    );
    assert!(
        parse_error("has_property(wrong = literal @1, property = literal @2)")
            .message
            .contains("unknown label")
    );
    assert!(parse_error("$x").message.contains("unknown binding"));
}
