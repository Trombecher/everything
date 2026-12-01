use super::{
    ConstructRef, MULTI, UNARY, builtin_atom, construct, is_reserved, is_valid_alias_name,
    is_valid_binding_name,
};

#[test]
fn constructs_are_found_by_name() {
    assert!(matches!(construct("map"), Some(ConstructRef::Multi(_))));
    assert!(matches!(construct("count"), Some(ConstructRef::Unary(_))));
    assert!(construct("literal").is_none());
}

#[test]
fn construct_names_are_reserved() {
    for construct in MULTI.iter().map(|construct| construct.name) {
        assert!(is_reserved(construct), "{construct} is not reserved");
    }

    for construct in UNARY.iter().map(|construct| construct.name) {
        assert!(is_reserved(construct), "{construct} is not reserved");
    }
}

#[test]
fn built_in_atom_names_are_reserved() {
    assert_eq!(builtin_atom("true"), Some(everything::model::Atom::TRUE));
    assert_eq!(
        builtin_atom("node_add_first"),
        Some(everything::model::Atom::NODE_ADD_FIRST)
    );
    assert!(builtin_atom("person").is_none());
    assert!(is_reserved("zero"));
    assert!(is_reserved("undefined"));
}

#[test]
fn alias_names_exclude_reserved_words_and_underscore() {
    assert!(is_valid_alias_name("person"));
    assert!(is_valid_alias_name("_person"));
    assert!(!is_valid_alias_name("_"));
    assert!(!is_valid_alias_name("1person"));
    assert!(!is_valid_alias_name("is"));
    assert!(!is_valid_alias_name("literal"));
}

#[test]
fn binding_names_are_identifier_like() {
    assert!(is_valid_binding_name("x"));
    assert!(is_valid_binding_name("_"));
    assert!(is_valid_binding_name("0"));
    assert!(is_valid_binding_name("a_b"));
    assert!(!is_valid_binding_name(""));
    assert!(!is_valid_binding_name("a b"));
    assert!(!is_valid_binding_name("^"));
}
