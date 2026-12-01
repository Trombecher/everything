//! Recognized node forms, infixes, and their properties.

use everything::model::{Atom, Object};

use crate::construct::{MultiConstruct, UnaryConstruct};

use super::{PREC_BINDER, PREC_CALL, PREC_NOT, PREC_PRIMARY};

/// A node object recognized as a construct form.
pub(super) enum Form<'a> {
    Function {
        name: Option<&'a str>,
        body: &'a Object,
    },
    Parameter(u32),
    FunctionSelf(u32),
    Literal(&'a Object),
    Let {
        name: Option<&'a str>,
        value: &'a Object,
        body: &'a Object,
    },
    Call {
        callee: &'a Object,
        with: &'a Object,
    },
    Not(&'a Object),
    Infix {
        infix: Infix,
        first: &'a Object,
        second: &'a Object,
    },
    If {
        condition: &'a Object,
        then: &'a Object,
        otherwise: &'a Object,
    },
    Multi {
        construct: &'static MultiConstruct,
        values: Vec<&'a Object>,
    },
    Unary {
        construct: &'static UnaryConstruct,
        value: &'a Object,
    },
    BuildSet(Vec<&'a Object>),
    BuildComposite(Vec<&'a Object>),
    BuildList(Vec<&'a Object>),
    BuildConstruction {
        constructor: &'a Object,
        value: &'a Object,
    },
}

impl Form<'_> {
    /// The precedence this form has when it appears as an operand.
    ///
    /// `if`, function binders, and `let` end in an expression that extends to
    /// the end, so they are parenthesized whenever something follows them.
    pub(super) const fn precedence(&self) -> u8 {
        match self {
            Self::Function { .. } | Self::Let { .. } | Self::If { .. } => PREC_BINDER,
            Self::Infix { infix, .. } => infix.precedence(),
            Self::Not(_) => PREC_NOT,
            Self::Call { .. } => PREC_CALL,
            Self::Parameter(_)
            | Self::FunctionSelf(_)
            | Self::Literal(_)
            | Self::Multi { .. }
            | Self::Unary { .. }
            | Self::BuildSet(_)
            | Self::BuildComposite(_)
            | Self::BuildList(_)
            | Self::BuildConstruction { .. } => PREC_PRIMARY,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Infix {
    Or,
    Xor,
    And,
    Equal,
    Less,
    Add,
    Union,
    Intersection,
    Difference,
    Multiply,
}

impl Infix {
    pub(super) const fn precedence(self) -> u8 {
        match self {
            Self::Or | Self::Xor => 3,
            Self::And => 4,
            Self::Equal | Self::Less => 6,
            Self::Add | Self::Union | Self::Intersection | Self::Difference => 7,
            Self::Multiply => 8,
        }
    }

    pub(super) const fn token(self) -> &'static str {
        match self {
            Self::Or => "or",
            Self::Xor => "xor",
            Self::And => "and",
            Self::Equal => "=",
            Self::Less => "<",
            Self::Add => "+",
            Self::Union => "union",
            Self::Intersection => "intersection",
            Self::Difference => "difference",
            Self::Multiply => "*",
        }
    }

    pub(super) const fn is_non_associative(self) -> bool {
        matches!(self, Self::Equal | Self::Less)
    }
}

pub(super) const INFIX_PROPERTIES: &[(Infix, Atom, Atom)] = &[
    (Infix::Or, Atom::NODE_OR_FIRST, Atom::NODE_OR_SECOND),
    (Infix::Xor, Atom::NODE_XOR_FIRST, Atom::NODE_XOR_SECOND),
    (Infix::And, Atom::NODE_AND_FIRST, Atom::NODE_AND_SECOND),
    (
        Infix::Equal,
        Atom::NODE_EQUAL_FIRST,
        Atom::NODE_EQUAL_SECOND,
    ),
    (Infix::Less, Atom::NODE_LESS_FIRST, Atom::NODE_LESS_SECOND),
    (Infix::Add, Atom::NODE_ADD_FIRST, Atom::NODE_ADD_SECOND),
    (
        Infix::Union,
        Atom::NODE_SET_UNION_FIRST,
        Atom::NODE_SET_UNION_SECOND,
    ),
    (
        Infix::Intersection,
        Atom::NODE_SET_INTERSECTION_FIRST,
        Atom::NODE_SET_INTERSECTION_SECOND,
    ),
    (
        Infix::Difference,
        Atom::NODE_SET_DIFFERENCE_FIRST,
        Atom::NODE_SET_DIFFERENCE_SECOND,
    ),
    (
        Infix::Multiply,
        Atom::NODE_MULTIPLY_FIRST,
        Atom::NODE_MULTIPLY_SECOND,
    ),
];
