//! Functions and `let`, including binder scopes.

use everything::model::{Atom, Object};

use crate::{error::Error, lexer::TokenKind};

use super::{
    Parser,
    helpers::{composite, function_object, property},
};

impl Parser<'_> {
    pub(super) fn parse_function(&mut self) -> Result<Object, Error> {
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

    pub(super) fn parse_let(&mut self) -> Result<Object, Error> {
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
}
