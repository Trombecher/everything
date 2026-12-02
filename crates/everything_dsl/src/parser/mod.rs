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

/// The result of compiling a document: its value and the aliases it defines.
///
/// `aliases` is the supplied alias table with the definitions of the document
/// added to it. Built-in names remain reserved and are never shadowed: a
/// definition cannot replace a built-in name, and a built-in atom always prints
/// with its built-in name. Since later documents are compiled against this
/// table, names defined by this document remain available to them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed<T> {
    /// The value the document denotes.
    pub value: T,
    /// The definitions of the document on top of the supplied alias table.
    pub aliases: Aliases,
}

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

/// Compiles an object document: optional alias definitions followed by any
/// expression.
///
/// `fresh_atom` supplies the identifiers for `%alias% = new`. Generation is a
/// tooling concern; the identifier must be a `u128` that is unique among what
/// the tool considers fresh.
///
/// # Errors
///
/// Returns [`Error`] if the document is malformed.
pub fn parse_object(
    source: &str,
    aliases: &Aliases,
    knowledge: &Knowledge,
    mut fresh_atom: impl FnMut() -> Atom,
) -> Result<Parsed<Object>, Error> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(&tokens, aliases, knowledge);
    let (object, _) = parser.parse_document(&mut fresh_atom)?;

    Ok(parser.with_aliases(object))
}

/// Compiles a node document: optional alias definitions followed by an
/// expression whose root must be a node.
///
/// `fresh_atom` supplies the identifiers for `%alias% = new`. Generation is a
/// tooling concern; the identifier must be a `u128` that is unique among what
/// the tool considers fresh.
///
/// # Errors
///
/// Returns [`Error`] if the document is malformed or its root is not a node.
pub fn parse_node(
    source: &str,
    aliases: &Aliases,
    knowledge: &Knowledge,
    mut fresh_atom: impl FnMut() -> Atom,
) -> Result<Parsed<Node>, Error> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(&tokens, aliases, knowledge);
    let (object, position) = parser.parse_document(&mut fresh_atom)?;

    let node = Node::new(&object, knowledge)
        .map_err(|source| Error::new(position, format!("the root must be a node: {source}")))?;

    Ok(parser.with_aliases(node))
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
) -> Result<Parsed<KnowledgeDocument>, Error> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(&tokens, aliases, knowledge);
    let mut document = KnowledgeDocument::default();

    parser.skip_newlines();

    while !parser.at_eof() {
        parser.parse_knowledge_line(&mut document, &mut fresh_atom)?;
        parser.expect_line_end()?;
        parser.skip_newlines();
    }

    let aliases = parser.merged_aliases();
    document.aliases = aliases.clone();
    document.definition_order = parser.definition_order.clone();

    Ok(Parsed {
        value: document,
        aliases,
    })
}

struct Parser<'a> {
    tokens: &'a [Token],
    index: usize,
    aliases: &'a Aliases,
    knowledge: &'a Knowledge,
    definitions: BTreeMap<String, Object>,
    /// The names of `definitions` in the order they were parsed.
    definition_order: Vec<String>,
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
            definition_order: Vec::new(),
            bindings: Vec::new(),
            quoted: false,
        }
    }

    /// Parses an object or node document: optional alias definitions followed
    /// by exactly one expression.
    ///
    /// A document with one logical line is always the expression, which keeps
    /// `x = 1` an equality. With more than one logical line, every line except
    /// the last is a definition.
    ///
    /// Returns the root object and the position where it starts.
    fn parse_document(
        &mut self,
        fresh_atom: &mut impl FnMut() -> Atom,
    ) -> Result<(Object, Position), Error> {
        let definitions = logical_line_count(self.tokens).saturating_sub(1);

        self.skip_newlines();

        for _ in 0..definitions {
            self.parse_definition(fresh_atom)?;
            self.expect_line_end()?;
            self.skip_newlines();
        }

        let position = self.position();
        let object = self.parse_expression()?;
        self.skip_newlines();
        self.expect_eof()?;

        Ok((object, position))
    }

    /// Returns `value` together with the alias table extended by the
    /// definitions of this document.
    fn with_aliases<T>(&self, value: T) -> Parsed<T> {
        let aliases = self.merged_aliases();

        Parsed { value, aliases }
    }

    /// Returns the supplied alias table extended by the definitions of this
    /// document.
    fn merged_aliases(&self) -> Aliases {
        let mut aliases = self.aliases.clone();

        for (name, object) in &self.definitions {
            // Definitions are validated while they are parsed. An invalid name
            // cannot appear here; if it did, leaving the table unchanged is the
            // only defensible outcome.
            let _ = aliases.insert(name.clone(), object.clone());
        }

        aliases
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

/// The number of non-empty logical lines in `tokens`.
///
/// The lexer emits a [`TokenKind::Newline`] only at bracket depth zero, so it
/// separates logical lines; a newline inside brackets is whitespace and part of
/// the surrounding line.
fn logical_line_count(tokens: &[Token]) -> usize {
    let mut count = 0;
    let mut in_line = false;

    for token in tokens {
        match token.kind {
            TokenKind::Newline => in_line = false,
            TokenKind::EndOfFile => {}
            _ if !in_line => {
                count += 1;
                in_line = true;
            }
            _ => {}
        }
    }

    count
}
