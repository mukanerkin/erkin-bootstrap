//! Lexer: splits source text into tokens.
//!
//! The core's operators become `Tok::Op`. Punctuation that is not in the core
//! (such as `!`) is not rejected; it becomes `Tok::Other` and the parser rejects it by name.

use crate::diag::{self, Diagnostic};
use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(u64),
    /// A float literal: the binary64 bit pattern, correctly rounded (B4).
    Float(u64),
    /// String contents: UTF-8 bytes with escapes resolved.
    Str(Vec<u8>),
    At,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    /// A core operator: `== != <= >= << >> + - * / % & | ^ ~ < >`; `.` (field),
    /// `..` (only in contract files), `:` `->` `;` (type annotations).
    Op(&'static str),
    Comma,
    Eq,
    Newline,
    Other(char),
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

/// Character cursor: it keeps the line and column (counting characters) itself.
struct Cursor {
    chars: Vec<char>,
    pos: usize,
    line: u32,
    col: u32,
}

impl Cursor {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn span(&self) -> Span {
        Span::new(self.line, self.col)
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }
}

pub fn lex(src: &str) -> Result<Vec<Token>, Diagnostic> {
    let mut cur = Cursor { chars: src.chars().collect(), pos: 0, line: 1, col: 1 };
    let mut out: Vec<Token> = Vec::new();
    while let Some(c) = cur.peek() {
        let span = cur.span();
        match c {
            ' ' | '\t' | '\r' => {
                cur.bump();
            }
            '\n' => {
                cur.bump();
                // Consecutive line ends collapse into one; a leading line end is never emitted.
                if !matches!(out.last(), None | Some(Token { tok: Tok::Newline, .. })) {
                    out.push(Token { tok: Tok::Newline, span });
                }
            }
            '/' if cur.chars.get(cur.pos + 1) == Some(&'/') => {
                while !matches!(cur.peek(), None | Some('\n')) {
                    cur.bump();
                }
            }
            '"' => out.push(Token { tok: lex_string(&mut cur)?, span }),
            '\'' => out.push(Token { tok: lex_char(&mut cur)?, span }),
            '0'..='9' => out.push(Token { tok: lex_number(&mut cur)?, span }),
            // `.5` is a malformed float; `..` and a field dot are handled below.
            '.' if cur.chars.get(cur.pos + 1).is_some_and(|d| d.is_ascii_digit()) => {
                return Err(diag::float_malformed(".5", "digits are needed before the dot", span));
            }
            'A'..='Z' | 'a'..='z' | '_' => {
                let mut name = String::new();
                while let Some(c) = cur.peek() {
                    if c.is_ascii_alphanumeric() || c == '_' {
                        name.push(c);
                        cur.bump();
                    } else {
                        break;
                    }
                }
                // A non-ASCII letter attached to an identifier (`wérld`) is not silently split off.
                if let Some(c) = cur.peek() {
                    if !c.is_ascii() && c.is_alphanumeric() {
                        return Err(diag::unexpected_char(c, cur.span()));
                    }
                }
                out.push(Token { tok: Tok::Ident(name), span });
            }
            // Operators: longest match first (`<=`, `<<` ... then single ones).
            '=' | '!' | '<' | '>' | '+' | '-' | '*' | '/' | '%' | '&' | '|' | '^' | '~' | ':' | ';' => {
                let next = cur.chars.get(cur.pos + 1).copied();
                let two = match (c, next) {
                    ('=', Some('=')) => Some("=="),
                    ('!', Some('=')) => Some("!="),
                    ('<', Some('=')) => Some("<="),
                    ('>', Some('=')) => Some(">="),
                    ('<', Some('<')) => Some("<<"),
                    ('>', Some('>')) => Some(">>"),
                    ('-', Some('>')) => Some("->"),
                    ('&', Some('&')) => Some("&&"),
                    ('|', Some('|')) => Some("||"),
                    _ => None,
                };
                let tok = if let Some(op) = two {
                    cur.bump();
                    cur.bump();
                    Tok::Op(op)
                } else {
                    cur.bump();
                    match c {
                        '=' => Tok::Eq,
                        '!' => Tok::Other('!'), // not in the core
                        '<' => Tok::Op("<"),
                        '>' => Tok::Op(">"),
                        '+' => Tok::Op("+"),
                        '-' => Tok::Op("-"),
                        '*' => Tok::Op("*"),
                        '/' => Tok::Op("/"),
                        '%' => Tok::Op("%"),
                        ':' => Tok::Op(":"),
                        ';' => Tok::Op(";"),
                        '&' => Tok::Op("&"),
                        '|' => Tok::Op("|"),
                        '^' => Tok::Op("^"),
                        _ => Tok::Op("~"),
                    }
                };
                out.push(Token { tok, span });
            }
            '.' => {
                cur.bump();
                let tok = if cur.peek() == Some('.') {
                    cur.bump();
                    Tok::Op("..")
                } else {
                    Tok::Op(".")
                };
                out.push(Token { tok, span });
            }
            '@' | '(' | ')' | '{' | '}' | '[' | ']' | ',' => {
                cur.bump();
                let tok = match c {
                    '@' => Tok::At,
                    '(' => Tok::LParen,
                    ')' => Tok::RParen,
                    '{' => Tok::LBrace,
                    '}' => Tok::RBrace,
                    '[' => Tok::LBracket,
                    ']' => Tok::RBracket,
                    _ => Tok::Comma,
                };
                out.push(Token { tok, span });
            }
            c if c.is_ascii_graphic() => {
                cur.bump();
                out.push(Token { tok: Tok::Other(c), span });
            }
            // Control characters and everything non-ASCII (outside strings/comments).
            c => return Err(diag::unexpected_char(c, span)),
        }
    }
    out.push(Token { tok: Tok::Eof, span: cur.span() });
    Ok(out)
}

fn lex_string(cur: &mut Cursor) -> Result<Tok, Diagnostic> {
    let open = cur.span();
    cur.bump(); // opening quote
    let mut bytes: Vec<u8> = Vec::new();
    loop {
        match cur.peek() {
            // A string cannot end at a line end or at the end of the file.
            None | Some('\n') => return Err(diag::unterminated_string(open)),
            Some('"') => {
                cur.bump();
                return Ok(Tok::Str(bytes));
            }
            Some('\\') => {
                let at = cur.span();
                cur.bump();
                let esc = match cur.peek() {
                    None | Some('\n') => return Err(diag::unterminated_string(open)),
                    Some(e) => e,
                };
                cur.bump();
                bytes.push(match esc {
                    'n' => b'\n',
                    't' => b'\t',
                    '\\' => b'\\',
                    '"' => b'"',
                    '0' => 0,
                    other => return Err(diag::unknown_escape(other, at)),
                });
            }
            Some(c) => {
                cur.bump();
                let mut buf = [0u8; 4];
                bytes.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            }
        }
    }
}

/// Character literal `'x'`: an integer whose value is the byte itself. The content is a single
/// printable ASCII byte (0x20–0x7E) or an escape (those of strings, plus `\'`). Errors are E0071,
/// located at the opening quote; an unknown escape is E0003, located at the backslash.
fn lex_char(cur: &mut Cursor) -> Result<Tok, Diagnostic> {
    let open = cur.span();
    cur.bump(); // opening quote
    let value = match cur.peek() {
        None | Some('\n') => return Err(diag::char_unterminated(open)),
        Some('\'') => return Err(diag::char_empty(open)),
        Some('\\') => {
            let at = cur.span();
            cur.bump();
            let esc = match cur.peek() {
                None | Some('\n') => return Err(diag::char_unterminated(open)),
                Some(e) => e,
            };
            cur.bump();
            match esc {
                'n' => b'\n',
                't' => b'\t',
                '\\' => b'\\',
                '"' => b'"',
                '\'' => b'\'',
                '0' => 0,
                other => return Err(diag::unknown_escape(other, at)),
            }
        }
        Some(c) => {
            cur.bump();
            if !(' '..='~').contains(&c) {
                // The byte rule comes first even if unterminated: `'é` and `'é'` get the same diagnostic.
                return Err(diag::char_not_byte(c, open));
            }
            c as u8
        }
    };
    match cur.peek() {
        Some('\'') => {
            cur.bump();
            Ok(Tok::Int(value as u64))
        }
        None | Some('\n') => Err(diag::char_unterminated(open)),
        Some(_) => {
            // If it closes on the same line there are extra characters; otherwise it is unterminated.
            let mut i = cur.pos;
            while let Some(&c) = cur.chars.get(i) {
                match c {
                    '\'' => return Err(diag::char_too_long(open)),
                    '\n' => break,
                    _ => i += 1,
                }
            }
            Err(diag::char_unterminated(open))
        }
    }
}

fn lex_number(cur: &mut Cursor) -> Result<Tok, Diagnostic> {
    let start = cur.span();
    // Every letter/digit attached to a number is part of it; if invalid it is rejected by name.
    let mut text = String::new();
    let mut cols: Vec<Span> = Vec::new();
    while let Some(c) = cur.peek() {
        if c.is_alphanumeric() || c == '_' {
            cols.push(cur.span());
            text.push(c);
            cur.bump();
        } else {
            break;
        }
    }
    // B4 floats: decimal digits followed by `.digit` (not `..`) are a float literal; `1e5` (no dot) and `1.` are malformed.
    if text.bytes().all(|b| b.is_ascii_digit()) && cur.peek() == Some('.') && cur.chars.get(cur.pos + 1) != Some(&'.') {
        return lex_float(cur, text, start);
    }
    if text.starts_with(|c: char| c.is_ascii_digit()) && text.contains(['e', 'E']) && !text.starts_with("0x") && !text.starts_with("0b") {
        let digits = text.trim_end_matches(|c: char| c.is_ascii_digit()).trim_start_matches(|c: char| c.is_ascii_digit());
        if digits == "e" || digits == "E" {
            return Err(diag::float_malformed(&text, "a float literal needs a dot before the exponent", start));
        }
    }
    let (radix, digits, skip) = if let Some(r) = text.strip_prefix("0x") {
        (16, r, 2)
    } else if let Some(r) = text.strip_prefix("0b") {
        (2, r, 2)
    } else {
        (10, text.as_str(), 0)
    };
    if digits.is_empty() {
        return Err(diag::expected("a digit", &format!("`{text}`"), start));
    }
    let mut value: u64 = 0;
    let mut overflow = false;
    for (i, c) in digits.chars().enumerate() {
        let Some(d) = c.to_digit(radix) else {
            return Err(diag::unexpected_char(c, cols[i + skip]));
        };
        match value.checked_mul(radix as u64).and_then(|v| v.checked_add(d as u64)) {
            Some(v) => value = v,
            None => overflow = true,
        }
    }
    if overflow {
        return Err(diag::number_overflow(&text, start));
    }
    Ok(Tok::Int(value))
}

/// `int` (decimal digits) consumed and the cursor is on the `.`: the fraction and the exponent.
fn lex_float(cur: &mut Cursor, int: String, start: Span) -> Result<Tok, Diagnostic> {
    let mut text = int;
    cur.bump(); // `.`
    text.push('.');
    let mut frac = 0;
    while let Some(c) = cur.peek().filter(char::is_ascii_digit) {
        text.push(c);
        cur.bump();
        frac += 1;
    }
    if frac == 0 {
        return Err(diag::float_malformed(&text, "digits are needed after the dot", start));
    }
    if matches!(cur.peek(), Some('e' | 'E')) {
        text.push(cur.bump().unwrap());
        if let Some(sign @ ('+' | '-')) = cur.peek() {
            text.push(sign);
            cur.bump();
        }
        let mut exp = 0;
        while let Some(c) = cur.peek().filter(char::is_ascii_digit) {
            text.push(c);
            cur.bump();
            exp += 1;
        }
        if exp == 0 {
            return Err(diag::float_malformed(&text, "digits are needed in the exponent", start));
        }
    }
    // Anything alphanumeric glued to the literal (`1.5x`) is not silently split off.
    if let Some(c) = cur.peek().filter(|c| c.is_alphanumeric() || *c == '_') {
        text.push(c);
        return Err(diag::float_malformed(&text, "unexpected character after the literal", start));
    }
    let v: f64 = text.parse().map_err(|_| diag::float_malformed(&text, "not a number", start))?;
    if v.is_infinite() {
        return Err(diag::float_malformed(&text, "the value is out of range for binary64", start));
    }
    Ok(Tok::Float(v.to_bits()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Expects a single string token and returns its bytes.
    fn str_of(src: &str) -> Vec<u8> {
        let toks = lex(src).unwrap();
        match &toks[0].tok {
            Tok::Str(b) => b.clone(),
            other => panic!("expected a string, found {other:?}"),
        }
    }

    fn toks(src: &str) -> Vec<Tok> {
        lex(src).unwrap().into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn utf8_string_byte_length() {
        assert_eq!(str_of(r#""héllo, wérld\n""#).len(), 15, "the length must be a byte count, not a character count");
    }

    #[test]
    fn escapes() {
        assert_eq!(str_of(r#""a\n\t\\\"\0""#), b"a\n\t\\\"\0".to_vec());
    }

    #[test]
    fn unknown_escape() {
        assert_eq!(lex(r#""\q""#).unwrap_err().code, "E0003");
    }

    #[test]
    fn unterminated_string_has_location() {
        let e = lex("\n  \"abc").unwrap_err();
        assert_eq!((e.code, e.span), ("E0002", Some(Span::new(2, 3))));
    }

    #[test]
    fn string_unterminated_at_line_end() {
        let e = lex("\"abc\ndef\"").unwrap_err();
        assert_eq!((e.code, e.span), ("E0002", Some(Span::new(1, 1))), "a string cannot end at a line end");
    }

    #[test]
    fn numbers() {
        assert_eq!(
            toks("42 0x2A 0b101010 0xFFFFFFFFFFFFFFFF"),
            vec![Tok::Int(42), Tok::Int(42), Tok::Int(42), Tok::Int(u64::MAX), Tok::Eof]
        );
    }

    #[test]
    fn overflowing_number() {
        assert_eq!(lex("18446744073709551616").unwrap_err().code, "E0004");
        assert_eq!(lex("0x10000000000000000").unwrap_err().code, "E0004");
        assert_eq!(toks("18446744073709551615"), vec![Tok::Int(u64::MAX), Tok::Eof]);
    }

    #[test]
    fn invalid_digit_is_diagnosed() {
        assert_eq!(lex("0b102").unwrap_err().code, "E0001");
        assert_eq!(lex("12abc").unwrap_err().code, "E0001");
        assert_eq!(lex("0x").unwrap_err().code, "E0005");
    }

    #[test]
    fn comment_and_line_end() {
        assert_eq!(
            toks("a // x\n\n\nb"),
            vec![Tok::Ident("a".into()), Tok::Newline, Tok::Ident("b".into()), Tok::Eof]
        );
    }

    #[test]
    fn leading_line_ends_are_skipped() {
        assert_eq!(toks("\n\n// y\n\na"), vec![Tok::Ident("a".into()), Tok::Eof]);
    }

    #[test]
    fn slash_and_percent_are_op_bang_stays_other() {
        assert!(toks("a / b").contains(&Tok::Op("/")), "`/` must be Op");
        assert!(toks("a % b").contains(&Tok::Op("%")), "`%` must be Op");
        assert!(toks("!a").contains(&Tok::Other('!')), "`!` must be Other");
    }

    #[test]
    fn new_tokens() {
        assert_eq!(
            toks(": ; -> / %"),
            vec![Tok::Op(":"), Tok::Op(";"), Tok::Op("->"), Tok::Op("/"), Tok::Op("%"), Tok::Eof]
        );
        assert_eq!(
            toks("a-b"),
            vec![Tok::Ident("a".into()), Tok::Op("-"), Tok::Ident("b".into()), Tok::Eof],
            "`-` on its own must still be minus"
        );
        assert_eq!(toks("a//b"), vec![Tok::Ident("a".into()), Tok::Eof], "`//` must still be a comment");
        assert_eq!(toks("- >"), vec![Tok::Op("-"), Tok::Op(">"), Tok::Eof], "`- >` with a space is not an arrow");
    }

    #[test]
    fn two_character_operators() {
        assert_eq!(
            toks("a<=b<<c"),
            vec![Tok::Ident("a".into()), Tok::Op("<="), Tok::Ident("b".into()), Tok::Op("<<"), Tok::Ident("c".into()), Tok::Eof]
        );
        assert_eq!(
            toks("== != <= >= << >>"),
            vec![Tok::Op("=="), Tok::Op("!="), Tok::Op("<="), Tok::Op(">="), Tok::Op("<<"), Tok::Op(">>"), Tok::Eof]
        );
    }

    #[test]
    fn logical_tokens() {
        assert_eq!(
            toks("a&&b || c"),
            vec![
                Tok::Ident("a".into()), Tok::Op("&&"), Tok::Ident("b".into()), Tok::Op("||"),
                Tok::Ident("c".into()), Tok::Eof
            ],
            "`&&` and `||` must be single tokens"
        );
        assert_eq!(
            toks("a & &x"),
            vec![Tok::Ident("a".into()), Tok::Op("&"), Tok::Op("&"), Tok::Ident("x".into()), Tok::Eof],
            "`& &` with a space must stay bitwise-and and address-of"
        );
        assert_eq!(toks("| |"), vec![Tok::Op("|"), Tok::Op("|"), Tok::Eof], "`| |` with a space is two bitwise-ors");
    }

    #[test]
    fn single_character_operators_and_brackets() {
        assert_eq!(
            toks("+ - * & | ^ ~ < > [ ] ="),
            vec![
                Tok::Op("+"), Tok::Op("-"), Tok::Op("*"), Tok::Op("&"), Tok::Op("|"), Tok::Op("^"),
                Tok::Op("~"), Tok::Op("<"), Tok::Op(">"), Tok::LBracket, Tok::RBracket, Tok::Eq, Tok::Eof
            ]
        );
    }

    #[test]
    fn assign_and_equality_are_distinct() {
        assert_eq!(
            toks("a = b == c"),
            vec![Tok::Ident("a".into()), Tok::Eq, Tok::Ident("b".into()), Tok::Op("=="), Tok::Ident("c".into()), Tok::Eof]
        );
    }

    #[test]
    fn punctuation_tokens() {
        assert_eq!(
            toks("@x(){},="),
            vec![
                Tok::At, Tok::Ident("x".into()), Tok::LParen, Tok::RParen,
                Tok::LBrace, Tok::RBrace, Tok::Comma, Tok::Eq, Tok::Eof
            ]
        );
    }

    #[test]
    fn non_ascii_identifier_is_rejected() {
        let e = lex("let déjà = 1").unwrap_err();
        assert_eq!((e.code, e.span), ("E0001", Some(Span::new(1, 6))), "the é character is in column 6");
    }

    #[test]
    fn column_counts_characters() {
        // The `é` inside the string is two bytes but one column.
        let t = lex("\"é\" x").unwrap();
        assert_eq!(t[1].span, Span::new(1, 5));
    }

    #[test]
    fn locations_line_and_column() {
        let t = lex("a\n  bb").unwrap();
        assert_eq!(t[0].span, Span::new(1, 1));
        assert_eq!(t[2].span, Span::new(2, 3));
    }

    #[test]
    fn crlf_becomes_line_end() {
        assert_eq!(toks("a\r\nb"), vec![Tok::Ident("a".into()), Tok::Newline, Tok::Ident("b".into()), Tok::Eof]);
    }

    #[test]
    fn character_literal_value() {
        // Values from the ASCII table: a=0x61, \n=0x0A, '=0x27, \=0x5C, "=0x22, NUL=0, space=0x20, ~=0x7E.
        let cases: [(&str, u64); 9] = [
            ("'a'", 97),
            ("'\\n'", 10),
            ("'\\t'", 9),
            ("'\\''", 39),
            ("'\\\\'", 92),
            ("'\"'", 34),
            ("'\\0'", 0),
            ("' '", 32),
            ("'~'", 126),
        ];
        for (src, v) in cases {
            assert_eq!(toks(src), vec![Tok::Int(v), Tok::Eof], "`{src}` must be {v}");
        }
        assert_eq!(
            toks("x == ':'"),
            vec![Tok::Ident("x".into()), Tok::Op("=="), Tok::Int(58), Tok::Eof],
            "a character literal is an integer in an expression"
        );
        let t = lex("  'a' b").unwrap();
        assert_eq!((t[0].span, t[1].span), (Span::new(1, 3), Span::new(1, 7)), "located at the opening quote; the next token in the right column");
    }

    #[test]
    fn character_literal_errors() {
        // All E0071, located at the opening quote (1:5).
        for src in ["x = ''", "x = 'ab'", "x = 'a", "x = 'a\n'", "x = 'é'", "x = '\t'", "x = '"] {
            let e = lex(src).unwrap_err();
            assert_eq!((e.code, e.span), ("E0071", Some(Span::new(1, 5))), "`{}` must give E0071 at the quote: {}", src.escape_debug(), e.message);
        }
        let e = lex("x = '\\q'").unwrap_err();
        assert_eq!((e.code, e.span), ("E0003", Some(Span::new(1, 6))), "an unknown escape is the existing E0003, located at the backslash");
    }

    #[test]
    fn character_literal_does_not_break_strings() {
        assert_eq!(str_of("\"it's\""), b"it's".to_vec(), "a single quote in a string is left alone");
        assert_eq!(toks("\"'\" 'x'"), vec![Tok::Str(b"'".to_vec()), Tok::Int(120), Tok::Eof]);
        assert_eq!(toks("// it's\na"), vec![Tok::Ident("a".into()), Tok::Eof], "a quote in a comment is left alone");
    }

    #[test]
    fn two_dot_operator() {
        assert_eq!(
            toks("0..10"),
            vec![Tok::Int(0), Tok::Op(".."), Tok::Int(10), Tok::Eof],
            "`0..10` must be three tokens"
        );
        assert_eq!(toks("a.b"), vec![Tok::Ident("a".into()), Tok::Op("."), Tok::Ident("b".into()), Tok::Eof]);
    }

    #[test]
    fn float_literal_tokens() {
        // Bit patterns from the IEEE 754 binary64 layout: 1.5 = sign 0, exponent 1023 (0x3FF), fraction .5 (top bit).
        assert_eq!(toks("1.5"), vec![Tok::Float(0x3FF8_0000_0000_0000), Tok::Eof]);
        assert_eq!(toks("0.25"), vec![Tok::Float(0x3FD0_0000_0000_0000), Tok::Eof]);
        // 0.1 rounds to nearest even: mantissa ...999A (Python `struct.pack('<d', 0.1)`).
        assert_eq!(toks("0.1"), vec![Tok::Float(0x3FB9_9999_9999_999A), Tok::Eof]);
        assert_eq!(toks("1.0e-3"), vec![Tok::Float(0x3F50_624D_D2F1_A9FC), Tok::Eof]);
        assert_eq!(toks("2.5E+1"), vec![Tok::Float(0x4039_0000_0000_0000), Tok::Eof], "25.0");
        // A range and a field access stay apart from floats.
        assert_eq!(toks("0..10"), vec![Tok::Int(0), Tok::Op(".."), Tok::Int(10), Tok::Eof]);
    }

    #[test]
    fn float_literal_malformed() {
        for src in ["1.", ".5", "1e5", "1.e5", "1e999", "1.0e999", "1.5e", "1.5e+", "1.5e-x", "1.5x"] {
            assert_eq!(lex(src).unwrap_err().code, "E0080", "`{src}` must be E0080");
        }
    }
}
