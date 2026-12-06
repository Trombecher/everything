//! The single table of language constructs.
//!
//! Every name, label, and property in this module is one-to-one with the
//! specification (`§7.2`) and is used by both the parser and the printer.

use everything::{compute::NodeKind, model::Atom};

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
    /// The node kind this construct writes.
    #[allow(dead_code)]
    pub kind: NodeKind,
    /// The labelled children.
    pub children: &'static [Child],
}

/// A construct written `name(expr)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnaryConstruct {
    /// The construct name.
    pub name: &'static str,
    /// The node kind this construct writes.
    #[allow(dead_code)]
    pub kind: NodeKind,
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

    #[allow(dead_code)]
    pub(crate) const fn kind(self) -> NodeKind {
        match self {
            Self::Multi(construct) => construct.kind,
            Self::Unary(construct) => construct.kind,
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
        kind: NodeKind::HasProperty,
        children: &[
            child("subject", Atom::NODE_HAS_PROPERTY_SUBJECT),
            child("property", Atom::NODE_HAS_PROPERTY_PROPERTY),
        ],
    },
    MultiConstruct {
        name: "contains",
        kind: NodeKind::SetContains,
        children: &[
            child("element", Atom::NODE_SET_CONTAINS_ELEMENT),
            child("set", Atom::NODE_SET_CONTAINS_SET),
        ],
    },
    MultiConstruct {
        name: "values",
        kind: NodeKind::QueryConstructionValues,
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
        kind: NodeKind::SetMap,
        children: &[
            child("set", Atom::NODE_SET_MAP_SET),
            child("mapper", Atom::NODE_SET_MAP_MAPPER),
        ],
    },
    MultiConstruct {
        name: "filter",
        kind: NodeKind::SetFilter,
        children: &[
            child("set", Atom::NODE_SET_FILTER_SET),
            child("predicate", Atom::NODE_SET_FILTER_FILTER),
        ],
    },
    MultiConstruct {
        name: "every",
        kind: NodeKind::SetEvery,
        children: &[
            child("set", Atom::NODE_SET_EVERY_SET),
            child("predicate", Atom::NODE_SET_EVERY_PREDICATE),
        ],
    },
    MultiConstruct {
        name: "any",
        kind: NodeKind::SetAny,
        children: &[
            child("set", Atom::NODE_SET_ANY_SET),
            child("predicate", Atom::NODE_SET_ANY_PREDICATE),
        ],
    },
    MultiConstruct {
        name: "fold_set",
        kind: NodeKind::SetFold,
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
        kind: NodeKind::SetCount,
        property: Atom::NODE_SET_COUNT,
    },
    UnaryConstruct {
        name: "list_length",
        kind: NodeKind::ListLength,
        property: Atom::NODE_LIST_LENGTH,
    },
    UnaryConstruct {
        name: "unwrap",
        kind: NodeKind::SetUnwrap,
        property: Atom::NODE_SET_UNWRAP_SET,
    },
    UnaryConstruct {
        name: "properties_of",
        kind: NodeKind::PropertiesOf,
        property: Atom::NODE_PROPERTIES_OF,
    },
    UnaryConstruct {
        name: "composite_from_set",
        kind: NodeKind::CompositeFromSet,
        property: Atom::NODE_COMPOSITE_FROM_SET,
    },
    UnaryConstruct {
        name: "has_a_set_item",
        kind: NodeKind::HasASetItem,
        property: Atom::NODE_HAS_A_SET_ITEM,
    },
    UnaryConstruct {
        name: "atoms_with_property",
        kind: NodeKind::QueryAtomsWithProperty,
        property: Atom::NODE_ATOMS_WITH_PROPERTY,
    },
    UnaryConstruct {
        name: "atoms_with_constructor",
        kind: NodeKind::QueryAtomsWithConstructor,
        property: Atom::NODE_ATOMS_WITH_CONSTRUCTOR,
    },
    UnaryConstruct {
        name: "constructions",
        kind: NodeKind::QueryConstructions,
        property: Atom::NODE_QUERY_CONSTRUCTIONS,
    },
    UnaryConstruct {
        name: "constructor_of",
        kind: NodeKind::ConstructionConstructor,
        property: Atom::NODE_CONSTRUCTOR_OF_CONSTRUCTION,
    },
    UnaryConstruct {
        name: "value_of",
        kind: NodeKind::ConstructionValue,
        property: Atom::NODE_VALUE_OF_CONSTRUCTION,
    },
    UnaryConstruct {
        name: "is_atom",
        kind: NodeKind::IsAtom,
        property: Atom::NODE_IS_ATOM,
    },
    UnaryConstruct {
        name: "is_composite",
        kind: NodeKind::IsComposite,
        property: Atom::NODE_IS_COMPOSITE,
    },
    UnaryConstruct {
        name: "is_construction",
        kind: NodeKind::IsConstruction,
        property: Atom::NODE_IS_CONSTRUCTION,
    },
    UnaryConstruct {
        name: "is_integer",
        kind: NodeKind::IsInteger,
        property: Atom::NODE_IS_INTEGER,
    },
    UnaryConstruct {
        name: "is_character",
        kind: NodeKind::IsCharacter,
        property: Atom::NODE_IS_CHARACTER,
    },
    UnaryConstruct {
        name: "is_text",
        kind: NodeKind::IsText,
        property: Atom::NODE_IS_TEXT,
    },
    UnaryConstruct {
        name: "is_byte",
        kind: NodeKind::IsByte,
        property: Atom::NODE_IS_BYTE,
    },
    UnaryConstruct {
        name: "is_bytes",
        kind: NodeKind::IsBytes,
        property: Atom::NODE_IS_BYTES,
    },
    UnaryConstruct {
        name: "is_node",
        kind: NodeKind::IsNode,
        property: Atom::NODE_IS_NODE,
    },
    UnaryConstruct {
        name: "is_canonical_list",
        kind: NodeKind::IsCanonicalList,
        property: Atom::NODE_IS_CANONICAL_LIST,
    },
];

/// The textual form a node kind is written with (`§7.2`, `§7.3`).
///
/// Every node kind has exactly one form. The mapping below is exhaustive: a new
/// [`NodeKind`] does not compile until it is given a form.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(crate) enum Form {
    /// A named construct from [`MULTI`] or [`UNARY`].
    Construct(&'static str),
    /// An infix binary operator.
    Operator(&'static str),
    /// A prefix unary operator.
    Prefix(&'static str),
    /// A binder (`|->` and `let`).
    Binder,
    /// A parameter reference (`$name`, `$^n`).
    Parameter,
    /// A function self-reference (`$~n`).
    SelfReference,
    /// A call by juxtaposition.
    Call,
    /// `literal`.
    Literal,
    /// `if … then … else`.
    Conditional,
    /// `build {…}`.
    BuildSet,
    /// `build ⟨…⟩` and the `build […]` shorthand.
    BuildComposite,
    /// `build (%constructor% ·· %value%)`.
    BuildConstruction,
}

/// Declares the form table and its lookup from one list.
///
/// The `match` in [`form`] is exhaustive, so a new node kind is a compile
/// error until it has a row, and the table can never be smaller than the
/// lookup.
#[cfg(test)]
macro_rules! forms {
    ($($kind:ident => $form:expr),* $(,)?) => {
        /// The form of every node kind, in [`NodeKind`] declaration order.
        pub(crate) static FORMS: &[(NodeKind, Form)] = &[$( (NodeKind::$kind, $form) ),*];

        /// Returns the form `kind` is written with.
        pub(crate) fn form(kind: NodeKind) -> Form {
            match kind {
                $( NodeKind::$kind => $form, )*
            }
        }
    };
}

#[cfg(test)]
forms! {
    Function => Form::Binder,
    Literal => Form::Literal,
    FunctionSelfReference => Form::SelfReference,
    Parameter => Form::Parameter,
    Call => Form::Call,
    SetCount => Form::Construct("count"),
    ListLength => Form::Construct("list_length"),
    PropertiesOf => Form::Construct("properties_of"),
    CompositeFromSet => Form::Construct("composite_from_set"),
    HasASetItem => Form::Construct("has_a_set_item"),
    HasProperty => Form::Construct("has_property"),
    Not => Form::Prefix("not"),
    And => Form::Operator("and"),
    Or => Form::Operator("or"),
    Equal => Form::Operator("="),
    Xor => Form::Operator("xor"),
    Add => Form::Operator("+"),
    SetUnion => Form::Operator("union"),
    SetIntersection => Form::Operator("intersection"),
    SetDifference => Form::Operator("difference"),
    SetMap => Form::Construct("map"),
    SetFilter => Form::Construct("filter"),
    Less => Form::Operator("<"),
    If => Form::Conditional,
    SetUnwrap => Form::Construct("unwrap"),
    Multiply => Form::Operator("*"),
    IsAtom => Form::Construct("is_atom"),
    SetEvery => Form::Construct("every"),
    SetAny => Form::Construct("any"),
    QueryAtomsWithProperty => Form::Construct("atoms_with_property"),
    QueryAtomsWithConstructor => Form::Construct("atoms_with_constructor"),
    QueryConstructionValues => Form::Construct("values"),
    QueryConstructions => Form::Construct("constructions"),
    SetContains => Form::Construct("contains"),
    IsConstruction => Form::Construct("is_construction"),
    IsComposite => Form::Construct("is_composite"),
    IsInteger => Form::Construct("is_integer"),
    IsCharacter => Form::Construct("is_character"),
    IsText => Form::Construct("is_text"),
    IsByte => Form::Construct("is_byte"),
    IsBytes => Form::Construct("is_bytes"),
    IsNode => Form::Construct("is_node"),
    IsCanonicalList => Form::Construct("is_canonical_list"),
    SetFold => Form::Construct("fold_set"),
    NewConstruction => Form::BuildConstruction,
    NewSet => Form::BuildSet,
    NewComposite => Form::BuildComposite,
    ConstructionConstructor => Form::Construct("constructor_of"),
    ConstructionValue => Form::Construct("value_of"),
}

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
