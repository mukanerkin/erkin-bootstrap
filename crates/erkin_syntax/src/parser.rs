//! Özyinelemeli iniş ayrıştırıcı (çekirdek).
//!
//! Üst seviyede yalnız `@katman`, `static` ve `fn` vardır. Çekirdeğin tanımadığı her
//! kelime ya da noktalama `E0006` ile adıyla reddedilir; hiçbiri yok sayılmaz.

use crate::ast::*;
use crate::diag::{self, Diagnostic};
use crate::lexer::{lex, Tok, Token};
use crate::span::Span;

/// Anahtar kelimeler; ad olarak kullanılamaz.
const KEYWORDS: [&str; 10] = ["fn", "let", "return", "if", "else", "label", "goto", "static", "raw", "clobbers"];

/// İkili işleç öncelik merdiveni, gevşekten sıkıya. 0. seviye karşılaştırmadır
/// ve zincirlenmez; ötekiler sola bağlıdır.
const LEVELS: [&[(&str, BinOp)]; 7] = [
    &[("==", BinOp::Eq), ("!=", BinOp::Ne), ("<", BinOp::Lt), ("<=", BinOp::Le), (">", BinOp::Gt), (">=", BinOp::Ge)],
    &[("|", BinOp::Or)],
    &[("^", BinOp::Xor)],
    &[("&", BinOp::And)],
    &[("<<", BinOp::Shl), (">>", BinOp::Shr)],
    &[("+", BinOp::Add), ("-", BinOp::Sub)],
    &[("*", BinOp::Mul)],
];

/// Biçim devretme arayüzü: kelime tablosundaki bir kelimeyi ayrıştırmayı kontrata verir.
pub trait FormHost {
    /// Kelimeyi sahiplenen kontratın adı.
    fn owns(&self, word: &str) -> Option<String>;
    /// Kelime tüketildikten sonra çağrılır; kalan ayrıştırmayı `cur` ile yürütür.
    ///
    /// `&self` alır: iç içe biçimlerde `cur.parse_block()` aynı host'un `expand`'ine
    /// **bu çağrı sürerken** yeniden girer. Host değişen durumunu `Cell`/`RefCell` ile
    /// tutar ve `cur`'u çağırırken hiçbir `RefCell` ödüncünü açık bırakmaz; bırakırsa
    /// sonuç tanımsız davranış değil, adıyla bir paniktir.
    fn expand(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic>;
}

/// Hiçbir kelimeyi sahiplenmeyen host (yalnız çekirdek).
pub struct NoForms;

impl FormHost for NoForms {
    fn owns(&self, _word: &str) -> Option<String> {
        None
    }

    fn expand(&self, word: &str, at: Span, _cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic> {
        Err(diag::no_contract_for(word, at))
    }
}

/// Ayrıştırıcının `FormHost::expand`'a açtığı imleç: kelimeden sonrasını okur.
pub struct Cursor<'a, 'h> {
    p: &'a mut Parser<'h>,
}

impl Cursor<'_, '_> {
    pub fn parse_expr(&mut self) -> Result<Expr, Diagnostic> {
        self.p.expr()
    }

    /// `{ ... }`: iç biçimler aynı host ile açılır (iç içe genişletme).
    pub fn parse_block(&mut self) -> Result<Vec<Stmt>, Diagnostic> {
        self.p.block()
    }

    pub fn parse_ident(&mut self) -> Result<(String, Span), Diagnostic> {
        self.p.name("ad")
    }

    pub fn expect_word(&mut self, w: &str) -> Result<(), Diagnostic> {
        if matches!(self.p.peek(), Tok::Ident(n) if n == w) {
            self.p.bump();
            Ok(())
        } else {
            Err(self.p.expected_here(&format!("`{w}`")))
        }
    }

    /// `Op(s)` bekler.
    pub fn expect_symbol(&mut self, s: &str) -> Result<(), Diagnostic> {
        if matches!(self.p.peek(), Tok::Op(o) if *o == s) {
            self.p.bump();
            Ok(())
        } else {
            Err(self.p.expected_here(&format!("`{s}`")))
        }
    }

    /// Tüketmeden: sıradaki belirteç bu kelime mi?
    pub fn peek_word(&self, w: &str) -> bool {
        matches!(self.p.peek(), Tok::Ident(n) if n == w)
    }

    /// Bu ad, açılmakta olan fonksiyonda **şimdiye kadar** parametre ya da `let` olarak
    /// bildirildi mi? Genişletmeden dönen `let`'ler de sayılır.
    pub fn declared(&self, name: &str) -> bool {
        self.p.declared.iter().any(|d| d == name)
    }

    /// Sıradaki belirtecin konumu.
    pub fn span(&self) -> Span {
        self.p.span()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// Uygulama kodu: `meta.`/`base.`/`contract` yasak.
    App,
    /// Kontrat dosyası.
    Contract,
}

struct Parser<'h> {
    toks: Vec<Token>,
    pos: usize,
    mode: Mode,
    /// Bu ayrıştırma boyunca yaşayan host. Paylaşılan ödünçtür: iç içe genişletmede
    /// `expand` sürerken aynı host'a yeniden girilir (bkz. `FormHost::expand`).
    host: &'h dyn FormHost,
    expansions: Vec<(Span, String)>,
    /// Açılmakta olan fonksiyonda şimdiye kadar bildirilen adlar.
    declared: Vec<String>,
}

pub fn parse(src: &str) -> Result<Program, Diagnostic> {
    parse_with(src, &NoForms)
}

pub fn parse_with(src: &str, host: &dyn FormHost) -> Result<Program, Diagnostic> {
    let mut p = Parser::new(src, host, Mode::App)?;
    p.program()
}

/// Kontrat dosyasını ayrıştırır: `@katman` satırları ve tam bir `contract` bildirimi.
pub fn parse_contract(src: &str, host: &dyn FormHost) -> Result<ContractFile, Diagnostic> {
    let mut p = Parser::new(src, host, Mode::Contract)?;
    p.contract_file()
}

impl<'h> Parser<'h> {
    fn new(src: &str, host: &'h dyn FormHost, mode: Mode) -> Result<Parser<'h>, Diagnostic> {
        Ok(Parser { toks: lex(src)?, pos: 0, mode, host, expansions: Vec::new(), declared: Vec::new() })
    }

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
            // `.` ve `..` çekirdekte anlam taşımaz; kontrat dosyasında da yalnız
            // `meta.`/`base.` ve `expect_symbol("..")` içindir.
            Tok::Op(o @ ("." | "..")) => diag::not_in_core_yet(o, self.span()),
            t => diag::expected(what, &diag::describe(t), self.span()),
        }
    }

    /// Her zaman `E0005` (yalnız çekirdek dışı noktalama adıyla `E0006`).
    fn expected_here(&self, what: &str) -> Diagnostic {
        match self.peek() {
            Tok::Other(c) => diag::not_in_core_yet(&c.to_string(), self.span()),
            t => diag::expected(what, &diag::describe(t), self.span()),
        }
    }

    /// Kelime tablosundaki kelimeyi sahiplenen kontratın adı.
    fn owner(&self, word: &str) -> Option<String> {
        self.host.owns(word)
    }

    /// Kelime tablosundaki ad `let`/`fn`/`static` adı olamaz.
    fn not_a_form(&self, name: &str, span: Span) -> Result<(), Diagnostic> {
        match self.owner(name) {
            Some(_) => Err(diag::duplicate_name(name, span)),
            None => Ok(()),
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
        let mut statics = Vec::new();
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
                Tok::Ident(w) if w == "static" => statics.push(self.static_def()?),
                Tok::Ident(w) if w == "fn" => functions.push(self.function()?),
                Tok::Ident(w) if w == "contract" => return Err(diag::outside_contract("contract", span)),
                Tok::Ident(w) => return Err(diag::not_in_core_yet(&w, span)),
                _ => return Err(self.unexpected("`fn` ya da `@katman`")),
            }
        }
        Ok(Program { layers, statics, functions, expansions: std::mem::take(&mut self.expansions) })
    }

    /// `@katman`lar, sonra tam bir `contract`; fazlası ya da eksiği `E0005`.
    fn contract_file(&mut self) -> Result<ContractFile, Diagnostic> {
        let mut layers = Vec::new();
        loop {
            self.skip_newlines();
            if *self.peek() != Tok::At {
                break;
            }
            let span = self.bump().span;
            let (name, _) = self.name("katman adı")?;
            layers.push((name, span));
            if !matches!(self.peek(), Tok::Newline | Tok::Eof) {
                return Err(self.unexpected("satır sonu"));
            }
        }
        if !matches!(self.peek(), Tok::Ident(w) if w == "contract") {
            return Err(self.unexpected("`contract`"));
        }
        let contract = self.contract_def()?;
        self.skip_newlines();
        if *self.peek() != Tok::Eof {
            return Err(self.unexpected("dosya sonu (dosyada tek `contract` olur)"));
        }
        Ok(ContractFile { layers, contract })
    }

    /// `contract ad [extends ad | extends "yol"] { .. }`
    fn contract_def(&mut self) -> Result<ContractDef, Diagnostic> {
        let span = self.bump().span; // `contract`
        let (name, _) = self.name("kontrat adı")?;
        let mut extends = None;
        if matches!(self.peek(), Tok::Ident(w) if w == "extends") {
            self.bump();
            let at = self.span();
            let target = match self.peek().clone() {
                Tok::Str(b) => {
                    self.bump();
                    ExtendsTarget::Path(String::from_utf8_lossy(&b).into_owned())
                }
                _ => ExtendsTarget::Name(self.name("kontrat adı ya da \"yol\"")?.0),
            };
            extends = Some((target, at));
        }
        self.expect(Tok::LBrace, "`{`")?;
        let mut def = ContractDef {
            name,
            extends,
            keywords: Vec::new(),
            uses: Vec::new(),
            parse_hook: None,
            lower_hook: None,
            helpers: Vec::new(),
            span,
        };
        loop {
            self.skip_newlines();
            let at = self.span();
            match self.peek().clone() {
                Tok::RBrace => {
                    self.bump();
                    break;
                }
                Tok::Ident(w) if w == "keywords" => {
                    self.bump();
                    def.keywords.extend(self.word_list(true)?);
                }
                Tok::Ident(w) if w == "uses" => {
                    self.bump();
                    def.uses.extend(self.word_list(false)?);
                }
                Tok::Ident(w) if w == "parse" || w == "lower" => {
                    self.bump();
                    let slot = if w == "parse" { &def.parse_hook } else { &def.lower_hook };
                    if slot.is_some() {
                        return Err(diag::duplicate_name(&w, at));
                    }
                    let f = self.function_rest(w.clone(), at)?;
                    if f.params.len() != 1 {
                        return Err(diag::arity(&w, 1, f.params.len(), at));
                    }
                    if w == "parse" {
                        def.parse_hook = Some(f);
                    } else {
                        def.lower_hook = Some(f);
                    }
                }
                Tok::Ident(w) if w == "fn" => {
                    let f = self.function()?;
                    if def.helpers.iter().any(|h| h.name == f.name) {
                        return Err(diag::duplicate_name(&f.name, f.span));
                    }
                    def.helpers.push(f);
                }
                _ => return Err(self.unexpected("`keywords`, `uses`, `parse`, `lower` ya da `fn`")),
            }
        }
        Ok(def)
    }

    /// `[a, b]`: ad listesi.
    /// `allow_core`: çekirdek anahtar kelimeleri de ad sayılır (`keywords` listesi; yükleyici
    /// onları E0043 ile adıyla reddeder, "beklenmeyen token" değil).
    fn word_list(&mut self, allow_core: bool) -> Result<Vec<(String, Span)>, Diagnostic> {
        self.expect(Tok::LBracket, "`[`")?;
        let mut out = Vec::new();
        if *self.peek() != Tok::RBracket {
            loop {
                match self.peek().clone() {
                    Tok::Ident(w) if allow_core => {
                        let span = self.bump().span;
                        out.push((w, span));
                    }
                    _ => out.push(self.name("ad")?),
                }
                if *self.peek() == Tok::Comma {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        self.expect(Tok::RBracket, "`]` ya da `,`")?;
        Ok(out)
    }

    fn function(&mut self) -> Result<FnDef, Diagnostic> {
        let span = self.bump().span; // `fn`
        let (name, name_span) = self.name("fonksiyon adı")?;
        self.not_a_form(&name, name_span)?;
        self.function_rest(name, span)
    }

    /// Ad okundu; `(parametreler) { gövde }`.
    fn function_rest(&mut self, name: String, span: Span) -> Result<FnDef, Diagnostic> {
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
        self.declared = params.clone();
        let body = self.block()?;
        Ok(FnDef { name, params, body, span })
    }

    /// `static ad[boyut]`: boyut bir tamsayı literalidir; sıfır denetimi indirmede.
    fn static_def(&mut self) -> Result<StaticDef, Diagnostic> {
        let span = self.bump().span; // `static`
        let (name, name_span) = self.name("static adı")?;
        self.not_a_form(&name, name_span)?;
        self.expect(Tok::LBracket, "`[`")?;
        let size = match self.peek().clone() {
            Tok::Int(v) => {
                self.bump();
                v
            }
            _ => return Err(self.unexpected("boyut (tamsayı)")),
        };
        self.expect(Tok::RBracket, "`]`")?;
        if !matches!(self.peek(), Tok::Newline | Tok::Eof) {
            return Err(self.unexpected("satır sonu"));
        }
        Ok(StaticDef { name, size, span })
    }

    /// `{ deyimler }`: kapanan `}` tüketilir.
    fn block(&mut self) -> Result<Vec<Stmt>, Diagnostic> {
        self.expect(Tok::LBrace, "`{`")?;
        let mut body = Vec::new();
        loop {
            self.skip_newlines();
            if *self.peek() == Tok::RBrace {
                self.bump();
                break;
            }
            self.statement_into(&mut body)?;
            // Deyim satır sonu ya da `}` ile biter (`}` tüketilmez).
            match self.peek() {
                Tok::Newline => {
                    self.bump();
                }
                Tok::RBrace => {}
                _ => return Err(self.unexpected("satır sonu ya da `}`")),
            }
        }
        Ok(body)
    }

    /// Bir deyim okur. Kelime tablosundaki bir kelimeyse ayrıştırma host'a devredilir ve
    /// dönen deyimler yerinde eklenir.
    fn statement_into(&mut self, out: &mut Vec<Stmt>) -> Result<(), Diagnostic> {
        if let Tok::Ident(w) = self.peek().clone() {
            if !KEYWORDS.contains(&w.as_str()) {
                if let Some(owner) = self.owner(&w) {
                    let at = self.bump().span;
                    self.expansions.push((at, owner));
                    // `host` paylaşılan ödünçtür; `expand` sürerken `Cursor` aracılığıyla
                    // aynı host'a yeniden girilebilir (iç içe biçimler).
                    let host = self.host;
                    let stmts = host.expand(&w, at, &mut Cursor { p: self })?;
                    self.declare_all(&stmts);
                    out.extend(stmts);
                    return Ok(());
                }
            }
        }
        out.push(self.statement()?);
        Ok(())
    }

    /// Genişletmeden dönen deyimlerdeki `let`'leri (iç bloklar dahil) bildirilmiş sayar.
    fn declare_all(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            match s {
                Stmt::Let { name, .. } => self.declared.push(name.clone()),
                Stmt::If { then, els, .. } => {
                    self.declare_all(then);
                    if let Some(e) = els {
                        self.declare_all(e);
                    }
                }
                _ => {}
            }
        }
    }

    /// `if ifade { .. } [else { .. } | else if ..]`; `else` kapanan `}` ile aynı satırda.
    fn if_stmt(&mut self) -> Result<Stmt, Diagnostic> {
        let span = self.bump().span; // `if`
        let cond = self.expr()?;
        let then = self.block()?;
        let els = if matches!(self.peek(), Tok::Ident(w) if w == "else") {
            self.bump();
            if matches!(self.peek(), Tok::Ident(w) if w == "if") {
                Some(vec![self.if_stmt()?])
            } else {
                Some(self.block()?)
            }
        } else {
            None
        };
        Ok(Stmt::If { cond, then, els, span })
    }

    /// `raw [bayt, ...] clobbers [yazmaç, ...]`
    fn raw_stmt(&mut self) -> Result<Stmt, Diagnostic> {
        let span = self.bump().span; // `raw`
        self.expect(Tok::LBracket, "`[`")?;
        let mut bytes = Vec::new();
        if *self.peek() != Tok::RBracket {
            loop {
                let at = self.span();
                match self.peek().clone() {
                    Tok::Int(v) => {
                        self.bump();
                        bytes.push((v, at));
                    }
                    _ => return Err(self.unexpected("bayt (tamsayı)")),
                }
                if *self.peek() == Tok::Comma {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        self.expect(Tok::RBracket, "`]` ya da `,`")?;
        if !matches!(self.peek(), Tok::Ident(w) if w == "clobbers") {
            return Err(self.unexpected("`clobbers`"));
        }
        self.bump();
        self.expect(Tok::LBracket, "`[`")?;
        let mut clobbers = Vec::new();
        if *self.peek() != Tok::RBracket {
            loop {
                clobbers.push(self.name("yazmaç adı")?);
                if *self.peek() == Tok::Comma {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        self.expect(Tok::RBracket, "`]` ya da `,`")?;
        Ok(Stmt::Raw { bytes, clobbers, span })
    }

    fn statement(&mut self) -> Result<Stmt, Diagnostic> {
        let span = self.span();
        match self.peek().clone() {
            Tok::Ident(w) if w == "let" => {
                self.bump();
                let (name, name_span) = self.name("ad")?;
                self.not_a_form(&name, name_span)?;
                self.expect(Tok::Eq, "`=`")?;
                let value = self.expr()?;
                self.declared.push(name.clone());
                Ok(Stmt::Let { name, value, span })
            }
            Tok::Ident(w) if w == "return" => {
                self.bump();
                let value = self.expr()?;
                Ok(Stmt::Return { value, span })
            }
            Tok::Ident(w) if w == "if" => self.if_stmt(),
            Tok::Ident(w) if w == "label" || w == "goto" => {
                self.bump();
                let (name, _) = self.name("etiket adı")?;
                Ok(if w == "label" { Stmt::Label { name, span } } else { Stmt::Goto { name, span } })
            }
            Tok::Ident(w) if w == "raw" => self.raw_stmt(),
            // `static` yalnız üst seviyede; gövdede çekirdek dışıdır.
            Tok::Ident(w) if w == "static" => Err(diag::not_in_core_yet(&w, span)),
            Tok::Ident(w) if w == "fn" || w == "else" || w == "clobbers" => Err(self.unexpected("deyim")),
            Tok::Ident(w) => match self.peek_at(1).clone() {
                Tok::Eq => {
                    self.bump();
                    self.bump();
                    let value = self.expr()?;
                    Ok(Stmt::Assign { name: w, value, span })
                }
                Tok::LParen | Tok::Op(_) | Tok::Newline | Tok::RBrace | Tok::Eof => Ok(Stmt::Expr(self.expr()?)),
                // `while x {`, `if c {` gibi: ad bir ifadeye değil, bilinmeyen bir
                // deyim kelimesine benziyor.
                // Kelimeyi sahiplenen kontrat yok: config'e eklenmemiş olabilir.
                Tok::Other(_) => Err(diag::no_contract_for(&w, span)),
                _ => Err(diag::no_contract_for(&w, span)),
            },
            _ => Ok(Stmt::Expr(self.expr()?)),
        }
    }

    fn expr(&mut self) -> Result<Expr, Diagnostic> {
        self.binary(0)
    }

    /// Bu seviyedeki işleç mi? Öyleyse işleci döndürür (tüketmez).
    fn level_op(&self, level: usize) -> Option<BinOp> {
        match self.peek() {
            Tok::Op(o) => LEVELS[level].iter().find(|(s, _)| s == o).map(|(_, op)| *op),
            _ => None,
        }
    }

    fn binary(&mut self, level: usize) -> Result<Expr, Diagnostic> {
        if level == LEVELS.len() {
            return self.unary();
        }
        let span = self.span();
        let mut lhs = self.binary(level + 1)?;
        while let Some(op) = self.level_op(level) {
            self.bump();
            let rhs = self.binary(level + 1)?;
            lhs = Expr::Binary { op, lhs: Box::new(lhs), rhs: Box::new(rhs), span };
            if level == 0 {
                // Karşılaştırma zincirlenmez: `a < b < c` belirsizdir.
                if self.level_op(0).is_some() {
                    return Err(self.unexpected("satır sonu ya da `)` (karşılaştırmalar zincirlenmez)"));
                }
                break;
            }
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> Result<Expr, Diagnostic> {
        let span = self.span();
        match self.peek().clone() {
            Tok::Op("-") | Tok::Op("~") => {
                let op = if *self.peek() == Tok::Op("-") { UnOp::Neg } else { UnOp::Not };
                self.bump();
                let expr = Box::new(self.unary()?);
                Ok(Expr::Unary { op, expr, span })
            }
            Tok::Op("&") => {
                self.bump();
                let (name, _) = self.name("ad (`&` yalnız ad alır)")?;
                Ok(Expr::AddrOf(name, span))
            }
            _ => self.primary(),
        }
    }

    /// `ad` okundu, sırada `.` var: `meta.x(..)` / `base.x(..)`.
    fn qualified(&mut self, ns: String, span: Span) -> Result<Expr, Diagnostic> {
        let dot = self.span();
        if ns != "meta" && ns != "base" {
            return Err(diag::not_in_core_yet(".", dot));
        }
        if self.mode == Mode::App {
            return Err(diag::outside_contract(&format!("{ns}."), span));
        }
        self.bump(); // `.`
        // Ad, anahtar kelime de olabilir (`meta.return`, `meta.let`).
        let name = match self.peek().clone() {
            Tok::Ident(n) => {
                self.bump();
                n
            }
            _ => return Err(self.unexpected("meta fonksiyon adı")),
        };
        self.expect(Tok::LParen, "`(`")?;
        let args = self.args()?;
        Ok(Expr::QualCall { ns, name, args, span })
    }

    /// `(` tüketildi; `)` dahil argüman listesini okur.
    fn args(&mut self) -> Result<Vec<Expr>, Diagnostic> {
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
        Ok(args)
    }

    fn primary(&mut self) -> Result<Expr, Diagnostic> {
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
            Tok::LParen => {
                self.bump();
                let e = self.expr()?;
                self.expect(Tok::RParen, "`)`")?;
                Ok(e)
            }
            Tok::Ident(_) => {
                let (name, _) = self.name("ifade")?;
                if *self.peek() == Tok::Op(".") {
                    return self.qualified(name, span);
                }
                if *self.peek() != Tok::LParen {
                    return Ok(Expr::Name(name, span));
                }
                self.bump();
                let args = self.args()?;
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
    fn struct_kontrat_ister() {
        let e = parse("struct P { }").unwrap_err();
        assert_eq!(e.code, "E0006");
        assert!(e.message.contains("struct"));
    }

    #[test]
    fn bolme_kontrat_ister() {
        let e = parse("fn main() { return 4 / 2 }").unwrap_err();
        assert_eq!(e.code, "E0006");
        assert!(e.message.contains('/'), "mesaj `/` içermeli: {}", e.message);
        assert_eq!(parse("fn main() {\n x % 1\n}").unwrap_err().code, "E0006");
        assert_eq!(parse("fn main() { return !1 }").unwrap_err().code, "E0006");
    }

    /// Tek deyimli gövdeden ifadeyi çıkarır (`return <ifade>`).
    fn ret(src: &str) -> Expr {
        let p = parse(&format!("fn main() {{ return {src} }}")).unwrap();
        match p.functions[0].body[0].clone() {
            Stmt::Return { value, .. } => value,
            diger => panic!("return bekleniyordu: {diger:?}"),
        }
    }

    /// Konumu yok sayıp yapıyı karşılaştırmak için ifadeyi kısa bir dizeye döker.
    fn show(e: &Expr) -> String {
        match e {
            Expr::Int(v, _) => v.to_string(),
            Expr::Str(..) => "str".into(),
            Expr::Name(n, _) => n.clone(),
            Expr::AddrOf(n, _) => format!("&{n}"),
            Expr::QualCall { ns, name, args, .. } => {
                format!("{ns}.{name}({})", args.iter().map(show).collect::<Vec<_>>().join(","))
            }
            Expr::Call { name, args, .. } => {
                format!("{name}({})", args.iter().map(show).collect::<Vec<_>>().join(","))
            }
            Expr::Unary { op, expr, .. } => format!("({op:?} {})", show(expr)),
            Expr::Binary { op, lhs, rhs, .. } => format!("({op:?} {} {})", show(lhs), show(rhs)),
        }
    }

    #[test]
    fn oncelik_carpma_toplamadan_once() {
        assert_eq!(show(&ret("1 + 2 * 3")), "(Add 1 (Mul 2 3))");
        assert_eq!(show(&ret("1 * 2 + 3")), "(Add (Mul 1 2) 3)");
    }

    #[test]
    fn oncelik_kaydirma_ve_and() {
        assert_eq!(show(&ret("a & b << 1")), "(And a (Shl b 1))");
        assert_eq!(show(&ret("a | b ^ c & d")), "(Or a (Xor b (And c d)))");
        assert_eq!(show(&ret("a << 1 + 2")), "(Shl a (Add 1 2))");
    }

    #[test]
    fn sola_baglanma_ve_parantez() {
        assert_eq!(show(&ret("a - b - c")), "(Sub (Sub a b) c)");
        assert_eq!(show(&ret("a - (b - c)")), "(Sub a (Sub b c))");
        assert_eq!(show(&ret("a + b < c * 2")), "(Lt (Add a b) (Mul c 2))");
    }

    #[test]
    fn karsilastirma_zincirlenmez() {
        assert_eq!(parse("fn main() { return a < b < c }").unwrap_err().code, "E0005");
        assert_eq!(parse("fn main() { return a == b != c }").unwrap_err().code, "E0005");
        assert_eq!(show(&ret("(a < b) == c")), "(Eq (Lt a b) c)");
    }

    #[test]
    fn tekli_eksi_ve_not() {
        assert_eq!(show(&ret("-~x")), "(Neg (Not x))");
        assert_eq!(show(&ret("-x * 2")), "(Mul (Neg x) 2)");
    }

    #[test]
    fn adres_alma() {
        assert!(matches!(ret("&x"), Expr::AddrOf(n, _) if n == "x"));
        assert_eq!(show(&ret("a & &b")), "(And a &b)");
        assert_eq!(parse("fn main() { return &1 }").unwrap_err().code, "E0005");
    }

    #[test]
    fn ifade_deyimi_operatorle_baslar() {
        let p = parse("fn main() {\n x + 1\n}").unwrap();
        assert!(matches!(&p.functions[0].body[0], Stmt::Expr(Expr::Binary { op: BinOp::Add, .. })));
    }

    #[test]
    fn if_else_if_else() {
        let p = parse("fn main() {\n if a { x = 1 } else if b { x = 2 } else { x = 3 }\n}").unwrap();
        let Stmt::If { cond, then, els, .. } = &p.functions[0].body[0] else { panic!("if bekleniyordu") };
        assert_eq!(show(cond), "a");
        assert_eq!(then.len(), 1);
        let els = els.as_ref().expect("else olmalı");
        assert_eq!(els.len(), 1);
        let Stmt::If { els: inner, then: t2, .. } = &els[0] else { panic!("else if bekleniyordu") };
        assert_eq!(t2.len(), 1);
        assert_eq!(inner.as_ref().expect("son else olmalı").len(), 1);
    }

    #[test]
    fn if_else_olmadan_ve_cok_satirli() {
        let p = parse("fn main() {\n if a < 1 {\n  return 1\n }\n return 0\n}").unwrap();
        assert!(matches!(&p.functions[0].body[0], Stmt::If { els: None, .. }));
        assert_eq!(p.functions[0].body.len(), 2);
    }

    #[test]
    fn else_ayni_satirda_olmali() {
        assert_eq!(parse("fn main() {\n if a { }\n else { }\n}").unwrap_err().code, "E0005");
    }

    #[test]
    fn label_goto() {
        let p = parse("fn main() {\nlabel top\ngoto top\n}").unwrap();
        assert!(matches!(&p.functions[0].body[0], Stmt::Label { name, .. } if name == "top"));
        assert!(matches!(&p.functions[0].body[1], Stmt::Goto { name, .. } if name == "top"));
    }

    #[test]
    fn static_ust_seviyede() {
        let p = parse("static buf[256]\nfn main(){}").unwrap();
        assert_eq!(p.statics.len(), 1);
        assert_eq!((p.statics[0].name.as_str(), p.statics[0].size), ("buf", 256));
        assert_eq!(p.statics[0].span, crate::span::Span { line: 1, col: 1 });
    }

    #[test]
    fn static_hatali_biciimler() {
        assert_eq!(parse("static buf\nfn main(){}").unwrap_err().code, "E0005");
        assert_eq!(parse("static buf[x]\nfn main(){}").unwrap_err().code, "E0005");
        assert_eq!(parse("static let[4]\nfn main(){}").unwrap_err().code, "E0005");
    }

    #[test]
    fn static_govdede_reddedilir() {
        assert_eq!(parse("fn main() {\n static buf[4]\n}").unwrap_err().code, "E0006");
    }

    #[test]
    fn raw_clobbers_zorunlu() {
        let e = parse("fn main() { raw [0x90] }").unwrap_err();
        assert_eq!(e.code, "E0005");
        assert!(e.message.contains("clobbers"), "mesaj `clobbers` içermeli: {}", e.message);
    }

    #[test]
    fn raw_ayristirilir() {
        let p = parse("fn main() { raw [0x0f, 0x31] clobbers [rax, rdx] }").unwrap();
        let Stmt::Raw { bytes, clobbers, .. } = &p.functions[0].body[0] else { panic!("raw bekleniyordu") };
        assert_eq!(bytes.iter().map(|b| b.0).collect::<Vec<_>>(), vec![15, 49]);
        assert_eq!(clobbers.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), vec!["rax", "rdx"]);
    }

    #[test]
    fn raw_bos_clobbers_ve_buyuk_bayt_ayristirilir() {
        // Aralık denetimi (E0037) indirmede yapılır; parser 300'ü kabul eder.
        let p = parse("fn main() { raw [300] clobbers [] }").unwrap();
        let Stmt::Raw { bytes, clobbers, .. } = &p.functions[0].body[0] else { panic!("raw bekleniyordu") };
        assert_eq!(bytes[0].0, 300);
        assert!(clobbers.is_empty());
    }

    #[test]
    fn yeni_anahtar_kelimeler_ad_olamaz() {
        for kw in ["if", "else", "label", "goto", "static", "raw", "clobbers"] {
            assert_eq!(parse(&format!("fn {kw}() {{ }}")).unwrap_err().code, "E0005", "{kw} ad olamaz");
        }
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

    // ---- M3 Görev 1: nokta işleçleri ve kontrat dosyası ----

    const FOR_KONTRATI: &str = "@metal\n\ncontract for {\n    keywords [for]\n    uses [while]\n\n    parse(cur) {\n        let i = meta.parse_ident(cur)\n        meta.expect_word(cur, \"in\")\n        return i\n    }\n\n    lower(form) {\n        return form\n    }\n    fn yardimci(x) { return x }\n}\n";

    fn kontrat(src: &str) -> Result<ContractFile, Diagnostic> {
        parse_contract(src, &NoForms)
    }

    #[test]
    fn uygulamada_meta_reddedilir() {
        let e = parse("fn main() { meta.int(1) }").unwrap_err();
        assert_eq!(e.code, "E0040");
        assert_eq!(parse("fn main() { base.lower(1) }").unwrap_err().code, "E0040");
    }

    #[test]
    fn uygulamada_nokta_reddedilir() {
        assert_eq!(parse("fn main() { a.b }").unwrap_err().code, "E0006");
        assert_eq!(parse("fn main() { return .5 }").unwrap_err().code, "E0006");
    }

    #[test]
    fn uygulamada_contract_reddedilir() {
        assert_eq!(parse("contract x { }").unwrap_err().code, "E0040");
    }

    #[test]
    fn kontrat_tam_bicim() {
        let f = kontrat(FOR_KONTRATI).unwrap();
        assert_eq!(f.layers.len(), 1);
        let c = &f.contract;
        assert_eq!(c.name, "for");
        assert!(c.extends.is_none());
        assert_eq!(c.keywords.iter().map(|k| k.0.as_str()).collect::<Vec<_>>(), vec!["for"]);
        assert_eq!(c.uses.iter().map(|k| k.0.as_str()).collect::<Vec<_>>(), vec!["while"]);
        let p = c.parse_hook.as_ref().expect("parse kancası olmalı");
        assert_eq!((p.name.as_str(), p.params.len()), ("parse", 1));
        let l = c.lower_hook.as_ref().expect("lower kancası olmalı");
        assert_eq!((l.name.as_str(), l.params.clone()), ("lower", vec!["form".to_string()]));
        assert_eq!(c.helpers.len(), 1);
        assert_eq!(c.helpers[0].name, "yardimci");
        assert!(matches!(&p.body[0], Stmt::Let { value: Expr::QualCall { ns, name, .. }, .. } if ns == "meta" && name == "parse_ident"));
    }

    #[test]
    fn kontrat_extends_ad_ve_yol() {
        let f = kontrat("contract a extends while { }").unwrap();
        assert!(matches!(&f.contract.extends, Some((ExtendsTarget::Name(n), _)) if n == "while"));
        let f = kontrat("contract a extends \"v/x.erkin\" { }").unwrap();
        assert!(matches!(&f.contract.extends, Some((ExtendsTarget::Path(p), _)) if p == "v/x.erkin"));
    }

    #[test]
    fn kontrat_govde_sirasi_serbest() {
        let f = kontrat("contract a {\n fn h() { }\n lower(f) { }\n uses [b]\n keywords [a]\n}").unwrap();
        assert!(f.contract.lower_hook.is_some() && f.contract.parse_hook.is_none());
        assert_eq!(f.contract.helpers.len(), 1);
    }

    #[test]
    fn kontrat_meta_return_anahtar() {
        let f = kontrat("contract a {\n lower(f) {\n  return meta.return(meta.int(0))\n }\n}").unwrap();
        let l = f.contract.lower_hook.unwrap();
        let Stmt::Return { value: Expr::QualCall { ns, name, args, .. }, .. } = &l.body[0] else {
            panic!("nitelikli çağrı bekleniyordu: {:?}", l.body[0])
        };
        assert_eq!((ns.as_str(), name.as_str(), args.len()), ("meta", "return", 1));
        assert!(matches!(&args[0], Expr::QualCall { name, .. } if name == "int"));
    }

    #[test]
    fn kontrat_base_cagrisi() {
        let f = kontrat("contract a extends b {\n lower(f) {\n  return base.lower(f)\n }\n}").unwrap();
        let l = f.contract.lower_hook.unwrap();
        assert!(matches!(&l.body[0], Stmt::Return { value: Expr::QualCall { ns, name, .. }, .. } if ns == "base" && name == "lower"));
    }

    #[test]
    fn kontrat_iki_lower() {
        assert_eq!(kontrat("contract a {\n lower(f) { }\n lower(g) { }\n}").unwrap_err().code, "E0008");
        assert_eq!(kontrat("contract a {\n parse(f) { }\n parse(g) { }\n}").unwrap_err().code, "E0008");
    }

    #[test]
    fn kontrat_hook_iki_parametre() {
        assert_eq!(kontrat("contract a {\n lower(a, b) { }\n}").unwrap_err().code, "E0009");
        assert_eq!(kontrat("contract a {\n parse() { }\n}").unwrap_err().code, "E0009");
    }

    #[test]
    fn kontrat_dosyasinda_iki_contract() {
        assert_eq!(kontrat("contract a { }\ncontract b { }").unwrap_err().code, "E0005");
    }

    #[test]
    fn kontrat_dosyasinda_contract_yok_ya_da_fazlalik() {
        assert_eq!(kontrat("@metal\n").unwrap_err().code, "E0005");
        assert_eq!(kontrat("contract a { }\nfn f() { }").unwrap_err().code, "E0005");
        assert_eq!(kontrat("contract a { 42 }").unwrap_err().code, "E0005");
    }

    #[test]
    fn kontrat_yabanci_nitelik() {
        let e = kontrat("contract a {\n lower(f) {\n  foo.bar(1)\n }\n}").unwrap_err();
        assert_eq!(e.code, "E0006");
    }

    // ---- M3 Görev 2: devretme, Cursor, declared ----

    /// Sahte host: `while c { B }` → `if c { B }`; `probe x` → `declared(x)`'i kaydeder;
    /// `mk` → `let i = 0` döndürür; `mkif` → `if 1 { let k = 0 }` döndürür;
    /// `rng` → `a..b` aralığını okur.
    #[derive(Default)]
    struct SahteHost {
        probe: std::cell::RefCell<Vec<bool>>,
    }

    impl FormHost for SahteHost {
        fn owns(&self, word: &str) -> Option<String> {
            ["while", "probe", "mk", "mkif", "rng"].contains(&word).then(|| word.to_string())
        }

        fn expand(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic> {
            let z = Expr::Int(0, at);
            match word {
                "while" => {
                    let cond = cur.parse_expr()?;
                    let then = cur.parse_block()?;
                    Ok(vec![Stmt::If { cond, then, els: None, span: at }])
                }
                "probe" => {
                    let (n, _) = cur.parse_ident()?;
                    let d = cur.declared(&n);
                    self.probe.borrow_mut().push(d);
                    Ok(vec![])
                }
                "mk" => Ok(vec![Stmt::Let { name: "i".into(), value: z, span: at }]),
                "mkif" => Ok(vec![Stmt::If {
                    cond: Expr::Int(1, at),
                    then: vec![Stmt::Let { name: "k".into(), value: z, span: at }],
                    els: None,
                    span: at,
                }]),
                "rng" => {
                    cur.parse_expr()?;
                    cur.expect_symbol("..")?;
                    cur.parse_expr()?;
                    Ok(vec![])
                }
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn sahipsiz_while_ipuclu() {
        let e = parse("fn main() {\n while 1 { }\n}").unwrap_err();
        assert_eq!(e.code, "E0006");
        assert!(e.message.contains("contracts"), "ipucu `contracts` anmalı: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2));
    }

    #[test]
    fn devretme_yerinde_acar() {
        let p = parse_with("fn main() {\n let a = 1\n while a { a = 2 }\n return a\n}", &mut SahteHost::default()).unwrap();
        let b = &p.functions[0].body;
        assert_eq!(b.len(), 3, "let, if, return sırasını korumalı: {b:?}");
        assert!(matches!(&b[0], Stmt::Let { .. }));
        let Stmt::If { cond, then, .. } = &b[1] else { panic!("if bekleniyordu: {:?}", b[1]) };
        assert_eq!(show(cond), "a");
        assert!(matches!(&then[0], Stmt::Assign { name, .. } if name == "a"));
        assert!(matches!(&b[2], Stmt::Return { .. }));
    }

    #[test]
    fn ic_ice_devretme() {
        let p = parse_with("fn main() {\n while a {\n  while b { return 1 }\n }\n}", &mut SahteHost::default()).unwrap();
        let Stmt::If { then, .. } = &p.functions[0].body[0] else { panic!("dış if bekleniyordu") };
        let Stmt::If { cond, then: ic, .. } = &then[0] else { panic!("iç if bekleniyordu: {:?}", then[0]) };
        assert_eq!(show(cond), "b");
        assert!(matches!(&ic[0], Stmt::Return { .. }));
        assert_eq!(p.expansions.len(), 2, "iki genişletme kaydedilmeli");
    }

    #[test]
    fn expansions_kaydi() {
        let p = parse_with("fn main() {\n return 0\n}\nfn g() {\n  while 1 { }\n}", &mut SahteHost::default()).unwrap();
        assert_eq!(p.expansions, vec![(Span { line: 5, col: 3 }, "while".to_string())]);
    }

    #[test]
    fn declared_parametre_ve_let() {
        let mut h = SahteHost::default();
        parse_with("fn f(x) {\n probe x\n probe y\n let y = 1\n probe y\n}", &mut h).unwrap();
        assert_eq!(*h.probe.borrow(), vec![true, false, true], "x parametre, y `let`ten sonra bildirilmiş olmalı");
    }

    #[test]
    fn declared_baska_fonksiyonda_sifirlanir() {
        let mut h = SahteHost::default();
        parse_with("fn f() {\n let y = 1\n}\nfn g() {\n probe y\n}", &mut h).unwrap();
        assert_eq!(*h.probe.borrow(), vec![false], "bildirimler fonksiyona özeldir");
    }

    #[test]
    fn declared_genisletmeden_donen_let() {
        let mut h = SahteHost::default();
        parse_with("fn main() {\n probe i\n mk\n probe i\n probe k\n mkif\n probe k\n}", &mut h).unwrap();
        assert_eq!(*h.probe.borrow(), vec![false, true, false, true], "genişletmeden dönen let (if gövdesindekiler dahil) görünmeli");
    }

    #[test]
    fn kelime_tablosundaki_ad_let_olamaz() {
        let e = parse_with("fn main() {\n let while = 1\n}", &mut SahteHost::default()).unwrap_err();
        assert_eq!(e.code, "E0008");
        assert_eq!(parse_with("fn while() { }", &mut SahteHost::default()).unwrap_err().code, "E0008");
        assert_eq!(parse_with("static while[4]\nfn main() { }", &mut SahteHost::default()).unwrap_err().code, "E0008");
        // Host sahiplenmiyorsa `while` sıradan bir addır.
        assert!(parse("fn main() {\n let while = 1\n}").is_ok());
    }

    #[test]
    fn expect_symbol_iki_nokta() {
        parse_with("fn main() {\n rng 0..10\n}", &mut SahteHost::default()).unwrap();
        let e = parse_with("fn main() {\n rng 0 10\n}", &mut SahteHost::default()).unwrap_err();
        assert_eq!(e.code, "E0005");
        assert!(e.message.contains(".."), "mesaj `..` içermeli: {}", e.message);
    }

    /// `cur` yöntemlerinin toplu denemesi: expect_word, peek_word, span.
    struct KelimeHost;

    impl FormHost for KelimeHost {
        fn owns(&self, w: &str) -> Option<String> {
            (w == "for").then(|| "for".to_string())
        }

        fn expand(&self, _w: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic> {
            cur.parse_ident()?;
            assert_eq!(cur.span(), Span { line: 2, col: 8 }, "span sıradaki belirteci göstermeli");
            assert!(!cur.peek_word("zzz"), "peek_word tüketmemeli ve yanlış kelimede false vermeli");
            cur.expect_word("in")?;
            cur.parse_expr()?;
            Ok(vec![Stmt::Expr(Expr::Int(7, at))])
        }
    }

    #[test]
    fn cursor_kelime_yontemleri() {
        let p = parse_with("fn main() {\n for i in 3\n}", &mut KelimeHost).unwrap();
        assert!(matches!(&p.functions[0].body[0], Stmt::Expr(Expr::Int(7, _))));
        assert_eq!(parse_with("fn main() {\n for i out 3\n}", &mut KelimeHost).unwrap_err().code, "E0005");
    }

    #[test]
    fn kontrat_dosyasinda_devretme() {
        // `uses [while]`: kontrat gövdesinde `while` host ile açılır.
        let f = parse_contract("contract a {\n lower(f) {\n  while 1 { return 0 }\n }\n}", &mut SahteHost::default()).unwrap();
        let l = f.contract.lower_hook.unwrap();
        assert!(matches!(&l.body[0], Stmt::If { .. }), "while açılmış olmalı: {:?}", l.body);
    }
}
