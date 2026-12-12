//! Lexer: kaynak metni belirteçlere böler.
//!
//! Çekirdeğin operatörleri `Tok::Op` olur. Çekirdekte olmayan noktalama
//! (`!` gibi) reddedilmez, `Tok::Other` olur; parser onu adıyla reddeder.

use crate::diag::{self, Diagnostic};
use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(u64),
    /// Dize içeriği, kaçışlar çözülmüş UTF-8 baytları.
    Str(Vec<u8>),
    At,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    /// Çekirdek operatörü: `== != <= >= << >> + - * / % & | ^ ~ < >`; `.` (alan),
    /// `..` (yalnız kontrat dosyasında), `:` `->` `;` (tür işaretleri).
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

/// Karakter imleci: satır ve sütunu (karakter sayarak) kendisi tutar.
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
                // Ardışık satır sonları teke iner; baştaki satır sonu hiç yazılmaz.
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
                // ASCII dışı harf tanımlayıcıya bitişikse (`dünya`) sessizce bölünmez.
                if let Some(c) = cur.peek() {
                    if !c.is_ascii() && c.is_alphanumeric() {
                        return Err(diag::unexpected_char(c, cur.span()));
                    }
                }
                out.push(Token { tok: Tok::Ident(name), span });
            }
            // Operatörler: en uzun eşleşme önce (`<=`, `<<` ... sonra tekli).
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
                        '!' => Tok::Other('!'), // çekirdekte yok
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
            // Denetim karakterleri ve ASCII dışı her şey (dize/yorum dışında).
            c => return Err(diag::unexpected_char(c, span)),
        }
    }
    out.push(Token { tok: Tok::Eof, span: cur.span() });
    Ok(out)
}

fn lex_string(cur: &mut Cursor) -> Result<Tok, Diagnostic> {
    let open = cur.span();
    cur.bump(); // açılış tırnağı
    let mut bytes: Vec<u8> = Vec::new();
    loop {
        match cur.peek() {
            // Dize satır sonunda ya da dosya sonunda bitemez.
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

/// Karakter sabiti `'x'`: değeri baytın kendisi olan bir tamsayı. İçerik tek bir basılabilir
/// ASCII baytı (0x20–0x7E) ya da kaçıştır (dizedekiler ve `\'`). Hatalar E0071, konum açılış
/// tırnağı; bilinmeyen kaçış E0003, konum ters bölü.
fn lex_char(cur: &mut Cursor) -> Result<Tok, Diagnostic> {
    let open = cur.span();
    cur.bump(); // açılış tırnağı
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
                // Kapanmamış olsa da önce bayt kuralı: `'ü` de `'ü'` de aynı teşhisi alır.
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
            // Aynı satırda kapanıyorsa fazla karakter, kapanmıyorsa kapanmamış sabit.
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
    // Sayıya bitişik her harf/rakam sayının parçasıdır; geçersizse adıyla reddedilir.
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
    let (radix, digits, skip) = if let Some(r) = text.strip_prefix("0x") {
        (16, r, 2)
    } else if let Some(r) = text.strip_prefix("0b") {
        (2, r, 2)
    } else {
        (10, text.as_str(), 0)
    };
    if digits.is_empty() {
        return Err(diag::expected("sayı rakamı", &format!("`{text}`"), start));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Tek dize belirteci bekleyip baytlarını döndürür.
    fn str_of(src: &str) -> Vec<u8> {
        let toks = lex(src).unwrap();
        match &toks[0].tok {
            Tok::Str(b) => b.clone(),
            diger => panic!("dize bekleniyordu, {diger:?} bulundu"),
        }
    }

    fn toks(src: &str) -> Vec<Tok> {
        lex(src).unwrap().into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn utf8_dize_bayt_uzunlugu() {
        assert_eq!(str_of(r#""merhaba, dünya\n""#).len(), 16, "uzunluk karakter değil bayt sayısı olmalı");
    }

    #[test]
    fn kacislar() {
        assert_eq!(str_of(r#""a\n\t\\\"\0""#), b"a\n\t\\\"\0".to_vec());
    }

    #[test]
    fn bilinmeyen_kacis() {
        assert_eq!(lex(r#""\q""#).unwrap_err().code, "E0003");
    }

    #[test]
    fn kapanmamis_dize_konumlu() {
        let e = lex("\n  \"abc").unwrap_err();
        assert_eq!((e.code, e.span), ("E0002", Some(Span::new(2, 3))));
    }

    #[test]
    fn satir_sonunda_kapanmayan_dize() {
        let e = lex("\"abc\ndef\"").unwrap_err();
        assert_eq!((e.code, e.span), ("E0002", Some(Span::new(1, 1))), "dize satır sonunda bitemez");
    }

    #[test]
    fn sayilar() {
        assert_eq!(
            toks("42 0x2A 0b101010 0xFFFFFFFFFFFFFFFF"),
            vec![Tok::Int(42), Tok::Int(42), Tok::Int(42), Tok::Int(u64::MAX), Tok::Eof]
        );
    }

    #[test]
    fn tasan_sayi() {
        assert_eq!(lex("18446744073709551616").unwrap_err().code, "E0004");
        assert_eq!(lex("0x10000000000000000").unwrap_err().code, "E0004");
        assert_eq!(toks("18446744073709551615"), vec![Tok::Int(u64::MAX), Tok::Eof]);
    }

    #[test]
    fn gecersiz_rakam_teshis_verir() {
        assert_eq!(lex("0b102").unwrap_err().code, "E0001");
        assert_eq!(lex("12abc").unwrap_err().code, "E0001");
        assert_eq!(lex("0x").unwrap_err().code, "E0005");
    }

    #[test]
    fn yorum_ve_satir_sonu() {
        assert_eq!(
            toks("a // x\n\n\nb"),
            vec![Tok::Ident("a".into()), Tok::Newline, Tok::Ident("b".into()), Tok::Eof]
        );
    }

    #[test]
    fn bastaki_satir_sonlari_atlanir() {
        assert_eq!(toks("\n\n// y\n\na"), vec![Tok::Ident("a".into()), Tok::Eof]);
    }

    #[test]
    fn bolme_yuzde_op_unlem_other_kalir() {
        assert!(toks("a / b").contains(&Tok::Op("/")), "`/` Op olmalı");
        assert!(toks("a % b").contains(&Tok::Op("%")), "`%` Op olmalı");
        assert!(toks("!a").contains(&Tok::Other('!')), "`!` Other olmalı");
    }

    #[test]
    fn yeni_belirtecler() {
        assert_eq!(
            toks(": ; -> / %"),
            vec![Tok::Op(":"), Tok::Op(";"), Tok::Op("->"), Tok::Op("/"), Tok::Op("%"), Tok::Eof]
        );
        assert_eq!(
            toks("a-b"),
            vec![Tok::Ident("a".into()), Tok::Op("-"), Tok::Ident("b".into()), Tok::Eof],
            "`-` tek başına hâlâ eksi olmalı"
        );
        assert_eq!(toks("a//b"), vec![Tok::Ident("a".into()), Tok::Eof], "`//` hâlâ yorum olmalı");
        assert_eq!(toks("- >"), vec![Tok::Op("-"), Tok::Op(">"), Tok::Eof], "boşluklu `- >` ok değildir");
    }

    #[test]
    fn iki_karakterli_operatorler() {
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
    fn mantiksal_belirtecler() {
        assert_eq!(
            toks("a&&b || c"),
            vec![
                Tok::Ident("a".into()), Tok::Op("&&"), Tok::Ident("b".into()), Tok::Op("||"),
                Tok::Ident("c".into()), Tok::Eof
            ],
            "`&&` ve `||` tek belirteç olmalı"
        );
        assert_eq!(
            toks("a & &x"),
            vec![Tok::Ident("a".into()), Tok::Op("&"), Tok::Op("&"), Tok::Ident("x".into()), Tok::Eof],
            "boşluklu `& &` bit-ve ve adres alma olarak kalmalı"
        );
        assert_eq!(toks("| |"), vec![Tok::Op("|"), Tok::Op("|"), Tok::Eof], "boşluklu `| |` iki bit-veya");
    }

    #[test]
    fn tek_karakterli_operatorler_ve_kose_parantez() {
        assert_eq!(
            toks("+ - * & | ^ ~ < > [ ] ="),
            vec![
                Tok::Op("+"), Tok::Op("-"), Tok::Op("*"), Tok::Op("&"), Tok::Op("|"), Tok::Op("^"),
                Tok::Op("~"), Tok::Op("<"), Tok::Op(">"), Tok::LBracket, Tok::RBracket, Tok::Eq, Tok::Eof
            ]
        );
    }

    #[test]
    fn esit_ve_esitlik_ayrimi() {
        assert_eq!(
            toks("a = b == c"),
            vec![Tok::Ident("a".into()), Tok::Eq, Tok::Ident("b".into()), Tok::Op("=="), Tok::Ident("c".into()), Tok::Eof]
        );
    }

    #[test]
    fn noktalama_belirtecleri() {
        assert_eq!(
            toks("@x(){},="),
            vec![
                Tok::At, Tok::Ident("x".into()), Tok::LParen, Tok::RParen,
                Tok::LBrace, Tok::RBrace, Tok::Comma, Tok::Eq, Tok::Eof
            ]
        );
    }

    #[test]
    fn ascii_disi_tanimlayici_reddedilir() {
        let e = lex("let dünya = 1").unwrap_err();
        assert_eq!((e.code, e.span), ("E0001", Some(Span::new(1, 6))), "ü karakteri 6. sütunda");
    }

    #[test]
    fn sutun_karakter_sayar() {
        // Dizenin içindeki `ü` iki bayttır ama tek sütundur.
        let t = lex("\"ü\" x").unwrap();
        assert_eq!(t[1].span, Span::new(1, 5));
    }

    #[test]
    fn konumlar_satir_ve_sutun() {
        let t = lex("a\n  bb").unwrap();
        assert_eq!(t[0].span, Span::new(1, 1));
        assert_eq!(t[2].span, Span::new(2, 3));
    }

    #[test]
    fn crlf_satir_sonu_olur() {
        assert_eq!(toks("a\r\nb"), vec![Tok::Ident("a".into()), Tok::Newline, Tok::Ident("b".into()), Tok::Eof]);
    }

    #[test]
    fn karakter_sabiti_deger() {
        // Değerler ASCII tablosundan: a=0x61, \n=0x0A, '=0x27, \=0x5C, "=0x22, NUL=0, boşluk=0x20, ~=0x7E.
        let durumlar: [(&str, u64); 9] = [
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
        for (src, v) in durumlar {
            assert_eq!(toks(src), vec![Tok::Int(v), Tok::Eof], "`{src}` {v} olmalı");
        }
        assert_eq!(
            toks("x == ':'"),
            vec![Tok::Ident("x".into()), Tok::Op("=="), Tok::Int(58), Tok::Eof],
            "karakter sabiti ifadede tamsayıdır"
        );
        let t = lex("  'a' b").unwrap();
        assert_eq!((t[0].span, t[1].span), (Span::new(1, 3), Span::new(1, 7)), "konum açılış tırnağı; sonraki belirteç doğru sütunda");
    }

    #[test]
    fn karakter_sabiti_hatalari() {
        // Hepsi E0071, konum açılış tırnağı (1:5).
        for src in ["x = ''", "x = 'ab'", "x = 'a", "x = 'a\n'", "x = 'ü'", "x = '\t'", "x = '"] {
            let e = lex(src).unwrap_err();
            assert_eq!((e.code, e.span), ("E0071", Some(Span::new(1, 5))), "`{}` E0071 ve tırnak konumu vermeli: {}", src.escape_debug(), e.message);
        }
        let e = lex("x = '\\q'").unwrap_err();
        assert_eq!((e.code, e.span), ("E0003", Some(Span::new(1, 6))), "bilinmeyen kaçış mevcut E0003, konum ters bölü");
    }

    #[test]
    fn karakter_sabiti_dizeyi_bozmaz() {
        assert_eq!(str_of("\"it's\""), b"it's".to_vec(), "dizedeki tek tırnak dokunulmaz");
        assert_eq!(toks("\"'\" 'x'"), vec![Tok::Str(b"'".to_vec()), Tok::Int(120), Tok::Eof]);
        assert_eq!(toks("// it's\na"), vec![Tok::Ident("a".into()), Tok::Eof], "yorumdaki tırnak dokunulmaz");
    }

    #[test]
    fn iki_nokta_operator() {
        assert_eq!(
            toks("0..10"),
            vec![Tok::Int(0), Tok::Op(".."), Tok::Int(10), Tok::Eof],
            "`0..10` üç belirteç olmalı"
        );
        assert_eq!(toks("a.b"), vec![Tok::Ident("a".into()), Tok::Op("."), Tok::Ident("b".into()), Tok::Eof]);
    }
}
