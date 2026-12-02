use everything::{
    knowledge::Knowledge,
    model::{Atom, Composite, Object},
};

use crate::{alias::Aliases, parse_object, print_object};

use super::{composite, integer, property, round_trip, unary};

#[test]
fn prints_binders() {
    assert_eq!(round_trip("$x |-> $x"), "$x |-> $x");
    assert_eq!(round_trip("_ |-> $^0"), "_ |-> $^0");
    assert_eq!(round_trip("$x |-> $y |-> $x"), "$x |-> $y |-> $x");
    assert_eq!(round_trip("$^0"), "$^0");
    assert_eq!(round_trip("$~0"), "$~0");
    assert_eq!(round_trip("$~2"), "$~2");
}

#[test]
fn prints_let_canonically() {
    assert_eq!(
        round_trip("let $x = literal 1 in $x"),
        "let $x = literal 1 in $x"
    );
    assert_eq!(
        round_trip("let _ = literal 1 in literal 2"),
        "let _ = literal 1 in literal 2"
    );
}

#[test]
fn prints_calls() {
    assert_eq!(
        round_trip("($x |-> $x) literal 1"),
        "let $x = literal 1 in $x"
    );
}

#[test]
fn prints_constructs() {
    for source in [
        "count(literal {})",
        "unwrap(literal {})",
        "properties_of(literal @1)",
        "is_node(literal 1)",
        "has_property(subject = literal @1, property = literal @2)",
        "map(set = literal {}, mapper = $x |-> $x)",
        "fold_set(set = literal {}, folder = $x |-> $y |-> $x, initial = literal 0)",
    ] {
        round_trip(source);
    }
}

#[test]
fn prints_build_forms() {
    assert_eq!(
        round_trip("build {literal 1, literal 2}"),
        "build {literal 1, literal 2}"
    );
    assert_eq!(round_trip("build ⟨literal 1⟩"), "build ⟨literal 1⟩");
    assert_eq!(
        round_trip("build (literal @1 ·· literal @2)"),
        "build (literal @1 ·· literal @2)"
    );
    assert_eq!(
        round_trip("build [literal 1, literal 2]"),
        "build [literal 1, literal 2]"
    );
    assert_eq!(round_trip("build []"), "literal ⟨⟩");
}

#[test]
fn prints_annotated_nodes_structurally() {
    let aliases = Aliases::with_known_atoms();

    let add = composite(vec![
        property(Atom::NODE_ADD_FIRST, unary(Atom::NODE_LITERAL, integer(1))),
        property(Atom::NODE_ADD_SECOND, unary(Atom::NODE_LITERAL, integer(2))),
        property(Atom::NAME, Object::Composite(Composite::from("annotation"))),
    ]);

    let text = print_object(&add, &aliases);

    assert!(text.starts_with('⟨'), "{text}");
    assert!(text.contains("node_add_first"), "{text}");

    let again = parse_object(&text, &aliases, &Knowledge::empty(), || Atom(0))
        .unwrap()
        .value;
    assert_eq!(add, again);
}

#[test]
fn aliases_apply_to_every_object() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();
    let mut aliases_with_f = aliases.clone();

    let function = parse_object("$x |-> $x", &aliases, &knowledge, || Atom(0))
        .unwrap()
        .value;
    aliases_with_f.insert("identity", function.clone()).unwrap();

    assert_eq!(print_object(&function, &aliases_with_f), "identity");
    assert_eq!(
        parse_object("identity", &aliases_with_f, &knowledge, || Atom(0))
            .unwrap()
            .value,
        function
    );
}

#[test]
fn sugars_a_node_with_an_annotated_child() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    let annotated_add = composite(vec![
        property(Atom::NODE_ADD_FIRST, unary(Atom::NODE_LITERAL, integer(1))),
        property(Atom::NODE_ADD_SECOND, unary(Atom::NODE_LITERAL, integer(2))),
        property(Atom::NAME, Object::Composite(Composite::from("annotation"))),
    ]);
    let multiply = composite(vec![
        property(Atom::NODE_MULTIPLY_FIRST, annotated_add),
        property(
            Atom::NODE_MULTIPLY_SECOND,
            unary(Atom::NODE_LITERAL, integer(3)),
        ),
    ]);

    let text = print_object(&multiply, &aliases);

    assert!(text.contains(" * "), "{text}");
    assert!(text.starts_with('⟨'), "{text}");
    assert_eq!(
        parse_object(&text, &aliases, &knowledge, || Atom(0))
            .unwrap()
            .value,
        multiply
    );
}

#[test]
fn prints_functions_with_unusable_parameter_names_structurally() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    let body = unary(Atom::NODE_LITERAL, integer(1));
    let function = composite(vec![
        property(Atom::NODE_FUNCTION, body),
        property(
            Atom::PARAMETER_NAME,
            Object::Composite(Composite::from("bad name")),
        ),
    ]);

    let text = print_object(&function, &aliases);

    assert!(text.starts_with('⟨'), "{text}");
    assert!(text.contains("parameter_name"), "{text}");
    assert_eq!(
        parse_object(&text, &aliases, &knowledge, || Atom(0))
            .unwrap()
            .value,
        function
    );
}

#[test]
fn prints_underscore_parameter_names() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    let body = composite(vec![property(Atom::NODE_PARAMETER, integer(0))]);
    let function = composite(vec![
        property(Atom::NODE_FUNCTION, body),
        property(
            Atom::PARAMETER_NAME,
            Object::Composite(Composite::from("_")),
        ),
    ]);

    let text = print_object(&function, &aliases);

    assert_eq!(text, "$_ |-> $_");
    assert_eq!(
        parse_object(&text, &aliases, &knowledge, || Atom(0))
            .unwrap()
            .value,
        function
    );
}
