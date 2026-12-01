//! The `build` forms and the delimited collections.

use everything::model::{Atom, Composite, Object};

use crate::{error::Error, lexer::TokenKind};

use super::{
    PREC_CONSTRUCTION, Parser,
    helpers::{Spanned, composite, empty_composite, list_object, property, unary_node},
};

impl Parser<'_> {
    pub(super) fn parse_build(&mut self) -> Result<Object, Error> {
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

    pub(super) fn parse_set(&mut self) -> Result<Object, Error> {
        let items = self.parse_delimited(&TokenKind::RightBrace)?;

        if items.is_empty() {
            Ok(empty_composite())
        } else {
            let items = items.into_iter().map(|(_, item)| item).collect::<Vec<_>>();
            Ok(Object::Composite(Composite::from_set_items(&items)))
        }
    }

    pub(super) fn parse_composite(&mut self) -> Result<Object, Error> {
        let items = self.parse_delimited(&TokenKind::RightAngleBracket)?;
        Ok(composite(items.into_iter().map(|(_, item)| item).collect()))
    }

    pub(super) fn parse_list(&mut self) -> Result<Object, Error> {
        let items = self.parse_delimited(&TokenKind::RightBracket)?;
        Ok(list_object(
            items.into_iter().map(|(_, item)| item).collect(),
        ))
    }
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

fn close_name(close: &TokenKind) -> &'static str {
    match close {
        TokenKind::RightParenthesis => ")",
        TokenKind::RightBrace => "}",
        TokenKind::RightAngleBracket => "⟩",
        TokenKind::RightBracket => "]",
        _ => "the closing delimiter",
    }
}
