use everything::{knowledge::Knowledge, model::Atom};

use crate::{alias::Aliases, parse_knowledge, print_knowledge, print_statement};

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
    .unwrap()
    .value;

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
    .unwrap()
    .value;

    assert_eq!(document.additions.len(), 4);

    let printed = print_knowledge(&document, &aliases);
    let reparsed = parse_knowledge(&printed, &aliases, &knowledge, || Atom(0))
        .unwrap()
        .value;

    assert_eq!(document, reparsed);
}

#[test]
fn prints_definitions_before_changes() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();
    let mut next = 0;

    let document = parse_knowledge("x = new\nadd x is @2\n", &aliases, &knowledge, || {
        next += 1;
        Atom(next)
    })
    .unwrap()
    .value;

    let printed = print_knowledge(&document, &aliases);

    assert_eq!(printed, "x = @1\nadd x is @2\n");

    let reparsed = parse_knowledge(&printed, &aliases, &knowledge, || Atom(0))
        .unwrap()
        .value;

    assert_eq!(document, reparsed);
}

#[test]
fn preserves_definition_order_independent_of_name_order() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    // `z` must be defined before `a` can refer to it, even though `a` sorts
    // first. Printing in alphabetical order would emit `a = z` too early.
    let document = parse_knowledge("z = @1\na = z\nadd a is z\n", &aliases, &knowledge, || {
        Atom(0)
    })
    .unwrap()
    .value;

    assert_eq!(document.definition_order, ["z", "a"]);

    let printed = print_knowledge(&document, &aliases);

    assert_eq!(printed, "z = @1\na = z\nadd a is a\n");

    let reparsed = parse_knowledge(&printed, &aliases, &knowledge, || Atom(0))
        .unwrap()
        .value;

    assert_eq!(document, reparsed);
}

#[test]
fn new_definitions_round_trip_with_generated_atoms() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();
    let mut next = 0;

    let document = parse_knowledge("x = new\n", &aliases, &knowledge, || {
        next += 1;
        Atom(next)
    })
    .unwrap()
    .value;

    let printed = print_knowledge(&document, &aliases);

    assert_eq!(printed, "x = @1\n");

    let reparsed = parse_knowledge(&printed, &aliases, &knowledge, || -> Atom {
        panic!("the printed document must not need a fresh atom")
    })
    .unwrap()
    .value;

    assert_eq!(document, reparsed);
}
