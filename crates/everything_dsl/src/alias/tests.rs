use everything::{
    knowledge::{Knowledge, Statement},
    model::{Atom, Composite, Construction, Object},
};

use super::Aliases;

#[test]
fn inserts_and_reads_aliases() {
    let mut aliases = Aliases::new();

    aliases.insert("x", Atom(7).into()).unwrap();
    aliases
        .insert("y", Object::Composite(Composite::from("text")))
        .unwrap();

    assert_eq!(aliases.get("x"), Some(&Atom(7).into()));
    assert_eq!(aliases.len(), 2);
    assert!(!aliases.is_empty());
}

#[test]
fn rejects_reserved_names() {
    let mut aliases = Aliases::new();

    for name in [
        "_",
        "true",
        "zero",
        "node_function",
        "count",
        "is",
        "let",
        "if",
        "literal",
        "build",
        "add",
    ] {
        assert!(
            aliases.insert(name, Atom(1).into()).is_err(),
            "accepted {name}"
        );
    }
}

#[test]
fn rejects_malformed_names() {
    let mut aliases = Aliases::new();

    for name in ["", "1x", "a b", "a-b", "🙂"] {
        assert!(
            aliases.insert(name, Atom(1).into()).is_err(),
            "accepted {name:?}"
        );
    }
}

#[test]
fn known_atoms_are_seeded() {
    let aliases = Aliases::with_known_atoms();

    assert_eq!(aliases.get("zero"), Some(&Atom::ZERO.into()));
    assert_eq!(aliases.get("true"), Some(&Atom::TRUE.into()));
    assert_eq!(
        aliases.get("node_function"),
        Some(&Atom::NODE_FUNCTION.into())
    );
}

fn name_statement(name: &str) -> Object {
    Construction::new(Atom::NAME.into(), Composite::from(name).into()).into()
}

#[test]
fn names_are_taken_from_the_knowledge() {
    let atom = Atom(1);
    let mut knowledge = Knowledge::empty();
    knowledge.add_statement(Statement {
        atom,
        object: name_statement("person"),
    });

    let aliases = Aliases::with_knowledge(&knowledge);

    assert_eq!(aliases.get("person"), Some(&atom.into()));
    // Built-in names are still available.
    assert_eq!(aliases.get("zero"), Some(&Atom::ZERO.into()));
}

#[test]
fn names_that_are_not_valid_aliases_are_skipped() {
    let atom = Atom(1);
    let mut knowledge = Knowledge::empty();

    for name in ["_", "true", "not a name"] {
        knowledge.add_statement(Statement {
            atom,
            object: name_statement(name),
        });
    }

    let aliases = Aliases::with_knowledge(&knowledge);

    assert_eq!(aliases.get("_"), None);
    assert_eq!(aliases.get("not a name"), None);
    // A reserved built-in name still refers to the built-in atom.
    assert_eq!(aliases.get("true"), Some(&Atom::TRUE.into()));
}

#[test]
fn non_name_statements_are_ignored() {
    let atom = Atom(1);
    let mut knowledge = Knowledge::empty();
    knowledge.add_statement(Statement {
        atom,
        object: Construction::new(Atom::NAME.into(), Object::Atom(Atom(2))).into(),
    });

    let aliases = Aliases::with_knowledge(&knowledge);

    assert_eq!(aliases.len(), Aliases::with_known_atoms().len());
}
