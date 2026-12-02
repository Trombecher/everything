use everything::model::{Atom, Construction, Object};

use super::{composite, empty, integer, literal, property};

#[test]
fn object_documents_define_an_alias_before_the_expression() {
    let (aliases, knowledge) = empty();

    let parsed = crate::parse_object("x = ⟨1⟩\nx", &aliases, &knowledge, || Atom(0)).unwrap();

    assert_eq!(parsed.value, composite(vec![integer(1)]));
    assert_eq!(parsed.aliases.get("x"), Some(&composite(vec![integer(1)])));
}

#[test]
fn object_documents_define_several_aliases() {
    let (aliases, knowledge) = empty();

    let parsed = crate::parse_object("a = @1\n\nb = @2\na ·· b", &aliases, &knowledge, || {
        Atom(0)
    })
    .unwrap();

    assert_eq!(
        parsed.value,
        Object::Construction(Construction::new(
            Object::Atom(Atom(1)),
            Object::Atom(Atom(2))
        ))
    );
}

#[test]
fn a_single_line_remains_an_equality_expression() {
    let (mut aliases, knowledge) = empty();
    aliases
        .insert("x".to_owned(), literal(Object::Atom(Atom(5))))
        .unwrap();

    let parsed = crate::parse_object("x = literal 1", &aliases, &knowledge, || Atom(0)).unwrap();

    assert_eq!(
        parsed.value,
        composite(vec![
            property(Atom::NODE_EQUAL_FIRST, literal(Object::Atom(Atom(5)))),
            property(Atom::NODE_EQUAL_SECOND, literal(integer(1))),
        ])
    );
}

#[test]
fn new_in_an_object_document_uses_the_callback() {
    let (aliases, knowledge) = empty();
    let mut next = 100_u128;

    let parsed = crate::parse_object("a = new\na", &aliases, &knowledge, || {
        next += 1;
        Atom(next)
    })
    .unwrap();

    assert_eq!(parsed.value, Object::Atom(Atom(101)));
    assert_eq!(parsed.aliases.get("a"), Some(&Object::Atom(Atom(101))));
}

#[test]
fn duplicate_definitions_are_rejected() {
    let (aliases, knowledge) = empty();

    let error =
        crate::parse_object("x = @1\nx = @2\nx", &aliases, &knowledge, || Atom(0)).unwrap_err();

    assert!(error.message.contains("more than once"), "{error}");
}

#[test]
fn use_before_definition_is_rejected() {
    let (aliases, knowledge) = empty();

    let error =
        crate::parse_object("x = y\ny = @1\nx", &aliases, &knowledge, || Atom(0)).unwrap_err();

    assert!(error.message.contains("unknown alias"), "{error}");
}

#[test]
fn definitions_without_a_final_expression_are_rejected() {
    let (aliases, knowledge) = empty();

    let error =
        crate::parse_object("x = @1\ny = @2", &aliases, &knowledge, || Atom(0)).unwrap_err();

    assert!(error.message.contains("unknown alias"), "{error}");
}

#[test]
fn node_documents_define_aliases() {
    let (aliases, knowledge) = empty();

    let parsed = crate::parse_node("n = @1\nliteral n", &aliases, &knowledge, || Atom(0)).unwrap();

    assert_eq!(parsed.value.into_object(), literal(Object::Atom(Atom(1))));
    assert_eq!(parsed.aliases.get("n"), Some(&Object::Atom(Atom(1))));
}

#[test]
fn knowledge_documents_return_their_definitions() {
    let (mut aliases, knowledge) = empty();
    aliases.insert("kept".to_owned(), Atom(3).into()).unwrap();

    let parsed =
        crate::parse_knowledge("x = @9\nadd x is @2", &aliases, &knowledge, || Atom(0)).unwrap();

    assert_eq!(parsed.aliases.get("x"), Some(&Object::Atom(Atom(9))));
    assert_eq!(parsed.aliases.get("kept"), Some(&Object::Atom(Atom(3))));
    assert_eq!(parsed.value.aliases, parsed.aliases);
    assert_eq!(parsed.value.definition_order, ["x"]);
}

#[test]
fn returned_aliases_resolve_the_defined_names() {
    let (aliases, knowledge) = empty();

    let parsed = crate::parse_object("x = @7\nx", &aliases, &knowledge, || Atom(0)).unwrap();
    let again = crate::parse_object("x", &parsed.aliases, &knowledge, || Atom(0)).unwrap();

    assert_eq!(again.value, Object::Atom(Atom(7)));
}
