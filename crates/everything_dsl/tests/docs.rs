//! Compiles the knowledge documents that the documentation shows, and checks
//! that the agent guides cover every node kind.
//!
//! The examples are not copied into the test. They are read from the pages, so
//! an example that stops compiling fails here before a reader finds it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use everything::{base::BASE_WITH_NAMES, compute::NodeKind, model::Atom};
use everything_dsl::{Aliases, parse_knowledge};

/// The first id handed out for `%alias% = new`.
///
/// Far above anything in [`BASE_WITH_NAMES`], so a fresh atom cannot collide
/// with a built-in one.
const FIRST_FRESH_ATOM: u128 = 1 << 100;

/// The directories whose pages may contain agent text.
const DOCUMENTATION: [&str; 3] = ["spec", "agent", "public"];

/// Returns every Markdown page of the documentation, in a stable order.
fn pages() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    let mut pages = Vec::new();

    for directory in DOCUMENTATION {
        let entries = std::fs::read_dir(root.join(directory))
            .unwrap_or_else(|error| panic!("cannot read `{directory}`: {error}"));

        for entry in entries {
            let path = entry.expect("a readable directory entry").path();

            if path.extension().is_some_and(|extension| extension == "md") {
                pages.push(path);
            }
        }
    }

    pages.sort();
    pages
}

/// Returns `true` iff `line` is one line of a knowledge document (`§6`).
///
/// Knowledge documents are written at the left margin. Indented lines are
/// continuations of a surrounding example, and `%` marks a metavariable, so
/// neither can be compiled.
fn is_knowledge_line(line: &str) -> bool {
    if line.contains('%') || line.starts_with([' ', '\t']) {
        return false;
    }

    if let Some(rest) = line.strip_prefix("add ") {
        return !rest.trim().is_empty();
    }

    if let Some(rest) = line.strip_prefix("remove ") {
        return !rest.trim().is_empty();
    }

    let Some((name, object)) = line.split_once(" = ") else {
        return false;
    };

    !object.trim().is_empty()
        && !name.is_empty()
        && name
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_lowercase() || first == '_')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
}

/// A knowledge document found in a page, with the line it starts on.
struct Example {
    line: usize,
    document: String,
}

/// Extracts the knowledge documents of one page.
///
/// Only fenced code blocks are searched. Within a block, a document is a run of
/// knowledge lines; blank lines continue a run, and any other line ends it. A
/// run that never leaves the block is the usual case, and a run after a request
/// line is the case of the HTTP examples in the guides.
fn examples(markdown: &str) -> Vec<Example> {
    let mut examples = Vec::new();
    let mut run = Vec::new();
    let mut start = 0;
    let mut in_fence = false;

    let finish = |run: &mut Vec<String>, start: usize, examples: &mut Vec<Example>| {
        if !run.is_empty() {
            examples.push(Example {
                line: start,
                document: run.join("\n"),
            });
            run.clear();
        }
    };

    for (offset, line) in markdown.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            finish(&mut run, start, &mut examples);
            in_fence = !in_fence;
            continue;
        }

        if !in_fence {
            continue;
        }

        if is_knowledge_line(line) {
            if run.is_empty() {
                start = offset + 1;
            }

            run.push(line.to_owned());
        } else if !line.trim().is_empty() {
            finish(&mut run, start, &mut examples);
        }
    }

    finish(&mut run, start, &mut examples);
    examples
}

/// Compiles every example, applies it to a knowledge that grows page by page,
/// and validates the result.
///
/// Examples in one page are compiled in document order, because later examples
/// build on the knowledge of earlier ones. Aliases do not carry over: an
/// example must define every name it uses or spell the atom as `@id`. Pages do
/// not share definitions either: each page starts from [`BASE_WITH_NAMES`].
#[test]
fn documentation_examples_compile_and_validate() {
    let mut failures = Vec::new();
    let mut examples_seen = 0;

    for page in pages() {
        let markdown = std::fs::read_to_string(&page)
            .unwrap_or_else(|error| panic!("cannot read `{}`: {error}", page.display()));
        let mut knowledge = (*BASE_WITH_NAMES).clone();
        let mut fresh_atoms = 0_u128;

        for example in examples(&markdown) {
            examples_seen += 1;

            let aliases = Aliases::with_known_atoms();
            let document = match parse_knowledge(&example.document, &aliases, &knowledge, || {
                fresh_atoms += 1;
                Atom(FIRST_FRESH_ATOM + fresh_atoms)
            }) {
                Ok(parsed) => parsed.value,
                Err(error) => {
                    failures.push(format!("{}:{}: {error}", page.display(), example.line));
                    continue;
                }
            };

            document.apply(&mut knowledge);

            if let Err(error) = knowledge.is_valid() {
                failures.push(format!(
                    "{}:{}: the example produces an invalid knowledge: {error}",
                    page.display(),
                    example.line
                ));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "the documentation has examples that do not compile:\n{}",
        failures.join("\n")
    );
    assert!(examples_seen > 0, "the documentation has no examples");
}

/// The section of `docs/agent/computation.md` that covers `kind`.
///
/// The match is exhaustive: a new node kind does not compile until the guide
/// has a section for it.
macro_rules! headings {
    ($($kind:ident => $heading:literal),* $(,)?) => {
        /// Every node kind and the guide section that covers it.
        fn headings() -> Vec<(NodeKind, &'static str)> {
            vec![$( (NodeKind::$kind, $heading) ),*]
        }

        /// Proves that [`headings`] is exhaustive.
        #[allow(dead_code)]
        fn heading_of(kind: NodeKind) -> &'static str {
            match kind {
                $( NodeKind::$kind => $heading, )*
            }
        }
    };
}

headings! {
    Function => "Functions",
    Literal => "Literals",
    FunctionSelfReference => "Function Self-References",
    Parameter => "Parameter References",
    Call => "Function Application (Call)",
    SetCount => "Set Count",
    ListLength => "List Length",
    PropertiesOf => "Properties Of",
    CompositeFromSet => "Composite From Set",
    HasASetItem => "Has a Set Item",
    HasProperty => "Has Property",
    Not => "Logical Not",
    And => "Logical And",
    Or => "Logical Or",
    Equal => "Equality",
    Xor => "Logical XOr",
    Add => "Addition",
    SetUnion => "Set Union",
    SetIntersection => "Set Intersection",
    SetDifference => "Set Difference",
    SetMap => "Set Map",
    SetFilter => "Set Filter",
    Less => "Less Than",
    If => "Conditional Nodes",
    SetUnwrap => "Set Unwrap",
    Multiply => "Multiplication",
    IsAtom => "Is Atom",
    SetEvery => "Set Every",
    SetAny => "Set Any",
    QueryAtomsWithProperty => "Query Atoms With Property",
    QueryAtomsWithConstructor => "Query Atoms With Constructor",
    QueryConstructionValues => "Query Construction Values",
    QueryConstructions => "Query Constructions",
    SetContains => "Set Contains",
    IsConstruction => "Is Construction",
    IsComposite => "Is Composite",
    IsInteger => "Is Integer",
    IsCharacter => "Is Character",
    IsText => "Is Text",
    IsByte => "Is Byte",
    IsBytes => "Is Bytes",
    IsNode => "Is Node",
    IsCanonicalList => "Is Canonical List",
    SetFold => "Set Fold",
    NewConstruction => "New Construction",
    NewSet => "New Set",
    NewComposite => "New Composite",
    ConstructionConstructor => "Construction Constructor and Value",
    ConstructionValue => "Construction Constructor and Value",
}

#[test]
fn computation_guide_covers_every_node_kind() {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/agent/computation.md");
    let markdown = std::fs::read_to_string(&page)
        .unwrap_or_else(|error| panic!("cannot read `{}`: {error}", page.display()));

    let sections = markdown
        .lines()
        .filter_map(|line| {
            line.strip_prefix("### ")
                .or_else(|| line.strip_prefix("## "))
        })
        .collect::<HashSet<_>>();

    for (kind, heading) in headings() {
        assert!(
            sections.contains(heading),
            "`{kind}` is not covered: `docs/agent/computation.md` has no `{heading}` section"
        );
    }
}
