//! The single table of language constructs.
//!
//! Every name, label, and property in this module is one-to-one with the
//! specification (`§7.2`) and is used by both the parser and the printer.

use everything::model::Atom;

#[cfg(test)]
mod tests;

/// A child of a labelled construct.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Child {
    /// The label written in text.
    pub label: &'static str,
    /// The property the child is stored under.
    pub property: Atom,
}

/// A construct written `name(label = expr, ...)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MultiConstruct {
    /// The construct name.
    pub name: &'static str,
    /// The labelled children.
    pub children: &'static [Child],
}

/// A construct written `name(expr)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnaryConstruct {
    /// The construct name.
    pub name: &'static str,
    /// The property the child is stored under.
    pub property: Atom,
}

/// A reference to a construct in the table.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ConstructRef {
    Multi(&'static MultiConstruct),
    Unary(&'static UnaryConstruct),
}

impl ConstructRef {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Multi(construct) => construct.name,
            Self::Unary(construct) => construct.name,
        }
    }
}

const fn child(label: &'static str, property: Atom) -> Child {
    Child { label, property }
}

/// The constructs that take labelled children.
pub(crate) static MULTI: &[MultiConstruct] = &[
    MultiConstruct {
        name: "has_property",
        children: &[
            child("subject", Atom::NODE_HAS_PROPERTY_SUBJECT),
            child("property", Atom::NODE_HAS_PROPERTY_PROPERTY),
        ],
    },
    MultiConstruct {
        name: "contains",
        children: &[
            child("element", Atom::NODE_SET_CONTAINS_ELEMENT),
            child("set", Atom::NODE_SET_CONTAINS_SET),
        ],
    },
    MultiConstruct {
        name: "values",
        children: &[
            child("object", Atom::NODE_CONSTRUCTION_VALUES_OBJECT),
            child(
                "constructor",
                Atom::NODE_CONSTRUCTION_VALUES_PROPERTY_CONSTRUCTOR,
            ),
        ],
    },
    MultiConstruct {
        name: "map",
        children: &[
            child("set", Atom::NODE_SET_MAP_SET),
            child("mapper", Atom::NODE_SET_MAP_MAPPER),
        ],
    },
    MultiConstruct {
        name: "filter",
        children: &[
            child("set", Atom::NODE_SET_FILTER_SET),
            child("predicate", Atom::NODE_SET_FILTER_FILTER),
        ],
    },
    MultiConstruct {
        name: "every",
        children: &[
            child("set", Atom::NODE_SET_EVERY_SET),
            child("predicate", Atom::NODE_SET_EVERY_PREDICATE),
        ],
    },
    MultiConstruct {
        name: "any",
        children: &[
            child("set", Atom::NODE_SET_ANY_SET),
            child("predicate", Atom::NODE_SET_ANY_PREDICATE),
        ],
    },
    MultiConstruct {
        name: "fold_set",
        children: &[
            child("set", Atom::NODE_SET_FOLD_SET),
            child("folder", Atom::NODE_SET_FOLD_FOLDER),
            child("initial", Atom::NODE_SET_FOLD_INITIAL),
        ],
    },
];

/// The constructs that take exactly one unlabelled child.
pub(crate) static UNARY: &[UnaryConstruct] = &[
    UnaryConstruct {
        name: "count",
        property: Atom::NODE_SET_COUNT,
    },
    UnaryConstruct {
        name: "unwrap",
        property: Atom::NODE_SET_UNWRAP_SET,
    },
    UnaryConstruct {
        name: "properties_of",
        property: Atom::NODE_PROPERTIES_OF,
    },
    UnaryConstruct {
        name: "composite_from_set",
        property: Atom::NODE_COMPOSITE_FROM_SET,
    },
    UnaryConstruct {
        name: "has_a_set_item",
        property: Atom::NODE_HAS_A_SET_ITEM,
    },
    UnaryConstruct {
        name: "atoms_with_property",
        property: Atom::NODE_ATOMS_WITH_PROPERTY,
    },
    UnaryConstruct {
        name: "atoms_with_constructor",
        property: Atom::NODE_ATOMS_WITH_CONSTRUCTOR,
    },
    UnaryConstruct {
        name: "constructions",
        property: Atom::NODE_QUERY_CONSTRUCTIONS,
    },
    UnaryConstruct {
        name: "constructor_of",
        property: Atom::NODE_CONSTRUCTOR_OF_CONSTRUCTION,
    },
    UnaryConstruct {
        name: "value_of",
        property: Atom::NODE_VALUE_OF_CONSTRUCTION,
    },
    UnaryConstruct {
        name: "is_atom",
        property: Atom::NODE_IS_ATOM,
    },
    UnaryConstruct {
        name: "is_composite",
        property: Atom::NODE_IS_COMPOSITE,
    },
    UnaryConstruct {
        name: "is_construction",
        property: Atom::NODE_IS_CONSTRUCTION,
    },
    UnaryConstruct {
        name: "is_integer",
        property: Atom::NODE_IS_INTEGER,
    },
    UnaryConstruct {
        name: "is_character",
        property: Atom::NODE_IS_CHARACTER,
    },
    UnaryConstruct {
        name: "is_text",
        property: Atom::NODE_IS_TEXT,
    },
    UnaryConstruct {
        name: "is_byte",
        property: Atom::NODE_IS_BYTE,
    },
    UnaryConstruct {
        name: "is_node",
        property: Atom::NODE_IS_NODE,
    },
];

/// The keywords that are not constructs.
static KEYWORDS: &[&str] = &[
    "add",
    "remove",
    "new",
    "is",
    "let",
    "in",
    "if",
    "then",
    "else",
    "literal",
    "build",
    "and",
    "or",
    "xor",
    "not",
    "union",
    "intersection",
    "difference",
];

/// Looks up a construct by name.
pub(crate) fn construct(name: &str) -> Option<ConstructRef> {
    MULTI
        .iter()
        .find(|construct| construct.name == name)
        .map(ConstructRef::Multi)
        .or_else(|| {
            UNARY
                .iter()
                .find(|construct| construct.name == name)
                .map(ConstructRef::Unary)
        })
}

/// Looks up the built-in atom with the given name.
pub(crate) fn builtin_atom(name: &str) -> Option<Atom> {
    Atom::KNOWN_ATOMS
        .iter()
        .find(|known| known.name == name)
        .map(|known| known.atom)
}

/// Returns `true` iff `name` is reserved and therefore may not be an alias.
pub(crate) fn is_reserved(name: &str) -> bool {
    KEYWORDS.contains(&name) || construct(name).is_some() || builtin_atom(name).is_some()
}

fn is_identifier(name: &str) -> bool {
    let mut characters = name.chars();

    match characters.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }

    characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

/// Returns `true` iff `name` satisfies the `%alias%` production.
pub(crate) fn is_valid_alias_name(name: &str) -> bool {
    name != "_" && is_identifier(name) && !is_reserved(name)
}

/// Returns `true` iff `name` is a valid `$`-binding name, i.e. a valid name
/// when written after `$`.
pub(crate) fn is_valid_binding_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
}
