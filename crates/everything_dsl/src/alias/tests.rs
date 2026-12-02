use everything::model::{Atom, Composite, Construction, Object};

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
fn definitions_and_builtins_are_separate() {
    let mut aliases = Aliases::with_known_atoms();
    let builtin_count = aliases.len();

    aliases.insert("x", Atom(7).into()).unwrap();

    assert_eq!(aliases.builtins().count(), builtin_count);
    assert_eq!(aliases.definitions().count(), 1);
    assert_eq!(
        aliases
            .definitions()
            .map(|(name, _)| name)
            .collect::<Vec<_>>(),
        ["x"]
    );
    assert_eq!(aliases.len(), builtin_count + 1);
}

#[test]
fn iterates_over_builtins_before_definitions() {
    let mut aliases = Aliases::new();
    aliases.insert("y", Atom(2).into()).unwrap();
    aliases.insert("a", Atom(1).into()).unwrap();

    assert_eq!(
        aliases
            .definitions()
            .map(|(name, _)| name)
            .collect::<Vec<_>>(),
        ["a", "y"]
    );

    let aliases = Aliases::with_known_atoms();
    let names: Vec<&str> = aliases.builtins().map(|(name, _)| name).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();

    assert_eq!(names, sorted);
    assert_eq!(aliases.iter().count(), aliases.len());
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
fn rejecting_a_builtin_name_does_not_alter_the_builtin() {
    let mut aliases = Aliases::with_known_atoms();
    let before = aliases.len();

    assert!(aliases.insert("zero", Atom(1).into()).is_err());

    assert_eq!(aliases.get("zero"), Some(&Atom::ZERO.into()));
    assert_eq!(aliases.len(), before);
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
    assert_eq!(aliases.builtins().count(), aliases.len());
    assert_eq!(aliases.definitions().count(), 0);
}

/// A `name ·· "text"` object is ordinary knowledge, not an alias definition.
///
/// Aliases come only from built-ins and from explicit definitions, so an alias
/// table that has never seen such an object cannot resolve its text.
#[test]
fn name_statements_do_not_define_aliases() {
    let statement: Object =
        Construction::new(Atom::NAME.into(), Composite::from("person").into()).into();
    let aliases = Aliases::with_known_atoms();

    let Object::Construction(Construction { value, .. }) = &statement else {
        panic!("a name statement is a construction");
    };
    let Object::Composite(Composite::Text(name)) = value.as_ref() else {
        panic!("a name statement names a text");
    };

    assert_eq!(name.as_str(), "person");
    assert_eq!(aliases.get(name.as_str()), None);
    assert_eq!(aliases.definitions().count(), 0);
}
