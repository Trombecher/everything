use std::collections::HashSet;

use everything::compute::NodeKind;

use super::{
    ConstructRef, FORMS, Form, MULTI, UNARY, builtin_atom, construct, form, is_reserved,
    is_valid_alias_name, is_valid_binding_name,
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

#[test]
fn every_construct_writes_its_own_kind() {
    for construct in MULTI {
        assert!(
            matches!(form(construct.kind), Form::Construct(name) if name == construct.name),
            "`{}` is not the form of {}",
            construct.name,
            construct.kind
        );
    }

    for construct in UNARY {
        assert!(
            matches!(form(construct.kind), Form::Construct(name) if name == construct.name),
            "`{}` is not the form of {}",
            construct.name,
            construct.kind
        );
    }
}

#[test]
fn every_form_names_a_construct_of_its_kind() {
    for &(kind, node_form) in FORMS {
        let Form::Construct(name) = node_form else {
            continue;
        };

        let construct = construct(name).unwrap_or_else(|| panic!("`{name}` is not a construct"));

        assert_eq!(construct.kind(), kind, "`{name}` writes the wrong kind");
    }
}

#[test]
fn every_kind_and_every_construct_has_exactly_one_form() {
    let kinds = FORMS
        .iter()
        .map(|(kind, _)| format!("{kind:?}"))
        .collect::<HashSet<_>>();

    assert_eq!(kinds.len(), FORMS.len(), "a node kind has several forms");

    let construct_forms = FORMS
        .iter()
        .filter_map(|(_, node_form)| match node_form {
            Form::Construct(name) => Some(*name),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(
        construct_forms.len(),
        MULTI.len() + UNARY.len(),
        "a construct has no form"
    );

    for construct in MULTI.iter().map(|construct| construct.name) {
        assert_eq!(
            construct_forms
                .iter()
                .filter(|name| **name == construct)
                .count(),
            1,
            "`{construct}` has several forms"
        );
    }

    for construct in UNARY.iter().map(|construct| construct.name) {
        assert_eq!(
            construct_forms
                .iter()
                .filter(|name| **name == construct)
                .count(),
            1,
            "`{construct}` has several forms"
        );
    }
}

/// One table row of a documentation page: a construct call and the properties
/// its object is made of.
struct ConstructRow {
    name: String,
    labels: Vec<String>,
    properties: Vec<String>,
}

/// Reads the construct rows of a documentation page.
///
/// A row is a Markdown table row whose first cell is a backticked construct
/// call. The properties are the `node_`-prefixed names anywhere else in the
/// row. `build` rows have a syntax but no construct name and are skipped.
fn construct_rows(text: &str) -> Vec<ConstructRow> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line.strip_prefix("| `")?;
            let (syntax, rest) = rest.split_once('`')?;
            let (name, arguments) = syntax.split_once('(')?;
            let name = name.trim();
            let arguments = arguments.strip_suffix(')')?;

            if name == "build" {
                return None;
            }

            // `subject = %a%, property = %b%` in the spec and `subject,
            // property` in the grammar card are both labelled. A unary form
            // has a single `%x%` argument, which is not an identifier.
            let labels = arguments
                .split(", ")
                .map(|argument| argument.split(" = ").next().expect("an argument"))
                .take_while(|argument| {
                    !argument.is_empty()
                        && argument
                            .chars()
                            .all(|character| character.is_ascii_lowercase() || character == '_')
                })
                .map(str::to_owned)
                .collect();

            let properties = rest
                .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
                .filter(|word| word.starts_with("node_"))
                .map(str::to_owned)
                .collect();

            Some(ConstructRow {
                name: name.to_owned(),
                labels,
                properties,
            })
        })
        .collect()
}

/// Returns the substring between `start` and `end`.
fn section<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("the documentation has no `{start}`"))
        + start.len();
    let to = text[from..]
        .find(end)
        .unwrap_or_else(|| panic!("`{start}` is not followed by `{end}`"));

    &text[from..from + to]
}

/// Returns the contents of every backticked span, in order.
fn backticked(text: &str) -> impl Iterator<Item = &str> {
    text.split('`')
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .map(|(_, span)| span)
}

/// Returns the first row of `text` whose syntax cell is `syntax`.
fn table_row<'a>(text: &'a str, syntax: &str) -> &'a str {
    text.lines()
        .find(|line| line.trim().starts_with(&format!("| `{syntax}`")))
        .unwrap_or_else(|| panic!("the documentation has no `{syntax}` row"))
}

/// Reads one of the documentation pages of this repository.
fn documentation(page: &str) -> String {
    let path = format!("{}/../../docs/{page}", env!("CARGO_MANIFEST_DIR"));

    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("cannot read `{path}`: {error}"))
}

#[test]
fn spec_construct_table_matches_the_construct_table() {
    let spec = documentation("spec/Agent Text Format.md");
    let rows = construct_rows(section(
        &spec,
        "### 7.2 Language constructs",
        "### 7.3 Dynamic construction",
    ));

    assert_eq!(rows.len(), MULTI.len(), "the spec and the table differ");

    let mut documented = rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>();
    let mut implemented = MULTI
        .iter()
        .map(|construct| construct.name)
        .collect::<Vec<_>>();
    documented.sort_unstable();
    implemented.sort_unstable();
    assert_eq!(documented, implemented);

    for row in rows {
        let construct = MULTI
            .iter()
            .find(|construct| construct.name == row.name)
            .unwrap_or_else(|| panic!("the table has no `{}`", row.name));

        let labels = construct
            .children
            .iter()
            .map(|child| child.label)
            .collect::<Vec<_>>();
        assert_eq!(row.labels, labels, "`{}` has different labels", row.name);

        let properties = construct
            .children
            .iter()
            .map(|child| {
                child
                    .property
                    .known_name()
                    .unwrap_or_else(|| panic!("`{}` has an unknown atom", row.name))
            })
            .collect::<Vec<_>>();
        assert_eq!(
            row.properties, properties,
            "`{}` has different properties",
            row.name
        );
    }
}

#[test]
fn spec_unary_forms_match_the_construct_table() {
    let spec = documentation("spec/Agent Text Format.md");
    let unary = section(
        section(
            &spec,
            "### 7.2 Language constructs",
            "### 7.3 Dynamic construction",
        ),
        "**Unary forms**",
        "**Dynamic construction**",
    );

    let names = backticked(unary)
        .filter(|span| {
            !span.starts_with("node_")
                && !span.is_empty()
                && span
                    .chars()
                    .all(|character| character.is_ascii_lowercase() || character == '_')
        })
        .collect::<Vec<_>>();
    let expected_names = UNARY
        .iter()
        .map(|construct| construct.name)
        .collect::<Vec<_>>();
    assert_eq!(names, expected_names, "the spec lists different constructs");

    let properties = backticked(unary)
        .flat_map(|span| {
            span.split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        })
        .filter(|word| word.starts_with("node_"))
        .collect::<Vec<_>>();
    let expected_properties = UNARY
        .iter()
        .map(|construct| {
            construct
                .property
                .known_name()
                .unwrap_or_else(|| panic!("`{}` has an unknown atom", construct.name))
        })
        .collect::<Vec<_>>();
    assert_eq!(properties, expected_properties);
}

#[test]
fn spec_operator_forms_match_the_form_table() {
    let spec = documentation("spec/Agent Text Format.md");
    let operators = section(
        &spec,
        "### 7.2 Language constructs",
        "### 7.3 Dynamic construction",
    )
    .lines()
    .filter(|line| line.starts_with("| `%a% ") || line.starts_with("| `not "))
    .collect::<Vec<_>>()
    .join("\n");

    for &(kind, node_form) in FORMS {
        let (Form::Operator(operator) | Form::Prefix(operator)) = node_form else {
            continue;
        };

        assert!(
            operators.contains(&format!("{operator} %")),
            "`{kind}` writes `{operator}`, which the spec does not document"
        );
    }
}

#[test]
fn spec_build_forms_match_the_form_table() {
    let spec = documentation("spec/Agent Text Format.md");
    let constructs = section(
        &spec,
        "### 7.2 Language constructs",
        "### 7.3 Dynamic construction",
    );
    let dynamic = section(&spec, "### 7.3 Dynamic construction", "#### 7.3.1 Lists");

    assert!(table_row(constructs, "build {%a%, %b%}").contains("node_new_set_item"));
    assert!(table_row(constructs, "build ⟨%a%, %b%⟩").contains("node_new_composite_property"));

    let construction = table_row(constructs, "build (%c% ·· %v%)");
    assert!(construction.contains("node_new_construction_constructor"));
    assert!(construction.contains("node_new_construction_value"));

    assert!(
        table_row(constructs, "build [%a%, %b%, …]").contains("the recursive lowering of §7.3.1")
    );
    assert!(table_row(dynamic, "build [%a%, %b%, …]").contains("the lowering of §7.3.1"));

    assert!(matches!(form(NodeKind::NewSet), Form::BuildSet));
    assert!(matches!(form(NodeKind::NewComposite), Form::BuildComposite));
    assert!(matches!(
        form(NodeKind::NewConstruction),
        Form::BuildConstruction
    ));
}

#[test]
fn grammar_card_matches_the_construct_table() {
    let grammar = documentation("agent/grammar.md");
    let rows = construct_rows(section(
        &grammar,
        "## Labelled constructs",
        "## Conditional",
    ));

    assert_eq!(
        rows.len(),
        MULTI.len() + UNARY.len(),
        "the grammar card and the table differ"
    );

    for row in rows {
        if let Some(construct) = MULTI.iter().find(|construct| construct.name == row.name) {
            let labels = construct
                .children
                .iter()
                .map(|child| child.label)
                .collect::<Vec<_>>();
            assert_eq!(row.labels, labels, "`{}` has different labels", row.name);

            let properties = construct
                .children
                .iter()
                .map(|child| {
                    child
                        .property
                        .known_name()
                        .unwrap_or_else(|| panic!("`{}` has an unknown atom", row.name))
                })
                .collect::<Vec<_>>();
            assert_eq!(
                row.properties, properties,
                "`{}` has different properties",
                row.name
            );
        } else if let Some(construct) = UNARY.iter().find(|construct| construct.name == row.name) {
            assert!(row.labels.is_empty(), "`{}` has labels", row.name);
            let property = construct
                .property
                .known_name()
                .unwrap_or_else(|| panic!("`{}` has an unknown atom", row.name));
            assert_eq!(row.properties, [property], "`{}` differs", row.name);
        } else {
            panic!("the table has no `{}`", row.name);
        }
    }
}
