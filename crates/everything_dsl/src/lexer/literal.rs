//! Scanning of literals, atoms, and bindings.

use everything::num_bigint::BigInt;

use crate::error::{Error, Position};

use super::scanner::Lexer;
use super::{TokenKind, is_identifier_continue};

impl Lexer {
    pub(super) fn identifier(&mut self) -> TokenKind {
        let mut name = String::new();

        while let Some(character) = self.peek() {
            if is_identifier_continue(character) {
                name.push(character);
                self.advance();
            } else {
                break;
            }
        }

        TokenKind::Identifier(name)
    }

    pub(super) fn dollar(&mut self, position: Position) -> Result<TokenKind, Error> {
        self.advance();

        match self.peek() {
            Some('^') => {
                self.advance();
                let depth = self.decimal(position, "parameter depth")?;
                Ok(TokenKind::Parameter(depth))
            }
            Some('~') => {
                self.advance();
                let depth = self.decimal(position, "function self depth")?;
                Ok(TokenKind::FunctionSelf(depth))
            }
            Some(character) if character.is_ascii_alphanumeric() || character == '_' => {
                let mut name = String::new();

                while let Some(character) = self.peek() {
                    if character.is_ascii_alphanumeric() || character == '_' {
                        name.push(character);
                        self.advance();
                    } else {
                        break;
                    }
                }

                Ok(TokenKind::Binding(name))
            }
            _ => Err(Error::new(
                position,
                "`$` must be followed by `^`, `~`, or a binding name",
            )),
        }
    }

    pub(super) fn atom(&mut self, position: Position) -> Result<TokenKind, Error> {
        self.advance();

        let mut digits = String::new();

        while let Some(character) = self.peek() {
            if character.is_ascii_digit() {
                digits.push(character);
                self.advance();
            } else {
                break;
            }
        }

        if digits.is_empty() {
            return Err(Error::new(position, "`@` must be followed by a decimal id"));
        }

        let id = digits
            .parse::<u128>()
            .map_err(|_| Error::new(position, "the atom id does not fit into a 128-bit integer"))?;

        Ok(TokenKind::Atom(id))
    }

    fn decimal(&mut self, position: Position, what: &str) -> Result<u32, Error> {
        let mut digits = String::new();

        while let Some(character) = self.peek() {
            if character.is_ascii_digit() {
                digits.push(character);
                self.advance();
            } else {
                break;
            }
        }

        if digits.is_empty() {
            return Err(Error::new(
                position,
                format!("expected a decimal {what} after `$`"),
            ));
        }

        digits
            .parse::<u32>()
            .map_err(|_| Error::new(position, format!("the {what} does not fit into 32 bits")))
    }

    pub(super) fn integer(&mut self, position: Position) -> Result<TokenKind, Error> {
        let negative = self.peek() == Some('-');

        if negative {
            self.advance();
        }

        if !self
            .peek()
            .is_some_and(|character| character.is_ascii_digit())
        {
            return Err(Error::new(
                position,
                "`-` is not an operator; a negative integer is only allowed where an operand is \
                 expected",
            ));
        }

        if !self.operand_expected {
            return Err(Error::new(
                position,
                "`-` is not an operator; a negative integer is only allowed where an operand is \
                 expected",
            ));
        }

        let mut digits = String::new();

        while let Some(character) = self.peek() {
            if character.is_ascii_digit() {
                digits.push(character);
                self.advance();
            } else {
                break;
            }
        }

        if digits.len() > 1 && digits.starts_with('0') {
            return Err(Error::new(
                position,
                "integer literals must not have leading zeros",
            ));
        }

        let text = if negative {
            format!("-{digits}")
        } else {
            digits
        };

        text.parse::<BigInt>()
            .map(TokenKind::Integer)
            .map_err(|_| Error::new(position, "invalid integer literal"))
    }

    pub(super) fn byte_value(&mut self, position: Position) -> Result<TokenKind, Error> {
        self.advance();
        self.advance();

        let mut digits = String::new();

        for _ in 0..2 {
            match self.peek() {
                Some(character) if character.is_ascii_hexdigit() => {
                    digits.push(character);
                    self.advance();
                }
                _ => {
                    return Err(Error::new(
                        position,
                        "a byte literal is `0x` followed by exactly two hexadecimal digits",
                    ));
                }
            }
        }

        u8::from_str_radix(&digits, 16)
            .map(TokenKind::Byte)
            .map_err(|_| Error::new(position, "invalid byte literal"))
    }

    pub(super) fn text(&mut self, position: Position) -> Result<String, Error> {
        self.advance();

        let mut text = String::new();

        loop {
            match self.peek() {
                Some('"') => {
                    self.advance();
                    return Ok(text);
                }
                Some('\\') => {
                    self.advance();
                    text.push(self.escape(position)?);
                }
                Some('\n') | None => {
                    return Err(Error::new(position, "unterminated text literal"));
                }
                Some(character) => {
                    self.advance();
                    text.push(character);
                }
            }
        }
    }

    pub(super) fn character(&mut self, position: Position) -> Result<char, Error> {
        self.advance();

        let character = match self.peek() {
            Some('\\') => {
                self.advance();
                self.escape(position)?
            }
            Some('\'' | '\n') | None => {
                return Err(Error::new(
                    position,
                    "a character literal must contain exactly one character",
                ));
            }
            Some(character) => {
                self.advance();
                character
            }
        };

        match self.peek() {
            Some('\'') => {
                self.advance();
                Ok(character)
            }
            _ => Err(Error::new(
                position,
                "a character literal must contain exactly one character",
            )),
        }
    }

    fn escape(&mut self, position: Position) -> Result<char, Error> {
        match self.advance() {
            Some('"') => Ok('"'),
            Some('\\') => Ok('\\'),
            Some('\'') => Ok('\''),
            Some('n') => Ok('\n'),
            Some('r') => Ok('\r'),
            Some('t') => Ok('\t'),
            Some('u') => self.unicode_escape(position),
            Some(other) => Err(Error::new(
                position,
                format!("unknown escape sequence `\\{other}`"),
            )),
            None => Err(Error::new(position, "unterminated escape sequence")),
        }
    }

    fn unicode_escape(&mut self, position: Position) -> Result<char, Error> {
        if self.peek() != Some('{') {
            return Err(Error::new(position, "`\\u` must be followed by `{...}`"));
        }

        self.advance();

        let mut digits = String::new();

        while let Some(character) = self.peek() {
            if character == '}' {
                break;
            }

            if !character.is_ascii_hexdigit() {
                return Err(Error::new(
                    position,
                    "`\\u{...}` must contain hexadecimal digits",
                ));
            }

            digits.push(character);
            self.advance();
        }

        if self.peek() != Some('}') {
            return Err(Error::new(position, "unterminated `\\u{...}` escape"));
        }

        self.advance();

        let value = u32::from_str_radix(&digits, 16)
            .map_err(|_| Error::new(position, "invalid `\\u{...}` escape"))?;

        char::from_u32(value)
            .ok_or_else(|| Error::new(position, "`\\u{...}` is not a Unicode scalar value"))
    }
}
