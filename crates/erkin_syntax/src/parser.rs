//! Özyinelemeli iniş ayrıştırıcı (M1 çekirdek alt kümesi).
//!
//! Üst seviyede yalnız `@katman` ve `fn` vardır. Çekirdeğin tanımadığı her
//! kelime ya da noktalama `E0006` ile adıyla reddedilir; hiçbiri yok sayılmaz.

use crate::ast::*;
use crate::diag::{self, Diagnostic};
use crate::lexer::{lex, Tok, Token};
use crate::span::Span;

/// M1'in tek anahtar kelimeleri; ad olarak kullanılamaz.
const KEYWORDS: [&str; 3] = ["let", "return", "fn"];

struct Parser {
    toks: Vec<Token>,
    pos: usize,
}

pub fn parse(src: &str) -> Result<Program, Diagnostic> {
    let mut p = Parser { toks: lex(src)?, pos: 0 };
    p.program()
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn peek_at(&self, n: usize) -> &Tok {
        // Eof her zaman sondadır; ötesine bakılırsa Eof döner.
        &self.toks[(self.pos + n).min(self.toks.len() - 1)].tok
    }

    fn span(&self) -> Span {
        self.toks[self.pos].span
    }

    fn bump(&mut self) -> Token {
        let t = self.toks[self.pos].clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }

    fn skip_newlines(&mut self) {
        while *self.peek() == Tok::Newline {
            self.bump();
        }
    }

    /// Beklenen belirteç değilse `E0005`; `Other` ise çekirdekte olmayan noktalama.
    fn expect(&mut self, want: Tok, what: &str) -> Result<Token, Diagnostic> {
        if *self.peek() == want {
            Ok(self.bump())
        } else {
            Err(self.unexpected(what))
        }
    }

    fn unexpected(&self, what: &str) -> Diagnostic {
        match self.peek() {
            Tok::Other(c) => diag::not_in_core_yet(&c.to_string(), self.span()),
            t => diag::expected(what, &diag::describe(t), self.span()),
        }
    }

    /// Anahtar kelime olmayan bir ad.
    fn name(&mut self, what: &str) -> Result<(String, Span), Diagnostic> {
        match self.peek() {
            Tok::Ident(n) if !KEYWORDS.contains(&n.as_str()) => {
                let n = n.clone();
                let span = self.span();
                self.bump();
                Ok((n, span))
            }
            _ => Err(self.unexpected(what)),
        }
    }

    fn program(&mut self) -> Result<Program, Diagnostic> {
        let mut layers = Vec::new();
        let mut functions = Vec::new();
        loop {
            self.skip_newlines();
            let span = self.span();
            match self.peek().clone() {
                Tok::Eof => break,
                Tok::At => {
                    self.bump();
                    let (name, _) = self.name("katman adı")?;
                    layers.push((name, span));
                    if !matches!(self.peek(), Tok::Newline | Tok::Eof) {
                        return Err(self.unexpected("satır sonu"));
                    }
                }
                Tok::Ident(w) if w == "fn" => functions.push(self.function()?),
                Tok::Ident(w) => return Err(diag::not_in_core_yet(&w, span)),
                _ => return Err(self.unexpected("`fn` ya da `@katman`")),
            }
        }
        Ok(Program { layers, functions })
    }

    fn function(&mut self) -> Result<FnDef, Diagnostic> {
        let span = self.bump().span; // `fn`
        let (name, _) = self.name("fonksiyon adı")?;
        self.expect(Tok::LParen, "`(`")?;
        let mut params = Vec::new();
        if *self.peek() != Tok::RParen {
            loop {
                params.push(self.name("parametre adı")?.0);
                if *self.peek() == Tok::Comma {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        self.expect(Tok::RParen, "`)`")?;
        self.expect(Tok::LBrace, "`{`")?;
        let mut body = Vec::new();
        loop {
            self.skip_newlines();
            if *self.peek() == Tok::RBrace {
                self.bump();
                break;
            }
            body.push(self.statement()?);
            // Deyim satır sonu ya da `}` ile biter (`}` tüketilmez).
            match self.peek() {
                Tok::Newline => {
                    self.bump();
                }
                Tok::RBrace => {}
                _ => return Err(self.unexpected("satır sonu ya da `}`")),
            }
        }
        Ok(FnDef { name, params, body, span })
    }

    fn statement(&mut self) -> Result<Stmt, Diagnostic> {
        let span = self.span();
        match self.peek().clone() {
            Tok::Ident(w) if w == "let" => {
                self.bump();
                let (name, _) = self.name("ad")?;
                self.expect(Tok::Eq, "`=`")?;
                let value = self.expr()?;
                Ok(Stmt::Let { name, value, span })
            }
            Tok::Ident(w) if w == "return" => {
                self.bump();
                let value = self.expr()?;
                Ok(Stmt::Return { value, span })
            }
            Tok::Ident(w) if w == "fn" => Err(self.unexpected("deyim")),
            Tok::Ident(w) => match self.peek_at(1).clone() {
                Tok::Eq => {
                    self.bump();
                    self.bump();
                    let value = self.expr()?;
                    Ok(Stmt::Assign { name: w, value, span })
                }
                Tok::LParen | Tok::Newline | Tok::RBrace | Tok::Eof => Ok(Stmt::Expr(self.expr()?)),
                // `while x {`, `if c {` gibi: ad bir ifadeye değil, bilinmeyen bir
                // deyim kelimesine benziyor.
                Tok::Other(c) => Err(diag::not_in_core_yet(&c.to_string(), self.toks[self.pos + 1].span)),
                _ => Err(diag::not_in_core_yet(&w, span)),
            },
            _ => Ok(Stmt::Expr(self.expr()?)),
        }
    }

    fn expr(&mut self) -> Result<Expr, Diagnostic> {
        let span = self.span();
        match self.peek().clone() {
            Tok::Int(v) => {
                self.bump();
                Ok(Expr::Int(v, span))
            }
            Tok::Str(b) => {
                self.bump();
                Ok(Expr::Str(b, span))
            }
            Tok::Ident(_) => {
                let (name, _) = self.name("ifade")?;
                if *self.peek() != Tok::LParen {
                    return Ok(Expr::Name(name, span));
                }
                self.bump();
                let mut args = Vec::new();
                if *self.peek() != Tok::RParen {
                    loop {
                        args.push(self.expr()?);
                        if *self.peek() == Tok::Comma {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                }
                self.expect(Tok::RParen, "`)` ya da `,`")?;
                Ok(Expr::Call { name, args, span })
            }
            _ => Err(self.unexpected("ifade")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MERHABA: &str = "@metal\n\nfn main() {\n    let msg = \"merhaba, dünya\\n\"\n    syscall(1, 1, msg, len(\"merhaba, dünya\\n\"))   // write(stdout, ...)\n    return 0\n}\n";

    #[test]
    fn merhaba_dunya_ayristirilir() {
        let p = parse(MERHABA).unwrap();
        assert_eq!(p.layers.len(), 1);
        assert_eq!(p.layers[0].0, "metal");
        assert_eq!(p.functions.len(), 1);
        let f = &p.functions[0];
        assert_eq!(f.name, "main");
        assert!(f.params.is_empty());
        assert_eq!(f.body.len(), 3, "üç deyim olmalı");
        assert!(matches!(&f.body[0], Stmt::Let { name, value: Expr::Str(b, _), .. } if name == "msg" && b.len() == 16));
        match &f.body[1] {
            Stmt::Expr(Expr::Call { name, args, .. }) => {
                assert_eq!(name, "syscall");
                assert_eq!(args.len(), 4);
                assert!(matches!(&args[3], Expr::Call { name, args, .. } if name == "len" && args.len() == 1));
            }
            diger => panic!("syscall çağrısı bekleniyordu: {diger:?}"),
        }
        assert!(matches!(&f.body[2], Stmt::Return { value: Expr::Int(0, _), .. }));
    }

    #[test]
    fn parametreli_fonksiyon() {
        let p = parse("fn f(a, b) { return a }").unwrap();
        assert_eq!(p.functions[0].params, vec!["a".to_string(), "b".to_string()]);
        assert!(matches!(&p.functions[0].body[0], Stmt::Return { value: Expr::Name(n, _), .. } if n == "a"));
    }

    #[test]
    fn atama_ve_bos_govde() {
        let p = parse("fn main() {\n let x = 1\n x = 2\n}\nfn g() { }").unwrap();
        assert!(matches!(&p.functions[0].body[1], Stmt::Assign { name, value: Expr::Int(2, _), .. } if name == "x"));
        assert!(p.functions[1].body.is_empty());
    }

    #[test]
    fn ayni_satirda_iki_fonksiyon() {
        let p = parse("fn f(a){return a} fn main(){return f(1)}").unwrap();
        assert_eq!(p.functions.len(), 2);
    }

    #[test]
    fn konumlar_dogru() {
        let p = parse("@sys\nfn main() {\n  let x = 1\n}").unwrap();
        assert_eq!(p.layers[0].1, crate::span::Span { line: 1, col: 1 }, "katman konumu `@` olmalı");
        assert!(matches!(&p.functions[0].body[0], Stmt::Let { span, .. } if span.line == 3 && span.col == 3));
    }

    #[test]
    fn eksik_kapanis_konumlu() {
        let e = parse("fn main() {\n  return 0\n").unwrap_err();
        assert_eq!(e.code, "E0005");
        assert_eq!(e.span.map(|s| s.line), Some(3), "hata dosya sonunu (3. satır) göstermeli");
    }

    #[test]
    fn while_kontrat_ister() {
        let e = parse("fn main() {\n while x { }\n}").unwrap_err();
        assert_eq!(e.code, "E0006");
        assert!(e.message.contains("while"), "mesaj `while` içermeli: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2));
    }

    #[test]
    fn if_ve_struct_kontrat_ister() {
        assert_eq!(parse("fn main() { if x { } }").unwrap_err().code, "E0006");
        let e = parse("struct P { }").unwrap_err();
        assert_eq!(e.code, "E0006");
        assert!(e.message.contains("struct"));
    }

    #[test]
    fn operator_kontrat_ister() {
        let e = parse("fn main() { return 1 + 2 }").unwrap_err();
        assert_eq!(e.code, "E0006");
        assert!(e.message.contains('+'), "mesaj `+` içermeli: {}", e.message);
        assert_eq!(parse("fn main() {\n x + 1\n}").unwrap_err().code, "E0006");
        assert_eq!(parse("fn main() { return -1 }").unwrap_err().code, "E0006");
    }

    #[test]
    fn ust_seviye_ifade_reddedilir() {
        assert_eq!(parse("let x = 1").unwrap_err().code, "E0006");
        assert_eq!(parse("42").unwrap_err().code, "E0005");
    }

    #[test]
    fn ayni_satirda_iki_deyim_reddedilir() {
        let e = parse("fn main() { f(1) return 0 }").unwrap_err();
        assert_eq!(e.code, "E0005", "deyimler satır sonu ya da `}}` ile bitmeli");
    }

    #[test]
    fn eksik_ifade_ve_kapanmayan_cagri() {
        assert_eq!(parse("fn main() { let x = }").unwrap_err().code, "E0005");
        assert_eq!(parse("fn main() { f(1, }").unwrap_err().code, "E0005");
        assert_eq!(parse("fn main() { f(1 }").unwrap_err().code, "E0005");
    }

    #[test]
    fn anahtar_kelime_ad_olamaz() {
        assert_eq!(parse("fn return() { }").unwrap_err().code, "E0005");
        assert_eq!(parse("fn main() { let let = 1 }").unwrap_err().code, "E0005");
        assert_eq!(parse("fn main() { return return }").unwrap_err().code, "E0005");
    }

    #[test]
    fn katman_satiri_hatalari() {
        assert_eq!(parse("@\nfn main() { }").unwrap_err().code, "E0005");
        assert_eq!(parse("@metal fn main() { }").unwrap_err().code, "E0005");
    }

    #[test]
    fn lexer_hatasi_aynen_gecer() {
        assert_eq!(parse("fn main() { return \"abc }").unwrap_err().code, "E0002");
    }
}
