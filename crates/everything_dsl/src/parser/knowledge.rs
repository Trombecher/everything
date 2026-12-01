//! Knowledge documents: `add`, `remove`, and alias definitions.

use everything::{
    knowledge::Statement,
    model::{Atom, Object},
};

use crate::{
    construct::is_valid_alias_name, error::Error, knowledge::KnowledgeDocument, lexer::TokenKind,
};

use super::Parser;

impl Parser<'_> {
    pub(super) fn parse_knowledge_line(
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

fn push_unique(statements: &mut Vec<Statement>, statement: Statement) {
    if !statements.contains(&statement) {
        statements.push(statement);
    }
}
