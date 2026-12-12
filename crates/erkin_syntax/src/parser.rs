//! Özyinelemeli iniş ayrıştırıcı (çekirdek).
//!
//! Üst seviyede `@katman`, `static`, `fn` ve kontratlara devredilen bildirimler vardır.
//! Çekirdeğin tanımadığı her kelime ya da noktalama `E0006` ile adıyla reddedilir;
//! hiçbiri yok sayılmaz. Tür işaretleri, `.`, `[]`, `as`, `/`, `%` okunur ama
//! anlamlandırılmaz: anlamlarını kontratlar verir, kalanları `lower` reddeder.

use crate::ast::*;
use crate::diag::{self, Diagnostic};
use crate::lexer::{lex, Tok, Token};
use crate::span::Span;

/// Anahtar kelimeler; ad olarak kullanılamaz.
const KEYWORDS: [&str; 16] = [
    "fn", "let", "return", "if", "else", "label", "goto", "static", "raw", "clobbers", "as", "use", "pub", "const", "break", "continue",
];

/// İkili işleç öncelik merdiveni, gevşekten sıkıya: önce kısa devreli `||` ve
/// `&&`, sonra karşılaştırma (`CMP_LEVEL`; zincirlenmez); ötekiler sola bağlıdır. En sıkı seviyenin altında `as`, onun
/// altında tekli işleçler ve sonekler (`.ad`, `[e]`, çağrı) gelir.
const LEVELS: [&[(&str, BinOp)]; 9] = [
    &[("||", BinOp::LogOr)],
    &[("&&", BinOp::LogAnd)],
    &[("==", BinOp::Eq), ("!=", BinOp::Ne), ("<", BinOp::Lt), ("<=", BinOp::Le), (">", BinOp::Gt), (">=", BinOp::Ge)],
    &[("|", BinOp::Or)],
    &[("^", BinOp::Xor)],
    &[("&", BinOp::And)],
    &[("<<", BinOp::Shl), (">>", BinOp::Shr)],
    &[("+", BinOp::Add), ("-", BinOp::Sub)],
    &[("*", BinOp::Mul), ("/", BinOp::Div), ("%", BinOp::Rem)],
];

/// Karşılaştırma seviyesinin `LEVELS` içindeki yeri.
const CMP_LEVEL: usize = 2;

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
    /// Üst seviye biçim: kelime tüketildikten sonra çağrılır; dönen bildirim
    /// `Program.decls`'e girer. Varsayılan: kelimeyi tanıyan kontrat yok.
    fn expand_decl(&self, word: &str, at: Span, _cur: &mut Cursor) -> Result<Decl, Diagnostic> {
        Err(diag::no_contract_for(word, at))
    }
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

    /// Sembol bekler: işleçler (`Op`), `=` ve `{ } ( ) [ ] ,` (M4-3).
    pub fn expect_symbol(&mut self, s: &str) -> Result<(), Diagnostic> {
        if self.peek_symbol(s) {
            self.p.bump();
            Ok(())
        } else {
            Err(self.p.expected_here(&format!("`{s}`")))
        }
    }

    /// Tüketmeden: sıradaki belirteç bu sembol mü? `expect_symbol` ile aynı kümeyi tanır.
    pub fn peek_symbol(&self, s: &str) -> bool {
        // `=` işleç değil, kendi belirteci (`Tok::Eq`); parantezler ve virgül de öyle.
        match self.p.peek() {
            Tok::Op(o) => *o == s,
            Tok::Eq => s == "=",
            Tok::LBrace => s == "{",
            Tok::RBrace => s == "}",
            Tok::LParen => s == "(",
            Tok::RParen => s == ")",
            Tok::LBracket => s == "[",
            Tok::RBracket => s == "]",
            Tok::Comma => s == ",",
            _ => false,
        }
    }

    /// Satır sonlarını atlar (çok satırlı gövdeler için, M4-3).
    pub fn skip_newlines(&mut self) {
        self.p.skip_newlines();
    }

    /// Tür ifadesi: `ad` · `*T` · `[T; N]`.
    pub fn parse_type(&mut self) -> Result<TypeExpr, Diagnostic> {
        self.p.type_expr()
    }

    /// Tüketmeden: sıradaki belirteç bu kelime mi?
    pub fn peek_word(&self, w: &str) -> bool {
        matches!(self.p.peek(), Tok::Ident(n) if n == w)
    }

    /// Bu ad, açılmakta olan fonksiyonda **şimdiye kadar** parametre, `let` ya da
    /// `let ad[N]` olarak bildirildi mi? Genişletmeden dönen `let`'ler de sayılır.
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
    /// Kaynak satırları: lexer yorumları atar; `use a//b`'deki boş parçayı görmek için.
    lines: Vec<Vec<char>>,
}

pub fn parse(src: &str) -> Result<Program, Diagnostic> {
    parse_with(src, &NoForms)
}

pub fn parse_with(src: &str, host: &dyn FormHost) -> Result<Program, Diagnostic> {
    parse_with_file(src, host, 0)
}

/// `parse_with` gibi, ama her konuma (teşhisler dahil) `file` dosya kimliğini yazar.
pub fn parse_with_file(src: &str, host: &dyn FormHost, file: u32) -> Result<Program, Diagnostic> {
    let mut p = Parser::new(src, host, Mode::App, file)?;
    p.program()
}

/// Kontrat dosyasını ayrıştırır: `@katman` satırları ve tam bir `contract` bildirimi.
pub fn parse_contract(src: &str, host: &dyn FormHost) -> Result<ContractFile, Diagnostic> {
    let mut p = Parser::new(src, host, Mode::Contract, 0)?;
    p.contract_file()
}

/// B2: profil dosyasını ayrıştırır: `profile <ad> { contracts [..]  forbid [..] }`. Satır sonları
/// ve yorumlar serbesttir; listelerde sondaki virgül olabilir. Bilinmeyen anahtar, aynı anahtar
/// iki kez, listede aynı ad iki kez, ikinci `profile` bloğu ve her biçim bozukluğu E0075.
pub fn parse_profile(src: &str) -> Result<ProfileFile, Diagnostic> {
    let toks = lex(src).map_err(|d| diag::profile_syntax(&d.message, d.span.unwrap_or(Span::new(1, 1))))?;
    let toks: Vec<Token> = toks.into_iter().filter(|t| t.tok != Tok::Newline).collect();
    let mut i = 0;
    let bad = |t: &Token, want: &str| diag::profile_syntax(&format!("{want} bekleniyordu, {} bulundu", diag::describe(&t.tok)), t.span);
    let ident = |t: &Token| match &t.tok {
        Tok::Ident(w) => Some(w.clone()),
        _ => None,
    };
    if ident(&toks[i]).as_deref() != Some("profile") {
        return Err(bad(&toks[i], "`profile`"));
    }
    i += 1;
    let Some(name) = ident(&toks[i]) else { return Err(bad(&toks[i], "profil adı")) };
    let name_span = toks[i].span;
    i += 1;
    if toks[i].tok != Tok::LBrace {
        return Err(bad(&toks[i], "`{`"));
    }
    i += 1;
    let mut prof = ProfileFile { name, name_span, contracts: Vec::new(), forbid: Vec::new() };
    let mut seen: Vec<String> = Vec::new();
    loop {
        let t = &toks[i];
        match &t.tok {
            Tok::RBrace => {
                i += 1;
                break;
            }
            Tok::Ident(key) if key == "contracts" || key == "forbid" => {
                if seen.contains(key) {
                    return Err(diag::profile_syntax(&format!("`{key}` iki kez yazılmış"), t.span));
                }
                seen.push(key.clone());
                i += 1;
                if toks[i].tok != Tok::LBracket {
                    return Err(bad(&toks[i], "`[`"));
                }
                i += 1;
                let mut list: Vec<(String, Span)> = Vec::new();
                loop {
                    let t = &toks[i];
                    match &t.tok {
                        Tok::RBracket => {
                            i += 1;
                            break;
                        }
                        Tok::Ident(w) => {
                            if list.iter().any(|(x, _)| x == w) {
                                return Err(diag::profile_syntax(&format!("`{w}` `{key}` listesinde iki kez"), t.span));
                            }
                            list.push((w.clone(), t.span));
                            i += 1;
                            match &toks[i].tok {
                                Tok::Comma => i += 1,
                                Tok::RBracket => {}
                                _ => return Err(bad(&toks[i], "`,` ya da `]`")),
                            }
                        }
                        _ => return Err(bad(t, "ad ya da `]`")),
                    }
                }
                if key == "contracts" {
                    prof.contracts = list;
                } else {
                    prof.forbid = list;
                }
            }
            Tok::Ident(key) => {
                return Err(diag::profile_syntax(&format!("bilinmeyen anahtar `{key}` (yalnız `contracts` ve `forbid`)"), t.span));
            }
            _ => return Err(bad(t, "`contracts`, `forbid` ya da `}`")),
        }
    }
    if toks[i].tok != Tok::Eof {
        return Err(diag::profile_syntax("dosyada tek `profile` bloğu olur", toks[i].span));
    }
    Ok(prof)
}

impl<'h> Parser<'h> {
    /// Bütün konumlar (sözcük hataları dahil) `file` dosya kimliğini taşır.
    fn new(src: &str, host: &'h dyn FormHost, mode: Mode, file: u32) -> Result<Parser<'h>, Diagnostic> {
        let mut toks = lex(src).map_err(|mut d| {
            if let Some(s) = &mut d.span {
                s.file = file;
            }
            d
        })?;
        for t in &mut toks {
            t.span.file = file;
        }
        let lines = src.lines().map(|l| l.chars().collect()).collect();
        Ok(Parser { toks, pos: 0, mode, host, expansions: Vec::new(), declared: Vec::new(), lines })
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
        let mut decls = Vec::new();
        let mut uses = Vec::new();
        let mut consts = Vec::new();
        // `use` satırının konumu; `use` yalnız katmanlardan sonra ve öğelerden önce gelir.
        let mut use_at: Option<Span> = None;
        let mut seen_item = false;
        loop {
            self.skip_newlines();
            let span = self.span();
            if matches!(self.peek(), Tok::Ident(w) if w == "static" || w == "fn" || w == "pub" || w == "const")
                || matches!(self.peek(), Tok::Ident(w) if !KEYWORDS.contains(&w.as_str()) && self.owner(w).is_some())
            {
                seen_item = true;
            }
            match self.peek().clone() {
                Tok::Eof => break,
                Tok::At => {
                    if let Some(u) = use_at {
                        return Err(diag::use_misplaced(u));
                    }
                    self.bump();
                    let (name, _) = self.name("katman adı")?;
                    layers.push((name, span));
                    if !matches!(self.peek(), Tok::Newline | Tok::Eof) {
                        return Err(self.unexpected("satır sonu"));
                    }
                }
                Tok::Ident(w) if w == "use" => {
                    if seen_item || use_at.is_some() {
                        return Err(diag::use_misplaced(span));
                    }
                    self.bump();
                    use_at = Some(span);
                    uses = self.use_list()?;
                }
                Tok::Ident(w) if w == "pub" => {
                    self.bump();
                    match self.peek().clone() {
                        Tok::Ident(w) if w == "static" => statics.push(self.static_def(true)?),
                        Tok::Ident(w) if w == "fn" => functions.push(self.function(true)?),
                        Tok::Ident(w) if w == "const" => consts.push(self.const_def(true)?),
                        Tok::Ident(w) if !KEYWORDS.contains(&w.as_str()) && self.owner(&w).is_some() => {
                            let mut d = self.decl(w)?;
                            d.public = true;
                            decls.push(d);
                        }
                        _ => return Err(self.unexpected("`pub`'dan sonra `fn`, `static`, `const` ya da bildirim")),
                    }
                }
                Tok::Ident(w) if w == "static" => statics.push(self.static_def(false)?),
                Tok::Ident(w) if w == "fn" => functions.push(self.function(false)?),
                Tok::Ident(w) if w == "const" => consts.push(self.const_def(false)?),
                Tok::Ident(w) if w == "contract" => return Err(diag::outside_contract("contract", span)),
                Tok::Ident(w) if !KEYWORDS.contains(&w.as_str()) && self.owner(&w).is_some() => {
                    decls.push(self.decl(w)?);
                }
                Tok::Ident(w) => return Err(diag::not_in_core_yet(&w, span)),
                _ => return Err(self.unexpected("`fn` ya da `@katman`")),
            }
        }
        Ok(Program {
            layers,
            statics,
            functions,
            decls,
            expansions: std::mem::take(&mut self.expansions),
            uses,
            files: Vec::new(),
            consts,
        })
    }

    /// `[pub] const AD = değer` (`pub` tüketildi); değer tamsayı (karakter sabiti dahil),
    /// `-tamsayı` ya da bir ad, ardından satır sonu. Kural ihlali E0072, konum ad.
    fn const_def(&mut self, public: bool) -> Result<ConstDef, Diagnostic> {
        let span = self.bump().span; // `const`
        let (name, name_span) = self.name("const adı")?;
        self.not_a_form(&name, name_span)?;
        let bad = || diag::const_bad_value(&name, name_span);
        if *self.peek() != Tok::Eq {
            return Err(bad());
        }
        self.bump();
        let at = self.span();
        let value = match self.peek().clone() {
            Tok::Int(v) => {
                self.bump();
                ConstValue::Int(v, at)
            }
            Tok::Op("-") => {
                self.bump();
                match self.peek().clone() {
                    Tok::Int(v) => {
                        self.bump();
                        ConstValue::Neg(v, at)
                    }
                    _ => return Err(bad()),
                }
            }
            Tok::Ident(n) if !KEYWORDS.contains(&n.as_str()) => {
                self.bump();
                ConstValue::Name(n, at)
            }
            _ => return Err(bad()),
        };
        if !matches!(self.peek(), Tok::Newline | Tok::Eof) {
            return Err(bad());
        }
        Ok(ConstDef { name, value, public, span, name_span })
    }

    /// Boyut yerinde: tamsayı literali ya da (birleştirmede çözülecek) `const` adı.
    fn size_or_const(&mut self) -> Option<(u64, Option<(String, Span)>)> {
        let at = self.span();
        match self.peek().clone() {
            Tok::Int(v) => {
                self.bump();
                Some((v, None))
            }
            Tok::Ident(n) if !KEYWORDS.contains(&n.as_str()) => {
                self.bump();
                Some((0, Some((n, at))))
            }
            _ => None,
        }
    }

    /// `use` tüketildi: `a, b/c` ve satır sonu. Her sözdizimi hatası `E0055`.
    fn use_list(&mut self) -> Result<Vec<(String, Span)>, Diagnostic> {
        let mut out = Vec::new();
        loop {
            out.push(self.use_path()?);
            match self.peek().clone() {
                Tok::Comma => {
                    self.bump();
                }
                Tok::Newline | Tok::Eof => return Ok(out),
                t => return Err(diag::use_syntax(&diag::describe(&t), self.span())),
            }
        }
    }

    /// Bir `use` öğesi: `ad ('/' ad)*`, araları boşluksuz. Konum ilk parçanın başıdır.
    /// `..`, boş parça, baştaki ya da sondaki `/` E0055.
    fn use_path(&mut self) -> Result<(String, Span), Diagnostic> {
        let at = self.span();
        let mut path = String::new();
        loop {
            let part = self.span();
            let name = match self.peek().clone() {
                Tok::Ident(n) if !KEYWORDS.contains(&n.as_str()) => n,
                t => return Err(diag::use_syntax(&diag::describe(&t), part)),
            };
            self.bump();
            path.push_str(&name);
            // Tanımlayıcılar ASCII'dir; sütun karakter sayar.
            let end = Span { col: part.col + name.len() as u32, ..part };
            if self.comment_at(end) {
                return Err(diag::use_empty_part(end));
            }
            match self.peek() {
                Tok::Op("/") if self.span() == end => {
                    self.bump();
                    path.push('/');
                }
                Tok::Op("/") => return Err(diag::use_path_gap(self.span())),
                _ => return Ok((path, at)),
            }
        }
    }

    /// `s` konumunda `//` (lexer'ın attığı bir yorum) başlıyor mu.
    fn comment_at(&self, s: Span) -> bool {
        let Some(line) = self.lines.get(s.line as usize - 1) else { return false };
        let i = s.col as usize - 1;
        line.get(i) == Some(&'/') && line.get(i + 1) == Some(&'/')
    }

    /// Üst seviye kontrat kelimesi: ayrıştırma sahibi kontratın `expand_decl`'ine devredilir.
    fn decl(&mut self, word: String) -> Result<Decl, Diagnostic> {
        let owner = self.owner(&word).expect("çağıran sahibi denetledi");
        let at = self.bump().span;
        self.expansions.push((at, owner));
        let host = self.host;
        let d = host.expand_decl(&word, at, &mut Cursor { p: self })?;
        if !matches!(self.peek(), Tok::Newline | Tok::Eof) {
            return Err(self.unexpected("satır sonu"));
        }
        Ok(d)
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
        if matches!(self.peek(), Tok::Ident(w) if w == "const") {
            return Err(diag::const_in_contract(self.span()));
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
            provides: Vec::new(),
            libs: Vec::new(),
            parse_hook: None,
            lower_hook: None,
            program_hook: None,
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
                Tok::Ident(w) if w == "provides" => {
                    self.bump();
                    def.provides.extend(self.word_list(false)?);
                }
                Tok::Ident(w) if w == "libs" => {
                    self.bump();
                    def.libs.extend(self.libs_list()?);
                }
                Tok::Ident(w) if w == "parse" || w == "lower" || w == "program" => {
                    self.bump();
                    let slot = match w.as_str() {
                        "parse" => &def.parse_hook,
                        "lower" => &def.lower_hook,
                        _ => &def.program_hook,
                    };
                    if slot.is_some() {
                        return Err(diag::duplicate_name(&w, at));
                    }
                    let f = self.function_rest(w.clone(), at)?;
                    if f.params.len() != 1 {
                        return Err(diag::arity(&w, 1, f.params.len(), at));
                    }
                    match w.as_str() {
                        "parse" => def.parse_hook = Some(f),
                        "lower" => def.lower_hook = Some(f),
                        _ => def.program_hook = Some(f),
                    }
                }
                Tok::Ident(w) if w == "const" => return Err(diag::const_in_contract(at)),
                Tok::Ident(w) if w == "fn" => {
                    let f = self.function(false)?;
                    if def.helpers.iter().any(|h| h.name == f.name) {
                        return Err(diag::duplicate_name(&f.name, f.span));
                    }
                    def.helpers.push(f);
                }
                _ => return Err(self.unexpected("`keywords`, `uses`, `provides`, `libs`, `parse`, `lower`, `program` ya da `fn`")),
            }
        }
        Ok(def)
    }

    /// `libs [a, b/c]`: `use` yolları listesi (dizinli modüller).
    fn libs_list(&mut self) -> Result<Vec<(String, Span)>, Diagnostic> {
        self.expect(Tok::LBracket, "`[`")?;
        let mut out = Vec::new();
        if *self.peek() != Tok::RBracket {
            loop {
                out.push(self.use_path()?);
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

    /// `public`: önünde `pub` vardı; `pub main` `E0062`.
    fn function(&mut self, public: bool) -> Result<FnDef, Diagnostic> {
        let span = self.bump().span; // `fn`
        let (name, name_span) = self.name("fonksiyon adı")?;
        self.not_a_form(&name, name_span)?;
        if public && name == "main" {
            return Err(diag::pub_main(name_span));
        }
        let mut f = self.function_rest(name, span)?;
        f.public = public;
        Ok(f)
    }

    /// Ad okundu; `(a[: T], ..) [-> T] { gövde }`.
    fn function_rest(&mut self, name: String, span: Span) -> Result<FnDef, Diagnostic> {
        self.expect(Tok::LParen, "`(`")?;
        let mut params = Vec::new();
        let mut param_types = Vec::new();
        let mut param_spans = Vec::new();
        if *self.peek() != Tok::RParen {
            loop {
                let (ad, at) = self.name("parametre adı")?;
                params.push(ad);
                param_spans.push(at);
                param_types.push(self.type_mark()?);
                if *self.peek() == Tok::Comma {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        self.expect(Tok::RParen, "`)`")?;
        let ret = if *self.peek() == Tok::Op("->") {
            self.bump();
            Some(self.type_expr()?)
        } else {
            None
        };
        self.declared = params.clone();
        let body = self.block()?;
        Ok(FnDef { name, params, param_types, param_spans, ret, body, public: false, span })
    }

    /// İsteğe bağlı `: T`.
    fn type_mark(&mut self) -> Result<Option<TypeExpr>, Diagnostic> {
        if *self.peek() != Tok::Op(":") {
            return Ok(None);
        }
        self.bump();
        Ok(Some(self.type_expr()?))
    }

    /// `T := ad | *T | [T; N]` (N tamsayı literali).
    fn type_expr(&mut self) -> Result<TypeExpr, Diagnostic> {
        let span = self.span();
        match self.peek().clone() {
            Tok::Op("*") => {
                self.bump();
                Ok(TypeExpr::Ptr(Box::new(self.type_expr()?), span))
            }
            Tok::LBracket => {
                self.bump();
                let elem = self.type_expr()?;
                if *self.peek() != Tok::Op(";") {
                    return Err(self.unexpected("`;`"));
                }
                self.bump();
                let t = match self.size_or_const() {
                    Some((n, None)) => TypeExpr::Array(Box::new(elem), n, span),
                    Some((_, Some((name, _)))) => TypeExpr::ArrayConst(Box::new(elem), name, span),
                    None => return Err(self.unexpected("dizi boyutu (tamsayı ya da `const` adı)")),
                };
                self.expect(Tok::RBracket, "`]`")?;
                Ok(t)
            }
            Tok::Ident(_) => Ok(TypeExpr::Name(self.name("tür")?.0, span)),
            _ => Err(self.unexpected("tür")),
        }
    }

    /// `static ad[boyut] [= [b0, ..]]` ya da `static ad: T [= e | = [e, ..]]`: boyut bir
    /// tamsayı literalidir; sıfır ve ilk değer denetimi indirmede.
    fn static_def(&mut self, public: bool) -> Result<StaticDef, Diagnostic> {
        let span = self.bump().span; // `static`
        let (name, name_span) = self.name("static adı")?;
        self.not_a_form(&name, name_span)?;
        if let Some(ty) = self.type_mark()? {
            let init_expr = if *self.peek() == Tok::Eq {
                self.bump();
                Some(self.static_init_expr()?)
            } else {
                None
            };
            self.end_of_line()?;
            return Ok(StaticDef { name, size: None, size_const: None, ty: Some(ty), init: None, init_expr, public, span });
        }
        self.expect(Tok::LBracket, "`[` ya da `:`")?;
        let Some((size, size_const)) = self.size_or_const() else {
            return Err(self.unexpected("boyut (tamsayı ya da `const` adı)"));
        };
        self.expect(Tok::RBracket, "`]`")?;
        let init = if *self.peek() == Tok::Eq {
            self.bump();
            Some(self.byte_list()?)
        } else {
            None
        };
        self.end_of_line()?;
        Ok(StaticDef { name, size: Some(size), size_const, ty: None, init, init_expr: None, public, span })
    }

    /// Satır sonu ya da dosya sonu bekler (tüketmez).
    fn end_of_line(&self) -> Result<(), Diagnostic> {
        if matches!(self.peek(), Tok::Newline | Tok::Eof) {
            Ok(())
        } else {
            Err(self.unexpected("satır sonu"))
        }
    }

    /// `[b0, b1, ..]`: tamsayı literalleri (boş liste geçerli); çok satırlı olabilir.
    fn byte_list(&mut self) -> Result<Vec<(u64, Span)>, Diagnostic> {
        self.expect(Tok::LBracket, "`[`")?;
        self.list_items(|p| {
            let at = p.span();
            match p.peek().clone() {
                Tok::Int(v) => {
                    p.bump();
                    Ok((v, at))
                }
                _ => Err(p.unexpected("bayt (tamsayı)")),
            }
        })
    }

    /// `[` tüketildi: `öğe, öğe, ..]` (`]` dahil). Çekirdeğin okuduğu köşeli parantezli
    /// listelerde (B1.5) `[` ve `,` sonrasındaki ve `]` önündeki satır sonları atlanır (yorumları
    /// lexer zaten atar); sondaki virgül serbesttir. Liste dışında satır sonu deyim bitirir.
    fn list_items<T>(&mut self, mut item: impl FnMut(&mut Self) -> Result<T, Diagnostic>) -> Result<Vec<T>, Diagnostic> {
        let mut out = Vec::new();
        self.skip_newlines();
        while *self.peek() != Tok::RBracket {
            out.push(item(self)?);
            self.skip_newlines();
            if *self.peek() != Tok::Comma {
                break;
            }
            self.bump();
            self.skip_newlines();
        }
        self.expect(Tok::RBracket, "`]` ya da `,`")?;
        Ok(out)
    }

    /// Türlü static'in ilk değeri: `[e, ..]` liste, değilse tek ifade.
    fn static_init_expr(&mut self) -> Result<StaticInit, Diagnostic> {
        if *self.peek() != Tok::LBracket {
            return Ok(StaticInit::Scalar(self.expr()?));
        }
        let at = self.bump().span; // `[`
        let items = self.list_items(|p| p.expr())?;
        Ok(StaticInit::List(items, at))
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
                Stmt::Let { name, .. } | Stmt::LetBuf { name, .. } => self.declared.push(name.clone()),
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
        let bytes = self.byte_list()?;
        if !matches!(self.peek(), Tok::Ident(w) if w == "clobbers") {
            return Err(self.unexpected("`clobbers`"));
        }
        self.bump();
        self.expect(Tok::LBracket, "`[`")?;
        let clobbers = self.list_items(|p| p.name("yazmaç adı"))?;
        Ok(Stmt::Raw { bytes, clobbers, span })
    }

    fn statement(&mut self) -> Result<Stmt, Diagnostic> {
        let span = self.span();
        match self.peek().clone() {
            Tok::Ident(w) if w == "let" => self.let_stmt(),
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
            // B1.5: çekirdek okur, anlamı döngü kontratından.
            Tok::Ident(w) if w == "break" || w == "continue" => {
                self.bump();
                Ok(if w == "break" { Stmt::Break(span) } else { Stmt::Continue(span) })
            }
            Tok::Ident(w) if w == "const" => Err(match self.mode {
                Mode::Contract => diag::const_in_contract(span),
                Mode::App => diag::const_not_top_level(span),
            }),
            // `static` yalnız üst seviyede; gövdede çekirdek dışıdır.
            Tok::Ident(w) if w == "static" => Err(diag::not_in_core_yet(&w, span)),
            Tok::Ident(w) if w == "use" => Err(diag::use_misplaced(span)),
            Tok::Ident(w) if w == "pub" => Err(self.unexpected("deyim")),
            Tok::Ident(w) if w == "fn" || w == "else" || w == "clobbers" => Err(self.unexpected("deyim")),
            Tok::Ident(w) => match self.peek_at(1).clone() {
                Tok::Eq => {
                    self.bump();
                    self.bump();
                    let value = self.expr()?;
                    Ok(Stmt::Assign { name: w, value, span })
                }
                Tok::LParen | Tok::LBracket | Tok::Op(_) | Tok::Newline | Tok::RBrace | Tok::Eof => self.expr_stmt(),
                Tok::Ident(a) if a == "as" => self.expr_stmt(),
                // `while x {`, `if c {` gibi: ad bir ifadeye değil, bilinmeyen bir
                // deyim kelimesine benziyor.
                // Kelimeyi sahiplenen kontrat yok: config'e eklenmemiş olabilir.
                Tok::Other(_) => Err(diag::no_contract_for(&w, span)),
                _ => Err(diag::no_contract_for(&w, span)),
            },
            _ => self.expr_stmt(),
        }
    }

    /// `let ad = e` · `let ad: T [= e]` · `let ad[N]`.
    fn let_stmt(&mut self) -> Result<Stmt, Diagnostic> {
        let span = self.bump().span; // `let`
        let (name, name_span) = self.name("ad")?;
        self.not_a_form(&name, name_span)?;
        if *self.peek() == Tok::LBracket {
            self.bump();
            let at = self.span();
            let (size, size_const) = match self.size_or_const() {
                Some((n, None)) if n > 0 => (n, None),
                Some((_, Some(c))) => (0, Some(c)),
                _ => return Err(diag::let_buf_size(&name, at)),
            };
            self.expect(Tok::RBracket, "`]`")?;
            self.declared.push(name.clone());
            return Ok(Stmt::LetBuf { name, size, size_const, span });
        }
        let ty = self.type_mark()?;
        let value = if ty.is_none() || *self.peek() == Tok::Eq {
            self.expect(Tok::Eq, "`=`, `:` ya da `[`")?;
            Some(self.expr()?)
        } else {
            None
        };
        self.declared.push(name.clone());
        Ok(Stmt::Let { name, ty, value, span })
    }

    /// İfade deyimi; ardından `=` gelirse hedef `Field`/`Index` ise `Set`, ad ise `Assign`.
    fn expr_stmt(&mut self) -> Result<Stmt, Diagnostic> {
        let span = self.span();
        let e = self.expr()?;
        if *self.peek() != Tok::Eq {
            return Ok(Stmt::Expr(e));
        }
        match e {
            Expr::Field { .. } | Expr::Index { .. } => {
                self.bump();
                let value = self.expr()?;
                Ok(Stmt::Set { place: e, value, span })
            }
            Expr::Name(name, _) => {
                self.bump();
                let value = self.expr()?;
                Ok(Stmt::Assign { name, value, span })
            }
            _ => Err(self.unexpected("satır sonu ya da `}` (yalnız ad, alan ya da indekse atanır)")),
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
            return self.cast();
        }
        let span = self.span();
        let mut lhs = self.binary(level + 1)?;
        while let Some(op) = self.level_op(level) {
            self.bump();
            let rhs = self.binary(level + 1)?;
            lhs = Expr::Binary { op, lhs: Box::new(lhs), rhs: Box::new(rhs), span };
            if level == CMP_LEVEL {
                // Karşılaştırma zincirlenmez: `a < b < c` belirsizdir.
                if self.level_op(CMP_LEVEL).is_some() {
                    return Err(self.unexpected("satır sonu ya da `)` (karşılaştırmalar zincirlenmez)"));
                }
                break;
            }
        }
        Ok(lhs)
    }

    /// `e as T`: tekliden gevşek, `* / %`'den sıkı; soldan bağlanır, tekrarlanabilir.
    fn cast(&mut self) -> Result<Expr, Diagnostic> {
        let span = self.span();
        let mut e = self.unary()?;
        while matches!(self.peek(), Tok::Ident(w) if w == "as") {
            self.bump();
            let ty = self.type_expr()?;
            e = Expr::Cast { expr: Box::new(e), ty, span };
        }
        Ok(e)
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
                let (name, ns) = self.name("ad (`&` ad ya da ad ile başlayan alan/indeks zinciri alır)")?;
                // `&ad` ardından `.f`/`[i]` gelirse bütün zincirin adresi (M4-3).
                if matches!(self.peek(), Tok::Op(".") | Tok::LBracket) {
                    let place = self.suffixes(Expr::Name(name, ns), ns)?;
                    return Ok(Expr::AddrOfPlace { place: Box::new(place), span });
                }
                Ok(Expr::AddrOf(name, span))
            }
            _ => self.postfix(),
        }
    }

    /// Birincil ifade ve sonekleri: `.ad`, `[e]`.
    fn postfix(&mut self) -> Result<Expr, Diagnostic> {
        let span = self.span();
        let e = self.primary()?;
        self.suffixes(e, span)
    }

    /// `e`'ye ardışık `.ad` ve `[e]` soneklerini ekler; `span` zincirin başıdır.
    fn suffixes(&mut self, mut e: Expr, span: Span) -> Result<Expr, Diagnostic> {
        loop {
            match self.peek() {
                Tok::Op(".") => {
                    let dot = self.bump().span;
                    let (name, _) = self.name("alan adı")?;
                    // `a.f(..)` yöntem çağrısıdır, alan değil: çekirdekte yok.
                    if *self.peek() == Tok::LParen {
                        return Err(diag::not_in_core_yet(".", dot));
                    }
                    e = Expr::Field { base: Box::new(e), name, span };
                }
                Tok::LBracket => {
                    self.bump();
                    let index = self.expr()?;
                    self.expect(Tok::RBracket, "`]`")?;
                    e = Expr::Index { base: Box::new(e), index: Box::new(index), span };
                }
                _ => return Ok(e),
            }
        }
    }

    /// `meta`/`base` okundu, sırada `.` var: `meta.x(..)` / `base.x(..)`.
    fn qualified(&mut self, ns: String, span: Span) -> Result<Expr, Diagnostic> {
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
                if *self.peek() == Tok::Op(".") && (name == "meta" || name == "base") {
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
        assert!(matches!(&f.body[0], Stmt::Let { name, value: Some(Expr::Str(b, _)), .. } if name == "msg" && b.len() == 16));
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
    fn parametre_konumlari() {
        let p = parse("fn f(a, bc: u8) { return a }").unwrap();
        let f = &p.functions[0];
        assert_eq!(f.param_spans, vec![Span::new(1, 6), Span::new(1, 9)], "her parametre kendi adının konumunu taşımalı");
        assert_eq!(f.param_spans.len(), f.params.len(), "param_spans params ile aynı uzunlukta olmalı");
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
        assert_eq!(p.layers[0].1, crate::span::Span::new(1, 1), "katman konumu `@` olmalı");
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
    fn bolme_okunur_unlem_kontrat_ister() {
        // M4: `/` ve `%` okunur (anlamı `types` kontratından); `!` hâlâ çekirdek dışı.
        assert_eq!(show(&ret("4 / 2")), "(Div 4 2)");
        assert!(parse("fn main() {\n x % 1\n}").is_ok());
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
            Expr::AddrOfPlace { place, .. } => format!("&{}", show(place)),
            Expr::QualCall { ns, name, args, .. } => {
                format!("{ns}.{name}({})", args.iter().map(show).collect::<Vec<_>>().join(","))
            }
            Expr::Call { name, args, .. } => {
                format!("{name}({})", args.iter().map(show).collect::<Vec<_>>().join(","))
            }
            Expr::Unary { op, expr, .. } => format!("({op:?} {})", show(expr)),
            Expr::Binary { op, lhs, rhs, .. } => format!("({op:?} {} {})", show(lhs), show(rhs)),
            Expr::Field { base, name, .. } => format!("{}.{name}", show(base)),
            Expr::Index { base, index, .. } => format!("{}[{}]", show(base), show(index)),
            Expr::Cast { expr, ty, .. } => format!("(Cast {} {})", show(expr), show_ty(ty)),
        }
    }

    fn show_ty(t: &TypeExpr) -> String {
        match t {
            TypeExpr::Name(n, _) => n.clone(),
            TypeExpr::Ptr(t, _) => format!("*{}", show_ty(t)),
            TypeExpr::Array(t, n, _) => format!("[{}; {n}]", show_ty(t)),
            TypeExpr::ArrayConst(t, n, _) => format!("[{}; {n}]", show_ty(t)),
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
    fn mantiksal_oncelik() {
        assert_eq!(show(&ret("a || b && c < d")), "(LogOr a (LogAnd b (Lt c d)))");
        assert_eq!(show(&ret("a < b && c < d")), "(LogAnd (Lt a b) (Lt c d))", "karşılaştırma `&&`'den sıkı");
        assert_eq!(show(&ret("a && b || c")), "(LogOr (LogAnd a b) c)");
        assert_eq!(show(&ret("a | b && c")), "(LogAnd (Or a b) c)", "bit-veya `&&`'den sıkı");
        assert_eq!(parse("fn main() { return a < b < c }").unwrap_err().code, "E0005", "karşılaştırma hâlâ zincirlenmez");
    }

    #[test]
    fn mantiksal_sol_birlesim() {
        assert_eq!(show(&ret("a && b && c")), "(LogAnd (LogAnd a b) c)");
        assert_eq!(show(&ret("a || b || c")), "(LogOr (LogOr a b) c)");
        assert_eq!(show(&ret("a&&b")), "(LogAnd a b)", "boşluksuz `&&` mantıksal");
        assert_eq!(show(&ret("a & &b")), "(And a &b)", "boşluklu `& &` bit-ve ve adres");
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
        assert_eq!((p.statics[0].name.as_str(), p.statics[0].size), ("buf", Some(256)));
        assert_eq!(p.statics[0].span, crate::span::Span::new(1, 1));
    }

    #[test]
    fn static_hatali_biciimler() {
        assert_eq!(parse("static buf\nfn main(){}").unwrap_err().code, "E0005");
        // B1.5: boyut yerinde ad `const` adıdır; çözümü (ya da E0039'u) birleştirme verir.
        assert!(parse("static buf[x]\nfn main(){}").is_ok());
        assert_eq!(parse("static buf[\"a\"]\nfn main(){}").unwrap_err().code, "E0005");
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

    // ---- B1.5 Görev 1: çok satırlı liste, const, break/continue ----

    #[test]
    fn cok_satirli_static_liste() {
        let p = parse("static t[4] = [\n    1,\n    2, // yorum\n\n    3,\n]\nfn main() { }").unwrap();
        assert_eq!(p.statics[0].init.as_ref().unwrap().iter().map(|b| b.0).collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(p.statics[0].init.as_ref().unwrap()[1].1, Span::new(3, 5), "öğe konumu korunur");
        let p = parse("static s: [u8; 3] = [\n    'a',\n    0x62, 99,\n]\nfn main() { }").unwrap();
        let Some(StaticInit::List(v, _)) = &p.statics[0].init_expr else { panic!("liste bekleniyordu") };
        assert_eq!(v.iter().map(show).collect::<Vec<_>>(), vec!["97", "98", "99"], "türlü liste çok satırlı ve sondaki virgüllü");
        let p = parse("static e[2] = [\n]\nfn main() { }").unwrap();
        assert!(p.statics[0].init.as_ref().unwrap().is_empty(), "satır sonlu boş liste");
        assert_eq!(parse("static t[2] = [1,,2]\nfn main() { }").unwrap_err().code, "E0005", "iki virgül hâlâ hata");
        assert_eq!(parse("static t[2] = [,]\nfn main() { }").unwrap_err().code, "E0005", "yalnız virgül hâlâ hata");
    }

    #[test]
    fn cok_satirli_raw() {
        let p = parse("fn main() {\n raw [\n  0x0f,\n  0x31, // rdtsc\n ] clobbers [\n  rax,\n  rdx,\n ]\n return 0\n}").unwrap();
        let Stmt::Raw { bytes, clobbers, .. } = &p.functions[0].body[0] else { panic!("raw bekleniyordu") };
        assert_eq!(bytes.iter().map(|b| b.0).collect::<Vec<_>>(), vec![15, 49]);
        assert_eq!(clobbers.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), vec!["rax", "rdx"]);
        assert_eq!(p.functions[0].body.len(), 2, "raw'dan sonraki deyim ayrı kalır");
    }

    #[test]
    fn liste_disinda_satir_sonu() {
        // Liste dışında satır sonu deyimi bitirir: `+ 2` yeni bir deyimin başı olur ve `+` ifade
        // başlatamadığı için bugünkü gibi E0005.
        let e = parse("fn main() {\n let x = 1\n + 2\n}").unwrap_err();
        assert_eq!((e.code, e.span), ("E0005", Some(Span::new(3, 2))), "satır sonu deyimi bitirir");
        let p = parse("fn main() {\n let x = 1\n - 2\n}").unwrap();
        assert_eq!(p.functions[0].body.len(), 2, "`- 2` ayrı bir ifade deyimidir");
        assert_eq!(parse("fn main() {\n f(1,\n 2)\n}").unwrap_err().code, "E0005", "çağrı argümanları çok satırlı değil");
        assert_eq!(parse("static t[4] = [1]\n= 2\nfn main() { }").unwrap_err().code, "E0005");
        assert_eq!(parse("fn main() { raw [0x90]\n clobbers [] }").unwrap_err().code, "E0005", "`clobbers` aynı satırda");
    }

    #[test]
    fn const_okunur() {
        let p = parse("const W = 64\npub const C = 'a'\nconst N = -5\nconst B = W\nfn main() { return W }").unwrap();
        let v: Vec<(&str, bool, &ConstValue)> = p.consts.iter().map(|c| (c.name.as_str(), c.public, &c.value)).collect();
        assert_eq!(v.len(), 4);
        assert!(matches!(v[0], ("W", false, ConstValue::Int(64, s)) if *s == Span::new(1, 11)));
        assert!(matches!(v[1], ("C", true, ConstValue::Int(97, _))));
        assert!(matches!(v[2], ("N", false, ConstValue::Neg(5, _))));
        assert!(matches!(v[3], ("B", false, ConstValue::Name(n, _)) if n == "W"));
        assert_eq!(p.consts[1].span, Span::new(2, 5), "`pub const` konumu `const` kelimesi");
    }

    #[test]
    fn const_deger_kurali() {
        for src in ["const X = 1 + 2", "const X = (1)", "const X = \"a\"", "const X =", "const X = - Y", "const X = f(1)"] {
            let e = parse(&format!("{src}\nfn main() {{ }}")).unwrap_err();
            assert_eq!(e.code, "E0072", "`{src}` E0072 vermeli: {}", e.message);
            assert_eq!(e.span, Some(Span::new(1, 7)), "konum const adı");
        }
        let e = parse("fn main() {\n const X = 1\n}").unwrap_err();
        assert_eq!((e.code, e.span), ("E0072", Some(Span::new(2, 2))), "fn içinde const E0072");
        assert_eq!(parse("const fn = 1\nfn main() { }").unwrap_err().code, "E0005", "anahtar kelime ad olamaz");
        let e = kontrat("const X = 1\ncontract a { }").unwrap_err();
        assert_eq!((e.code, e.span), ("E0072", Some(Span::new(1, 1))), "kontrat dosyasında const E0072");
        let e = kontrat("contract a {\n const X = 1\n}").unwrap_err();
        assert_eq!((e.code, e.span), ("E0072", Some(Span::new(2, 2))), "kontrat gövdesinde const E0072");
        let e = kontrat("contract a {\n lower(f) {\n  const X = 1\n }\n}").unwrap_err();
        assert_eq!(e.code, "E0072", "kanca gövdesinde const E0072");
    }

    #[test]
    fn boyutta_const_adi() {
        let p = parse("static b[N]\nstatic t[M] = [1, 2]\nstatic a: [u8; K]\nfn main() { }").unwrap();
        assert!(matches!(&p.statics[0].size_const, Some((n, s)) if n == "N" && *s == Span::new(1, 10)));
        assert!(matches!(&p.statics[1].size_const, Some((n, _)) if n == "M"));
        assert!(matches!(&p.statics[2].ty, Some(TypeExpr::ArrayConst(_, n, _)) if n == "K"));
    }

    #[test]
    fn break_continue_okunur() {
        let p = parse("fn main() {\n break\n if a { continue }\n}").unwrap();
        assert_eq!(p.functions[0].body[0], Stmt::Break(Span::new(2, 2)));
        let Stmt::If { then, .. } = &p.functions[0].body[1] else { panic!("if bekleniyordu") };
        assert_eq!(then[0], Stmt::Continue(Span::new(3, 9)));
        assert_eq!(ilk_hata("break 1").code, "E0005", "break'ten sonra satır sonu");
        for kw in ["break", "continue", "const"] {
            assert_eq!(parse(&format!("fn {kw}() {{ }}")).unwrap_err().code, "E0005", "{kw} ad olamaz");
        }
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
    fn uygulamada_nokta_alan_olur() {
        // M4: `a.b` artık `Field`; baştaki `.` hâlâ çekirdek dışı.
        assert_eq!(show(&ret("a.b")), "a.b");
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
        assert!(matches!(&p.body[0], Stmt::Let { value: Some(Expr::QualCall { ns, name, .. }), .. } if ns == "meta" && name == "parse_ident"));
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
            ["while", "probe", "mk", "mkif", "rng", "sabit", "ata"].contains(&word).then(|| word.to_string())
        }

        /// `sabit ad: T e` → `Form::List([Name, Type, Expr])`.
        fn expand_decl(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Decl, Diagnostic> {
            let (n, ns) = cur.parse_ident()?;
            cur.expect_symbol(":")?;
            let t = cur.parse_type()?;
            let e = cur.parse_expr()?;
            let form = Form::List(vec![Form::Name(n, ns), Form::Type(t), Form::Expr(e)], at);
            Ok(Decl { keyword: word.to_string(), contract: "sabitler".to_string(), form, public: false, span: at })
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
                "mk" => Ok(vec![Stmt::Let { name: "i".into(), ty: None, value: Some(z), span: at }]),
                "mkif" => Ok(vec![Stmt::If {
                    cond: Expr::Int(1, at),
                    then: vec![Stmt::Let { name: "k".into(), ty: None, value: Some(z), span: at }],
                    els: None,
                    span: at,
                }]),
                "ata" => {
                    let (n, _) = cur.parse_ident()?;
                    cur.expect_symbol("=")?;
                    let e = cur.parse_expr()?;
                    Ok(vec![Stmt::Let { name: n, ty: None, value: Some(e), span: at }])
                }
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
        assert_eq!(p.expansions, vec![(Span::new(5, 3), "while".to_string())]);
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

    #[test]
    fn expect_symbol_esittir() {
        let p = parse_with("fn main() {\n ata x = 5\n}", &mut SahteHost::default()).unwrap();
        assert!(
            matches!(&p.functions[0].body[0], Stmt::Let { name, value: Some(Expr::Int(5, _)), .. } if name == "x"),
            "`=` sembolü expect_symbol ile okunabilmeli"
        );
    }

    /// `cur` yöntemlerinin toplu denemesi: expect_word, peek_word, span.
    struct KelimeHost;

    impl FormHost for KelimeHost {
        fn owns(&self, w: &str) -> Option<String> {
            (w == "for").then(|| "for".to_string())
        }

        fn expand(&self, _w: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic> {
            cur.parse_ident()?;
            assert_eq!(cur.span(), Span::new(2, 8), "span sıradaki belirteci göstermeli");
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


    // ---- M4 Görev 1: tür işaretleri ve yeni biçimler ----

    /// `main` gövdesinin ilk deyimi.
    fn ilk(src: &str) -> Stmt {
        let p = parse(&format!("fn main() {{\n {src}\n}}")).unwrap();
        p.functions[0].body[0].clone()
    }

    fn ilk_hata(src: &str) -> Diagnostic {
        parse(&format!("fn main() {{\n {src}\n}}")).unwrap_err()
    }

    #[test]
    fn let_turlu() {
        let Stmt::Let { name, ty, value, .. } = ilk("let x: u32 = 5") else { panic!("let bekleniyordu") };
        assert_eq!(name, "x");
        assert!(matches!(ty, Some(TypeExpr::Name(n, s)) if n == "u32" && s == Span::new(2, 9)), "tür u32, konumu 2:9 olmalı");
        assert!(matches!(value, Some(Expr::Int(5, _))));
        // Türsüz let eskisi gibi.
        assert!(matches!(ilk("let y = 1"), Stmt::Let { ty: None, value: Some(_), .. }));
    }

    #[test]
    fn let_degersiz_turlu() {
        let Stmt::Let { ty, value, .. } = ilk("let h: Header") else { panic!("let bekleniyordu") };
        assert!(matches!(ty, Some(TypeExpr::Name(n, _)) if n == "Header"));
        assert!(value.is_none(), "değersiz let'in değeri None olmalı");
        assert_eq!(ilk_hata("let h").code, "E0005", "ne tür ne değer: E0005");
    }

    #[test]
    fn let_tampon() {
        let Stmt::LetBuf { name, size, size_const: None, span } = ilk("let b[16]") else { panic!("LetBuf bekleniyordu") };
        assert_eq!((name.as_str(), size, span), ("b", 16, Span::new(2, 2)));
        assert_eq!(ilk_hata("let b[\"a\"]").code, "E0039", "boyut tamsayı literali ya da ad olmalı");
        assert!(matches!(ilk("let b[N]"), Stmt::LetBuf { size_const: Some((n, s)), .. } if n == "N" && s == Span::new(2, 8)), "ad boyut `const` adıdır");
        assert_eq!(ilk_hata("let b[0]").code, "E0039", "boyut sıfır olamaz");
        let mut h = SahteHost::default();
        parse_with("fn main() {\n let b[8]\n probe b\n}", &mut h).unwrap();
        assert_eq!(*h.probe.borrow(), vec![true], "tampon adı bildirilmiş sayılmalı");
    }

    #[test]
    fn tur_ifadeleri() {
        for (src, beklenen) in [("*u8", "*u8"), ("[u32; 64]", "[u32; 64]"), ("*[u8; 4]", "*[u8; 4]"), ("**P", "**P")] {
            let Stmt::Let { ty: Some(t), .. } = ilk(&format!("let x: {src}")) else { panic!("türlü let bekleniyordu: {src}") };
            assert_eq!(show_ty(&t), beklenen);
        }
        assert_eq!(ilk_hata("let x: [u8 4]").code, "E0005", "`;` eksik");
        assert_eq!(ilk_hata("let x: [u8; \"a\"]").code, "E0005", "dizi boyutu literal ya da ad olmalı");
        let Stmt::Let { ty: Some(t), .. } = ilk("let x: [u8; N]") else { panic!("türlü let bekleniyordu") };
        assert_eq!(show_ty(&t), "[u8; N]", "ad boyut `const` adıdır");
        assert_eq!(ilk_hata("let x: 5").code, "E0005");
    }

    #[test]
    fn fn_imzasi_turlu() {
        let p = parse("fn f(a: u32, b) -> u64 { return a }\nfn main() { }").unwrap();
        let f = &p.functions[0];
        assert_eq!(f.params, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(f.param_types.len(), 2);
        assert!(matches!(&f.param_types[0], Some(TypeExpr::Name(n, _)) if n == "u32"));
        assert!(f.param_types[1].is_none());
        assert!(matches!(&f.ret, Some(TypeExpr::Name(n, _)) if n == "u64"));
        let g = &p.functions[1];
        assert!(g.ret.is_none() && g.param_types.is_empty());
    }

    #[test]
    fn static_turlu() {
        let p = parse("static s: u32\nstatic b[8]\nfn main() { }").unwrap();
        assert!(p.statics[0].size.is_none());
        assert!(matches!(&p.statics[0].ty, Some(TypeExpr::Name(n, _)) if n == "u32"));
        assert_eq!((p.statics[1].size, p.statics[1].ty.clone()), (Some(8), None));
    }

    #[test]
    fn alan_ve_indeks() {
        assert_eq!(show(&ret("h.count")), "h.count");
        assert_eq!(show(&ret("x[i].a")), "x[i].a");
        assert_eq!(show(&ret("p[0][1]")), "p[0][1]");
        assert_eq!(show(&ret("f(1).a + b[2 * i]")), "(Add f(1).a b[(Mul 2 i)])");
        assert_eq!(show(&ret("-h.n")), "(Neg h.n)", "sonek tekliden sıkı bağlanmalı");
    }

    #[test]
    fn set_deyimi() {
        let Stmt::Set { place, value, .. } = ilk("h.count = 5") else { panic!("Set bekleniyordu") };
        assert_eq!((show(&place), show(&value)), ("h.count".to_string(), "5".to_string()));
        let Stmt::Set { place, .. } = ilk("x[i] = v") else { panic!("Set bekleniyordu") };
        assert_eq!(show(&place), "x[i]");
        assert!(matches!(ilk("x = 1"), Stmt::Assign { .. }), "ada atama hâlâ Assign");
        assert!(matches!(ilk("x[i]"), Stmt::Expr(Expr::Index { .. })), "atamasız indeks ifade deyimi");
        assert!(matches!(ilk("x as u8"), Stmt::Expr(Expr::Cast { .. })), "`ad as T` ifade deyimi");
        assert_eq!(ilk_hata("f() = 1").code, "E0005");
        assert_eq!(ilk_hata("1 + a = 1").code, "E0005");
    }

    #[test]
    fn as_onceligi() {
        assert_eq!(show(&ret("-x as u32 * 2")), "(Mul (Cast (Neg x) u32) 2)");
        assert_eq!(show(&ret("x as u8 as u64")), "(Cast (Cast x u8) u64)", "as soldan bağlanır");
        assert_eq!(show(&ret("a + b as *u8")), "(Add a (Cast b *u8))");
    }

    #[test]
    fn bolme_onceligi() {
        assert_eq!(show(&ret("a + b / c % d")), "(Add a (Rem (Div b c) d))");
        assert_eq!(show(&ret("a * b / c")), "(Div (Mul a b) c)");
    }

    #[test]
    fn as_ad_olamaz() {
        assert_eq!(ilk_hata("let as = 1").code, "E0005");
        assert_eq!(parse("fn as() { }").unwrap_err().code, "E0005");
    }

    #[test]
    fn ust_seviye_bildirim() {
        let p = parse_with("sabit N: u32 4\nfn main() { }", &mut SahteHost::default()).unwrap();
        assert_eq!(p.decls.len(), 1);
        let d = &p.decls[0];
        assert_eq!((d.keyword.as_str(), d.contract.as_str(), d.span), ("sabit", "sabitler", Span::new(1, 1)));
        let Form::List(parcalar, _) = &d.form else { panic!("liste bekleniyordu: {:?}", d.form) };
        assert!(matches!(&parcalar[0], Form::Name(n, _) if n == "N"));
        assert!(matches!(&parcalar[1], Form::Type(TypeExpr::Name(n, _)) if n == "u32"));
        assert_eq!(p.expansions, vec![(Span::new(1, 1), "sabit".to_string())]);
        // Varsayılan `expand_decl`: kelimeyi tanıyan kontrat yok.
        struct Yalniz;
        impl FormHost for Yalniz {
            fn owns(&self, w: &str) -> Option<String> {
                (w == "k").then(|| "k".to_string())
            }
            fn expand(&self, _w: &str, _at: Span, _c: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic> {
                Ok(vec![])
            }
        }
        assert_eq!(parse_with("k x\nfn main() { }", &Yalniz).unwrap_err().code, "E0006");
    }

    #[test]
    fn kontratta_program_kancasi() {
        let f = kontrat("contract a {\n program(p) { return 0 }\n}").unwrap();
        let h = f.contract.program_hook.expect("program kancası olmalı");
        assert_eq!((h.name.as_str(), h.params.clone()), ("program", vec!["p".to_string()]));
        assert_eq!(kontrat("contract a {\n program(p) { }\n program(q) { }\n}").unwrap_err().code, "E0008");
        assert_eq!(kontrat("contract a {\n program(p, q) { }\n}").unwrap_err().code, "E0009");
    }

    #[test]
    fn kontratta_meta_hala_qualcall() {
        let f = kontrat("contract a {\n lower(f) {\n  return meta.int(h.n)\n }\n}").unwrap();
        let l = f.contract.lower_hook.unwrap();
        let Stmt::Return { value: Expr::QualCall { ns, name, args, .. }, .. } = &l.body[0] else {
            panic!("nitelikli çağrı bekleniyordu: {:?}", l.body[0])
        };
        assert_eq!((ns.as_str(), name.as_str()), ("meta", "int"));
        assert_eq!(show(&args[0]), "h.n", "kontratta da başka `.ad` alan olmalı");
        assert_eq!(parse("fn main() { meta.int(1) }").unwrap_err().code, "E0040", "uygulamada meta hâlâ yasak");
        // `0..10` hâlâ aralık.
        parse_with("fn main() {\n rng 0..10\n}", &mut SahteHost::default()).unwrap();
    }

    // ---- M4-3 Görev 1: struct gövdesi için ayrıştırma araçları ----

    /// `kayit { a: T, b: T \n c: T }` biçimini `peek_symbol`/`skip_newlines` ile okuyan host;
    /// `ayrac ( ) [ ] , = :` ise her sembolü önce `peek_symbol` ile görüp sonra tüketir.
    struct SembolHost;

    impl FormHost for SembolHost {
        fn owns(&self, w: &str) -> Option<String> {
            ["kayit", "ayrac"].contains(&w).then(|| w.to_string())
        }

        fn expand_decl(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Decl, Diagnostic> {
            cur.expect_symbol("{")?;
            assert!(!cur.peek_symbol("}"), "satır sonu varken `}}` görünmemeli");
            let mut alanlar = Vec::new();
            loop {
                cur.skip_newlines();
                if cur.peek_symbol("}") {
                    assert!(cur.peek_symbol("}"), "peek_symbol tüketmemeli");
                    break;
                }
                let (n, ns) = cur.parse_ident()?;
                cur.expect_symbol(":")?;
                let t = cur.parse_type()?;
                alanlar.push(Form::List(vec![Form::Name(n, ns), Form::Type(t)], ns));
                if cur.peek_symbol(",") {
                    cur.expect_symbol(",")?;
                }
            }
            cur.expect_symbol("}")?;
            Ok(Decl { keyword: word.to_string(), contract: "k".to_string(), form: Form::List(alanlar, at), public: false, span: at })
        }

        fn expand(&self, _w: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic> {
            for s in ["(", ")", "[", "]", ",", "=", ":"] {
                let gorunur = cur.peek_symbol(s);
                assert!(!cur.peek_symbol("}}"), "olmayan sembol görünmemeli");
                cur.expect_symbol(s)?;
                assert!(gorunur, "`{s}` tüketilmeden önce görünmeli");
            }
            Ok(vec![Stmt::Expr(Expr::Int(9, at))])
        }
    }

    #[test]
    fn peek_symbol_ve_skip_newlines_yapi_govdesi() {
        let src = "kayit {\n  a: u8,\n  b: [u32; 4]\n\n  c: *u16,\n}\nfn main() {\n return 0\n}";
        let p = parse_with(src, &SembolHost).unwrap();
        let Form::List(alanlar, _) = &p.decls[0].form else { panic!("liste bekleniyordu") };
        let adlar: Vec<&str> = alanlar
            .iter()
            .map(|f| match f {
                Form::List(v, _) => match &v[0] {
                    Form::Name(n, _) => n.as_str(),
                    _ => panic!("ad bekleniyordu"),
                },
                _ => panic!("liste bekleniyordu"),
            })
            .collect();
        assert_eq!(adlar, ["a", "b", "c"], "virgül ve satır sonu ayırıcı olmalı, son ayırıcı isteğe bağlı");
        let tek = parse_with("kayit { a: u8 }\nfn main() {\n return 0\n}", &SembolHost).unwrap();
        assert!(matches!(&tek.decls[0].form, Form::List(v, _) if v.len() == 1), "tek satırlık gövde okunmalı");
    }

    #[test]
    fn expect_symbol_parantez_ve_virgul() {
        let p = parse_with("fn main() {\n ayrac ( ) [ ] , = :\n}", &SembolHost).unwrap();
        assert!(matches!(&p.functions[0].body[0], Stmt::Expr(Expr::Int(9, _))));
    }

    #[test]
    fn expect_symbol_kapanis_uymazsa_e0005() {
        let e = parse_with("kayit )\nfn main() {\n return 0\n}", &SembolHost).unwrap_err();
        assert_eq!(e.code, "E0005", "`{{` beklenirken `)` E0005 olmalı: {}", e.message);
        assert!(e.message.contains("`{`"), "mesaj beklenen `{{`'yi anmalı: {}", e.message);
        assert_eq!(e.span, Some(Span::new(1, 7)), "konum `)` olmalı");
        // `ayrac`'ta `(`'dan sonra `)` beklenir; `]` gelirse E0005.
        let e = parse_with("fn main() {\n ayrac ( ]\n}", &SembolHost).unwrap_err();
        assert_eq!(e.code, "E0005", "`)` beklenirken `]` E0005 olmalı: {}", e.message);
        assert!(e.message.contains("`)`"), "mesaj beklenen `)`'yi anmalı: {}", e.message);
        assert_eq!(e.span, Some(Span::new(2, 10)), "konum `]` olmalı");
    }

    #[test]
    fn addr_sonek_zinciri() {
        // `&ad` eskisi gibi.
        assert!(matches!(ret("&x"), Expr::AddrOf(n, _) if n == "x"));
        let Expr::AddrOfPlace { place, span } = ret("&h.n") else { panic!("yer adresi bekleniyordu") };
        assert_eq!(show(&place), "h.n");
        assert_eq!(span, Span::new(1, 20), "konum `&` olmalı");
        let Expr::AddrOfPlace { place, .. } = ret("&a[1].c[i + 2]") else { panic!("yer adresi bekleniyordu") };
        assert_eq!(show(&place), "a[1].c[(Add i 2)]", "sonek zinciri bütün olarak taban olmalı");
        // `&` sonekten gevşek, `as`'tan sıkı.
        let Expr::Cast { expr, .. } = ret("&h.n as word") else { panic!("cast bekleniyordu") };
        assert!(matches!(*expr, Expr::AddrOfPlace { .. }));
        // `&a.f(..)` yöntem çağrısı çekirdekte yok.
        assert_eq!(ilk_hata("return &a.f(1)").code, "E0006");
    }

    // ---- M5 Görev 1: dosya kimliği, `use`, `pub`, ilk değerli static ----

    #[test]
    fn span_dosya_kimligi() {
        let src = "@sys\nuse a\npub static t[2] = [1, 2]\nstatic K: u64 = 7\nfn f(a: u8) -> u8 {\n let x = a + 1\n if x { return x }\n return -x\n}";
        let p = parse_with_file(src, &NoForms, 3).unwrap();
        let mut konumlar = vec![p.layers[0].1, p.uses[0].1, p.statics[0].span, p.statics[1].span];
        konumlar.extend(p.statics[0].init.as_ref().unwrap().iter().map(|(_, s)| *s));
        let f = &p.functions[0];
        konumlar.push(f.span);
        konumlar.extend(f.param_spans.iter().copied());
        konumlar.push(f.param_types[0].as_ref().unwrap().span());
        konumlar.push(f.ret.as_ref().unwrap().span());
        match &f.body[0] {
            Stmt::Let { span, value: Some(Expr::Binary { span: es, lhs, .. }), .. } => {
                konumlar.extend([*span, *es]);
                if let Expr::Name(_, ns) = &**lhs {
                    konumlar.push(*ns);
                }
            }
            d => panic!("let bekleniyordu: {d:?}"),
        }
        match &f.body[1] {
            Stmt::If { span, then, .. } => {
                konumlar.push(*span);
                if let Stmt::Return { span, .. } = &then[0] {
                    konumlar.push(*span);
                }
            }
            d => panic!("if bekleniyordu: {d:?}"),
        }
        assert!(konumlar.len() >= 14, "yeterince konum toplanmalı: {}", konumlar.len());
        for k in konumlar {
            assert_eq!(k.file, 3, "her konum dosya kimliği 3'ü taşımalı: {k:?}");
        }
        // `parse` dosya 0 kullanır.
        assert_eq!(parse(src).unwrap().functions[0].span.file, 0, "parse dosya 0 vermeli");
        assert_eq!(Span::new(2, 5), Span { line: 2, col: 5, file: 0 }, "Span::new dosya 0 vermeli");
        // Ayrıştırma ve sözcük hatalarının konumu da dosyayı taşır.
        let e = parse_with_file("fn f( {", &NoForms, 4).unwrap_err();
        assert_eq!(e.span.map(|s| s.file), Some(4), "parser hatası dosya 4'ü göstermeli");
        let e = parse_with_file("fn f() {\n let s = \"abc\n}", &NoForms, 5).unwrap_err();
        assert_eq!((e.code, e.span.map(|s| s.file)), ("E0002", Some(5)), "lexer hatası dosya 5'i göstermeli");
    }

    #[test]
    fn use_satiri() {
        let p = parse("@sys\nuse a, b\nfn f() {}").unwrap();
        let adlar: Vec<&str> = p.uses.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(adlar, vec!["a", "b"], "use listesi okunmalı");
        assert_eq!(p.uses[1].1, Span::new(2, 8), "her adın konumu kendi yeri olmalı");
        assert!(parse("fn f() {}").unwrap().uses.is_empty(), "use yoksa liste boş olmalı");
        assert!(parse("use a\n\nfn f() {}").unwrap().files.is_empty(), "tek dosyada dosya tablosu boş olmalı");
        // `@katman` olmadan da dosyanın ilk satırı olabilir.
        assert_eq!(parse("use a\nfn f() {}").unwrap().uses.len(), 1);
    }

    #[test]
    fn use_yolu_ayristirilir() {
        let p = parse("use a/b/c, d\nfn f() {}").unwrap();
        let adlar: Vec<&str> = p.uses.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(adlar, vec!["a/b/c", "d"], "dizinli yol tek öğe olmalı");
        assert_eq!(p.uses[0].1, Span::new(1, 5), "yolun konumu ilk parçanın başı olmalı");
        assert_eq!(p.uses[1].1, Span::new(1, 12), "ikinci öğenin konumu kendi yeri olmalı");
        // Yoldan sonra yorum serbesttir (boşlukla ayrılmışsa).
        let p = parse("use third_party/foo // açıklama\nfn f() {}").unwrap();
        assert_eq!(p.uses[0].0, "third_party/foo");
    }

    #[test]
    fn use_yolu_hatalari() {
        let durumlar = [
            ("use a/../b\n", Span::new(1, 7), "`..` parçası"),
            ("use /a\n", Span::new(1, 5), "baştaki `/`"),
            ("use a/\n", Span::new(1, 7), "sondaki `/`"),
            ("use a//b\n", Span::new(1, 6), "boş parça"),
            ("use a/, b\n", Span::new(1, 7), "virgülden önce `/`"),
            ("use a / b\n", Span::new(1, 7), "parçalar arasında boşluk"),
            ("use a/fn\n", Span::new(1, 7), "anahtar kelime parça olamaz"),
            ("use a/3\n", Span::new(1, 7), "sayı parça olamaz"),
        ];
        for (src, yer, neden) in durumlar {
            let e = parse(src).unwrap_err();
            assert_eq!(e.code, "E0055", "{neden}: {src:?} → {}", e.message);
            assert_eq!(e.span, Some(yer), "{neden}: konum");
        }
        assert!(parse("use a//b\n").unwrap_err().message.contains("boş"), "boş parça adıyla anılmalı");
    }

    #[test]
    fn use_yanlis_yerde() {
        let durumlar = [
            ("fn f() {}\nuse a", "fn'den sonra use"),
            ("static b[4]\nuse a", "static'ten sonra use"),
            ("use a\nuse b\nfn f() {}", "iki use satırı"),
            ("use\nfn f() {}", "boş use"),
            ("use a,\nfn f() {}", "sonda virgül"),
            ("use a b\nfn f() {}", "virgülsüz liste"),
            ("use fn\n", "anahtar kelime dosya adı olamaz"),
            ("use 3\n", "sayı dosya adı olamaz"),
            ("use a\n@sys\nfn f() {}", "use @katman'dan önce"),
            ("fn f() {\n use a\n}", "gövdede use"),
        ];
        for (src, neden) in durumlar {
            let e = parse(src).unwrap_err();
            assert_eq!(e.code, "E0055", "{neden}: {src:?} → {}", e.message);
            assert!(e.span.is_some(), "{neden}: konum olmalı");
        }
        assert_eq!(parse("fn f() {}\nuse a").unwrap_err().span, Some(Span::new(2, 1)), "konum `use` olmalı");
    }

    #[test]
    fn pub_fn_ve_static() {
        let p = parse("pub fn f() {}\nfn g() {}\npub static t[4]\nstatic u[2]\npub static K: u64 = 1").unwrap();
        let fns: Vec<bool> = p.functions.iter().map(|f| f.public).collect();
        assert_eq!(fns, vec![true, false], "fn public bayrakları");
        let sts: Vec<bool> = p.statics.iter().map(|s| s.public).collect();
        assert_eq!(sts, vec![true, false, true], "static public bayrakları");
        assert_eq!(p.functions[0].span, Span::new(1, 5), "fn konumu `fn` kelimesi olmalı");
        let d = parse_with("pub sabit N: u32 4\nsabit M: u32 5\nfn main() { }", &SahteHost::default()).unwrap();
        let dec: Vec<bool> = d.decls.iter().map(|x| x.public).collect();
        assert_eq!(dec, vec![true, false], "decl public bayrakları");
    }

    #[test]
    fn pub_yanlis_yerde() {
        let durumlar = [
            ("fn f() {\n pub let x = 1\n}", "gövdede pub"),
            ("pub @sys\nfn f() {}", "pub @katman"),
            ("pub pub fn f() {}", "çift pub"),
            ("pub use a\nfn f() {}", "pub use"),
            ("pub\nfn f() {}", "satır sonunda pub"),
            ("pub x\n", "tanınmayan kelime"),
        ];
        for (src, neden) in durumlar {
            let e = parse(src).unwrap_err();
            assert_eq!(e.code, "E0005", "{neden}: {src:?} → {}", e.message);
        }
        assert_eq!(parse("fn pub() {}").unwrap_err().code, "E0005", "pub ad olamaz");
        assert_eq!(ilk_hata("let use = 1").code, "E0005", "use ad olamaz");
    }

    #[test]
    fn pub_main() {
        let e = parse("pub fn main() {\n return 0\n}").unwrap_err();
        assert_eq!((e.code, e.span), ("E0062", Some(Span::new(1, 8))), "pub main E0062, konum `main`");
    }

    #[test]
    fn ilk_degerli_static() {
        let p = parse("static t[4] = [1, 2, 255]\nstatic b[4]\nstatic z[2] = []").unwrap();
        let t = &p.statics[0];
        assert_eq!((t.size, t.ty.is_none(), t.init_expr.is_none()), (Some(4), true, true));
        let init = t.init.as_ref().expect("ilk değer olmalı");
        assert_eq!(init.iter().map(|(v, _)| *v).collect::<Vec<_>>(), vec![1, 2, 255], "öğeler sırayla");
        assert_eq!(init[2].1, Span::new(1, 22), "öğe konumu kendi yeri");
        assert_eq!(p.statics[1].init, None, "ilk değersiz static");
        assert_eq!(p.statics[2].init, Some(vec![]), "boş liste geçerli: hepsi sıfır");
        // Sınır denetimi `lower`'da; ayrıştırıcı büyük sayıyı da okur.
        assert_eq!(parse("static t[1] = [256]").unwrap().statics[0].init.as_ref().unwrap()[0].0, 256);
        for src in ["static t[4] = [x]", "static t[4] = 1", "static t[4] = [1,", "static t[4] = [1] 2", "static t[4] ="] {
            assert_eq!(parse(src).unwrap_err().code, "E0005", "{src:?}");
        }
    }

    #[test]
    fn turlu_ilk_deger_okunur() {
        let p = parse("static K: [u32; 2] = [1, 2]\nstatic s: u64 = 5 + 1\nstatic n: u64").unwrap();
        match &p.statics[0].init_expr {
            Some(StaticInit::List(v, at)) => {
                assert_eq!(v.len(), 2, "iki öğe");
                assert_eq!(*at, Span::new(1, 22), "liste konumu `[` olmalı");
            }
            d => panic!("liste ilk değeri bekleniyordu: {d:?}"),
        }
        assert!(matches!(&p.statics[1].init_expr, Some(StaticInit::Scalar(Expr::Binary { op: BinOp::Add, .. }))), "skaler ifade");
        assert_eq!(p.statics[2].init_expr, None, "ilk değersiz türlü static");
        assert!(p.statics.iter().all(|s| s.init.is_none()), "türlü static'te bayt listesi olmaz");
        assert!(parse("static K: u8 = [1,]").is_ok(), "B1.5: sondaki virgül serbest");
        assert_eq!(parse("static K: u8 = [1,,]").unwrap_err().code, "E0005");
        assert_eq!(parse("static K: u8 =\n").unwrap_err().code, "E0005");
    }

    #[test]
    fn kontrat_provides_ve_libs() {
        let f = kontrat("contract r {\n    keywords [region]\n    provides [heap, net]\n    libs [mem, a/b]\n    lower(f) { return f }\n}").unwrap();
        let c = &f.contract;
        assert_eq!(c.provides.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["heap", "net"]);
        assert_eq!(c.libs.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["mem", "a/b"], "libs dizinli yol alabilmeli");
        assert_eq!(c.libs[0].1, Span::new(4, 11), "libs öğesinin konumu kendi yeri olmalı");
        assert!(kontrat("contract r { libs [] lower(f) { return f } }").unwrap().contract.libs.is_empty());
        assert_eq!(kontrat("contract r { libs [a//b] lower(f) { return f } }").unwrap_err().code, "E0055");
    }

    #[test]
    fn profil_ayristirma() {
        let p = parse_profile("// yorum\nprofile web {\n    contracts [\n        region, types,\n    ]\n    forbid [net] // yorum\n}\n").unwrap();
        assert_eq!(p.name, "web");
        assert_eq!(p.name_span, Span::new(2, 9));
        assert_eq!(p.contracts.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["region", "types"]);
        assert_eq!(p.forbid, vec![("net".to_string(), Span::new(6, 13))]);
        let bos = parse_profile("profile a {}").unwrap();
        assert!(bos.contracts.is_empty() && bos.forbid.is_empty(), "boş profil geçerli");
        for kotu in [
            "",
            "contract a {}",
            "profile {}",
            "profile a",
            "profile a { exclude [x] }",
            "profile a { contracts x }",
            "profile a { contracts [a b] }",
            "profile a { contracts [a, a] }",
            "profile a { contracts [a] contracts [b] }",
            "profile a { contracts [\"x.erkin\"] }",
            "profile a {}\nprofile b {}",
            "profile a { # }",
        ] {
            let e = parse_profile(kotu).unwrap_err();
            assert_eq!(e.code, "E0075", "`{kotu}` E0075 olmalı: {}", e.message);
            assert!(e.span.is_some(), "`{kotu}`: sözdizimi hatası konumlu olmalı");
        }
    }
}
