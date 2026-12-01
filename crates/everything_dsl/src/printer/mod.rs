//! Back transformation: objects and statements to text (`§8`).

use std::{collections::BTreeMap, fmt::Write as _};

use everything::{
    compute::Node,
    knowledge::{Knowledge, Statement},
    model::{Atom, Composite, CompositeApi, Construction, Object},
};

use crate::{
    alias::Aliases,
    construct::{MULTI, MultiConstruct, UNARY, UnaryConstruct, is_valid_binding_name},
    knowledge::{ChangeKind, KnowledgeDocument},
};

#[cfg(test)]
mod tests;

const PREC_BINDER: u8 = 1;
const PREC_CONSTRUCTION: u8 = 2;
const PREC_NOT: u8 = 5;
const PREC_CALL: u8 = 9;
const PREC_PRIMARY: u8 = 10;

/// The text of `object`.
///
/// The alias table is the only source of names. An object that the table maps
/// is written as that alias; an atom that is not in the table is written
/// `@%id%`.
#[must_use]
pub fn print_object(object: &Object, aliases: &Aliases) -> String {
    let mut printer = Printer::new(aliases);
    printer.write(object, 0);
    printer.out
}

/// The text of a statement to add, i.e. `add %atom% is %object%`.
#[must_use]
pub fn print_statement(statement: &Statement, aliases: &Aliases) -> String {
    print_change(ChangeKind::Add, statement, aliases)
}

/// The text of a statement with an explicit change kind.
#[must_use]
pub fn print_change(kind: ChangeKind, statement: &Statement, aliases: &Aliases) -> String {
    let mut printer = Printer::new(aliases);
    printer.write_statement(kind, statement);
    printer.out
}

/// The text of a knowledge document.
///
/// Removals are written first, then additions, because removals are applied
/// before additions.
#[must_use]
pub fn print_knowledge(document: &KnowledgeDocument, aliases: &Aliases) -> String {
    let mut printer = Printer::new(aliases);
    let mut lines: Vec<String> = Vec::new();

    for (kind, statement) in document.changes() {
        printer.out.clear();
        printer.write_statement(kind, statement);
        lines.push(printer.out.clone());
    }

    if lines.is_empty() {
        String::new()
    } else {
        let mut text = lines.join("\n");
        text.push('\n');
        text
    }
}

struct Printer<'a> {
    out: String,
    by_object: BTreeMap<Object, &'a str>,
    bindings: Vec<Binding>,
}

enum Binding {
    Named(String),
    Anonymous,
}

impl<'a> Printer<'a> {
    fn new(aliases: &'a Aliases) -> Self {
        let mut by_object = BTreeMap::new();

        for (name, object) in aliases.iter() {
            by_object.entry(object.clone()).or_insert(name);
        }

        Self {
            out: String::new(),
            by_object,
            bindings: Vec::new(),
        }
    }

    fn write_statement(&mut self, kind: ChangeKind, statement: &Statement) {
        self.out.push_str(kind.keyword());
        self.out.push(' ');
        self.write(&statement.atom.into(), 0);
        self.out.push_str(" is ");
        self.write(&statement.object, 0);
    }

    fn write(&mut self, object: &Object, minimum: u8) {
        if let Some(name) = self.by_object.get(object) {
            self.out.push_str(name);
            return;
        }

        if let Some(form) = node_form(object) {
            let precedence = form.precedence();
            let parenthesize = precedence < minimum;

            if parenthesize {
                self.out.push('(');
            }

            self.write_form(&form);

            if parenthesize {
                self.out.push(')');
            }

            return;
        }

        self.write_data(object, minimum);
    }

    #[allow(clippy::too_many_lines)]
    fn write_form(&mut self, form: &Form<'_>) {
        match form {
            Form::Function { name, body } => {
                if let Some(name) = name {
                    self.bindings.push(Binding::Named((*name).to_owned()));
                    self.out.push('$');
                    self.out.push_str(name);
                } else {
                    self.bindings.push(Binding::Anonymous);
                    self.out.push('_');
                }

                self.out.push_str(" |-> ");
                self.write(body, PREC_BINDER);
                self.bindings.pop();
            }
            Form::Parameter(depth) => self.write_parameter(*depth),
            Form::FunctionSelf(depth) => {
                self.out.push_str("$~");
                self.out.push_str(&depth.to_string());
            }
            Form::Literal(object) => {
                self.out.push_str("literal ");
                self.write(object, PREC_PRIMARY);
            }
            Form::Let { name, value, body } => {
                self.out.push_str("let ");

                if let Some(name) = name {
                    self.out.push('$');
                    self.out.push_str(name);
                } else {
                    self.out.push('_');
                }

                self.out.push_str(" = ");
                self.write(value, PREC_BINDER);
                self.out.push_str(" in ");

                match name {
                    Some(name) => self.bindings.push(Binding::Named((*name).to_owned())),
                    None => self.bindings.push(Binding::Anonymous),
                }

                self.write(body, PREC_BINDER);
                self.bindings.pop();
            }
            Form::Call { callee, with } => {
                self.write(callee, PREC_CALL);
                self.out.push(' ');
                self.write(with, PREC_PRIMARY);
            }
            Form::Not(operand) => {
                self.out.push_str("not ");
                self.write(operand, PREC_NOT);
            }
            Form::Infix {
                infix,
                first,
                second,
            } => {
                let precedence = infix.precedence();
                let first_minimum = if infix.is_non_associative() {
                    precedence + 1
                } else {
                    precedence
                };

                self.write(first, first_minimum);
                self.out.push(' ');
                self.out.push_str(infix.token());
                self.out.push(' ');
                self.write(second, precedence + 1);
            }
            Form::If {
                condition,
                then,
                otherwise,
            } => {
                self.out.push_str("if ");
                self.write(condition, PREC_BINDER);
                self.out.push_str(" then ");
                self.write(then, PREC_BINDER);
                self.out.push_str(" else ");
                self.write(otherwise, PREC_BINDER);
            }
            Form::Multi { construct, values } => {
                self.out.push_str(construct.name);
                self.out.push('(');

                let mut first = true;

                for (child, value) in construct.children.iter().zip(values) {
                    if first {
                        first = false;
                    } else {
                        self.out.push_str(", ");
                    }

                    self.out.push_str(child.label);
                    self.out.push_str(" = ");
                    self.write(value, PREC_BINDER);
                }

                self.out.push(')');
            }
            Form::Unary { construct, value } => {
                self.out.push_str(construct.name);
                self.out.push('(');
                self.write(value, PREC_BINDER);
                self.out.push(')');
            }
            Form::BuildSet(items) => {
                self.out.push_str("build {");
                self.write_items(items);
                self.out.push('}');
            }
            Form::BuildComposite(items) => {
                self.out.push_str("build ⟨");
                self.write_items(items);
                self.out.push('⟩');
            }
            Form::BuildList(items) => {
                self.out.push_str("build [");
                self.write_items(items);
                self.out.push(']');
            }
            Form::BuildConstruction { constructor, value } => {
                self.out.push_str("build (");
                self.write(constructor, PREC_CONSTRUCTION + 1);
                self.out.push_str(" ·· ");
                self.write(value, PREC_BINDER);
                self.out.push(')');
            }
        }
    }

    fn write_items(&mut self, items: &[&Object]) {
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                self.out.push_str(", ");
            }

            self.write(item, PREC_BINDER);
        }
    }

    fn write_parameter(&mut self, depth: u32) {
        let depth_index = usize::try_from(depth).unwrap_or(usize::MAX);

        if let Some(index) = self.bindings.len().checked_sub(1 + depth_index)
            && let Binding::Named(name) = &self.bindings[index]
        {
            let shadowed = self.bindings[index + 1..]
                .iter()
                .any(|binding| matches!(binding, Binding::Named(other) if other == name));

            if !shadowed && is_valid_binding_name(name) {
                self.out.push('$');
                self.out.push_str(name);
                return;
            }
        }

        self.out.push_str("$^");
        self.out.push_str(&depth.to_string());
    }

    fn write_data(&mut self, object: &Object, minimum: u8) {
        match object {
            Object::Atom(atom) => self.write_atom(*atom),
            Object::Construction(construction) => {
                let parenthesize = PREC_CONSTRUCTION < minimum;

                if parenthesize {
                    self.out.push('(');
                }

                self.write(&construction.constructor, PREC_CONSTRUCTION + 1);
                self.out.push_str(" ·· ");
                self.write(&construction.value, PREC_CONSTRUCTION);

                if parenthesize {
                    self.out.push(')');
                }
            }
            Object::Composite(composite) => self.write_composite(composite),
        }
    }

    fn write_atom(&mut self, atom: Atom) {
        self.out.push('@');
        self.out.push_str(&atom.0.to_string());
    }

    fn write_composite(&mut self, composite: &Composite) {
        match composite {
            Composite::Integer(integer) => {
                self.out
                    .push_str(&integer.representing.get_as_ref().to_string());
            }
            Composite::Character(character) => self.write_character(character.representing),
            Composite::Byte(byte) => {
                let _ = write!(self.out, "0x{:02X}", byte.0);
            }
            Composite::Text(text) => self.write_text(text.as_str()),
            Composite::OneConstruction(one) => {
                let construction = one.construction();

                if is_contains(construction) {
                    self.out.push('{');
                    self.write(&construction.value, PREC_BINDER);
                    self.out.push('}');
                } else {
                    self.out.push('⟨');
                    self.write(&construction.constructor, PREC_CONSTRUCTION + 1);
                    self.out.push_str(" ·· ");
                    self.write(&construction.value, PREC_CONSTRUCTION);
                    self.out.push('⟩');
                }
            }
            Composite::Any(any) => {
                if is_list(any.as_slice()) {
                    self.write_list(any.as_slice());
                } else {
                    self.out.push('⟨');
                    self.write_composite_members(any.as_slice().iter());
                    self.out.push('⟩');
                }
            }
            Composite::Set(set) => {
                if set.rest().is_empty() {
                    if set.items().is_empty() {
                        self.out.push_str("⟨⟩");
                    } else {
                        self.out.push('{');
                        self.write_composite_members(set.items().iter());
                        self.out.push('}');
                    }
                } else {
                    let members: Vec<Object> = set.clone().into_iter().collect();

                    self.out.push('⟨');
                    self.write_composite_members(members.iter());
                    self.out.push('⟩');
                }
            }
        }
    }

    fn write_composite_members<'b>(&mut self, members: impl IntoIterator<Item = &'b Object>) {
        let mut first = true;

        for member in members {
            if first {
                first = false;
            } else {
                self.out.push_str(", ");
            }

            self.write(member, PREC_BINDER);
        }
    }

    fn write_list(&mut self, members: &[Object]) {
        self.out.push('[');
        self.write_list_elements(members, true);
        self.out.push(']');
    }

    fn write_list_elements(&mut self, members: &[Object], first: bool) {
        let (item, tail) = list_item_tail(members).expect("the list shape was checked");

        if !first {
            self.out.push_str(", ");
        }

        self.write(item, PREC_BINDER);
        self.write_list_tail(tail);
    }

    fn write_list_tail(&mut self, tail: &Object) {
        match tail {
            Object::Composite(Composite::Any(any)) => {
                self.write_list_elements(any.as_slice(), false);
            }
            Object::Composite(Composite::Text(text)) => {
                for character in text.as_str().chars() {
                    self.out.push_str(", ");
                    self.write_character(character);
                }
            }
            Object::Composite(composite) if composite.size() == 0 => {}
            _ => unreachable!("the list shape was checked"),
        }
    }

    fn write_text(&mut self, text: &str) {
        self.out.push('"');

        for character in text.chars() {
            match character {
                '"' => self.out.push_str("\\\""),
                '\\' => self.out.push_str("\\\\"),
                '\n' => self.out.push_str("\\n"),
                '\r' => self.out.push_str("\\r"),
                '\t' => self.out.push_str("\\t"),
                character if character.is_control() => {
                    self.out.push_str("\\u{");
                    let _ = write!(self.out, "{:x}", u32::from(character));
                    self.out.push('}');
                }
                character => self.out.push(character),
            }
        }

        self.out.push('"');
    }

    fn write_character(&mut self, character: char) {
        self.out.push('\'');

        match character {
            '\'' => self.out.push_str("\\u{27}"),
            '\\' => self.out.push_str("\\\\"),
            '\n' => self.out.push_str("\\n"),
            '\r' => self.out.push_str("\\r"),
            '\t' => self.out.push_str("\\t"),
            '"' => self.out.push_str("\\\""),
            character if character.is_control() => {
                self.out.push_str("\\u{");
                let _ = write!(self.out, "{:x}", u32::from(character));
                self.out.push('}');
            }
            character => self.out.push(character),
        }

        self.out.push('\'');
    }
}

// ----------------------------------------------------------------------- shapes

/// A node object recognized as a construct form.
enum Form<'a> {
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
    const fn precedence(&self) -> u8 {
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
enum Infix {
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
    const fn precedence(self) -> u8 {
        match self {
            Self::Or | Self::Xor => 3,
            Self::And => 4,
            Self::Equal | Self::Less => 6,
            Self::Add | Self::Union | Self::Intersection | Self::Difference => 7,
            Self::Multiply => 8,
        }
    }

    const fn token(self) -> &'static str {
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

    const fn is_non_associative(self) -> bool {
        matches!(self, Self::Equal | Self::Less)
    }
}

/// Recognizes `object` as exactly the object a construct form compiles to.
///
/// Every node-slot child must itself be recognized as a node. An atom is never
/// recognized as a node, because that would need the knowledge and the back
/// transformation has no context.
#[allow(clippy::too_many_lines)]
fn node_form(object: &Object) -> Option<Form<'_>> {
    let members = members(object)?;

    if let Some(values) = collect_props(&members, &[Atom::NODE_FUNCTION])
        && node(values[0])
    {
        return Some(Form::Function {
            name: None,
            body: values[0],
        });
    }

    if let Some(values) = collect_props(&members, &[Atom::NODE_FUNCTION, Atom::PARAMETER_NAME]) {
        let name = text_of(values[1]).filter(|name| is_valid_binding_name(name))?;

        if !node(values[0]) {
            return None;
        }

        return Some(Form::Function {
            name: Some(name),
            body: values[0],
        });
    }

    if let Some(values) = collect_props(&members, &[Atom::NODE_PARAMETER]) {
        return Some(Form::Parameter(depth_of(values[0])?));
    }

    if let Some(values) = collect_props(&members, &[Atom::NODE_FUNCTION_SELF]) {
        return Some(Form::FunctionSelf(depth_of(values[0])?));
    }

    if let Some(values) = collect_props(&members, &[Atom::NODE_LITERAL]) {
        return Some(Form::Literal(values[0]));
    }

    if let Some(values) = collect_props(&members, &[Atom::NODE_CALL_CALLEE, Atom::NODE_CALL_WITH]) {
        if !node(values[0]) || !node(values[1]) {
            return None;
        }

        return Some(match node_form(values[0]) {
            Some(Form::Function { name, body }) => Form::Let {
                name,
                value: values[1],
                body,
            },
            _ => Form::Call {
                callee: values[0],
                with: values[1],
            },
        });
    }

    if let Some(values) = collect_props(&members, &[Atom::NODE_NOT])
        && node(values[0])
    {
        return Some(Form::Not(values[0]));
    }

    for &(infix, first, second) in INFIX_PROPERTIES {
        if let Some(values) = collect_props(&members, &[first, second])
            && node(values[0])
            && node(values[1])
        {
            return Some(Form::Infix {
                infix,
                first: values[0],
                second: values[1],
            });
        }
    }

    if let Some(values) = collect_props(
        &members,
        &[
            Atom::NODE_IF_CONDITION,
            Atom::NODE_IF_THEN,
            Atom::NODE_IF_ELSE,
        ],
    ) && node(values[0])
        && node(values[1])
        && node(values[2])
    {
        return Some(Form::If {
            condition: values[0],
            then: values[1],
            otherwise: values[2],
        });
    }

    for construct in MULTI {
        let properties = construct
            .children
            .iter()
            .map(|child| child.property)
            .collect::<Vec<_>>();

        if let Some(values) = collect_props(&members, &properties) {
            if values.iter().all(|value| node(value)) {
                return Some(Form::Multi { construct, values });
            }

            return None;
        }
    }

    for construct in UNARY {
        if let Some(values) = collect_props(&members, &[construct.property]) {
            if node(values[0]) {
                return Some(Form::Unary {
                    construct,
                    value: values[0],
                });
            }

            return None;
        }
    }

    if let Some(values) = collect_repeated(&members, Atom::NODE_NEW_SET_ITEM) {
        if !values.iter().all(|value| node(value)) {
            return None;
        }

        return Some(Form::BuildSet(values));
    }

    if let Some(values) = collect_repeated(&members, Atom::NODE_NEW_COMPOSITE_PROPERTY) {
        if !values.iter().all(|value| node(value)) {
            return None;
        }

        if let Some(items) = as_built_list(&values) {
            return Some(Form::BuildList(items));
        }

        return Some(Form::BuildComposite(values));
    }

    if let Some(values) = collect_props(
        &members,
        &[
            Atom::NODE_NEW_CONSTRUCTION_CONSTRUCTOR,
            Atom::NODE_NEW_CONSTRUCTION_VALUE,
        ],
    ) && node(values[0])
        && node(values[1])
    {
        return Some(Form::BuildConstruction {
            constructor: values[0],
            value: values[1],
        });
    }

    None
}

/// Returns `true` iff `object` is a node without consulting any knowledge.
///
/// The back transformation has no context, so it uses the empty knowledge: an
/// atom is therefore never a node, while a composite is a node exactly when it
/// matches a node kind and its required children are nodes. Annotations are
/// allowed, because node definitions are open.
fn node(object: &Object) -> bool {
    Node::new(object, &Knowledge::empty()).is_ok()
}

const INFIX_PROPERTIES: &[(Infix, Atom, Atom)] = &[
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

#[derive(Clone, Copy)]
enum Member<'a> {
    Object(&'a Object),
    Construction(&'a Construction),
}

impl<'a> Member<'a> {
    fn as_construction(self) -> Option<&'a Construction> {
        match self {
            Self::Object(Object::Construction(construction)) | Self::Construction(construction) => {
                Some(construction)
            }
            Self::Object(_) => None,
        }
    }
}

fn members(object: &Object) -> Option<Vec<Member<'_>>> {
    match object {
        Object::Composite(Composite::Any(any)) => {
            Some(any.as_slice().iter().map(Member::Object).collect())
        }
        Object::Composite(Composite::OneConstruction(one)) => {
            Some(vec![Member::Construction(one.construction())])
        }
        _ => None,
    }
}

fn collect_props<'a>(members: &[Member<'a>], expected: &[Atom]) -> Option<Vec<&'a Object>> {
    let mut constructions = Vec::with_capacity(members.len());

    for member in members {
        let construction = member.as_construction()?;
        let Object::Atom(atom) = construction.constructor.as_ref() else {
            return None;
        };

        constructions.push((*atom, construction.value.as_ref()));
    }

    if constructions.len() != expected.len() {
        return None;
    }

    let mut values = Vec::with_capacity(expected.len());

    for atom in expected {
        let index = constructions
            .iter()
            .position(|(candidate, _)| candidate == atom)?;

        values.push(constructions.remove(index).1);
    }

    if constructions.is_empty() {
        Some(values)
    } else {
        None
    }
}

fn collect_repeated<'a>(members: &[Member<'a>], atom: Atom) -> Option<Vec<&'a Object>> {
    if members.is_empty() {
        return None;
    }

    let mut values = Vec::with_capacity(members.len());

    for member in members {
        let construction = member.as_construction()?;
        let Object::Atom(candidate) = construction.constructor.as_ref() else {
            return None;
        };

        if *candidate != atom {
            return None;
        }

        values.push(construction.value.as_ref());
    }

    Some(values)
}

fn depth_of(object: &Object) -> Option<u32> {
    let integer = object.integer()?;

    u32::try_from(integer).ok()
}

fn text_of(object: &Object) -> Option<&str> {
    match object {
        Object::Composite(Composite::Text(text)) => Some(text.as_str()),
        Object::Composite(composite) if composite.size() == 0 => Some(""),
        _ => None,
    }
}

fn is_contains(construction: &Construction) -> bool {
    matches!(
        construction.constructor.as_ref(),
        Object::Atom(Atom::CONTAINS)
    )
}

fn is_literal_of(object: &Object, atom: Atom) -> bool {
    let Some(members) = members(object) else {
        return false;
    };

    let Some(values) = collect_props(&members, &[Atom::NODE_LITERAL]) else {
        return false;
    };

    values[0] == &Object::Atom(atom)
}

fn is_literal_empty(object: &Object) -> bool {
    let Some(members) = members(object) else {
        return false;
    };

    let Some(values) = collect_props(&members, &[Atom::NODE_LITERAL]) else {
        return false;
    };

    matches!(values[0], Object::Composite(composite) if composite.size() == 0)
}

/// Recognizes a built list (`§7.3.1`) among the members of a new composite.
///
/// The members are the values of `node_new_composite_property`. Returns the
/// flat list of elements if the members form a built list.
fn as_built_list<'a>(items: &[&'a Object]) -> Option<Vec<&'a Object>> {
    let [first, second] = items else {
        return None;
    };

    let (first_is_tail, first_value) = new_construction_role(first)?;
    let (second_is_tail, second_value) = new_construction_role(second)?;

    let (item, tail) = match (first_is_tail, second_is_tail) {
        (false, true) => (first_value, second_value),
        (true, false) => (second_value, first_value),
        _ => return None,
    };

    let mut result = vec![item];

    if is_literal_empty(tail) {
        return Some(result);
    }

    match node_form(tail)? {
        Form::BuildList(tail_items) => {
            result.extend(tail_items);
            Some(result)
        }
        _ => None,
    }
}

/// Returns the list role and value of a new-construction object whose
/// constructor is a literal `list_item` or `list_tail`.
fn new_construction_role(object: &Object) -> Option<(bool, &Object)> {
    let members = members(object)?;

    let values = collect_props(
        &members,
        &[
            Atom::NODE_NEW_CONSTRUCTION_CONSTRUCTOR,
            Atom::NODE_NEW_CONSTRUCTION_VALUE,
        ],
    )?;

    if is_literal_of(values[0], Atom::LIST_ITEM) {
        Some((false, values[1]))
    } else if is_literal_of(values[0], Atom::LIST_TAIL) {
        Some((true, values[1]))
    } else {
        None
    }
}

fn is_list(members: &[Object]) -> bool {
    list_item_tail(members).is_some_and(|(_, tail)| is_list_tail(tail))
}

fn is_list_tail(object: &Object) -> bool {
    match object {
        Object::Composite(Composite::Any(any)) => is_list(any.as_slice()),
        Object::Composite(Composite::Text(_)) => true,
        Object::Composite(composite) => composite.size() == 0,
        _ => false,
    }
}

fn list_item_tail(members: &[Object]) -> Option<(&Object, &Object)> {
    if members.len() != 2 {
        return None;
    }

    let mut item = None;
    let mut tail = None;

    for member in members {
        let Object::Construction(Construction { constructor, value }) = member else {
            return None;
        };

        match constructor.as_ref() {
            Object::Atom(Atom::LIST_ITEM) if item.is_none() => item = Some(value.as_ref()),
            Object::Atom(Atom::LIST_TAIL) if tail.is_none() => tail = Some(value.as_ref()),
            _ => return None,
        }
    }

    Some((item?, tail?))
}
