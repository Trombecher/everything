use everything::{
    knowledge::{Knowledge, Statement},
    model::{Atom, Object},
};

use super::{ChangeKind, KnowledgeDocument};

#[test]
fn applies_removals_before_additions() {
    let mut knowledge = Knowledge::empty();

    knowledge.add_statement(Statement {
        atom: Atom(1),
        object: Object::Atom(Atom(2)),
    });
    knowledge.add_statement(Statement {
        atom: Atom(3),
        object: Object::Atom(Atom(4)),
    });

    let document = KnowledgeDocument {
        removals: vec![Statement {
            atom: Atom(1),
            object: Object::Atom(Atom(2)),
        }],
        additions: vec![Statement {
            atom: Atom(1),
            object: Object::Atom(Atom(2)),
        }],
        ..KnowledgeDocument::default()
    };

    document.apply(&mut knowledge);

    assert!(
        knowledge
            .properties_of_atom(&Atom(1))
            .has(&Object::Atom(Atom(2)))
    );
    assert!(
        knowledge
            .properties_of_atom(&Atom(3))
            .has(&Object::Atom(Atom(4)))
    );
}

#[test]
fn changes_are_removals_then_additions() {
    let document = KnowledgeDocument {
        removals: vec![Statement {
            atom: Atom(1),
            object: Object::Atom(Atom(2)),
        }],
        additions: vec![Statement {
            atom: Atom(3),
            object: Object::Atom(Atom(4)),
        }],
        ..KnowledgeDocument::default()
    };

    let changes: Vec<_> = document.changes().map(|(kind, _)| kind).collect();

    assert_eq!(changes, vec![ChangeKind::Remove, ChangeKind::Add]);
    assert_eq!(ChangeKind::Add.keyword(), "add");
    assert_eq!(ChangeKind::Remove.keyword(), "remove");
}

#[test]
fn empty_documents_change_nothing() {
    let document = KnowledgeDocument::default();

    assert!(document.is_empty());
    assert_eq!(document.changes().count(), 0);
}
