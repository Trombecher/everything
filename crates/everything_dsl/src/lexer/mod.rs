//! The lexical structure of the Agent Text Format (`§3`).

use everything::num_bigint::BigInt;

use crate::error::{Error, Position};

#[cfg(test)]
mod tests;

/// A token of the language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TokenKind {
    /// `[A-Za-z_][A-Za-z0-9_]*`
    Identifier(String),
    /// `$` followed by `[A-Za-z0-9_]+`
    Binding(String),
    /// `$^` followed by `[0-9]+`
    Parameter(u32),
    /// `$~` followed by `[0-9]+`
    FunctionSelf(u32),
    /// `@` followed by `[0-9]+`
    Atom(u128),
    /// `-`? followed by `[0-9]+`
    Integer(BigInt),
    /// A double-quoted string, decoded.
    Text(String),
    /// A single-quoted character, decoded.
    Character(char),
    /// A `0x` byte, decoded.
    Byte(u8),
    /// `|->`
    Arrow,
    /// `··`
    Construction,
    LeftParenthesis,
    RightParenthesis,
    LeftBrace,
    RightBrace,
    LeftAngleBracket,
    RightAngleBracket,
    LeftBracket,
    RightBracket,
    Comma,
    Equals,
    Less,
    Plus,
    Star,
    /// A newline at bracket depth zero.
    Newline,
    EndOfFile,
}

/// A token together with its position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Token {
    pub kind: TokenKind,
    pub position: Position,
}

struct Lexer {
    characters: Vec<char>,
    index: usize,
    line: usize,
    column: usize,
    depth: usize,
    operand_expected: bool,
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

    fn peek(&self) -> Option<char> {
        self.characters.get(self.index).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.characters.get(self.index + offset).copied()
    }

    fn advance(&mut self) -> Option<char> {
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

    fn identifier(&mut self) -> TokenKind {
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

    fn dollar(&mut self, position: Position) -> Result<TokenKind, Error> {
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

    fn atom(&mut self, position: Position) -> Result<TokenKind, Error> {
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

    fn integer(&mut self, position: Position) -> Result<TokenKind, Error> {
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

    fn byte_value(&mut self, position: Position) -> Result<TokenKind, Error> {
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

    fn text(&mut self, position: Position) -> Result<String, Error> {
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

    fn character(&mut self, position: Position) -> Result<char, Error> {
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

fn is_identifier_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

fn is_identifier_continue(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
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

/// Returns `true` iff an operand is expected after `kind`.
fn expects_operand(kind: &TokenKind) -> bool {
    match kind {
        TokenKind::Identifier(name) => matches!(
            name.as_str(),
            "add"
                | "remove"
                | "is"
                | "let"
                | "in"
                | "if"
                | "then"
                | "else"
                | "literal"
                | "build"
                | "and"
                | "or"
                | "xor"
                | "not"
                | "union"
                | "intersection"
                | "difference"
        ),
        TokenKind::Binding(_)
        | TokenKind::Parameter(_)
        | TokenKind::FunctionSelf(_)
        | TokenKind::Atom(_)
        | TokenKind::Integer(_)
        | TokenKind::Text(_)
        | TokenKind::Character(_)
        | TokenKind::Byte(_)
        | TokenKind::RightParenthesis
        | TokenKind::RightBrace
        | TokenKind::RightAngleBracket
        | TokenKind::RightBracket => false,
        TokenKind::Arrow
        | TokenKind::Construction
        | TokenKind::LeftParenthesis
        | TokenKind::LeftBrace
        | TokenKind::LeftAngleBracket
        | TokenKind::LeftBracket
        | TokenKind::Comma
        | TokenKind::Equals
        | TokenKind::Less
        | TokenKind::Plus
        | TokenKind::Star
        | TokenKind::Newline
        | TokenKind::EndOfFile => true,
    }
}
