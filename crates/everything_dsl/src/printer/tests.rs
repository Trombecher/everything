use everything::{
    knowledge::Knowledge,
    model::{Atom, Composite, Construction, Object},
};

use super::{print_knowledge, print_object, print_statement};
use crate::{alias::Aliases, parse_knowledge, parse_node, parse_object};

fn round_trip(source: &str) -> String {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    let object = parse_object(source, &aliases, &knowledge)
        .unwrap_or_else(|error| panic!("could not parse {source:?}: {error}"));

    let text = print_object(&object, &aliases);

    let again = parse_object(&text, &aliases, &knowledge)
        .unwrap_or_else(|error| panic!("could not parse the printed {text:?}: {error}"));

    assert_eq!(object, again, "{source:?} printed as {text:?}");
    assert_eq!(
        text,
        print_object(&again, &aliases),
        "printing is not idempotent for {source:?}"
    );

    text
}

fn property(atom: Atom, value: Object) -> Object {
    Construction::new(atom.into(), value).into()
}

fn composite(mut values: Vec<Object>) -> Object {
    Object::Composite(Composite::from(values.as_mut_slice()))
}

fn unary(atom: Atom, value: Object) -> Object {
    composite(vec![property(atom, value)])
}

fn integer(value: i64) -> Object {
    Object::new_integer(value.into())
}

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
fn prints_quoted_compound_expressions() {
    assert_eq!(round_trip("literal (1 ·· 2)"), "literal (1 ·· 2)");
    assert_eq!(
        round_trip("literal (literal 1 + literal 2)"),
        "literal (literal 1 + literal 2)"
    );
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

    let again = parse_object(&text, &aliases, &Knowledge::empty()).unwrap();
    assert_eq!(add, again);
}

#[test]
fn prints_statements_and_documents() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    let document = parse_knowledge(
        "add @1 is @2\nremove @3 is ⟨@4⟩\n",
        &aliases,
        &knowledge,
        || Atom(0),
    )
    .unwrap();

    assert_eq!(
        print_knowledge(&document, &aliases),
        "remove @3 is ⟨@4⟩\nadd @1 is @2\n"
    );

    assert_eq!(
        print_statement(&document.additions[0], &aliases),
        "add @1 is @2"
    );
}

#[test]
fn prints_knowledge_documents_the_spec_example() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();
    let mut next = 0;

    let source = r"
person = new
date_time = new
born = new
david = new

add person is non_constructed_property ·· ($s |-> $v |-> literal true)
add born is property_constructor ·· ($s |-> $v |-> has_property(subject = $s, property = literal person))

add david is person
add david is born ·· ⟨date_time ·· 1700000000⟩
";

    let document = parse_knowledge(source, &aliases, &knowledge, || {
        next += 1;
        Atom(next)
    })
    .unwrap();

    assert_eq!(document.additions.len(), 4);

    let printed = print_knowledge(&document, &aliases);
    let reparsed = parse_knowledge(&printed, &aliases, &knowledge, || Atom(0)).unwrap();

    assert_eq!(document, reparsed);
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

    let object = parse_object("0", &aliases, &knowledge).unwrap();
    assert_eq!(print_object(&object, &aliases), "zero");

    let bare = Aliases::new();
    assert_eq!(print_object(&object, &bare), format!("@{}", Atom::ZERO.0));
}

#[test]
fn parses_and_prints_multi_line_collections() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    let source = "⟨\n    literal 1,\n    literal 2\n⟩";

    let object = parse_object(source, &aliases, &knowledge).unwrap();
    assert_eq!(print_object(&object, &aliases), "⟨literal 1, literal 2⟩");
}

#[test]
fn aliases_apply_to_every_object() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();
    let mut aliases_with_f = aliases.clone();

    let function = parse_object("$x |-> $x", &aliases, &knowledge).unwrap();
    aliases_with_f.insert("identity", function.clone()).unwrap();

    assert_eq!(print_object(&function, &aliases_with_f), "identity");
    assert_eq!(
        parse_object("identity", &aliases_with_f, &knowledge).unwrap(),
        function
    );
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

    let quoted = parse_object("literal (1 + 2)", &aliases, &knowledge).unwrap();
    let unquoted = parse_object("literal 1 + literal 2", &aliases, &knowledge).unwrap();

    assert_ne!(quoted, unquoted);
}

#[test]
fn round_trips_objects_with_non_node_children() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    let reparse = |object: &Object| {
        let text = print_object(object, &aliases);
        parse_object(&text, &aliases, &knowledge)
            .unwrap_or_else(|error| panic!("printed {text:?}, which does not compile: {error}"))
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

/// A tiny deterministic pseudo-random generator for the round-trip corpus.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        if limit == 0 {
            0
        } else {
            usize::try_from(self.next() % u64::try_from(limit).unwrap()).unwrap()
        }
    }
}

fn random_object(rng: &mut Rng, depth: u32) -> Object {
    let choice = if depth == 0 {
        rng.below(5)
    } else {
        rng.below(9)
    };

    match choice {
        0 => Object::Atom(everything::model::Atom(u128::from(rng.next()))),
        1 => integer(i64::try_from(rng.below(2_000_000)).unwrap() - 1_000_000),
        2 => {
            let characters = [
                'a', 'Z', '0', ' ', '"', '\\', '\n', '\t', '\u{7f}', 'é', '😀',
            ];
            let length = rng.below(5);
            let text: String = (0..length)
                .map(|_| characters[rng.below(characters.len())])
                .collect();
            Object::Composite(Composite::from(text.as_str()))
        }
        3 => {
            let characters = ['a', '\'', '"', '\\', '\n', '\u{7f}', 'é'];
            let character = characters[rng.below(characters.len())];
            Object::Composite(Composite::Character(
                everything::model::CharacterComposite {
                    representing: character,
                },
            ))
        }
        4 => Object::Composite(Composite::Byte(everything::model::ByteComposite(
            u8::try_from(rng.below(256)).unwrap(),
        ))),
        5 => Object::Construction(Construction::new(
            random_object(rng, depth - 1),
            random_object(rng, depth - 1),
        )),
        6 => {
            let length = rng.below(4);
            let members: Vec<Object> = (0..length).map(|_| random_object(rng, depth - 1)).collect();
            composite(members)
        }
        7 => {
            let length = rng.below(4);
            let items: Vec<Object> = (0..length).map(|_| random_object(rng, depth - 1)).collect();
            Object::Composite(Composite::from_set_items(&items))
        }
        _ => {
            let length = rng.below(4);
            let items: Vec<Object> = (0..length).map(|_| random_object(rng, depth - 1)).collect();

            let mut list = Object::Composite(Composite::empty());
            for item in items.into_iter().rev() {
                list = composite(vec![
                    property(Atom::LIST_ITEM, item),
                    property(Atom::LIST_TAIL, list),
                ]);
            }
            list
        }
    }
}

#[test]
fn round_trips_random_objects() {
    let aliases = Aliases::new();
    let knowledge = Knowledge::empty();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);

    for _ in 0..1000 {
        let object = random_object(&mut rng, 4);
        let text = print_object(&object, &aliases);
        let reparsed = parse_object(&text, &aliases, &knowledge)
            .unwrap_or_else(|error| panic!("printed {text:?}, which does not compile: {error}"));

        assert_eq!(object, reparsed, "printed as {text:?}");
        assert_eq!(text, print_object(&reparsed, &aliases), "not canonical");
    }
}

fn random_node(rng: &mut Rng, depth: u32) -> everything::compute::Node {
    use everything::compute::Node;

    let choice = if depth == 0 {
        rng.below(4)
    } else {
        rng.below(14)
    };

    match choice {
        0 => Node::Literal(random_object(rng, 1)),
        1 => Node::Parameter {
            depth: u32::try_from(rng.below(3)).unwrap(),
        },
        2 => Node::FunctionSelf {
            depth: u32::try_from(rng.below(3)).unwrap(),
        },
        3 => Node::Literal(random_object(rng, 2)),
        4 => Node::Add {
            first: random_node(rng, depth - 1).into(),
            second: random_node(rng, depth - 1).into(),
        },
        5 => Node::Multiply {
            first: random_node(rng, depth - 1).into(),
            second: random_node(rng, depth - 1).into(),
        },
        6 => Node::Not(random_node(rng, depth - 1).into()),
        7 => Node::Equal {
            first: random_node(rng, depth - 1).into(),
            second: random_node(rng, depth - 1).into(),
        },
        8 => Node::And {
            first: random_node(rng, depth - 1).into(),
            second: random_node(rng, depth - 1).into(),
        },
        9 => Node::If {
            condition: random_node(rng, depth - 1).into(),
            then: random_node(rng, depth - 1).into(),
            otherwise: random_node(rng, depth - 1).into(),
        },
        10 => Node::Call {
            callee: random_node(rng, depth - 1).into(),
            with: random_node(rng, depth - 1).into(),
        },
        11 => Node::function(random_node(rng, depth - 1)),
        12 => {
            let length = 1 + rng.below(3);
            Node::NewSet {
                items: (0..length)
                    .map(|_| random_node(rng, depth - 1).into())
                    .collect(),
            }
        }
        13 => Node::NewConstruction {
            constructor: random_node(rng, depth - 1).into(),
            value: random_node(rng, depth - 1).into(),
        },
        _ => unreachable!(),
    }
}

#[test]
fn round_trips_random_nodes() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();
    let mut rng = Rng(0xDEAD_BEEF_CAFE_F00D);

    for _ in 0..500 {
        let node = random_node(&mut rng, 5);
        let object = node.into_object();

        let text = print_object(&object, &aliases);
        let reparsed = parse_object(&text, &aliases, &knowledge)
            .unwrap_or_else(|error| panic!("printed {text:?}, which does not compile: {error}"));

        assert_eq!(object, reparsed, "printed as {text:?}");

        let node = parse_node(&text, &aliases, &knowledge)
            .unwrap_or_else(|error| panic!("printed {text:?}, which is not a node: {error}"));

        assert_eq!(object, node.into_object(), "printed as {text:?}");
    }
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
    assert_eq!(parse_object(&text, &aliases, &knowledge).unwrap(), multiply);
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
    assert_eq!(parse_object(&text, &aliases, &knowledge).unwrap(), function);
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
    assert_eq!(parse_object(&text, &aliases, &knowledge).unwrap(), function);
}
