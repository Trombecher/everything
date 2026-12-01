use everything::model::{Atom, Composite, Object};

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
