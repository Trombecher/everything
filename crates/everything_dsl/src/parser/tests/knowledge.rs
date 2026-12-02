use everything::model::Atom;

use super::empty;

#[test]
fn rejects_non_atom_statement_subjects() {
    let (aliases, knowledge) = empty();

    let error =
        crate::parse_knowledge("add ⟨1⟩ is @2", &aliases, &knowledge, || Atom(0)).unwrap_err();

    assert!(error.message.contains("atom"), "{error}");
}

#[test]
fn definitions_shadow_the_table_and_are_ordered() {
    let (mut aliases, knowledge) = empty();
    aliases.insert("x".to_owned(), Atom(1).into()).unwrap();

    let document = crate::parse_knowledge("x = @9\nadd x is @2", &aliases, &knowledge, || Atom(0))
        .unwrap()
        .value;

    assert_eq!(document.additions.len(), 1);
    assert_eq!(document.additions[0].atom, Atom(9));
    assert_eq!(document.additions[0].object, Atom(2).into());
}

#[test]
fn new_generates_atoms() {
    let (aliases, knowledge) = empty();
    let mut next = 100;

    let document =
        crate::parse_knowledge("a = new\nb = new\nadd a is b", &aliases, &knowledge, || {
            next += 1;
            Atom(next)
        })
        .unwrap()
        .value;

    assert_eq!(document.additions.len(), 1);
    assert_eq!(document.additions[0].atom, Atom(101));
    assert_eq!(document.additions[0].object, Atom(102).into());
}

#[test]
fn duplicate_definitions_are_rejected() {
    let (aliases, knowledge) = empty();

    let error =
        crate::parse_knowledge("x = @1\nx = @2", &aliases, &knowledge, || Atom(0)).unwrap_err();

    assert!(error.message.contains("more than once"), "{error}");
}

#[test]
fn use_before_definition_is_rejected() {
    let (aliases, knowledge) = empty();

    let error = crate::parse_knowledge("add x is @1\nx = @2", &aliases, &knowledge, || Atom(0))
        .unwrap_err();

    assert!(error.message.contains("unknown alias"), "{error}");
}

#[test]
fn knowledge_documents_are_all_or_nothing() {
    let (aliases, knowledge) = empty();

    let error = crate::parse_knowledge("a = new\nadd a is person\n", &aliases, &knowledge, || {
        Atom(1)
    })
    .unwrap_err();

    assert!(error.message.contains("unknown alias"), "{error}");
}
