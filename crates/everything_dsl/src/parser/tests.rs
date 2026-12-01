use everything::{
    knowledge::{Knowledge, Statement},
    model::{Atom, ByteComposite, CharacterComposite, Composite, Construction, Object},
    num_bigint::BigInt,
};

use super::{parse_knowledge, parse_node, parse_object};
use crate::alias::Aliases;

fn empty() -> (Aliases, Knowledge) {
    (Aliases::with_known_atoms(), Knowledge::empty())
}

fn object(source: &str) -> Object {
    let (aliases, knowledge) = empty();
    parse_object(source, &aliases, &knowledge).expect(source)
}

fn parse_error(source: &str) -> crate::Error {
    let (aliases, knowledge) = empty();
    parse_object(source, &aliases, &knowledge).expect_err(source)
}

fn property(atom: Atom, value: Object) -> Object {
    Construction::new(atom.into(), value).into()
}

fn composite(mut values: Vec<Object>) -> Object {
    Object::Composite(Composite::from(values.as_mut_slice()))
}

fn integer(value: i64) -> Object {
    Object::new_integer(BigInt::from(value))
}

fn text(value: &str) -> Object {
    Object::Composite(Composite::from(value))
}

fn unary(atom: Atom, value: Object) -> Object {
    composite(vec![property(atom, value)])
}

fn literal(value: Object) -> Object {
    unary(Atom::NODE_LITERAL, value)
}

fn parameter(depth: u32) -> Object {
    unary(Atom::NODE_PARAMETER, integer(i64::from(depth)))
}

fn function(body: Object, name: Option<&str>) -> Object {
    let mut members = vec![property(Atom::NODE_FUNCTION, body)];

    if let Some(name) = name {
        members.push(property(Atom::PARAMETER_NAME, text(name)));
    }

    composite(members)
}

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
fn literal_quotes_an_object_expression() {
    assert_eq!(
        object("literal (1 + 2)"),
        literal(composite(vec![
            property(Atom::NODE_ADD_FIRST, integer(1)),
            property(Atom::NODE_ADD_SECOND, integer(2)),
        ]))
    );
}

#[test]
fn rejects_implicit_quotes() {
    let error = parse_error("1 + 2");
    assert!(error.message.contains("node"), "{error}");
    assert!(error.suggestion.is_some(), "{error}");
}

#[test]
fn rejects_unknown_aliases_with_a_suggestion() {
    let (mut aliases, knowledge) = empty();
    aliases.insert("person".to_owned(), Atom(7).into()).unwrap();

    let error = parse_object("persn", &aliases, &knowledge).unwrap_err();

    assert!(error.message.contains("unknown alias"), "{error}");
    assert_eq!(error.suggestion.as_deref(), Some("did you mean `person`?"));
}

#[test]
fn rejects_non_atom_statement_subjects() {
    let (aliases, knowledge) = empty();

    let error = parse_knowledge("add ⟨1⟩ is @2", &aliases, &knowledge, || Atom(0)).unwrap_err();

    assert!(error.message.contains("atom"), "{error}");
}

#[test]
fn definitions_shadow_the_table_and_are_ordered() {
    let (mut aliases, knowledge) = empty();
    aliases.insert("x".to_owned(), Atom(1).into()).unwrap();

    let document =
        parse_knowledge("x = @9\nadd x is @2", &aliases, &knowledge, || Atom(0)).unwrap();

    assert_eq!(document.additions.len(), 1);
    assert_eq!(document.additions[0].atom, Atom(9));
    assert_eq!(document.additions[0].object, Atom(2).into());
}

#[test]
fn new_generates_atoms() {
    let (aliases, knowledge) = empty();
    let mut next = 100;

    let document = parse_knowledge("a = new\nb = new\nadd a is b", &aliases, &knowledge, || {
        next += 1;
        Atom(next)
    })
    .unwrap();

    assert_eq!(document.additions.len(), 1);
    assert_eq!(document.additions[0].atom, Atom(101));
    assert_eq!(document.additions[0].object, Atom(102).into());
}

#[test]
fn duplicate_definitions_are_rejected() {
    let (aliases, knowledge) = empty();

    let error = parse_knowledge("x = @1\nx = @2", &aliases, &knowledge, || Atom(0)).unwrap_err();

    assert!(error.message.contains("more than once"), "{error}");
}

#[test]
fn use_before_definition_is_rejected() {
    let (aliases, knowledge) = empty();

    let error =
        parse_knowledge("add x is @1\nx = @2", &aliases, &knowledge, || Atom(0)).unwrap_err();

    assert!(error.message.contains("unknown alias"), "{error}");
}

#[test]
fn knowledge_documents_are_all_or_nothing() {
    let (aliases, knowledge) = empty();

    let error = parse_knowledge("a = new\nadd a is person\n", &aliases, &knowledge, || {
        Atom(1)
    })
    .unwrap_err();

    assert!(error.message.contains("unknown alias"), "{error}");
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

    let object = parse_object("@1 literal 2", &aliases, &knowledge).unwrap();

    assert_eq!(
        object,
        composite(vec![
            property(Atom::NODE_CALL_CALLEE, Object::Atom(Atom(1))),
            property(Atom::NODE_CALL_WITH, literal(integer(2))),
        ])
    );

    let error = parse_object("@1 literal 2", &aliases, &Knowledge::empty()).unwrap_err();
    assert!(error.message.contains("callee"), "{error}");
}

#[test]
fn parses_node_documents() {
    let (aliases, knowledge) = empty();

    let node = parse_node("literal 1", &aliases, &knowledge).unwrap();

    assert_eq!(node.into_object(), literal(integer(1)));

    let error = parse_node("1", &aliases, &knowledge).unwrap_err();
    assert!(error.message.contains("root"), "{error}");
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

#[test]
fn reports_positions_in_lines_and_columns() {
    let error = parse_error("⟨\n  persn\n⟩");

    assert_eq!(error.position.line, 2);
    assert_eq!(error.position.column, 3);
    assert!(error.message.contains("unknown alias"));
}

#[test]
fn newline_ends_an_expression_outside_brackets() {
    let error = parse_error("literal @1\n+ literal @2");

    assert!(error.message.contains("unexpected"), "{error}");
}
