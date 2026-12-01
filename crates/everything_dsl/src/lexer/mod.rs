//! The lexical structure of the Agent Text Format (`§3`).

use everything::num_bigint::BigInt;

use crate::error::Position;

mod literal;
mod scanner;
#[cfg(test)]
mod tests;

pub(crate) use scanner::tokenize;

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

/// Returns `true` iff `character` may start an identifier.
fn is_identifier_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

/// Returns `true` iff `character` may continue an identifier.
fn is_identifier_continue(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}
