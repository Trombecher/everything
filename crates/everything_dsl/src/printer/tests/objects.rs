use everything::{
    knowledge::Knowledge,
    model::{Atom, Construction, Object},
};

use crate::{alias::Aliases, parse_object, print_object};

use super::{composite, integer, property, round_trip, unary};

#[test]
fn prints_atoms() {
    assert_eq!(
        print_object(&Object::Atom(Atom(42)), &Aliases::new()),
        "@42"
    );
    assert_eq!(
        print_object(&Object::Atom(Atom(42)), &Aliases::with_known_atoms()),
        "@42"
    );
    assert_eq!(
        print_object(&Object::Atom(Atom::TRUE), &Aliases::with_known_atoms()),
        "true"
    );
}

#[test]
fn definitions_do_not_shadow_builtin_names_when_printing() {
    let mut aliases = Aliases::with_known_atoms();
    // `x` sorts before `zero`, but the built-in name still wins.
    aliases.insert("x", Atom::ZERO.into()).unwrap();

    assert_eq!(aliases.get("x"), Some(&Atom::ZERO.into()));
    assert_eq!(print_object(&Atom::ZERO.into(), &aliases), "zero");
}

#[test]
fn prints_definition_names_for_objects_without_a_builtin_name() {
    let mut aliases = Aliases::with_known_atoms();
    aliases.insert("x", Atom(42).into()).unwrap();

    assert_eq!(print_object(&Atom(42).into(), &aliases), "x");
}

#[test]
fn prints_the_alphabetically_first_definition_name() {
    let mut aliases = Aliases::with_known_atoms();
    aliases.insert("zeta", Atom(42).into()).unwrap();
    aliases.insert("alpha", Atom(42).into()).unwrap();

    assert_eq!(print_object(&Atom(42).into(), &aliases), "alpha");
}

#[test]
fn prints_data() {
    for source in [
        "1",
        "-5",
        "@42",
        r#""hello""#,
        r#""a\"b\nc""#,
        "'a'",
        "'\\u{27}'",
        "0x00",
        "0xA5",
        "true",
        "false",
        "undefined",
        "zero",
    ] {
        assert_eq!(round_trip(source), source);
    }
}

#[test]
fn prints_empty_collections_canonically() {
    for source in ["⟨⟩", "{}", "[]"] {
        assert_eq!(round_trip(source), "⟨⟩");
    }
}

#[test]
fn prints_collections() {
    for source in [
        "⟨1, 2⟩",
        "{1, 2}",
        "{1}",
        "[1, 2]",
        "[1]",
        "[0x00, 0xA5, 0xFF]",
        "[1, 0xA5, 2]",
        "[[1], [2, 3]]",
        "⟨@1 ·· @2, @3⟩",
        "⟨{1, 2}, [3], @4⟩",
    ] {
        round_trip(source);
    }
}

#[test]
fn prints_constructions_right_associatively() {
    assert_eq!(round_trip("@1 ·· @2 ·· @3"), "@1 ·· @2 ·· @3");
    assert_eq!(round_trip("(@1 ·· @2) ·· @3"), "(@1 ·· @2) ·· @3");
}

#[test]
fn prints_operators() {
    for source in [
        "literal 1 + literal 2 * literal 3",
        "(literal 1 + literal 2) * literal 3",
        "literal true and literal false or literal true",
        "literal true xor literal false",
        "not literal true",
        "not (literal true and literal false)",
        "literal true = literal false",
        "literal true < literal false",
        "literal {} union literal {}",
        "literal {} intersection literal {}",
        "literal {} difference literal {}",
    ] {
        round_trip(source);
    }
}

#[test]
fn prints_if() {
    assert_eq!(
        round_trip("if literal true then literal 1 else literal 2"),
        "if literal true then literal 1 else literal 2"
    );

    // An `if` that is followed by an operator must be grouped because its
    // `else` branch extends to the end.
    assert_eq!(
        round_trip("(if literal true then literal 1 else literal 2) + literal 3"),
        "(if literal true then literal 1 else literal 2) + literal 3"
    );
}

#[test]
fn prints_quoted_compound_expressions() {
    assert_eq!(round_trip("literal (1 ·· 2)"), "literal (1 ·· 2)");
    assert_eq!(
        round_trip("literal (literal 1 + literal 2)"),
        "literal (literal 1 + literal 2)"
    );
}

#[test]
fn round_trips_a_broad_corpus() {
    for source in [
        "0",
        "-0",
        "literal (1 + 2)",
        "literal (literal 1 + literal 2)",
        r#"⟨"a", 'b', 0x0F⟩"#,
        r#"{"b", "a", @2, @1}"#,
        "[literal 1]",
        "[[1, 2], [3]]",
        "['a', 'b', 'c']",
        "$x |-> $x + literal 1",
        "$x |-> $y |-> $^1 + $^0",
        "$x |-> $x |-> $^1",
        "$x |-> $x |-> $^0",
        "let $x = literal 1 in let $y = literal 2 in $x + $y",
        "if literal true then if literal false then literal 1 else literal 2 else literal 3",
        "(if literal true then literal 1 else literal 2) + (if literal false then literal 3 else literal 4)",
        "not not literal true",
        "not (literal true = literal false)",
        "count(literal {}) + literal 1",
        "map(set = literal {}, mapper = $x |-> literal 1)",
        "build {literal (1 + 2)}",
        "build ⟨literal 1, literal 2⟩",
        "build ⟨literal 2, literal 1⟩",
        "build (literal @1 ·· build ⟨literal @2⟩)",
        "build [build [literal 1], literal 2]",
        "⟨build [literal 1, literal 2]⟩",
        "fold_set(set = literal {}, folder = $x |-> $y |-> $x, initial = literal 0)",
        "has_property(subject = literal @1, property = literal @2) and is_node(literal 1)",
        "contains(element = literal @1, set = literal @2)",
        "⟨contains ·· @1, contains ·· @2⟩",
    ] {
        round_trip(source);
    }
}

#[test]
fn prints_sets_in_object_order() {
    assert_eq!(round_trip("{@2, @1}"), "{@1, @2}");
    assert_eq!(round_trip(r#"{"b", "a"}"#), r#"{"a", "b"}"#);
}

#[test]
fn prints_characters_and_control_characters() {
    assert_eq!(round_trip(r#""\u{7f}""#), r#""\u{7f}""#);
    assert_eq!(round_trip("'\\u{27}'"), "'\\u{27}'");
    assert_eq!(round_trip(r#""é""#), r#""é""#);
}

#[test]
fn prints_zero_as_an_atom() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    let object = parse_object("0", &aliases, &knowledge, || Atom(0))
        .unwrap()
        .value;
    assert_eq!(print_object(&object, &aliases), "zero");

    let bare = Aliases::new();
    assert_eq!(print_object(&object, &bare), format!("@{}", Atom::ZERO.0));
}

#[test]
fn parses_and_prints_multi_line_collections() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    let source = "⟨\n    literal 1,\n    literal 2\n⟩";

    let object = parse_object(source, &aliases, &knowledge, || Atom(0))
        .unwrap()
        .value;
    assert_eq!(print_object(&object, &aliases), "⟨literal 1, literal 2⟩");
}

#[test]
fn prints_lists_with_text_tails() {
    assert_eq!(round_trip("[1, 'a', 'b']"), "[1, 'a', 'b']");
    assert_eq!(round_trip("[1, \"ab\"]"), "[1, \"ab\"]");
    assert_eq!(round_trip("['a']"), "\"a\"");
}

#[test]
fn quoted_and_unquoted_additions_are_different_objects() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    let quoted = parse_object("literal (1 + 2)", &aliases, &knowledge, || Atom(0))
        .unwrap()
        .value;
    let unquoted = parse_object("literal 1 + literal 2", &aliases, &knowledge, || Atom(0))
        .unwrap()
        .value;

    assert_ne!(quoted, unquoted);
}

#[test]
fn round_trips_objects_with_non_node_children() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    let reparse = |object: &Object| {
        let text = print_object(object, &aliases);
        parse_object(&text, &aliases, &knowledge, || Atom(0))
            .unwrap_or_else(|error| panic!("printed {text:?}, which does not compile: {error}"))
            .value
    };

    // An add object whose operands are plain integers, not nodes.
    let add = composite(vec![
        property(Atom::NODE_ADD_FIRST, integer(1)),
        property(Atom::NODE_ADD_SECOND, integer(2)),
    ]);
    assert_eq!(reparse(&add), add);

    // A call whose argument is a construction, not a node.
    let function = unary(Atom::NODE_FUNCTION, unary(Atom::NODE_PARAMETER, integer(0)));
    let call = composite(vec![
        property(Atom::NODE_CALL_CALLEE, function),
        property(
            Atom::NODE_CALL_WITH,
            Object::Construction(Construction::new(Atom(1).into(), Atom(2).into())),
        ),
    ]);
    assert_eq!(reparse(&call), call);
}
