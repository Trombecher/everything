//! Expressions: precedence, calls, primaries, and `if`.

use everything::{
    model::{Atom, Composite, Construction, Object},
    num_bigint::BigInt,
};

use crate::{
    construct::{builtin_atom, construct, is_valid_alias_name},
    error::{Error, Position},
    lexer::TokenKind,
};

use super::{
    PREC_ADD, PREC_AND, PREC_COMPARE, PREC_CONSTRUCTION, PREC_MULTIPLY, PREC_NOT, PREC_OR_XOR,
    Parser,
    helpers::{composite, integer_object, parameter_object, property, text_object, unary_node},
};

impl Parser<'_> {
    pub(super) fn parse_expression(&mut self) -> Result<Object, Error> {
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

    pub(super) fn parse_binary(&mut self, minimum: u8) -> Result<Object, Error> {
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
