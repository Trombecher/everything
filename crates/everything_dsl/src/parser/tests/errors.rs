use everything::{
    knowledge::{Knowledge, Statement},
    model::{Atom, Object},
};

use crate::alias::Aliases;

use super::{composite, empty, integer, literal, parse_error, property};

#[test]
fn rejects_unknown_aliases_with_a_suggestion() {
    let (mut aliases, knowledge) = empty();
    aliases.insert("person".to_owned(), Atom(7).into()).unwrap();

    let error = crate::parse_object("persn", &aliases, &knowledge, || Atom(0)).unwrap_err();

    assert!(error.message.contains("unknown alias"), "{error}");
    assert_eq!(error.suggestion.as_deref(), Some("did you mean `person`?"));
}

#[test]
fn accepts_atoms_that_the_knowledge_declares_as_nodes() {
    let aliases = Aliases::with_known_atoms();
    let mut knowledge = Knowledge::empty();

    let body = literal(integer(1));
    knowledge.add_statement(Statement {
        atom: Atom(1),
        object: property(Atom::NODE_FUNCTION, body),
    });

    let object = crate::parse_object("@1 literal 2", &aliases, &knowledge, || Atom(0))
        .unwrap()
        .value;

    assert_eq!(
        object,
        composite(vec![
            property(Atom::NODE_CALL_CALLEE, Object::Atom(Atom(1))),
            property(Atom::NODE_CALL_WITH, literal(integer(2))),
        ])
    );

    let error =
        crate::parse_object("@1 literal 2", &aliases, &Knowledge::empty(), || Atom(0)).unwrap_err();
    assert!(error.message.contains("callee"), "{error}");
}

#[test]
fn parses_node_documents() {
    let (aliases, knowledge) = empty();

    let node = crate::parse_node("literal 1", &aliases, &knowledge, || Atom(0))
        .unwrap()
        .value;

    assert_eq!(node.into_object(), literal(integer(1)));

    let error = crate::parse_node("1", &aliases, &knowledge, || Atom(0)).unwrap_err();
    assert!(error.message.contains("root"), "{error}");
}

#[test]
fn reports_positions_in_lines_and_columns() {
    let error = parse_error("⟨\n  persn\n⟩");

    assert_eq!(error.position.line, 2);
    assert_eq!(error.position.column, 3);
    assert!(error.message.contains("unknown alias"));
}

#[test]
fn newline_ends_an_expression_outside_brackets() {
    // The second logical line is a definition, not a continuation of the
    // first expression, so `literal` is not accepted as an alias name.
    let error = parse_error("literal @1\n+ literal @2");

    assert!(
        error.message.contains("cannot be used as an alias"),
        "{error}"
    );
}
