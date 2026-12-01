//! Compilation: text to objects and statements (`§5`–`§7`).

use std::collections::BTreeMap;

use everything::{
    compute::Node,
    knowledge::{Knowledge, Statement},
    model::{Atom, Composite, Construction, Object},
    num_bigint::BigInt,
};

use crate::{
    alias::Aliases,
    construct::{ConstructRef, MultiConstruct, builtin_atom, construct, is_valid_alias_name},
    error::{Error, Position},
    knowledge::KnowledgeDocument,
    lexer::{Token, TokenKind, tokenize},
};

#[cfg(test)]
mod tests;

/// An object together with the position where its text started.
type Spanned = (Position, Object);

// The precedence levels of `§7.1`.
const PREC_CONSTRUCTION: u8 = 2;
const PREC_OR_XOR: u8 = 3;
const PREC_AND: u8 = 4;
const PREC_NOT: u8 = 5;
const PREC_COMPARE: u8 = 6;
const PREC_ADD: u8 = 7;
const PREC_MULTIPLY: u8 = 8;

/// Compiles an object document: any expression.
///
/// # Errors
///
/// Returns [`Error`] if the document is malformed.
pub fn parse_object(
    source: &str,
    aliases: &Aliases,
    knowledge: &Knowledge,
) -> Result<Object, Error> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(&tokens, aliases, knowledge);

    parser.skip_newlines();
    let object = parser.parse_expression()?;
    parser.skip_newlines();
    parser.expect_eof()?;

    Ok(object)
}

/// Compiles a node document: an expression whose root must be a node.
///
/// # Errors
///
/// Returns [`Error`] if the document is malformed or its root is not a node.
pub fn parse_node(source: &str, aliases: &Aliases, knowledge: &Knowledge) -> Result<Node, Error> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(&tokens, aliases, knowledge);

    parser.skip_newlines();
    let position = parser.position();
    let object = parser.parse_expression()?;
    parser.skip_newlines();
    parser.expect_eof()?;

    Node::new(&object, knowledge)
        .map_err(|source| Error::new(position, format!("the root must be a node: {source}")))
}

/// Compiles a knowledge document: a sequence of `add`, `remove`, and
/// definition lines (`§6`).
///
/// `fresh_atom` supplies the identifiers for `%alias% = new`. Generation is a
/// tooling concern; the identifier must be a `u128` that is unique among what
/// the tool considers fresh.
///
/// # Errors
///
/// Returns [`Error`] if the document is malformed.
pub fn parse_knowledge(
    source: &str,
    aliases: &Aliases,
    knowledge: &Knowledge,
    mut fresh_atom: impl FnMut() -> Atom,
) -> Result<KnowledgeDocument, Error> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(&tokens, aliases, knowledge);
    let mut document = KnowledgeDocument::default();

    parser.skip_newlines();

    while !parser.at_eof() {
        parser.parse_knowledge_line(&mut document, &mut fresh_atom)?;
        parser.expect_line_end()?;
        parser.skip_newlines();
    }

    Ok(document)
}

struct Parser<'a> {
    tokens: &'a [Token],
    index: usize,
    aliases: &'a Aliases,
    knowledge: &'a Knowledge,
    definitions: BTreeMap<String, Object>,
    bindings: Vec<Option<String>>,
    /// Set while compiling the operand of a `literal`.
    ///
    /// The operand is an object slot, not a node slot, so the expression is
    /// compiled as data: none of its children are required to be nodes.
    quoted: bool,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token], aliases: &'a Aliases, knowledge: &'a Knowledge) -> Self {
        Self {
            tokens,
            index: 0,
            aliases,
            knowledge,
            definitions: BTreeMap::new(),
            bindings: Vec::new(),
            quoted: false,
        }
    }

    fn token(&self) -> &'a Token {
        &self.tokens[self.index.min(self.tokens.len() - 1)]
    }

    fn peek(&self) -> &'a TokenKind {
        &self.token().kind
    }

    fn peek_at(&self, offset: usize) -> &'a TokenKind {
        &self.tokens[(self.index + offset).min(self.tokens.len() - 1)].kind
    }

    fn position(&self) -> Position {
        self.token().position
    }

    fn advance(&mut self) -> &'a Token {
        let token = &self.tokens[self.index.min(self.tokens.len() - 1)];

        if self.index < self.tokens.len() - 1 {
            self.index += 1;
        }

        token
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek(), TokenKind::EndOfFile)
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek(), TokenKind::Newline) {
            self.advance();
        }
    }

    fn error(&self, message: impl Into<String>) -> Error {
        Error::new(self.position(), message)
    }

    fn expect(&mut self, kind: &TokenKind, message: &str) -> Result<(), Error> {
        if self.peek() == kind {
            self.advance();
            Ok(())
        } else {
            Err(self.error(message))
        }
    }

    fn peek_keyword(&self, keyword: &str) -> bool {
        matches!(self.peek(), TokenKind::Identifier(name) if name == keyword)
    }

    fn expect_keyword(&mut self, keyword: &str) -> Result<(), Error> {
        if self.peek_keyword(keyword) {
            self.advance();
            Ok(())
        } else {
            Err(self.error(format!("expected `{keyword}`")))
        }
    }

    fn expect_eof(&mut self) -> Result<(), Error> {
        if self.at_eof() {
            Ok(())
        } else {
            Err(self.error("unexpected token after the end of the document"))
        }
    }

    fn expect_line_end(&mut self) -> Result<(), Error> {
        match self.peek() {
            TokenKind::Newline => {
                self.advance();
                Ok(())
            }
            TokenKind::EndOfFile => Ok(()),
            _ => Err(self.error("expected the end of the line")),
        }
    }

    // ---------------------------------------------------------------- expressions

    fn parse_expression(&mut self) -> Result<Object, Error> {
        if self.at_binder_position() {
            return self.parse_function();
        }

        if self.peek_keyword("let") {
            return self.parse_let();
        }

        self.parse_binary(0)
    }

    fn at_binder_position(&self) -> bool {
        if !matches!(self.peek_at(1), TokenKind::Arrow) {
            return false;
        }

        match self.peek() {
            TokenKind::Binding(_) => true,
            TokenKind::Identifier(name) => name == "_",
            _ => false,
        }
    }

    fn parse_binder(&mut self, what: &str) -> Result<Option<String>, Error> {
        let name = match self.peek() {
            TokenKind::Binding(name) => Some(name.clone()),
            TokenKind::Identifier(name) if name == "_" => None,
            _ => {
                return Err(self.error(format!("expected a `$`-binding or `_` as the {what}")));
            }
        };

        self.advance();
        Ok(name)
    }

    fn parse_function(&mut self) -> Result<Object, Error> {
        let name = self.parse_binder("binder of `|->`")?;

        self.expect(&TokenKind::Arrow, "expected `|->` after the binder")?;
        self.bindings.push(name.clone());
        let body_position = self.position();
        let body = self.parse_expression();
        self.bindings.pop();
        let body = body?;

        self.require_node(&body, body_position, "the body of `|->`")?;

        Ok(function_object(body, name))
    }

    fn parse_let(&mut self) -> Result<Object, Error> {
        self.advance();
        let name = self.parse_binder("binder of `let`")?;

        self.expect(&TokenKind::Equals, "expected `=` after the `let` binder")?;

        let value_position = self.position();
        let value = self.parse_expression()?;
        self.require_node(&value, value_position, "the value of `let`")?;

        self.expect_keyword("in")?;

        self.bindings.push(name.clone());
        let body_position = self.position();
        let body = self.parse_expression();
        self.bindings.pop();
        let body = body?;

        self.require_node(&body, body_position, "the body of `let`")?;

        Ok(composite(vec![
            property(Atom::NODE_CALL_CALLEE, function_object(body, name)),
            property(Atom::NODE_CALL_WITH, value),
        ]))
    }

    fn parse_binary(&mut self, minimum: u8) -> Result<Object, Error> {
        let left_position = self.position();

        let mut left = if self.peek_keyword("not") && PREC_NOT >= minimum {
            let operand_position = self.position();
            self.advance();
            let operand = self.parse_binary(PREC_NOT)?;
            self.require_node(&operand, operand_position, "the operand of `not`")?;
            unary_node(Atom::NODE_NOT, operand)
        } else {
            self.parse_call()?
        };

        while let Some(infix) = self.peek_infix() {
            let precedence = infix.precedence();

            if precedence < minimum {
                break;
            }

            self.advance();

            let next_minimum = if infix.is_right_associative() {
                precedence
            } else {
                precedence + 1
            };

            let right_position = self.position();
            let right = self.parse_binary(next_minimum)?;

            if infix == Infix::Construction {
                left = Object::Construction(Construction::new(left, right));
            } else {
                self.require_node(&left, left_position, "the left operand")?;
                self.require_node(&right, right_position, "the right operand")?;
                left = infix.build(left, right);
            }

            if infix.is_non_associative()
                && self
                    .peek_infix()
                    .is_some_and(|next| next.precedence() == precedence)
            {
                return Err(self.error("comparison operators are non-associative"));
            }
        }

        Ok(left)
    }

    fn peek_infix(&self) -> Option<Infix> {
        match self.peek() {
            TokenKind::Construction => Some(Infix::Construction),
            TokenKind::Equals => Some(Infix::Equal),
            TokenKind::Less => Some(Infix::Less),
            TokenKind::Plus => Some(Infix::Add),
            TokenKind::Star => Some(Infix::Multiply),
            TokenKind::Identifier(name) => match name.as_str() {
                "or" => Some(Infix::Or),
                "xor" => Some(Infix::Xor),
                "and" => Some(Infix::And),
                "union" => Some(Infix::Union),
                "intersection" => Some(Infix::Intersection),
                "difference" => Some(Infix::Difference),
                _ => None,
            },
            _ => None,
        }
    }

    fn parse_call(&mut self) -> Result<Object, Error> {
        let callee_position = self.position();
        let mut callee = self.parse_primary()?;

        while self.can_start_primary() {
            let argument_position = self.position();
            let argument = self.parse_primary()?;

            self.require_node(&callee, callee_position, "the callee of a call")?;
            self.require_node(&argument, argument_position, "the argument of a call")?;

            callee = composite(vec![
                property(Atom::NODE_CALL_CALLEE, callee),
                property(Atom::NODE_CALL_WITH, argument),
            ]);
        }

        Ok(callee)
    }

    fn can_start_primary(&self) -> bool {
        match self.peek() {
            TokenKind::LeftParenthesis
            | TokenKind::LeftBrace
            | TokenKind::LeftAngleBracket
            | TokenKind::LeftBracket
            | TokenKind::Atom(_)
            | TokenKind::Integer(_)
            | TokenKind::Text(_)
            | TokenKind::Character(_)
            | TokenKind::Byte(_)
            | TokenKind::Binding(_)
            | TokenKind::Parameter(_)
            | TokenKind::FunctionSelf(_) => true,
            TokenKind::Identifier(name) => {
                matches!(name.as_str(), "if" | "literal" | "build")
                    || builtin_atom(name).is_some()
                    || construct(name).is_some()
                    || is_valid_alias_name(name)
            }
            _ => false,
        }
    }

    fn parse_primary(&mut self) -> Result<Object, Error> {
        let position = self.position();

        match self.peek().clone() {
            TokenKind::LeftParenthesis => {
                self.advance();
                let expression = self.parse_expression()?;
                self.expect(&TokenKind::RightParenthesis, "expected `)`")?;
                Ok(expression)
            }
            TokenKind::LeftBrace => self.parse_set(),
            TokenKind::LeftAngleBracket => self.parse_composite(),
            TokenKind::LeftBracket => self.parse_list(),
            TokenKind::Identifier(name) => self.parse_identifier(&name, position),
            TokenKind::Binding(name) => {
                self.advance();
                self.resolve_binding(&name, position)
            }
            TokenKind::Parameter(depth) => {
                self.advance();
                Ok(parameter_object(depth))
            }
            TokenKind::FunctionSelf(depth) => {
                self.advance();
                Ok(unary_node(
                    Atom::NODE_FUNCTION_SELF,
                    integer_object(BigInt::from(depth)),
                ))
            }
            TokenKind::Atom(id) => {
                self.advance();
                Ok(Atom(id).into())
            }
            TokenKind::Integer(value) => {
                self.advance();
                Ok(integer_object(value))
            }
            TokenKind::Text(text) => {
                self.advance();
                Ok(text_object(&text))
            }
            TokenKind::Character(character) => {
                self.advance();
                Ok(Object::Composite(Composite::Character(
                    everything::model::CharacterComposite {
                        representing: character,
                    },
                )))
            }
            TokenKind::Byte(value) => {
                self.advance();
                Ok(Object::Composite(Composite::Byte(
                    everything::model::ByteComposite(value),
                )))
            }
            _ => Err(self.error("expected an expression")),
        }
    }

    fn parse_identifier(&mut self, name: &str, position: Position) -> Result<Object, Error> {
        match name {
            "if" => self.parse_if(),
            "literal" => {
                self.advance();
                let quoted = self.quoted;
                self.quoted = true;
                let operand = self.parse_primary();
                self.quoted = quoted;
                Ok(unary_node(Atom::NODE_LITERAL, operand?))
            }
            "build" => self.parse_build(),
            _ => {
                if let Some(construct) = construct(name) {
                    if matches!(self.peek_at(1), TokenKind::LeftParenthesis) {
                        self.advance();
                        return self.parse_construct(construct, position);
                    }

                    // `contains` is both a construct name and a built-in atom
                    // name. Without `(` it is the atom; every other construct
                    // name is only valid with its argument list.
                    if builtin_atom(name).is_none() {
                        return Err(Error::new(position, format!("expected `(` after `{name}`")));
                    }
                }

                if let Some(atom) = builtin_atom(name) {
                    self.advance();
                    return Ok(atom.into());
                }

                if is_valid_alias_name(name) {
                    self.advance();
                    return self.resolve_alias(name, position);
                }

                Err(Error::new(
                    position,
                    format!("`{name}` cannot be used as an expression"),
                ))
            }
        }
    }

    fn parse_construct(
        &mut self,
        construct: ConstructRef,
        position: Position,
    ) -> Result<Object, Error> {
        self.expect(
            &TokenKind::LeftParenthesis,
            &format!("expected `(` after `{}`", construct.name()),
        )?;

        match construct {
            ConstructRef::Unary(construct) => {
                let argument_position = self.position();
                let argument = self.parse_expression()?;
                self.require_node(
                    &argument,
                    argument_position,
                    &format!("the argument of `{}`", construct.name),
                )?;
                self.expect(
                    &TokenKind::RightParenthesis,
                    &format!("expected `)` after the argument of `{}`", construct.name),
                )?;

                Ok(unary_node(construct.property, argument))
            }
            ConstructRef::Multi(construct) => self.parse_multi_construct(construct, position),
        }
    }

    fn parse_multi_construct(
        &mut self,
        construct: &'static MultiConstruct,
        position: Position,
    ) -> Result<Object, Error> {
        let mut values: Vec<Option<Object>> = construct.children.iter().map(|_| None).collect();

        loop {
            if matches!(self.peek(), TokenKind::RightParenthesis) {
                break;
            }

            let label_position = self.position();
            let label = match self.peek() {
                TokenKind::Identifier(label) => label.clone(),
                _ => {
                    return Err(self.error(format!("expected a label for `{}`", construct.name)));
                }
            };

            let Some(index) = construct
                .children
                .iter()
                .position(|child| child.label == label)
            else {
                let labels = construct
                    .children
                    .iter()
                    .map(|child| format!("`{}`", child.label))
                    .collect::<Vec<_>>()
                    .join(", ");

                return Err(Error::new(
                    label_position,
                    format!("unknown label `{label}` for `{}`", construct.name),
                )
                .with_suggestion(format!("the labels are {labels}")));
            };

            if values[index].is_some() {
                return Err(Error::new(
                    label_position,
                    format!("duplicate label `{label}`"),
                ));
            }

            self.advance();
            self.expect(
                &TokenKind::Equals,
                &format!("expected `=` after the label `{label}`"),
            )?;

            let value_position = self.position();
            let value = self.parse_expression()?;
            self.require_node(
                &value,
                value_position,
                &format!("`{label}` of `{}`", construct.name),
            )?;
            values[index] = Some(value);

            if matches!(self.peek(), TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }

        self.expect(
            &TokenKind::RightParenthesis,
            &format!("expected `)` after the children of `{}`", construct.name),
        )?;

        let mut members = Vec::with_capacity(construct.children.len());

        for (child, value) in construct.children.iter().zip(values) {
            let Some(value) = value else {
                return Err(Error::new(
                    position,
                    format!(
                        "`{}` is missing the label `{}`",
                        construct.name, child.label
                    ),
                ));
            };

            members.push(property(child.property, value));
        }

        Ok(composite(members))
    }

    fn parse_if(&mut self) -> Result<Object, Error> {
        self.advance();

        let condition_position = self.position();
        let condition = self.parse_expression()?;
        self.require_node(&condition, condition_position, "the condition of `if`")?;

        self.expect_keyword("then")?;

        let then_position = self.position();
        let then = self.parse_expression()?;
        self.require_node(&then, then_position, "the `then` branch of `if`")?;

        self.expect_keyword("else")?;

        let else_position = self.position();
        let otherwise = self.parse_expression()?;
        self.require_node(&otherwise, else_position, "the `else` branch of `if`")?;

        Ok(composite(vec![
            property(Atom::NODE_IF_CONDITION, condition),
            property(Atom::NODE_IF_THEN, then),
            property(Atom::NODE_IF_ELSE, otherwise),
        ]))
    }

    fn parse_build(&mut self) -> Result<Object, Error> {
        self.advance();

        match self.peek() {
            TokenKind::LeftBrace => {
                let position = self.position();
                let items = self.parse_delimited(&TokenKind::RightBrace)?;

                if items.is_empty() {
                    return Err(Error::new(position, "`build {…}` needs at least one child"));
                }

                self.require_nodes(&items, "a child of `build {…}`")?;

                Ok(composite(
                    items
                        .into_iter()
                        .map(|(_, item)| property(Atom::NODE_NEW_SET_ITEM, item))
                        .collect(),
                ))
            }
            TokenKind::LeftAngleBracket => {
                let position = self.position();
                let properties = self.parse_delimited(&TokenKind::RightAngleBracket)?;

                if properties.is_empty() {
                    return Err(Error::new(position, "`build ⟨…⟩` needs at least one child"));
                }

                self.require_nodes(&properties, "a child of `build ⟨…⟩`")?;

                Ok(composite(
                    properties
                        .into_iter()
                        .map(|(_, property_value)| {
                            property(Atom::NODE_NEW_COMPOSITE_PROPERTY, property_value)
                        })
                        .collect(),
                ))
            }
            TokenKind::LeftBracket => {
                let items = self.parse_delimited(&TokenKind::RightBracket)?;
                self.require_nodes(&items, "an element of `build […]`")?;

                Ok(lower_list(
                    &items.into_iter().map(|(_, item)| item).collect::<Vec<_>>(),
                ))
            }
            TokenKind::LeftParenthesis => {
                self.advance();

                let constructor_position = self.position();
                let constructor = self.parse_binary(PREC_CONSTRUCTION + 1)?;

                self.expect(&TokenKind::Construction, "expected `··` in `build (…)`")?;

                let value_position = self.position();
                let value = self.parse_expression()?;

                self.expect(
                    &TokenKind::RightParenthesis,
                    "expected `)` after the construction of `build`",
                )?;

                self.require_node(
                    &constructor,
                    constructor_position,
                    "the constructor of `build (…)`",
                )?;
                self.require_node(&value, value_position, "the value of `build (…)`")?;

                Ok(composite(vec![
                    property(Atom::NODE_NEW_CONSTRUCTION_CONSTRUCTOR, constructor),
                    property(Atom::NODE_NEW_CONSTRUCTION_VALUE, value),
                ]))
            }
            _ => Err(self.error("expected `{`, `⟨`, `(`, or `[` after `build`")),
        }
    }

    fn parse_delimited(&mut self, close: &TokenKind) -> Result<Vec<Spanned>, Error> {
        self.advance();

        let mut items = Vec::new();

        loop {
            if self.peek() == close {
                self.advance();
                return Ok(items);
            }

            let position = self.position();
            items.push((position, self.parse_expression()?));

            if matches!(self.peek(), TokenKind::Comma) {
                self.advance();
            } else if self.peek() == close {
                self.advance();
                return Ok(items);
            } else {
                return Err(self.error(format!("expected `,` or `{}`", close_name(close))));
            }
        }
    }

    fn parse_set(&mut self) -> Result<Object, Error> {
        let items = self.parse_delimited(&TokenKind::RightBrace)?;

        if items.is_empty() {
            Ok(empty_composite())
        } else {
            let items = items.into_iter().map(|(_, item)| item).collect::<Vec<_>>();
            Ok(Object::Composite(Composite::from_set_items(&items)))
        }
    }

    fn parse_composite(&mut self) -> Result<Object, Error> {
        let items = self.parse_delimited(&TokenKind::RightAngleBracket)?;
        Ok(composite(items.into_iter().map(|(_, item)| item).collect()))
    }

    fn parse_list(&mut self) -> Result<Object, Error> {
        let items = self.parse_delimited(&TokenKind::RightBracket)?;
        Ok(list_object(
            items.into_iter().map(|(_, item)| item).collect(),
        ))
    }

    // ------------------------------------------------------------------ resolution

    fn resolve_binding(&self, name: &str, position: Position) -> Result<Object, Error> {
        for (depth, binder) in self.bindings.iter().rev().enumerate() {
            if binder.as_deref() == Some(name) {
                return Ok(parameter_object(u32::try_from(depth).unwrap_or(u32::MAX)));
            }
        }

        Err(Error::new(position, format!("unknown binding `${name}`")))
    }

    fn resolve_alias(&self, name: &str, position: Position) -> Result<Object, Error> {
        if let Some(object) = self.definitions.get(name) {
            return Ok(object.clone());
        }

        if let Some(object) = self.aliases.get(name) {
            return Ok(object.clone());
        }

        let mut error = Error::new(position, format!("unknown alias `{name}`"));

        if let Some(suggestion) = self.suggest_alias(name) {
            error = error.with_suggestion(format!("did you mean `{suggestion}`?"));
        }

        Err(error)
    }

    fn suggest_alias(&self, name: &str) -> Option<String> {
        let mut candidates: Vec<&str> = self.definitions.keys().map(String::as_str).collect();

        candidates.extend(self.aliases.iter().map(|(name, _)| name));
        candidates.extend(Atom::KNOWN_ATOMS.iter().map(|known| known.name));
        candidates.extend(
            crate::construct::MULTI
                .iter()
                .map(|construct| construct.name),
        );
        candidates.extend(
            crate::construct::UNARY
                .iter()
                .map(|construct| construct.name),
        );

        closest(name, candidates)
    }

    // ---------------------------------------------------------------- node checking

    fn require_node(&self, object: &Object, position: Position, role: &str) -> Result<(), Error> {
        if self.quoted {
            return Ok(());
        }

        let Err(source) = Node::new(object, self.knowledge) else {
            return Ok(());
        };

        let message = match object {
            Object::Atom(atom) => format!(
                "{role} must be a node, but the atom `{atom:?}` is not a node in this knowledge: \
                 {source}"
            ),
            _ => format!("{role} must be a node: {source}"),
        };

        Err(Error::new(position, message).with_suggestion("wrap the value in `literal`"))
    }

    fn require_nodes(&self, objects: &[Spanned], role: &str) -> Result<(), Error> {
        for (position, object) in objects {
            self.require_node(object, *position, role)?;
        }

        Ok(())
    }

    // -------------------------------------------------------------------- knowledge

    fn parse_knowledge_line(
        &mut self,
        document: &mut KnowledgeDocument,
        fresh_atom: &mut impl FnMut() -> Atom,
    ) -> Result<(), Error> {
        match self.peek().clone() {
            TokenKind::Identifier(name) if name == "add" || name == "remove" => {
                self.advance();

                let subject_position = self.position();
                let subject = self.parse_expression()?;

                let Object::Atom(atom) = subject else {
                    return Err(Error::new(
                        subject_position,
                        "the subject of an `add` or `remove` line must be an atom",
                    ));
                };

                self.expect_keyword("is")?;
                let object = self.parse_expression()?;
                let statement = Statement { atom, object };

                if name == "add" {
                    push_unique(&mut document.additions, statement);
                } else {
                    push_unique(&mut document.removals, statement);
                }

                Ok(())
            }
            TokenKind::Identifier(name) => {
                let position = self.position();

                if !is_valid_alias_name(&name) {
                    return Err(Error::new(
                        position,
                        format!("`{name}` cannot be used as an alias"),
                    ));
                }

                self.advance();
                self.expect(&TokenKind::Equals, "expected `=` after the alias name")?;

                let object = if self.peek_keyword("new") {
                    self.advance();
                    Object::Atom(fresh_atom())
                } else {
                    self.parse_expression()?
                };

                if self.definitions.contains_key(&name) {
                    return Err(Error::new(
                        position,
                        format!("`{name}` is defined more than once in this document"),
                    ));
                }

                self.definitions.insert(name, object);

                Ok(())
            }
            _ => Err(self.error("expected `add`, `remove`, or an alias definition")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Infix {
    Construction,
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
            Self::Construction => PREC_CONSTRUCTION,
            Self::Or | Self::Xor => PREC_OR_XOR,
            Self::And => PREC_AND,
            Self::Equal | Self::Less => PREC_COMPARE,
            Self::Add | Self::Union | Self::Intersection | Self::Difference => PREC_ADD,
            Self::Multiply => PREC_MULTIPLY,
        }
    }

    const fn is_right_associative(self) -> bool {
        matches!(self, Self::Construction)
    }

    const fn is_non_associative(self) -> bool {
        matches!(self, Self::Equal | Self::Less)
    }

    fn build(self, first: Object, second: Object) -> Object {
        let properties = match self {
            Self::Construction => unreachable!("constructions are built by the parser"),
            Self::Or => (Atom::NODE_OR_FIRST, Atom::NODE_OR_SECOND),
            Self::Xor => (Atom::NODE_XOR_FIRST, Atom::NODE_XOR_SECOND),
            Self::And => (Atom::NODE_AND_FIRST, Atom::NODE_AND_SECOND),
            Self::Equal => (Atom::NODE_EQUAL_FIRST, Atom::NODE_EQUAL_SECOND),
            Self::Less => (Atom::NODE_LESS_FIRST, Atom::NODE_LESS_SECOND),
            Self::Add => (Atom::NODE_ADD_FIRST, Atom::NODE_ADD_SECOND),
            Self::Union => (Atom::NODE_SET_UNION_FIRST, Atom::NODE_SET_UNION_SECOND),
            Self::Intersection => (
                Atom::NODE_SET_INTERSECTION_FIRST,
                Atom::NODE_SET_INTERSECTION_SECOND,
            ),
            Self::Difference => (
                Atom::NODE_SET_DIFFERENCE_FIRST,
                Atom::NODE_SET_DIFFERENCE_SECOND,
            ),
            Self::Multiply => (Atom::NODE_MULTIPLY_FIRST, Atom::NODE_MULTIPLY_SECOND),
        };

        composite(vec![
            property(properties.0, first),
            property(properties.1, second),
        ])
    }
}

// ----------------------------------------------------------------------- helpers

fn integer_object(value: BigInt) -> Object {
    Object::new_integer(value)
}

fn text_object(text: &str) -> Object {
    Object::Composite(Composite::from(text))
}

fn property(atom: Atom, value: Object) -> Object {
    Construction::new(atom.into(), value).into()
}

fn composite(mut members: Vec<Object>) -> Object {
    Object::Composite(Composite::from(members.as_mut_slice()))
}

fn unary_node(atom: Atom, value: Object) -> Object {
    composite(vec![property(atom, value)])
}

fn empty_composite() -> Object {
    Object::Composite(Composite::empty())
}

fn parameter_object(depth: u32) -> Object {
    unary_node(Atom::NODE_PARAMETER, integer_object(BigInt::from(depth)))
}

fn function_object(body: Object, name: Option<String>) -> Object {
    let mut members = vec![property(Atom::NODE_FUNCTION, body)];

    if let Some(name) = name {
        members.push(property(Atom::PARAMETER_NAME, text_object(&name)));
    }

    composite(members)
}

fn list_object(items: Vec<Object>) -> Object {
    let mut list = empty_composite();

    for item in items.into_iter().rev() {
        list = composite(vec![
            property(Atom::LIST_ITEM, item),
            property(Atom::LIST_TAIL, list),
        ]);
    }

    list
}

/// The recursive lowering of `build […]` (`§7.3.1`).
fn lower_list(items: &[Object]) -> Object {
    let Some((item, rest)) = items.split_first() else {
        return unary_node(Atom::NODE_LITERAL, empty_composite());
    };

    let item_node = composite(vec![
        property(
            Atom::NODE_NEW_CONSTRUCTION_CONSTRUCTOR,
            unary_node(Atom::NODE_LITERAL, Atom::LIST_ITEM.into()),
        ),
        property(Atom::NODE_NEW_CONSTRUCTION_VALUE, item.clone()),
    ]);

    let tail_node = if rest.is_empty() {
        unary_node(Atom::NODE_LITERAL, empty_composite())
    } else {
        lower_list(rest)
    };

    let tail = composite(vec![
        property(
            Atom::NODE_NEW_CONSTRUCTION_CONSTRUCTOR,
            unary_node(Atom::NODE_LITERAL, Atom::LIST_TAIL.into()),
        ),
        property(Atom::NODE_NEW_CONSTRUCTION_VALUE, tail_node),
    ]);

    composite(vec![
        property(Atom::NODE_NEW_COMPOSITE_PROPERTY, item_node),
        property(Atom::NODE_NEW_COMPOSITE_PROPERTY, tail),
    ])
}

fn push_unique(statements: &mut Vec<Statement>, statement: Statement) {
    if !statements.contains(&statement) {
        statements.push(statement);
    }
}

fn close_name(close: &TokenKind) -> &'static str {
    match close {
        TokenKind::RightParenthesis => ")",
        TokenKind::RightBrace => "}",
        TokenKind::RightAngleBracket => "⟩",
        TokenKind::RightBracket => "]",
        _ => "the closing delimiter",
    }
}

/// Returns the closest candidate to `name`, if any candidate is close enough.
fn closest<'a>(name: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut best: Option<(&str, usize)> = None;

    for candidate in candidates {
        let distance = edit_distance(name, candidate);

        if best.is_none_or(|(_, best_distance)| distance < best_distance) {
            best = Some((candidate, distance));
        }
    }

    let (candidate, distance) = best?;
    let longest = name.chars().count().max(candidate.chars().count());

    (distance <= 2 && distance * 2 < longest).then(|| candidate.to_owned())
}

fn edit_distance(left: &str, right: &str) -> usize {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();

    let mut previous: Vec<usize> = (0..=right.len()).collect();

    for (i, left_character) in left.iter().enumerate() {
        let mut current = vec![i + 1];

        for (j, right_character) in right.iter().enumerate() {
            let substitution = previous[j] + usize::from(left_character != right_character);
            let insertion = current[j] + 1;
            let deletion = previous[j + 1] + 1;

            current.push(substitution.min(insertion).min(deletion));
        }

        previous = current;
    }

    previous[right.len()]
}
