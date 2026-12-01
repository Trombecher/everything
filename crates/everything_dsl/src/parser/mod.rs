//! Compilation: text to objects and statements (`§5`–`§7`).

use std::collections::BTreeMap;

use everything::{
    compute::Node,
    knowledge::Knowledge,
    model::{Atom, Object},
};

use crate::{
    alias::Aliases,
    error::{Error, Position},
    knowledge::KnowledgeDocument,
    lexer::{Token, TokenKind, tokenize},
};

mod binder;
mod build;
mod construct;
mod expression;
mod helpers;
mod knowledge;
mod node;
mod resolution;
mod suggest;
#[cfg(test)]
mod tests;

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
}
