//! Character-level scanning of the source into tokens.

use crate::error::{Error, Position};

use super::{Token, TokenKind, expects_operand, is_identifier_start};

pub(super) struct Lexer {
    characters: Vec<char>,
    index: usize,
    line: usize,
    column: usize,
    depth: usize,
    pub(super) operand_expected: bool,
}

/// Splits `source` into tokens.
pub(crate) fn tokenize(source: &str) -> Result<Vec<Token>, Error> {
    Lexer {
        characters: source.chars().collect(),
        index: 0,
        line: 1,
        column: 1,
        depth: 0,
        operand_expected: true,
    }
    .tokenize()
}

impl Lexer {
    fn position(&self) -> Position {
        Position::new(self.line, self.column)
    }

    pub(super) fn peek(&self) -> Option<char> {
        self.characters.get(self.index).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.characters.get(self.index + offset).copied()
    }

    pub(super) fn advance(&mut self) -> Option<char> {
        let character = self.peek()?;

        self.index += 1;

        if character == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }

        Some(character)
    }

    #[allow(clippy::too_many_lines)]
    fn tokenize(mut self) -> Result<Vec<Token>, Error> {
        let mut tokens = Vec::new();

        while let Some(character) = self.peek() {
            let position = self.position();

            if character == '\n' {
                self.advance();
                self.operand_expected = true;

                if self.depth == 0 {
                    tokens.push(Token {
                        kind: TokenKind::Newline,
                        position,
                    });
                }

                continue;
            }

            if character.is_whitespace() {
                self.advance();
                continue;
            }

            if character == '"' {
                let text = self.text(position)?;
                self.push(&mut tokens, TokenKind::Text(text), position);
                continue;
            }

            if character == '\'' {
                let character = self.character(position)?;
                self.push(&mut tokens, TokenKind::Character(character), position);
                continue;
            }

            if character == '$' {
                let kind = self.dollar(position)?;
                self.push(&mut tokens, kind, position);
                continue;
            }

            if character == '@' {
                let kind = self.atom(position)?;
                self.push(&mut tokens, kind, position);
                continue;
            }

            if character == '0' && self.peek_at(1) == Some('x') {
                let kind = self.byte_value(position)?;
                self.push(&mut tokens, kind, position);
                continue;
            }

            if character == '-' || character.is_ascii_digit() {
                let kind = self.integer(position)?;
                self.push(&mut tokens, kind, position);
                continue;
            }

            if is_identifier_start(character) {
                let kind = self.identifier();
                self.push(&mut tokens, kind, position);
                continue;
            }

            let kind = match character {
                '|' => {
                    self.advance();
                    expect_character(&mut self, '-', position, "`|` must start `|->`")?;
                    expect_character(&mut self, '>', position, "`|-` must end `|->`")?;
                    TokenKind::Arrow
                }
                '·' => {
                    self.advance();
                    expect_character(
                        &mut self,
                        '·',
                        position,
                        "`·` must be followed by another `·`",
                    )?;
                    TokenKind::Construction
                }
                '(' => {
                    self.advance();
                    self.depth += 1;
                    TokenKind::LeftParenthesis
                }
                ')' => {
                    self.advance();
                    self.depth = self.depth.saturating_sub(1);
                    TokenKind::RightParenthesis
                }
                '{' => {
                    self.advance();
                    self.depth += 1;
                    TokenKind::LeftBrace
                }
                '}' => {
                    self.advance();
                    self.depth = self.depth.saturating_sub(1);
                    TokenKind::RightBrace
                }
                '⟨' => {
                    self.advance();
                    self.depth += 1;
                    TokenKind::LeftAngleBracket
                }
                '⟩' => {
                    self.advance();
                    self.depth = self.depth.saturating_sub(1);
                    TokenKind::RightAngleBracket
                }
                '[' => {
                    self.advance();
                    self.depth += 1;
                    TokenKind::LeftBracket
                }
                ']' => {
                    self.advance();
                    self.depth = self.depth.saturating_sub(1);
                    TokenKind::RightBracket
                }
                ',' => {
                    self.advance();
                    TokenKind::Comma
                }
                '=' => {
                    self.advance();
                    TokenKind::Equals
                }
                '<' => {
                    self.advance();
                    TokenKind::Less
                }
                '+' => {
                    self.advance();
                    TokenKind::Plus
                }
                '*' => {
                    self.advance();
                    TokenKind::Star
                }
                _ => {
                    return Err(Error::new(
                        position,
                        format!("unexpected character `{character}`"),
                    ));
                }
            };

            self.push(&mut tokens, kind, position);
        }

        tokens.push(Token {
            kind: TokenKind::EndOfFile,
            position: self.position(),
        });

        Ok(tokens)
    }

    fn push(&mut self, tokens: &mut Vec<Token>, kind: TokenKind, position: Position) {
        self.operand_expected = expects_operand(&kind);

        tokens.push(Token { kind, position });
    }
}

fn expect_character(
    lexer: &mut Lexer,
    expected: char,
    position: Position,
    message: &'static str,
) -> Result<(), Error> {
    if lexer.peek() == Some(expected) {
        lexer.advance();
        Ok(())
    } else {
        Err(Error::new(position, message))
    }
}
