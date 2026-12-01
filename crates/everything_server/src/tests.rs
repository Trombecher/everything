use everything::{
    base::BASE,
    knowledge::{Knowledge, Properties, Statement},
    model::{Atom, Composite, Construction, Object},
};

use super::{
    pending_statement_changes,
    routes_v1::validation_response,
    wire::{JsonObject, JsonValidationResponse},
};

#[test]
fn empty_knowledge_is_valid() {
    let response = validation_response(&Knowledge::empty());

    assert_eq!(
        response,
        JsonValidationResponse::Valid { statement_count: 0 }
    );
}

#[test]
fn validation_reports_a_missing_base_property_constructor() {
    let mut knowledge = Knowledge::empty();
    knowledge.add_statement(Statement {
        atom: Atom(1),
        object: Object::Atom(Atom(2)),
    });

    let json =
        serde_json::to_value(validation_response(&knowledge)).expect("the response serializes");

    assert_eq!(json["kind"], "invalid");
    assert_eq!(json["statementCount"], 1);
    assert_eq!(json["error"]["kind"], "baseAtomNotPropertyConstructor");
    assert_eq!(
        json["error"]["atom"],
        Atom::PROPERTY_CONSTRUCTOR.0.to_string()
    );
}

#[test]
fn validation_returns_the_structural_diagnostic_of_invalid_knowledge() {
    let mut knowledge = BASE.clone();
    knowledge.add_statement(Statement {
        atom: Atom(1),
        object: Construction::new(Atom(2).into(), Object::Atom(Atom(3))).into(),
    });

    let statement_count = knowledge
        .clone()
        .known_atoms()
        .map(|atom| knowledge.properties_of_atom(&atom).size())
        .sum::<u64>();

    let json =
        serde_json::to_value(validation_response(&knowledge)).expect("the response serializes");

    assert_eq!(json["kind"], "invalid");
    assert_eq!(json["statementCount"], statement_count);
    assert_eq!(json["error"]["kind"], "invalidStatement");
    assert_eq!(json["error"]["atom"], "1");
    assert_eq!(json["error"]["property"]["type"], "construction");
    assert_eq!(json["error"]["cause"]["kind"], "invalidObject");
    assert_eq!(
        json["error"]["cause"]["cause"]["kind"],
        "notAPropertyConstructor"
    );
}

#[test]
fn empty_text_and_empty_composite_are_the_same_statement() {
    let atom = Atom(1);
    let empty_text = Object::from(JsonObject::Text {
        text: String::new(),
    });
    let empty_composite = Object::Composite(Composite::empty());

    assert_eq!(empty_text, empty_composite);

    let (adds, removes) = pending_statement_changes(
        atom,
        vec![empty_text],
        vec![empty_composite],
        &Properties::empty(),
    );

    assert_eq!(
        adds,
        vec![Statement {
            atom,
            object: Object::Composite(Composite::empty()),
        }]
    );
    assert!(removes.is_empty());
}

#[test]
fn an_alias_of_an_existing_statement_is_not_written() {
    let atom = Atom(1);
    let empty_text = Object::from(JsonObject::Text {
        text: String::new(),
    });
    let current = Properties::from([Object::Composite(Composite::empty())]);

    let (adds, removes) = pending_statement_changes(
        atom,
        vec![empty_text],
        vec![Object::Composite(Composite::empty())],
        &current,
    );

    assert!(adds.is_empty());
    assert!(removes.is_empty());
}

#[test]
fn changes_are_deduplicated_and_filtered_by_the_current_properties() {
    let atom = Atom(1);
    let existing = Object::Atom(Atom(1));
    let added = Object::Atom(Atom(2));
    let current = Properties::from([existing.clone()]);

    let (adds, removes) = pending_statement_changes(
        atom,
        vec![added.clone(), added.clone()],
        vec![existing.clone(), existing.clone()],
        &current,
    );

    assert_eq!(
        adds,
        vec![Statement {
            atom,
            object: added,
        }]
    );
    assert_eq!(
        removes,
        vec![Statement {
            atom,
            object: existing,
        }]
    );
}
