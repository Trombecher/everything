use everything::num_bigint::BigInt;

use super::{TokenKind, tokenize};
use crate::error::Position;

fn kinds(source: &str) -> Vec<TokenKind> {
    tokenize(source)
        .unwrap()
        .into_iter()
        .map(|token| token.kind)
        .collect()
}

#[test]
fn tokenizes_data() {
    assert_eq!(
        kinds("-7"),
        vec![TokenKind::Integer(BigInt::from(-7)), TokenKind::EndOfFile]
    );

    assert_eq!(
        kinds("@42 0xFF \"hi\" 'a' $x $^2 $~3"),
        vec![
            TokenKind::Atom(42),
            TokenKind::Byte(0xFF),
            TokenKind::Text("hi".to_owned()),
            TokenKind::Character('a'),
            TokenKind::Binding("x".to_owned()),
            TokenKind::Parameter(2),
            TokenKind::FunctionSelf(3),
            TokenKind::EndOfFile,
        ]
    );
}

#[test]
fn tokenizes_punctuation() {
    assert_eq!(
        kinds("( ) { } ⟨ ⟩ [ ] , = < + * |-> ··"),
        vec![
            TokenKind::LeftParenthesis,
            TokenKind::RightParenthesis,
            TokenKind::LeftBrace,
            TokenKind::RightBrace,
            TokenKind::LeftAngleBracket,
            TokenKind::RightAngleBracket,
            TokenKind::LeftBracket,
            TokenKind::RightBracket,
            TokenKind::Comma,
            TokenKind::Equals,
            TokenKind::Less,
            TokenKind::Plus,
            TokenKind::Star,
            TokenKind::Arrow,
            TokenKind::Construction,
            TokenKind::EndOfFile,
        ]
    );
}

#[test]
fn newlines_only_end_lines_at_depth_zero() {
    assert_eq!(
        kinds("1\n2"),
        vec![
            TokenKind::Integer(BigInt::from(1)),
            TokenKind::Newline,
            TokenKind::Integer(BigInt::from(2)),
            TokenKind::EndOfFile,
        ]
    );

    assert_eq!(
        kinds("⟨1\n2⟩"),
        vec![
            TokenKind::LeftAngleBracket,
            TokenKind::Integer(BigInt::from(1)),
            TokenKind::Integer(BigInt::from(2)),
            TokenKind::RightAngleBracket,
            TokenKind::EndOfFile,
        ]
    );
}

#[test]
fn decodes_escapes() {
    assert_eq!(
        kinds(r#""a\"b\\c\n\r\t\u{1F600}""#),
        vec![
            TokenKind::Text("a\"b\\c\n\r\t😀".to_owned()),
            TokenKind::EndOfFile,
        ]
    );

    assert_eq!(
        kinds("'\\u{27}'"),
        vec![TokenKind::Character('\''), TokenKind::EndOfFile]
    );
}

#[test]
fn positions_are_one_based() {
    let tokens = tokenize("a\n  b").unwrap();

    assert_eq!(tokens[0].position, Position::new(1, 1));
    assert_eq!(tokens[1].kind, TokenKind::Newline);
    assert_eq!(tokens[1].position, Position::new(1, 2));
    assert_eq!(tokens[2].kind, TokenKind::Identifier("b".to_owned()));
    assert_eq!(tokens[2].position, Position::new(2, 3));
}

#[test]
fn rejects_malformed_input() {
    for source in [
        "\"unterminated",
        "'ab'",
        "''",
        "007",
        "0x1",
        "0xGG",
        "- 1",
        "1 - 2",
        "$",
        "$^",
        "@",
        "?",
        "\\",
        "|",
        "·",
    ] {
        assert!(tokenize(source).is_err(), "accepted {source:?}");
    }
}
