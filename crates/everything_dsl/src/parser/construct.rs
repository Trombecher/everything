//! Labelled and unary constructs.

use everything::model::Object;

use crate::{
    construct::{ConstructRef, MultiConstruct},
    error::{Error, Position},
    lexer::TokenKind,
};

use super::{
    Parser,
    helpers::{composite, property, unary_node},
};

impl Parser<'_> {
    pub(super) fn parse_construct(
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
}
