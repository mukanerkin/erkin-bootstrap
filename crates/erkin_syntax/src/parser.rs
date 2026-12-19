//! Recursive-descent parser (core).
//!
//! The top level holds `@layer`, `static`, `fn` and declarations handed over to contracts.
//! Every word or punctuation the core does not recognise is rejected by name with `E0006`;
//! none is ignored. Type annotations, `.`, `[]`, `as`, `/`, `%` are read but given no
//! meaning: contracts give them meaning, and `lower` rejects whatever is left over.

use crate::ast::*;
use crate::diag::{self, Diagnostic};
use crate::lexer::{lex, Tok, Token};
use crate::span::Span;

/// Keywords; they cannot be used as names.
const KEYWORDS: [&str; 16] = [
    "fn", "let", "return", "if", "else", "label", "goto", "static", "raw", "clobbers", "as", "use", "pub", "const", "break", "continue",
];

/// The binary operator precedence ladder, from loosest to tightest: first the short-circuit `||`
/// and `&&`, then comparison (`CMP_LEVEL`; not chainable); the others are left-associative. Below
/// the tightest level comes `as`, and below it the unary operators and suffixes (`.name`, `[e]`, call).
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

/// The position of the comparison level in `LEVELS`.
const CMP_LEVEL: usize = 2;

/// The form delegation interface: hands the parsing of a word in the word table to a contract.
pub trait FormHost {
    /// The name of the contract that owns the word.
    fn owns(&self, word: &str) -> Option<String>;
    /// Called after the word is consumed; drives the remaining parsing with `cur`.
    ///
    /// Takes `&self`: with nested forms, `cur.parse_block()` re-enters the same host's `expand`
    /// **while this call is still running**. The host keeps its changing state in `Cell`/`RefCell`
    /// and never leaves a `RefCell` borrow open while calling `cur`; if it does, the result is
    /// not undefined behaviour but a panic with a name.
    fn expand(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic>;
    /// A top-level form: called after the word is consumed; the returned declaration goes
    /// into `Program.decls`. Default: no contract recognises the word.
    fn expand_decl(&self, word: &str, at: Span, _cur: &mut Cursor) -> Result<Decl, Diagnostic> {
        Err(diag::no_contract_for(word, at))
    }
}

/// A host that owns no word (core only).
pub struct NoForms;

impl FormHost for NoForms {
    fn owns(&self, _word: &str) -> Option<String> {
        None
    }

    fn expand(&self, word: &str, at: Span, _cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic> {
        Err(diag::no_contract_for(word, at))
    }
}

/// The cursor the parser opens to `FormHost::expand`: it reads what follows the word.
pub struct Cursor<'a, 'h> {
    p: &'a mut Parser<'h>,
}

impl Cursor<'_, '_> {
    pub fn parse_expr(&mut self) -> Result<Expr, Diagnostic> {
        self.p.expr()
    }

    /// `{ ... }`: inner forms are opened with the same host (nested expansion).
    pub fn parse_block(&mut self) -> Result<Vec<Stmt>, Diagnostic> {
        self.p.block()
    }

    pub fn parse_ident(&mut self) -> Result<(String, Span), Diagnostic> {
        self.p.name("a name")
    }

    pub fn expect_word(&mut self, w: &str) -> Result<(), Diagnostic> {
        if matches!(self.p.peek(), Tok::Ident(n) if n == w) {
            self.p.bump();
            Ok(())
        } else {
            Err(self.p.expected_here(&format!("`{w}`")))
        }
    }

    /// Expects a symbol: operators (`Op`), `=` and `{ } ( ) [ ] ,` (M4-3).
    pub fn expect_symbol(&mut self, s: &str) -> Result<(), Diagnostic> {
        if self.peek_symbol(s) {
            self.p.bump();
            Ok(())
        } else {
            Err(self.p.expected_here(&format!("`{s}`")))
        }
    }

    /// Without consuming: is the next token this symbol? Recognises the same set as `expect_symbol`.
    pub fn peek_symbol(&self, s: &str) -> bool {
        // `=` is not an operator but its own token (`Tok::Eq`); so are brackets and the comma.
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

    /// Skips line ends (for multi-line bodies, M4-3).
    pub fn skip_newlines(&mut self) {
        self.p.skip_newlines();
    }

    /// A type expression: `name` · `*T` · `[T; N]`.
    pub fn parse_type(&mut self) -> Result<TypeExpr, Diagnostic> {
        self.p.type_expr()
    }

    /// Without consuming: is the next token this word?
    pub fn peek_word(&self, w: &str) -> bool {
        matches!(self.p.peek(), Tok::Ident(n) if n == w)
    }

    /// Has this name been declared **so far** in the function being opened, as a parameter, a `let`
    /// or a `let name[N]`? `let`s returned from expansions count too.
    pub fn declared(&self, name: &str) -> bool {
        self.p.declared.iter().any(|d| d == name)
    }

    /// The location of the next token.
    pub fn span(&self) -> Span {
        self.p.span()
    }

    /// The source text from `start` up to the next token (a trailing `//` comment and surrounding
    /// blanks removed; line breaks inside become single spaces). Empty if `start` is not before it.
    pub fn text_since(&self, start: Span) -> String {
        let end = self.p.span();
        let mut out = String::new();
        let mut line = start.line;
        while line <= end.line {
            let Some(chars) = self.p.lines.get(line as usize - 1) else { break };
            let from = if line == start.line { start.col as usize - 1 } else { 0 };
            let to = if line == end.line { (end.col as usize - 1).min(chars.len()) } else { chars.len() };
            if from < to {
                out.extend(&chars[from..to]);
            }
            out.push(' ');
            line += 1;
        }
        // Drop a `//` comment that is not inside a string.
        let mut in_str = false;
        let cs: Vec<char> = out.chars().collect();
        let mut cut = cs.len();
        let mut k = 0;
        while k < cs.len() {
            match cs[k] {
                '"' => in_str = !in_str,
                '\\' if in_str => k += 1,
                '/' if !in_str && cs.get(k + 1) == Some(&'/') => {
                    cut = k;
                    break;
                }
                _ => {}
            }
            k += 1;
        }
        cs[..cut].iter().collect::<String>().trim().to_string()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// Application code: `meta.`/`base.`/`contract` are forbidden.
    App,
    /// A contract file.
    Contract,
}

struct Parser<'h> {
    toks: Vec<Token>,
    pos: usize,
    mode: Mode,
    /// The host that lives for the whole parse. It is a shared borrow: with nested expansion the
    /// same host is re-entered while `expand` is running (see `FormHost::expand`).
    host: &'h dyn FormHost,
    expansions: Vec<(Span, String)>,
    /// The names declared so far in the function being opened.
    declared: Vec<String>,
    /// Step 4.5: the library names of the file's `use` line (single-segment paths): `lib.name(..)` and `lib.Type` are
    /// qualified names (design §1.6) only when `lib` is one of them; any other `a.f(..)` stays outside the core.
    libs: Vec<String>,
    /// Source lines: the lexer drops comments; needed to see the empty part in `use a//b`.
    lines: Vec<Vec<char>>,
}

pub fn parse(src: &str) -> Result<Program, Diagnostic> {
    parse_with(src, &NoForms)
}

pub fn parse_with(src: &str, host: &dyn FormHost) -> Result<Program, Diagnostic> {
    parse_with_file(src, host, 0)
}

/// Like `parse_with`, but writes the file id `file` into every location (diagnostics included).
pub fn parse_with_file(src: &str, host: &dyn FormHost, file: u32) -> Result<Program, Diagnostic> {
    let mut p = Parser::new(src, host, Mode::App, file)?;
    p.program()
}

/// Parses a contract file: `@layer` lines and one complete `contract` declaration.
pub fn parse_contract(src: &str, host: &dyn FormHost) -> Result<ContractFile, Diagnostic> {
    let mut p = Parser::new(src, host, Mode::Contract, 0)?;
    p.contract_file()
}

/// B2: parses a profile file: `profile <name> { contracts [..]  forbid [..] }`. Line ends and
/// comments are free; lists may have a trailing comma. An unknown key, the same key twice, the
/// same name twice in a list, a second `profile` block and any malformed form are E0075.
pub fn parse_profile(src: &str) -> Result<ProfileFile, Diagnostic> {
    let toks = lex(src).map_err(|d| diag::profile_syntax(&d.message, d.span.unwrap_or(Span::new(1, 1))))?;
    let toks: Vec<Token> = toks.into_iter().filter(|t| t.tok != Tok::Newline).collect();
    let mut i = 0;
    let bad = |t: &Token, want: &str| diag::profile_syntax(&format!("expected {want}, found {}", diag::describe(&t.tok)), t.span);
    let ident = |t: &Token| match &t.tok {
        Tok::Ident(w) => Some(w.clone()),
        _ => None,
    };
    if ident(&toks[i]).as_deref() != Some("profile") {
        return Err(bad(&toks[i], "`profile`"));
    }
    i += 1;
    let Some(name) = ident(&toks[i]) else { return Err(bad(&toks[i], "a profile name")) };
    let name_span = toks[i].span;
    i += 1;
    if toks[i].tok != Tok::LBrace {
        return Err(bad(&toks[i], "`{`"));
    }
    i += 1;
    let mut prof = ProfileFile { name, name_span, contracts: Vec::new(), forbid: Vec::new(), target: None, layer: None, memory: None };
    let mut seen: Vec<String> = Vec::new();
    loop {
        let t = &toks[i];
        match &t.tok {
            Tok::RBrace => {
                i += 1;
                break;
            }
            Tok::Ident(key) if key == "target" || key == "layer" || key == "memory" => {
                if seen.contains(key) {
                    return Err(diag::profile_syntax(&format!("`{key}` written twice"), t.span));
                }
                seen.push(key.clone());
                i += 1;
                // A name; a target name may hold `-` (`x86_64-linux-elf`): words joined by `-`.
                let at = toks[i].span;
                let Some(mut value) = ident(&toks[i]) else { return Err(bad(&toks[i], &format!("a {key} name"))) };
                i += 1;
                while toks[i].tok == Tok::Op("-") && key == "target" {
                    let Some(w) = ident(&toks[i + 1]) else { return Err(bad(&toks[i + 1], "a target name")) };
                    value = format!("{value}-{w}");
                    i += 2;
                }
                let v = Some((value, at));
                match key.as_str() {
                    "target" => prof.target = v,
                    "layer" => prof.layer = v,
                    _ => prof.memory = v,
                }
            }
            Tok::Ident(key) if key == "contracts" || key == "forbid" || key == "rules" => {
                if seen.contains(key) {
                    return Err(diag::profile_syntax(&format!("`{key}` written twice"), t.span));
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
                                return Err(diag::profile_syntax(&format!("`{w}` twice in the `{key}` list"), t.span));
                            }
                            list.push((w.clone(), t.span));
                            i += 1;
                            match &toks[i].tok {
                                Tok::Comma => i += 1,
                                Tok::RBracket => {}
                                _ => return Err(bad(&toks[i], "`,` or `]`")),
                            }
                        }
                        _ => return Err(bad(t, "a name or `]`")),
                    }
                }
                if key == "rules" {
                    // The key exists, only the empty list is accepted until rule sets are defined.
                    if let Some((rule, sp)) = list.first() {
                        return Err(diag::profile_rules_not_empty(rule, *sp));
                    }
                } else if key == "contracts" {
                    prof.contracts = list;
                } else {
                    prof.forbid = list;
                }
            }
            Tok::Ident(key) => {
                return Err(diag::profile_syntax(&format!("unknown key `{key}` (keys: `contracts`, `forbid`, `target`, `layer`, `memory`, `rules`)"), t.span));
            }
            _ => return Err(bad(t, "a profile key (`contracts`, `forbid`, `target`, `layer`, `memory`, `rules`) or `}`")),
        }
    }
    if toks[i].tok != Tok::Eof {
        return Err(diag::profile_syntax("a file holds a single `profile` block", toks[i].span));
    }
    Ok(prof)
}

impl<'h> Parser<'h> {
    /// Every location (lexical errors included) carries the file id `file`.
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
        Ok(Parser { toks, pos: 0, mode, host, expansions: Vec::new(), declared: Vec::new(), libs: Vec::new(), lines })
    }

    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn peek_at(&self, n: usize) -> &Tok {
        // Eof is always last; looking past it returns Eof.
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

    /// `E0005` if it is not the expected token; for `Other`, punctuation that is not in the core.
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
            // `.` and `..` carry no meaning in the core; in a contract file too they are only
            // for `meta.`/`base.` and `expect_symbol("..")`.
            Tok::Op(o @ ("." | "..")) => diag::not_in_core_yet(o, self.span()),
            t => diag::expected(what, &diag::describe(t), self.span()),
        }
    }

    /// Always `E0005` (only punctuation outside the core gets `E0006`, by name).
    fn expected_here(&self, what: &str) -> Diagnostic {
        match self.peek() {
            Tok::Other(c) => diag::not_in_core_yet(&c.to_string(), self.span()),
            t => diag::expected(what, &diag::describe(t), self.span()),
        }
    }

    /// The name of the contract that owns a word in the word table.
    fn owner(&self, word: &str) -> Option<String> {
        self.host.owns(word)
    }

    /// A name in the word table cannot be a `let`/`fn`/`static` name.
    fn not_a_form(&self, name: &str, span: Span) -> Result<(), Diagnostic> {
        match self.owner(name) {
            Some(_) => Err(diag::duplicate_name(name, span)),
            None => Ok(()),
        }
    }

    /// A name that is not a keyword.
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
        let mut use_lists = Vec::new();
        let mut consts = Vec::new();
        // Location of the `use` line; `use` comes only after the layers and before the items.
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
                    let (name, _) = self.name("a layer name")?;
                    layers.push((name, span));
                    if !matches!(self.peek(), Tok::Newline | Tok::Eof) {
                        return Err(self.unexpected("end of line"));
                    }
                }
                Tok::Ident(w) if w == "use" => {
                    if seen_item || use_at.is_some() {
                        return Err(diag::use_misplaced(span));
                    }
                    self.bump();
                    use_at = Some(span);
                    (uses, use_lists) = self.use_list()?;
                    self.libs = uses.iter().filter(|(p, _)| !p.contains('/')).map(|(p, _)| p.clone()).collect();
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
                        _ => return Err(self.unexpected("`fn`, `static`, `const` or a declaration after `pub`")),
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
                _ => return Err(self.unexpected("`fn` or `@layer`")),
            }
        }
        Ok(Program {
            layers,
            statics,
            functions,
            decls,
            expansions: std::mem::take(&mut self.expansions),
            uses,
            use_lists,
            files: Vec::new(),
            consts,
        })
    }

    /// `[pub] const NAME = value` (`pub` consumed); the value is an integer (character literals
    /// included), `-integer` or a name, followed by a line end. A rule violation is E0072, at the name.
    fn const_def(&mut self, public: bool) -> Result<ConstDef, Diagnostic> {
        let span = self.bump().span; // `const`
        let (name, name_span) = self.name("a const name")?;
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
            Tok::Float(v) => {
                self.bump();
                ConstValue::Float(v, at)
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

    /// In a size position: an integer literal or a `const` name (resolved during merging).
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

    /// `use` consumed: `a, b/c` and a line end. Every syntax error is `E0055`.
    fn use_list(&mut self) -> Result<(Vec<(String, Span)>, Vec<UseList>), Diagnostic> {
        let mut out = Vec::new();
        let mut lists = Vec::new();
        loop {
            let (path, at) = self.use_path()?;
            // Step 4.5: `lib { a, b }` makes only those names of `lib` visible.
            if matches!(self.peek(), Tok::LBrace) {
                let open = self.span();
                self.bump();
                let mut names: Vec<(String, Span)> = Vec::new();
                loop {
                    match self.peek().clone() {
                        Tok::RBrace if names.is_empty() => return Err(diag::use_empty_list(&path, open)),
                        Tok::Ident(n) if !KEYWORDS.contains(&n.as_str()) => {
                            let span = self.span();
                            self.bump();
                            names.push((n, span));
                        }
                        t => return Err(diag::use_syntax(&diag::describe(&t), self.span())),
                    }
                    match self.peek().clone() {
                        Tok::Comma => {
                            self.bump();
                        }
                        Tok::RBrace => {
                            self.bump();
                            break;
                        }
                        t => return Err(diag::use_syntax(&diag::describe(&t), self.span())),
                    }
                }
                lists.push(UseList { module: path.clone(), names });
            }
            out.push((path, at));
            match self.peek().clone() {
                Tok::Comma => {
                    self.bump();
                }
                Tok::Newline | Tok::Eof => return Ok((out, lists)),
                t => return Err(diag::use_syntax(&diag::describe(&t), self.span())),
            }
        }
    }

    /// One `use` item: `name ('/' name)*`, without spaces. The location is the start of the first part.
    /// `..`, an empty part, a leading or trailing `/` are E0055.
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
            // Identifiers are ASCII; the column counts characters.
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

    /// Does a `//` (a comment the lexer dropped) start at location `s`?
    fn comment_at(&self, s: Span) -> bool {
        let Some(line) = self.lines.get(s.line as usize - 1) else { return false };
        let i = s.col as usize - 1;
        line.get(i) == Some(&'/') && line.get(i + 1) == Some(&'/')
    }

    /// A top-level contract word: parsing is handed to the owning contract's `expand_decl`.
    fn decl(&mut self, word: String) -> Result<Decl, Diagnostic> {
        let owner = self.owner(&word).expect("the caller checked the owner");
        let at = self.bump().span;
        self.expansions.push((at, owner));
        let host = self.host;
        let d = host.expand_decl(&word, at, &mut Cursor { p: self })?;
        if !matches!(self.peek(), Tok::Newline | Tok::Eof) {
            return Err(self.unexpected("end of line"));
        }
        Ok(d)
    }

    /// `@layer`s, then one complete `contract`; anything more or less is `E0005`.
    fn contract_file(&mut self) -> Result<ContractFile, Diagnostic> {
        let mut layers = Vec::new();
        loop {
            self.skip_newlines();
            if *self.peek() != Tok::At {
                break;
            }
            let span = self.bump().span;
            let (name, _) = self.name("a layer name")?;
            layers.push((name, span));
            if !matches!(self.peek(), Tok::Newline | Tok::Eof) {
                return Err(self.unexpected("end of line"));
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
            return Err(self.unexpected("end of file (a file holds a single `contract`)"));
        }
        Ok(ContractFile { layers, contract })
    }

    /// `contract name [extends name | extends "path"] { .. }`
    fn contract_def(&mut self) -> Result<ContractDef, Diagnostic> {
        let span = self.bump().span; // `contract`
        let (name, _) = self.name("a contract name")?;
        let mut extends = None;
        if matches!(self.peek(), Tok::Ident(w) if w == "extends") {
            self.bump();
            let at = self.span();
            let target = match self.peek().clone() {
                Tok::Str(b) => {
                    self.bump();
                    ExtendsTarget::Path(String::from_utf8_lossy(&b).into_owned())
                }
                _ => ExtendsTarget::Name(self.name("a contract name or \"path\"")?.0),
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
                _ => return Err(self.unexpected("`keywords`, `uses`, `provides`, `libs`, `parse`, `lower`, `program` or `fn`")),
            }
        }
        Ok(def)
    }

    /// `libs [a, b/c]`: a list of `use` paths (modules in directories).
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
        self.expect(Tok::RBracket, "`]` or `,`")?;
        Ok(out)
    }

    /// `[a, b]`: a list of names.
    /// `allow_core`: core keywords count as names too (the `keywords` list; the loader rejects
    /// them by name with E0043, not as an "unexpected token").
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
                    _ => out.push(self.name("a name")?),
                }
                if *self.peek() == Tok::Comma {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        self.expect(Tok::RBracket, "`]` or `,`")?;
        Ok(out)
    }

    /// `public`: there was a `pub` before it; `pub main` is `E0062`.
    fn function(&mut self, public: bool) -> Result<FnDef, Diagnostic> {
        let span = self.bump().span; // `fn`
        let (name, name_span) = self.name("a function name")?;
        self.not_a_form(&name, name_span)?;
        if public && name == "main" {
            return Err(diag::pub_main(name_span));
        }
        let mut f = self.function_rest(name, span)?;
        f.public = public;
        Ok(f)
    }

    /// The name has been read; `(a[: T], ..) [-> T] { body }`.
    fn function_rest(&mut self, name: String, span: Span) -> Result<FnDef, Diagnostic> {
        self.expect(Tok::LParen, "`(`")?;
        let mut params = Vec::new();
        let mut param_types = Vec::new();
        let mut param_spans = Vec::new();
        if *self.peek() != Tok::RParen {
            loop {
                let (param, at) = self.name("a parameter name")?;
                params.push(param);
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

    /// An optional `: T`.
    fn type_mark(&mut self) -> Result<Option<TypeExpr>, Diagnostic> {
        if *self.peek() != Tok::Op(":") {
            return Ok(None);
        }
        self.bump();
        Ok(Some(self.type_expr()?))
    }

    /// `T := name | *T | [T; N]` (N an integer literal).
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
                    None => return Err(self.unexpected("an array size (an integer or a `const` name)")),
                };
                self.expect(Tok::RBracket, "`]`")?;
                Ok(t)
            }
            Tok::Ident(w) if w == "fn" => {
                self.bump();
                if *self.peek() != Tok::LParen {
                    return Err(self.unexpected("`(`"));
                }
                self.bump();
                let mut params = Vec::new();
                while *self.peek() != Tok::RParen {
                    params.push(self.type_expr()?);
                    if *self.peek() == Tok::Comma {
                        self.bump();
                    } else if *self.peek() != Tok::RParen {
                        return Err(self.unexpected("`,` or `)`"));
                    }
                }
                self.bump();
                let ret = if *self.peek() == Tok::Op("->") {
                    self.bump();
                    Some(Box::new(self.type_expr()?))
                } else {
                    None
                };
                Ok(TypeExpr::Fn(params, ret, span))
            }
            Tok::Ident(_) => {
                let (name, _) = self.name("a type")?;
                // `lib.Type`: the dotted name is resolved by `sources`, like a qualified call.
                if *self.peek() == Tok::Op(".")
                    && self.libs.contains(&name)
                    && matches!(self.peek_at(1), Tok::Ident(m) if !KEYWORDS.contains(&m.as_str()))
                {
                    self.bump();
                    let (member, _) = self.name("a type")?;
                    return Ok(TypeExpr::Name(format!("{name}.{member}"), span));
                }
                Ok(TypeExpr::Name(name, span))
            }
            _ => Err(self.unexpected("a type")),
        }
    }

    /// `static name[size] [= [b0, ..]]` or `static name: T [= e | = [e, ..]]`: the size is an
    /// integer literal; zero and the initial value are checked during lowering.
    fn static_def(&mut self, public: bool) -> Result<StaticDef, Diagnostic> {
        let span = self.bump().span; // `static`
        let (name, name_span) = self.name("a static name")?;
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
        self.expect(Tok::LBracket, "`[` or `:`")?;
        let Some((size, size_const)) = self.size_or_const() else {
            return Err(self.unexpected("a size (an integer or a `const` name)"));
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

    /// Expects a line end or the end of the file (does not consume it).
    fn end_of_line(&self) -> Result<(), Diagnostic> {
        if matches!(self.peek(), Tok::Newline | Tok::Eof) {
            Ok(())
        } else {
            Err(self.unexpected("end of line"))
        }
    }

    /// `[b0, b1, ..]`: integer literals (an empty list is valid); may span several lines.
    fn byte_list(&mut self) -> Result<Vec<(u64, Span)>, Diagnostic> {
        self.expect(Tok::LBracket, "`[`")?;
        self.list_items(|p| {
            let at = p.span();
            match p.peek().clone() {
                Tok::Int(v) => {
                    p.bump();
                    Ok((v, at))
                }
                Tok::Float(_) => Err(diag::float_not_allowed("`raw` or a byte `static` initializer (they hold bytes)", at)),
                _ => Err(p.unexpected("a byte (an integer)")),
            }
        })
    }

    /// `[` consumed: `item, item, ..]` (`]` included). In the bracketed lists the core reads (B1.5),
    /// line ends after `[` and `,` and before `]` are skipped (the lexer already drops comments);
    /// a trailing comma is free. Outside a list a line end ends the statement.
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
        self.expect(Tok::RBracket, "`]` or `,`")?;
        Ok(out)
    }

    /// The initial value of a typed static: a `[e, ..]` list, otherwise a single expression.
    fn static_init_expr(&mut self) -> Result<StaticInit, Diagnostic> {
        if *self.peek() != Tok::LBracket {
            return Ok(StaticInit::Scalar(self.expr()?));
        }
        let at = self.bump().span; // `[`
        let items = self.list_items(|p| p.expr())?;
        Ok(StaticInit::List(items, at))
    }

    /// `{ statements }`: the closing `}` is consumed.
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
            // A statement ends with a line end or `}` (the `}` is not consumed).
            match self.peek() {
                Tok::Newline => {
                    self.bump();
                }
                Tok::RBrace => {}
                _ => return Err(self.unexpected("end of line or `}`")),
            }
        }
        Ok(body)
    }

    /// Reads one statement. If it is a word in the word table, parsing is handed to the host and
    /// the returned statements are inserted in place.
    fn statement_into(&mut self, out: &mut Vec<Stmt>) -> Result<(), Diagnostic> {
        if let Tok::Ident(w) = self.peek().clone() {
            if !KEYWORDS.contains(&w.as_str()) {
                if let Some(owner) = self.owner(&w) {
                    let at = self.bump().span;
                    self.expansions.push((at, owner));
                    // `host` is a shared borrow; while `expand` runs the same host may be
                    // re-entered through the `Cursor` (nested forms).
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

    /// Counts the `let`s (inner blocks included) in statements returned from an expansion as declared.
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

    /// `if expr { .. } [else { .. } | else if ..]`; `else` on the same line as the closing `}`.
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

    /// `raw [byte, ...] clobbers [register, ...]`
    fn raw_stmt(&mut self) -> Result<Stmt, Diagnostic> {
        let span = self.bump().span; // `raw`
        let bytes = self.byte_list()?;
        if !matches!(self.peek(), Tok::Ident(w) if w == "clobbers") {
            return Err(self.unexpected("`clobbers`"));
        }
        self.bump();
        self.expect(Tok::LBracket, "`[`")?;
        let clobbers = self.list_items(|p| p.name("a register name"))?;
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
                let (name, _) = self.name("a label name")?;
                Ok(if w == "label" { Stmt::Label { name, span } } else { Stmt::Goto { name, span } })
            }
            Tok::Ident(w) if w == "raw" => self.raw_stmt(),
            // B1.5: the core reads it, its meaning comes from a loop contract.
            Tok::Ident(w) if w == "break" || w == "continue" => {
                self.bump();
                Ok(if w == "break" { Stmt::Break(span) } else { Stmt::Continue(span) })
            }
            Tok::Ident(w) if w == "const" => Err(match self.mode {
                Mode::Contract => diag::const_in_contract(span),
                Mode::App => diag::const_not_top_level(span),
            }),
            // `static` only at the top level; in a body it is outside the core.
            Tok::Ident(w) if w == "static" => Err(diag::not_in_core_yet(&w, span)),
            Tok::Ident(w) if w == "use" => Err(diag::use_misplaced(span)),
            Tok::Ident(w) if w == "pub" => Err(self.unexpected("a statement")),
            Tok::Ident(w) if w == "fn" || w == "else" || w == "clobbers" => Err(self.unexpected("a statement")),
            Tok::Ident(w) => match self.peek_at(1).clone() {
                Tok::Eq => {
                    self.bump();
                    self.bump();
                    let value = self.expr()?;
                    Ok(Stmt::Assign { name: w, value, span })
                }
                Tok::LParen | Tok::LBracket | Tok::Op(_) | Tok::Newline | Tok::RBrace | Tok::Eof => self.expr_stmt(),
                Tok::Ident(a) if a == "as" => self.expr_stmt(),
                // Like `while x {`, `if c {`: the name looks not like an expression but like an
                // unknown statement word.
                // No contract owns the word: it may not have been added to the config.
                Tok::Other(_) => Err(diag::no_contract_for(&w, span)),
                _ => Err(diag::no_contract_for(&w, span)),
            },
            _ => self.expr_stmt(),
        }
    }

    /// `let name = e` · `let name: T [= e]` · `let name[N]`.
    fn let_stmt(&mut self) -> Result<Stmt, Diagnostic> {
        let span = self.bump().span; // `let`
        let (name, name_span) = self.name("a name")?;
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
            self.expect(Tok::Eq, "`=`, `:` or `[`")?;
            Some(self.expr()?)
        } else {
            None
        };
        self.declared.push(name.clone());
        Ok(Stmt::Let { name, ty, value, span })
    }

    /// An expression statement; if `=` follows, `Set` when the target is a `Field`/`Index`, `Assign` when it is a name.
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
            _ => Err(self.unexpected("end of line or `}` (only a name, a field or an index can be assigned)")),
        }
    }

    fn expr(&mut self) -> Result<Expr, Diagnostic> {
        self.binary(0)
    }

    /// Is this an operator of this level? If so returns the operator (does not consume it).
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
                // Comparisons do not chain: `a < b < c` is ambiguous.
                if self.level_op(CMP_LEVEL).is_some() {
                    return Err(self.unexpected("end of line or `)` (comparisons do not chain)"));
                }
                break;
            }
        }
        Ok(lhs)
    }

    /// `e as T`: looser than unary, tighter than `* / %`; left-associative, repeatable.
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
                let (name, ns) = self.name("a name (`&` takes a name or a field/index chain starting with a name)")?;
                // If `.f`/`[i]` follows `&name`, it is the address of the whole chain (M4-3).
                if matches!(self.peek(), Tok::Op(".") | Tok::LBracket) {
                    let place = self.suffixes(Expr::Name(name, ns), ns)?;
                    return Ok(Expr::AddrOfPlace { place: Box::new(place), span });
                }
                Ok(Expr::AddrOf(name, span))
            }
            _ => self.postfix(),
        }
    }

    /// A primary expression and its suffixes: `.name`, `[e]`.
    fn postfix(&mut self) -> Result<Expr, Diagnostic> {
        let span = self.span();
        let e = self.primary()?;
        self.suffixes(e, span)
    }

    /// Appends successive `.name` and `[e]` suffixes to `e`; `span` is the start of the chain.
    fn suffixes(&mut self, mut e: Expr, span: Span) -> Result<Expr, Diagnostic> {
        loop {
            match self.peek() {
                Tok::Op(".") => {
                    let dot = self.bump().span;
                    let (name, _) = self.name("a field name")?;
                    // `a.f(..)` is a method call, not a field: not in the core.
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

    /// `meta`/`base` has been read and a `.` follows: `meta.x(..)` / `base.x(..)`.
    fn qualified(&mut self, ns: String, span: Span) -> Result<Expr, Diagnostic> {
        if self.mode == Mode::App {
            return Err(diag::outside_contract(&format!("{ns}."), span));
        }
        self.bump(); // `.`
        // The name may also be a keyword (`meta.return`, `meta.let`).
        let name = match self.peek().clone() {
            Tok::Ident(n) => {
                self.bump();
                n
            }
            _ => return Err(self.unexpected("a meta function name")),
        };
        self.expect(Tok::LParen, "`(`")?;
        let args = self.args()?;
        Ok(Expr::QualCall { ns, name, args, span })
    }

    /// `(` consumed; reads the argument list, `)` included.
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
        self.expect(Tok::RParen, "`)` or `,`")?;
        Ok(args)
    }

    fn primary(&mut self) -> Result<Expr, Diagnostic> {
        let span = self.span();
        match self.peek().clone() {
            Tok::Int(v) => {
                self.bump();
                Ok(Expr::Int(v, span))
            }
            Tok::Float(v) => {
                self.bump();
                Ok(Expr::Float(v, span))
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
                let (name, _) = self.name("an expression")?;
                if *self.peek() == Tok::Op(".") && (name == "meta" || name == "base") {
                    return self.qualified(name, span);
                }
                // `lib.name(..)` with `lib` in the file's `use` line: a qualified call, carried as the dotted name
                // `lib.name` until `sources` resolves it to the bare name (a dotted name never reaches a contract).
                if *self.peek() == Tok::Op(".")
                    && self.libs.contains(&name)
                    && matches!(self.peek_at(1), Tok::Ident(m) if !KEYWORDS.contains(&m.as_str()))
                    && *self.peek_at(2) == Tok::LParen
                {
                    self.bump(); // `.`
                    let (member, _) = self.name("a name")?;
                    self.bump(); // `(`
                    let args = self.args()?;
                    return Ok(Expr::Call { name: format!("{name}.{member}"), args, span });
                }
                if *self.peek() != Tok::LParen {
                    return Ok(Expr::Name(name, span));
                }
                self.bump();
                let args = self.args()?;
                Ok(Expr::Call { name, args, span })
            }
            _ => Err(self.unexpected("an expression")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO: &str = "@metal\n\nfn main() {\n    let msg = \"héllo, wórld!\\n\"\n    syscall(1, 1, msg, len(\"héllo, wórld!\\n\"))   // write(stdout, ...)\n    return 0\n}\n";

    #[test]
    fn hello_world_parses() {
        let p = parse(HELLO).unwrap();
        assert_eq!(p.layers.len(), 1);
        assert_eq!(p.layers[0].0, "metal");
        assert_eq!(p.functions.len(), 1);
        let f = &p.functions[0];
        assert_eq!(f.name, "main");
        assert!(f.params.is_empty());
        assert_eq!(f.body.len(), 3, "there must be three statements");
        assert!(matches!(&f.body[0], Stmt::Let { name, value: Some(Expr::Str(b, _)), .. } if name == "msg" && b.len() == 16));
        match &f.body[1] {
            Stmt::Expr(Expr::Call { name, args, .. }) => {
                assert_eq!(name, "syscall");
                assert_eq!(args.len(), 4);
                assert!(matches!(&args[3], Expr::Call { name, args, .. } if name == "len" && args.len() == 1));
            }
            other => panic!("expected a syscall call: {other:?}"),
        }
        assert!(matches!(&f.body[2], Stmt::Return { value: Expr::Int(0, _), .. }));
    }

    #[test]
    fn function_with_parameters() {
        let p = parse("fn f(a, b) { return a }").unwrap();
        assert_eq!(p.functions[0].params, vec!["a".to_string(), "b".to_string()]);
        assert!(matches!(&p.functions[0].body[0], Stmt::Return { value: Expr::Name(n, _), .. } if n == "a"));
    }

    #[test]
    fn parameter_locations() {
        let p = parse("fn f(a, bc: u8) { return a }").unwrap();
        let f = &p.functions[0];
        assert_eq!(f.param_spans, vec![Span::new(1, 6), Span::new(1, 9)], "each parameter must carry the location of its own name");
        assert_eq!(f.param_spans.len(), f.params.len(), "param_spans must be as long as params");
    }

    #[test]
    fn assignment_and_empty_body() {
        let p = parse("fn main() {\n let x = 1\n x = 2\n}\nfn g() { }").unwrap();
        assert!(matches!(&p.functions[0].body[1], Stmt::Assign { name, value: Expr::Int(2, _), .. } if name == "x"));
        assert!(p.functions[1].body.is_empty());
    }

    #[test]
    fn two_functions_on_one_line() {
        let p = parse("fn f(a){return a} fn main(){return f(1)}").unwrap();
        assert_eq!(p.functions.len(), 2);
    }

    #[test]
    fn locations_are_correct() {
        let p = parse("@sys\nfn main() {\n  let x = 1\n}").unwrap();
        assert_eq!(p.layers[0].1, crate::span::Span::new(1, 1), "the layer location must be the `@`");
        assert!(matches!(&p.functions[0].body[0], Stmt::Let { span, .. } if span.line == 3 && span.col == 3));
    }

    #[test]
    fn missing_close_has_location() {
        let e = parse("fn main() {\n  return 0\n").unwrap_err();
        assert_eq!(e.code, "E0005");
        assert_eq!(e.span.map(|s| s.line), Some(3), "the error must point at the end of the file (line 3)");
    }

    #[test]
    fn while_needs_a_contract() {
        let e = parse("fn main() {\n while x { }\n}").unwrap_err();
        assert_eq!(e.code, "E0006");
        assert!(e.message.contains("while"), "the message must contain `while`: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2));
    }

    #[test]
    fn struct_needs_a_contract() {
        let e = parse("struct P { }").unwrap_err();
        assert_eq!(e.code, "E0006");
        assert!(e.message.contains("struct"));
    }

    #[test]
    fn division_is_read_bang_needs_a_contract() {
        // M4: `/` and `%` are read (their meaning comes from the `types` contract); `!` is still outside the core.
        assert_eq!(show(&ret("4 / 2")), "(Div 4 2)");
        assert!(parse("fn main() {\n x % 1\n}").is_ok());
        assert_eq!(parse("fn main() { return !1 }").unwrap_err().code, "E0006");
    }

    /// Extracts the expression from a single-statement body (`return <expr>`).
    fn ret(src: &str) -> Expr {
        let p = parse(&format!("fn main() {{ return {src} }}")).unwrap();
        match p.functions[0].body[0].clone() {
            Stmt::Return { value, .. } => value,
            other => panic!("expected return: {other:?}"),
        }
    }

    /// Dumps an expression to a short string, to compare structure while ignoring locations.
    fn show(e: &Expr) -> String {
        match e {
            Expr::Int(v, _) => v.to_string(),
            Expr::Float(v, _) => format!("f{v:#x}"),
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
            TypeExpr::Fn(ps, r, _) => format!("fn({}){}", ps.iter().map(show_ty).collect::<Vec<_>>().join(", "), r.as_ref().map(|r| format!(" -> {}", show_ty(r))).unwrap_or_default()),
        }
    }

    #[test]
    fn precedence_multiplication_before_addition() {
        assert_eq!(show(&ret("1 + 2 * 3")), "(Add 1 (Mul 2 3))");
        assert_eq!(show(&ret("1 * 2 + 3")), "(Add (Mul 1 2) 3)");
    }

    #[test]
    fn precedence_shift_and_and() {
        assert_eq!(show(&ret("a & b << 1")), "(And a (Shl b 1))");
        assert_eq!(show(&ret("a | b ^ c & d")), "(Or a (Xor b (And c d)))");
        assert_eq!(show(&ret("a << 1 + 2")), "(Shl a (Add 1 2))");
    }

    #[test]
    fn left_associativity_and_parentheses() {
        assert_eq!(show(&ret("a - b - c")), "(Sub (Sub a b) c)");
        assert_eq!(show(&ret("a - (b - c)")), "(Sub a (Sub b c))");
        assert_eq!(show(&ret("a + b < c * 2")), "(Lt (Add a b) (Mul c 2))");
    }

    #[test]
    fn comparisons_do_not_chain() {
        assert_eq!(parse("fn main() { return a < b < c }").unwrap_err().code, "E0005");
        assert_eq!(parse("fn main() { return a == b != c }").unwrap_err().code, "E0005");
        assert_eq!(show(&ret("(a < b) == c")), "(Eq (Lt a b) c)");
    }

    #[test]
    fn unary_minus_and_not() {
        assert_eq!(show(&ret("-~x")), "(Neg (Not x))");
        assert_eq!(show(&ret("-x * 2")), "(Mul (Neg x) 2)");
    }

    #[test]
    fn logical_precedence() {
        assert_eq!(show(&ret("a || b && c < d")), "(LogOr a (LogAnd b (Lt c d)))");
        assert_eq!(show(&ret("a < b && c < d")), "(LogAnd (Lt a b) (Lt c d))", "comparison binds tighter than `&&`");
        assert_eq!(show(&ret("a && b || c")), "(LogOr (LogAnd a b) c)");
        assert_eq!(show(&ret("a | b && c")), "(LogAnd (Or a b) c)", "bitwise-or binds tighter than `&&`");
        assert_eq!(parse("fn main() { return a < b < c }").unwrap_err().code, "E0005", "comparisons still do not chain");
    }

    #[test]
    fn logical_left_associativity() {
        assert_eq!(show(&ret("a && b && c")), "(LogAnd (LogAnd a b) c)");
        assert_eq!(show(&ret("a || b || c")), "(LogOr (LogOr a b) c)");
        assert_eq!(show(&ret("a&&b")), "(LogAnd a b)", "`&&` without a space is logical");
        assert_eq!(show(&ret("a & &b")), "(And a &b)", "`& &` with a space is bitwise-and and address-of");
    }

    #[test]
    fn address_of() {
        assert!(matches!(ret("&x"), Expr::AddrOf(n, _) if n == "x"));
        assert_eq!(show(&ret("a & &b")), "(And a &b)");
        assert_eq!(parse("fn main() { return &1 }").unwrap_err().code, "E0005");
    }

    #[test]
    fn expression_statement_starts_with_an_operator() {
        let p = parse("fn main() {\n x + 1\n}").unwrap();
        assert!(matches!(&p.functions[0].body[0], Stmt::Expr(Expr::Binary { op: BinOp::Add, .. })));
    }

    #[test]
    fn if_else_if_else() {
        let p = parse("fn main() {\n if a { x = 1 } else if b { x = 2 } else { x = 3 }\n}").unwrap();
        let Stmt::If { cond, then, els, .. } = &p.functions[0].body[0] else { panic!("expected if") };
        assert_eq!(show(cond), "a");
        assert_eq!(then.len(), 1);
        let els = els.as_ref().expect("there must be an else");
        assert_eq!(els.len(), 1);
        let Stmt::If { els: inner, then: t2, .. } = &els[0] else { panic!("expected else if") };
        assert_eq!(t2.len(), 1);
        assert_eq!(inner.as_ref().expect("there must be a final else").len(), 1);
    }

    #[test]
    fn if_without_else_and_multi_line() {
        let p = parse("fn main() {\n if a < 1 {\n  return 1\n }\n return 0\n}").unwrap();
        assert!(matches!(&p.functions[0].body[0], Stmt::If { els: None, .. }));
        assert_eq!(p.functions[0].body.len(), 2);
    }

    #[test]
    fn else_must_be_on_the_same_line() {
        assert_eq!(parse("fn main() {\n if a { }\n else { }\n}").unwrap_err().code, "E0005");
    }

    #[test]
    fn label_goto() {
        let p = parse("fn main() {\nlabel top\ngoto top\n}").unwrap();
        assert!(matches!(&p.functions[0].body[0], Stmt::Label { name, .. } if name == "top"));
        assert!(matches!(&p.functions[0].body[1], Stmt::Goto { name, .. } if name == "top"));
    }

    #[test]
    fn static_at_top_level() {
        let p = parse("static buf[256]\nfn main(){}").unwrap();
        assert_eq!(p.statics.len(), 1);
        assert_eq!((p.statics[0].name.as_str(), p.statics[0].size), ("buf", Some(256)));
        assert_eq!(p.statics[0].span, crate::span::Span::new(1, 1));
    }

    #[test]
    fn static_malformed_forms() {
        assert_eq!(parse("static buf\nfn main(){}").unwrap_err().code, "E0005");
        // B1.5: a name in the size position is a `const` name; merging resolves it (or gives E0039).
        assert!(parse("static buf[x]\nfn main(){}").is_ok());
        assert_eq!(parse("static buf[\"a\"]\nfn main(){}").unwrap_err().code, "E0005");
        assert_eq!(parse("static let[4]\nfn main(){}").unwrap_err().code, "E0005");
    }

    #[test]
    fn static_in_body_is_rejected() {
        assert_eq!(parse("fn main() {\n static buf[4]\n}").unwrap_err().code, "E0006");
    }

    #[test]
    fn raw_requires_clobbers() {
        let e = parse("fn main() { raw [0x90] }").unwrap_err();
        assert_eq!(e.code, "E0005");
        assert!(e.message.contains("clobbers"), "the message must contain `clobbers`: {}", e.message);
    }

    #[test]
    fn raw_is_parsed() {
        let p = parse("fn main() { raw [0x0f, 0x31] clobbers [rax, rdx] }").unwrap();
        let Stmt::Raw { bytes, clobbers, .. } = &p.functions[0].body[0] else { panic!("expected raw") };
        assert_eq!(bytes.iter().map(|b| b.0).collect::<Vec<_>>(), vec![15, 49]);
        assert_eq!(clobbers.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), vec!["rax", "rdx"]);
    }

    #[test]
    fn raw_with_empty_clobbers_and_large_byte_is_parsed() {
        // The range check (E0037) happens during lowering; the parser accepts 300.
        let p = parse("fn main() { raw [300] clobbers [] }").unwrap();
        let Stmt::Raw { bytes, clobbers, .. } = &p.functions[0].body[0] else { panic!("expected raw") };
        assert_eq!(bytes[0].0, 300);
        assert!(clobbers.is_empty());
    }

    #[test]
    fn new_keywords_cannot_be_names() {
        for kw in ["if", "else", "label", "goto", "static", "raw", "clobbers"] {
            assert_eq!(parse(&format!("fn {kw}() {{ }}")).unwrap_err().code, "E0005", "{kw} cannot be a name");
        }
    }

    #[test]
    fn top_level_expression_is_rejected() {
        assert_eq!(parse("let x = 1").unwrap_err().code, "E0006");
        assert_eq!(parse("42").unwrap_err().code, "E0005");
    }

    #[test]
    fn two_statements_on_one_line_are_rejected() {
        let e = parse("fn main() { f(1) return 0 }").unwrap_err();
        assert_eq!(e.code, "E0005", "statements must end with a line end or `}}`");
    }

    #[test]
    fn missing_expression_and_unclosed_call() {
        assert_eq!(parse("fn main() { let x = }").unwrap_err().code, "E0005");
        assert_eq!(parse("fn main() { f(1, }").unwrap_err().code, "E0005");
        assert_eq!(parse("fn main() { f(1 }").unwrap_err().code, "E0005");
    }

    #[test]
    fn keyword_cannot_be_a_name() {
        assert_eq!(parse("fn return() { }").unwrap_err().code, "E0005");
        assert_eq!(parse("fn main() { let let = 1 }").unwrap_err().code, "E0005");
        assert_eq!(parse("fn main() { return return }").unwrap_err().code, "E0005");
    }

    #[test]
    fn layer_line_errors() {
        assert_eq!(parse("@\nfn main() { }").unwrap_err().code, "E0005");
        assert_eq!(parse("@metal fn main() { }").unwrap_err().code, "E0005");
    }

    #[test]
    fn lexer_error_passes_through() {
        assert_eq!(parse("fn main() { return \"abc }").unwrap_err().code, "E0002");
    }

    // ---- B1.5 task 1: multi-line lists, const, break/continue ----

    #[test]
    fn multi_line_static_list() {
        let p = parse("static t[4] = [\n    1,\n    2, // comment\n\n    3,\n]\nfn main() { }").unwrap();
        assert_eq!(p.statics[0].init.as_ref().unwrap().iter().map(|b| b.0).collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(p.statics[0].init.as_ref().unwrap()[1].1, Span::new(3, 5), "item locations are kept");
        let p = parse("static s: [u8; 3] = [\n    'a',\n    0x62, 99,\n]\nfn main() { }").unwrap();
        let Some(StaticInit::List(v, _)) = &p.statics[0].init_expr else { panic!("expected a list") };
        assert_eq!(v.iter().map(show).collect::<Vec<_>>(), vec!["97", "98", "99"], "a typed list may span lines and have a trailing comma");
        let p = parse("static e[2] = [\n]\nfn main() { }").unwrap();
        assert!(p.statics[0].init.as_ref().unwrap().is_empty(), "an empty list with a line end");
        assert_eq!(parse("static t[2] = [1,,2]\nfn main() { }").unwrap_err().code, "E0005", "two commas are still an error");
        assert_eq!(parse("static t[2] = [,]\nfn main() { }").unwrap_err().code, "E0005", "a lone comma is still an error");
    }

    #[test]
    fn multi_line_raw() {
        let p = parse("fn main() {\n raw [\n  0x0f,\n  0x31, // rdtsc\n ] clobbers [\n  rax,\n  rdx,\n ]\n return 0\n}").unwrap();
        let Stmt::Raw { bytes, clobbers, .. } = &p.functions[0].body[0] else { panic!("expected raw") };
        assert_eq!(bytes.iter().map(|b| b.0).collect::<Vec<_>>(), vec![15, 49]);
        assert_eq!(clobbers.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), vec!["rax", "rdx"]);
        assert_eq!(p.functions[0].body.len(), 2, "the statement after raw stays separate");
    }

    #[test]
    fn line_end_outside_a_list() {
        // Outside a list a line end ends the statement: `+ 2` starts a new statement and, since `+`
        // cannot start an expression, it is E0005 as today.
        let e = parse("fn main() {\n let x = 1\n + 2\n}").unwrap_err();
        assert_eq!((e.code, e.span), ("E0005", Some(Span::new(3, 2))), "a line end ends the statement");
        let p = parse("fn main() {\n let x = 1\n - 2\n}").unwrap();
        assert_eq!(p.functions[0].body.len(), 2, "`- 2` is a separate expression statement");
        assert_eq!(parse("fn main() {\n f(1,\n 2)\n}").unwrap_err().code, "E0005", "call arguments do not span lines");
        assert_eq!(parse("static t[4] = [1]\n= 2\nfn main() { }").unwrap_err().code, "E0005");
        assert_eq!(parse("fn main() { raw [0x90]\n clobbers [] }").unwrap_err().code, "E0005", "`clobbers` on the same line");
    }

    #[test]
    fn const_is_read() {
        let p = parse("const W = 64\npub const C = 'a'\nconst N = -5\nconst B = W\nfn main() { return W }").unwrap();
        let v: Vec<(&str, bool, &ConstValue)> = p.consts.iter().map(|c| (c.name.as_str(), c.public, &c.value)).collect();
        assert_eq!(v.len(), 4);
        assert!(matches!(v[0], ("W", false, ConstValue::Int(64, s)) if *s == Span::new(1, 11)));
        assert!(matches!(v[1], ("C", true, ConstValue::Int(97, _))));
        assert!(matches!(v[2], ("N", false, ConstValue::Neg(5, _))));
        assert!(matches!(v[3], ("B", false, ConstValue::Name(n, _)) if n == "W"));
        assert_eq!(p.consts[1].span, Span::new(2, 5), "the location of `pub const` is the `const` word");
    }

    #[test]
    fn const_value_rule() {
        for src in ["const X = 1 + 2", "const X = (1)", "const X = \"a\"", "const X =", "const X = - Y", "const X = f(1)"] {
            let e = parse(&format!("{src}\nfn main() {{ }}")).unwrap_err();
            assert_eq!(e.code, "E0072", "`{src}` must give E0072: {}", e.message);
            assert_eq!(e.span, Some(Span::new(1, 7)), "located at the const name");
        }
        let e = parse("fn main() {\n const X = 1\n}").unwrap_err();
        assert_eq!((e.code, e.span), ("E0072", Some(Span::new(2, 2))), "const inside fn is E0072");
        assert_eq!(parse("const fn = 1\nfn main() { }").unwrap_err().code, "E0005", "a keyword cannot be a name");
        let e = contract_file("const X = 1\ncontract a { }").unwrap_err();
        assert_eq!((e.code, e.span), ("E0072", Some(Span::new(1, 1))), "const in a contract file is E0072");
        let e = contract_file("contract a {\n const X = 1\n}").unwrap_err();
        assert_eq!((e.code, e.span), ("E0072", Some(Span::new(2, 2))), "const in a contract body is E0072");
        let e = contract_file("contract a {\n lower(f) {\n  const X = 1\n }\n}").unwrap_err();
        assert_eq!(e.code, "E0072", "const in a hook body is E0072");
    }

    #[test]
    fn const_name_in_size() {
        let p = parse("static b[N]\nstatic t[M] = [1, 2]\nstatic a: [u8; K]\nfn main() { }").unwrap();
        assert!(matches!(&p.statics[0].size_const, Some((n, s)) if n == "N" && *s == Span::new(1, 10)));
        assert!(matches!(&p.statics[1].size_const, Some((n, _)) if n == "M"));
        assert!(matches!(&p.statics[2].ty, Some(TypeExpr::ArrayConst(_, n, _)) if n == "K"));
    }

    #[test]
    fn break_continue_are_read() {
        let p = parse("fn main() {\n break\n if a { continue }\n}").unwrap();
        assert_eq!(p.functions[0].body[0], Stmt::Break(Span::new(2, 2)));
        let Stmt::If { then, .. } = &p.functions[0].body[1] else { panic!("expected if") };
        assert_eq!(then[0], Stmt::Continue(Span::new(3, 9)));
        assert_eq!(first_err("break 1").code, "E0005", "a line end after break");
        for kw in ["break", "continue", "const"] {
            assert_eq!(parse(&format!("fn {kw}() {{ }}")).unwrap_err().code, "E0005", "{kw} cannot be a name");
        }
    }

    // ---- M3 task 1: dot operators and contract files ----

    const FOR_CONTRACT: &str = "@metal\n\ncontract for {\n    keywords [for]\n    uses [while]\n\n    parse(cur) {\n        let i = meta.parse_ident(cur)\n        meta.expect_word(cur, \"in\")\n        return i\n    }\n\n    lower(form) {\n        return form\n    }\n    fn helper(x) { return x }\n}\n";

    fn contract_file(src: &str) -> Result<ContractFile, Diagnostic> {
        parse_contract(src, &NoForms)
    }

    #[test]
    fn meta_is_rejected_in_applications() {
        let e = parse("fn main() { meta.int(1) }").unwrap_err();
        assert_eq!(e.code, "E0040");
        assert_eq!(parse("fn main() { base.lower(1) }").unwrap_err().code, "E0040");
    }

    #[test]
    fn dot_is_a_field_in_applications() {
        // M4: `a.b` is now a `Field`; a leading `.` is still outside the core.
        assert_eq!(show(&ret("a.b")), "a.b");
        assert_eq!(parse("fn main() { return .x }").unwrap_err().code, "E0006");
    }

    #[test]
    fn contract_is_rejected_in_applications() {
        assert_eq!(parse("contract x { }").unwrap_err().code, "E0040");
    }

    #[test]
    fn contract_full_form() {
        let f = contract_file(FOR_CONTRACT).unwrap();
        assert_eq!(f.layers.len(), 1);
        let c = &f.contract;
        assert_eq!(c.name, "for");
        assert!(c.extends.is_none());
        assert_eq!(c.keywords.iter().map(|k| k.0.as_str()).collect::<Vec<_>>(), vec!["for"]);
        assert_eq!(c.uses.iter().map(|k| k.0.as_str()).collect::<Vec<_>>(), vec!["while"]);
        let p = c.parse_hook.as_ref().expect("there must be a parse hook");
        assert_eq!((p.name.as_str(), p.params.len()), ("parse", 1));
        let l = c.lower_hook.as_ref().expect("there must be a lower hook");
        assert_eq!((l.name.as_str(), l.params.clone()), ("lower", vec!["form".to_string()]));
        assert_eq!(c.helpers.len(), 1);
        assert_eq!(c.helpers[0].name, "helper");
        assert!(matches!(&p.body[0], Stmt::Let { value: Some(Expr::QualCall { ns, name, .. }), .. } if ns == "meta" && name == "parse_ident"));
    }

    #[test]
    fn contract_extends_name_and_path() {
        let f = contract_file("contract a extends while { }").unwrap();
        assert!(matches!(&f.contract.extends, Some((ExtendsTarget::Name(n), _)) if n == "while"));
        let f = contract_file("contract a extends \"v/x.erkin\" { }").unwrap();
        assert!(matches!(&f.contract.extends, Some((ExtendsTarget::Path(p), _)) if p == "v/x.erkin"));
    }

    #[test]
    fn contract_body_order_is_free() {
        let f = contract_file("contract a {\n fn h() { }\n lower(f) { }\n uses [b]\n keywords [a]\n}").unwrap();
        assert!(f.contract.lower_hook.is_some() && f.contract.parse_hook.is_none());
        assert_eq!(f.contract.helpers.len(), 1);
    }

    #[test]
    fn contract_meta_return_keyword() {
        let f = contract_file("contract a {\n lower(f) {\n  return meta.return(meta.int(0))\n }\n}").unwrap();
        let l = f.contract.lower_hook.unwrap();
        let Stmt::Return { value: Expr::QualCall { ns, name, args, .. }, .. } = &l.body[0] else {
            panic!("expected a qualified call: {:?}", l.body[0])
        };
        assert_eq!((ns.as_str(), name.as_str(), args.len()), ("meta", "return", 1));
        assert!(matches!(&args[0], Expr::QualCall { name, .. } if name == "int"));
    }

    #[test]
    fn contract_base_call() {
        let f = contract_file("contract a extends b {\n lower(f) {\n  return base.lower(f)\n }\n}").unwrap();
        let l = f.contract.lower_hook.unwrap();
        assert!(matches!(&l.body[0], Stmt::Return { value: Expr::QualCall { ns, name, .. }, .. } if ns == "base" && name == "lower"));
    }

    #[test]
    fn contract_two_lowers() {
        assert_eq!(contract_file("contract a {\n lower(f) { }\n lower(g) { }\n}").unwrap_err().code, "E0008");
        assert_eq!(contract_file("contract a {\n parse(f) { }\n parse(g) { }\n}").unwrap_err().code, "E0008");
    }

    #[test]
    fn contract_hook_with_two_parameters() {
        assert_eq!(contract_file("contract a {\n lower(a, b) { }\n}").unwrap_err().code, "E0009");
        assert_eq!(contract_file("contract a {\n parse() { }\n}").unwrap_err().code, "E0009");
    }

    #[test]
    fn two_contracts_in_a_contract_file() {
        assert_eq!(contract_file("contract a { }\ncontract b { }").unwrap_err().code, "E0005");
    }

    #[test]
    fn contract_file_without_contract_or_with_extra() {
        assert_eq!(contract_file("@metal\n").unwrap_err().code, "E0005");
        assert_eq!(contract_file("contract a { }\nfn f() { }").unwrap_err().code, "E0005");
        assert_eq!(contract_file("contract a { 42 }").unwrap_err().code, "E0005");
    }

    #[test]
    fn contract_foreign_qualifier() {
        let e = contract_file("contract a {\n lower(f) {\n  foo.bar(1)\n }\n}").unwrap_err();
        assert_eq!(e.code, "E0006");
    }

    // ---- M3 task 2: delegation, Cursor, declared ----

    /// Fake host: `while c { B }` → `if c { B }`; `probe x` records `declared(x)`;
    /// `mk` returns `let i = 0`; `mkif` returns `if 1 { let k = 0 }`;
    /// `rng` reads an `a..b` range.
    #[derive(Default)]
    struct FakeHost {
        probe: std::cell::RefCell<Vec<bool>>,
    }

    impl FormHost for FakeHost {
        fn owns(&self, word: &str) -> Option<String> {
            ["while", "probe", "mk", "mkif", "rng", "fixed", "set"].contains(&word).then(|| word.to_string())
        }

        /// `fixed name: T e` → `Form::List([Name, Type, Expr])`.
        fn expand_decl(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Decl, Diagnostic> {
            let (n, ns) = cur.parse_ident()?;
            cur.expect_symbol(":")?;
            let t = cur.parse_type()?;
            let e = cur.parse_expr()?;
            let form = Form::List(vec![Form::Name(n, ns), Form::Type(t), Form::Expr(e)], at);
            Ok(Decl { keyword: word.to_string(), contract: "fixed_set".to_string(), form, public: false, span: at })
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
                "set" => {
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
    fn unowned_while_has_a_hint() {
        let e = parse("fn main() {\n while 1 { }\n}").unwrap_err();
        assert_eq!(e.code, "E0006");
        assert!(e.message.contains("contracts"), "the hint must name `contracts`: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2));
    }

    #[test]
    fn delegation_expands_in_place() {
        let p = parse_with("fn main() {\n let a = 1\n while a { a = 2 }\n return a\n}", &mut FakeHost::default()).unwrap();
        let b = &p.functions[0].body;
        assert_eq!(b.len(), 3, "must keep the let, if, return order: {b:?}");
        assert!(matches!(&b[0], Stmt::Let { .. }));
        let Stmt::If { cond, then, .. } = &b[1] else { panic!("expected if: {:?}", b[1]) };
        assert_eq!(show(cond), "a");
        assert!(matches!(&then[0], Stmt::Assign { name, .. } if name == "a"));
        assert!(matches!(&b[2], Stmt::Return { .. }));
    }

    #[test]
    fn nested_delegation() {
        let p = parse_with("fn main() {\n while a {\n  while b { return 1 }\n }\n}", &mut FakeHost::default()).unwrap();
        let Stmt::If { then, .. } = &p.functions[0].body[0] else { panic!("expected the outer if") };
        let Stmt::If { cond, then: inner_body, .. } = &then[0] else { panic!("expected the inner if: {:?}", then[0]) };
        assert_eq!(show(cond), "b");
        assert!(matches!(&inner_body[0], Stmt::Return { .. }));
        assert_eq!(p.expansions.len(), 2, "two expansions must be recorded");
    }

    #[test]
    fn expansions_are_recorded() {
        let p = parse_with("fn main() {\n return 0\n}\nfn g() {\n  while 1 { }\n}", &mut FakeHost::default()).unwrap();
        assert_eq!(p.expansions, vec![(Span::new(5, 3), "while".to_string())]);
    }

    #[test]
    fn declared_parameter_and_let() {
        let mut h = FakeHost::default();
        parse_with("fn f(x) {\n probe x\n probe y\n let y = 1\n probe y\n}", &mut h).unwrap();
        assert_eq!(*h.probe.borrow(), vec![true, false, true], "x is a parameter, y must be declared after the `let`");
    }

    #[test]
    fn declared_resets_in_another_function() {
        let mut h = FakeHost::default();
        parse_with("fn f() {\n let y = 1\n}\nfn g() {\n probe y\n}", &mut h).unwrap();
        assert_eq!(*h.probe.borrow(), vec![false], "declarations belong to the function");
    }

    #[test]
    fn declared_let_returned_from_expansion() {
        let mut h = FakeHost::default();
        parse_with("fn main() {\n probe i\n mk\n probe i\n probe k\n mkif\n probe k\n}", &mut h).unwrap();
        assert_eq!(*h.probe.borrow(), vec![false, true, false, true], "lets returned from an expansion (those in an if body included) must be visible");
    }

    #[test]
    fn word_table_name_cannot_be_a_let() {
        let e = parse_with("fn main() {\n let while = 1\n}", &mut FakeHost::default()).unwrap_err();
        assert_eq!(e.code, "E0008");
        assert_eq!(parse_with("fn while() { }", &mut FakeHost::default()).unwrap_err().code, "E0008");
        assert_eq!(parse_with("static while[4]\nfn main() { }", &mut FakeHost::default()).unwrap_err().code, "E0008");
        // If the host does not own it, `while` is an ordinary name.
        assert!(parse("fn main() {\n let while = 1\n}").is_ok());
    }

    #[test]
    fn expect_symbol_two_dots() {
        parse_with("fn main() {\n rng 0..10\n}", &mut FakeHost::default()).unwrap();
        let e = parse_with("fn main() {\n rng 0 10\n}", &mut FakeHost::default()).unwrap_err();
        assert_eq!(e.code, "E0005");
        assert!(e.message.contains(".."), "the message must contain `..`: {}", e.message);
    }

    #[test]
    fn expect_symbol_equals() {
        let p = parse_with("fn main() {\n set x = 5\n}", &mut FakeHost::default()).unwrap();
        assert!(
            matches!(&p.functions[0].body[0], Stmt::Let { name, value: Some(Expr::Int(5, _)), .. } if name == "x"),
            "the `=` symbol must be readable with expect_symbol"
        );
    }

    /// A combined check of the `cur` methods: expect_word, peek_word, span.
    struct WordHost;

    impl FormHost for WordHost {
        fn owns(&self, w: &str) -> Option<String> {
            (w == "for").then(|| "for".to_string())
        }

        fn expand(&self, _w: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic> {
            cur.parse_ident()?;
            assert_eq!(cur.span(), Span::new(2, 8), "span must point at the next token");
            assert!(!cur.peek_word("zzz"), "peek_word must not consume and must return false for a wrong word");
            cur.expect_word("in")?;
            cur.parse_expr()?;
            Ok(vec![Stmt::Expr(Expr::Int(7, at))])
        }
    }

    #[test]
    fn cursor_word_methods() {
        let p = parse_with("fn main() {\n for i in 3\n}", &mut WordHost).unwrap();
        assert!(matches!(&p.functions[0].body[0], Stmt::Expr(Expr::Int(7, _))));
        assert_eq!(parse_with("fn main() {\n for i out 3\n}", &mut WordHost).unwrap_err().code, "E0005");
    }

    #[test]
    fn delegation_in_a_contract_file() {
        // `uses [while]`: in a contract body `while` is opened with the host.
        let f = parse_contract("contract a {\n lower(f) {\n  while 1 { return 0 }\n }\n}", &mut FakeHost::default()).unwrap();
        let l = f.contract.lower_hook.unwrap();
        assert!(matches!(&l.body[0], Stmt::If { .. }), "while must have been expanded: {:?}", l.body);
    }


    // ---- M4 task 1: type annotations and new forms ----

    /// The first statement of the `main` body.
    fn first_stmt(src: &str) -> Stmt {
        let p = parse(&format!("fn main() {{\n {src}\n}}")).unwrap();
        p.functions[0].body[0].clone()
    }

    fn first_err(src: &str) -> Diagnostic {
        parse(&format!("fn main() {{\n {src}\n}}")).unwrap_err()
    }

    #[test]
    fn typed_let() {
        let Stmt::Let { name, ty, value, .. } = first_stmt("let x: u32 = 5") else { panic!("expected let") };
        assert_eq!(name, "x");
        assert!(matches!(ty, Some(TypeExpr::Name(n, s)) if n == "u32" && s == Span::new(2, 9)), "the type must be u32, located at 2:9");
        assert!(matches!(value, Some(Expr::Int(5, _))));
        // An untyped let is as before.
        assert!(matches!(first_stmt("let y = 1"), Stmt::Let { ty: None, value: Some(_), .. }));
    }

    #[test]
    fn typed_let_without_value() {
        let Stmt::Let { ty, value, .. } = first_stmt("let h: Header") else { panic!("expected let") };
        assert!(matches!(ty, Some(TypeExpr::Name(n, _)) if n == "Header"));
        assert!(value.is_none(), "the value of a let without a value must be None");
        assert_eq!(first_err("let h").code, "E0005", "neither a type nor a value: E0005");
    }

    #[test]
    fn let_buffer() {
        let Stmt::LetBuf { name, size, size_const: None, span } = first_stmt("let b[16]") else { panic!("expected LetBuf") };
        assert_eq!((name.as_str(), size, span), ("b", 16, Span::new(2, 2)));
        assert_eq!(first_err("let b[\"a\"]").code, "E0039", "the size must be an integer literal or a name");
        assert!(matches!(first_stmt("let b[N]"), Stmt::LetBuf { size_const: Some((n, s)), .. } if n == "N" && s == Span::new(2, 8)), "a name is a `const` size name");
        assert_eq!(first_err("let b[0]").code, "E0039", "the size cannot be zero");
        let mut h = FakeHost::default();
        parse_with("fn main() {\n let b[8]\n probe b\n}", &mut h).unwrap();
        assert_eq!(*h.probe.borrow(), vec![true], "a buffer name must count as declared");
    }

    #[test]
    fn type_expressions() {
        for (src, expected) in [("*u8", "*u8"), ("[u32; 64]", "[u32; 64]"), ("*[u8; 4]", "*[u8; 4]"), ("**P", "**P")] {
            let Stmt::Let { ty: Some(t), .. } = first_stmt(&format!("let x: {src}")) else { panic!("expected a typed let: {src}") };
            assert_eq!(show_ty(&t), expected);
        }
        assert_eq!(first_err("let x: [u8 4]").code, "E0005", "missing `;`");
        assert_eq!(first_err("let x: [u8; \"a\"]").code, "E0005", "an array size must be a literal or a name");
        let Stmt::Let { ty: Some(t), .. } = first_stmt("let x: [u8; N]") else { panic!("expected a typed let") };
        assert_eq!(show_ty(&t), "[u8; N]", "a name is a `const` size name");
        assert_eq!(first_err("let x: 5").code, "E0005");
    }

    #[test]
    fn typed_fn_signature() {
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
    fn typed_static() {
        let p = parse("static s: u32\nstatic b[8]\nfn main() { }").unwrap();
        assert!(p.statics[0].size.is_none());
        assert!(matches!(&p.statics[0].ty, Some(TypeExpr::Name(n, _)) if n == "u32"));
        assert_eq!((p.statics[1].size, p.statics[1].ty.clone()), (Some(8), None));
    }

    #[test]
    fn field_and_index() {
        assert_eq!(show(&ret("h.count")), "h.count");
        assert_eq!(show(&ret("x[i].a")), "x[i].a");
        assert_eq!(show(&ret("p[0][1]")), "p[0][1]");
        assert_eq!(show(&ret("f(1).a + b[2 * i]")), "(Add f(1).a b[(Mul 2 i)])");
        assert_eq!(show(&ret("-h.n")), "(Neg h.n)", "a suffix must bind tighter than unary");
    }

    #[test]
    fn set_statement() {
        let Stmt::Set { place, value, .. } = first_stmt("h.count = 5") else { panic!("expected Set") };
        assert_eq!((show(&place), show(&value)), ("h.count".to_string(), "5".to_string()));
        let Stmt::Set { place, .. } = first_stmt("x[i] = v") else { panic!("expected Set") };
        assert_eq!(show(&place), "x[i]");
        assert!(matches!(first_stmt("x = 1"), Stmt::Assign { .. }), "assigning to a name is still Assign");
        assert!(matches!(first_stmt("x[i]"), Stmt::Expr(Expr::Index { .. })), "an index without assignment is an expression statement");
        assert!(matches!(first_stmt("x as u8"), Stmt::Expr(Expr::Cast { .. })), "`name as T` is an expression statement");
        assert_eq!(first_err("f() = 1").code, "E0005");
        assert_eq!(first_err("1 + a = 1").code, "E0005");
    }

    #[test]
    fn as_precedence() {
        assert_eq!(show(&ret("-x as u32 * 2")), "(Mul (Cast (Neg x) u32) 2)");
        assert_eq!(show(&ret("x as u8 as u64")), "(Cast (Cast x u8) u64)", "as is left-associative");
        assert_eq!(show(&ret("a + b as *u8")), "(Add a (Cast b *u8))");
    }

    #[test]
    fn division_precedence() {
        assert_eq!(show(&ret("a + b / c % d")), "(Add a (Rem (Div b c) d))");
        assert_eq!(show(&ret("a * b / c")), "(Div (Mul a b) c)");
    }

    #[test]
    fn as_cannot_be_a_name() {
        assert_eq!(first_err("let as = 1").code, "E0005");
        assert_eq!(parse("fn as() { }").unwrap_err().code, "E0005");
    }

    #[test]
    fn top_level_declaration() {
        let p = parse_with("fixed N: u32 4\nfn main() { }", &mut FakeHost::default()).unwrap();
        assert_eq!(p.decls.len(), 1);
        let d = &p.decls[0];
        assert_eq!((d.keyword.as_str(), d.contract.as_str(), d.span), ("fixed", "fixed_set", Span::new(1, 1)));
        let Form::List(parts, _) = &d.form else { panic!("expected a list: {:?}", d.form) };
        assert!(matches!(&parts[0], Form::Name(n, _) if n == "N"));
        assert!(matches!(&parts[1], Form::Type(TypeExpr::Name(n, _)) if n == "u32"));
        assert_eq!(p.expansions, vec![(Span::new(1, 1), "fixed".to_string())]);
        // The default `expand_decl`: no contract recognises the word.
        struct Lone;
        impl FormHost for Lone {
            fn owns(&self, w: &str) -> Option<String> {
                (w == "k").then(|| "k".to_string())
            }
            fn expand(&self, _w: &str, _at: Span, _c: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic> {
                Ok(vec![])
            }
        }
        assert_eq!(parse_with("k x\nfn main() { }", &Lone).unwrap_err().code, "E0006");
    }

    #[test]
    fn program_hook_in_a_contract() {
        let f = contract_file("contract a {\n program(p) { return 0 }\n}").unwrap();
        let h = f.contract.program_hook.expect("there must be a program hook");
        assert_eq!((h.name.as_str(), h.params.clone()), ("program", vec!["p".to_string()]));
        assert_eq!(contract_file("contract a {\n program(p) { }\n program(q) { }\n}").unwrap_err().code, "E0008");
        assert_eq!(contract_file("contract a {\n program(p, q) { }\n}").unwrap_err().code, "E0009");
    }

    #[test]
    fn meta_is_still_a_qualcall_in_contracts() {
        let f = contract_file("contract a {\n lower(f) {\n  return meta.int(h.n)\n }\n}").unwrap();
        let l = f.contract.lower_hook.unwrap();
        let Stmt::Return { value: Expr::QualCall { ns, name, args, .. }, .. } = &l.body[0] else {
            panic!("expected a qualified call: {:?}", l.body[0])
        };
        assert_eq!((ns.as_str(), name.as_str()), ("meta", "int"));
        assert_eq!(show(&args[0]), "h.n", "in a contract too, any other `.name` must be a field");
        assert_eq!(parse("fn main() { meta.int(1) }").unwrap_err().code, "E0040", "meta is still forbidden in applications");
        // `0..10` is still a range.
        parse_with("fn main() {\n rng 0..10\n}", &mut FakeHost::default()).unwrap();
    }

    // ---- M4-3 task 1: parsing tools for struct bodies ----

    /// A host that reads the `shape { a: T, b: T \n c: T }` form with `peek_symbol`/`skip_newlines`;
    /// `delim ( ) [ ] , = :` first sees each symbol with `peek_symbol`, then consumes it.
    struct SymbolHost;

    impl FormHost for SymbolHost {
        fn owns(&self, w: &str) -> Option<String> {
            ["shape", "delim"].contains(&w).then(|| w.to_string())
        }

        fn expand_decl(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Decl, Diagnostic> {
            cur.expect_symbol("{")?;
            assert!(!cur.peek_symbol("}"), "`}}` must not be visible while there is a line end");
            let mut fields = Vec::new();
            loop {
                cur.skip_newlines();
                if cur.peek_symbol("}") {
                    assert!(cur.peek_symbol("}"), "peek_symbol must not consume");
                    break;
                }
                let (n, ns) = cur.parse_ident()?;
                cur.expect_symbol(":")?;
                let t = cur.parse_type()?;
                fields.push(Form::List(vec![Form::Name(n, ns), Form::Type(t)], ns));
                if cur.peek_symbol(",") {
                    cur.expect_symbol(",")?;
                }
            }
            cur.expect_symbol("}")?;
            Ok(Decl { keyword: word.to_string(), contract: "k".to_string(), form: Form::List(fields, at), public: false, span: at })
        }

        fn expand(&self, _w: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic> {
            for s in ["(", ")", "[", "]", ",", "=", ":"] {
                let visible = cur.peek_symbol(s);
                assert!(!cur.peek_symbol("}}"), "a symbol that is not there must not be visible");
                cur.expect_symbol(s)?;
                assert!(visible, "`{s}` must be visible before it is consumed");
            }
            Ok(vec![Stmt::Expr(Expr::Int(9, at))])
        }
    }

    #[test]
    fn peek_symbol_and_skip_newlines_struct_body() {
        let src = "shape {\n  a: u8,\n  b: [u32; 4]\n\n  c: *u16,\n}\nfn main() {\n return 0\n}";
        let p = parse_with(src, &SymbolHost).unwrap();
        let Form::List(fields, _) = &p.decls[0].form else { panic!("expected a list") };
        let names: Vec<&str> = fields
            .iter()
            .map(|f| match f {
                Form::List(v, _) => match &v[0] {
                    Form::Name(n, _) => n.as_str(),
                    _ => panic!("expected a name"),
                },
                _ => panic!("expected a list"),
            })
            .collect();
        assert_eq!(names, ["a", "b", "c"], "commas and line ends must be separators, the last separator optional");
        let single = parse_with("shape { a: u8 }\nfn main() {\n return 0\n}", &SymbolHost).unwrap();
        assert!(matches!(&single.decls[0].form, Form::List(v, _) if v.len() == 1), "a one-line body must be read");
    }

    #[test]
    fn expect_symbol_brackets_and_comma() {
        let p = parse_with("fn main() {\n delim ( ) [ ] , = :\n}", &SymbolHost).unwrap();
        assert!(matches!(&p.functions[0].body[0], Stmt::Expr(Expr::Int(9, _))));
    }

    #[test]
    fn expect_symbol_mismatched_close_is_e0005() {
        let e = parse_with("shape )\nfn main() {\n return 0\n}", &SymbolHost).unwrap_err();
        assert_eq!(e.code, "E0005", "`)` where `{{` is expected must be E0005: {}", e.message);
        assert!(e.message.contains("`{`"), "the message must name the expected `{{`: {}", e.message);
        assert_eq!(e.span, Some(Span::new(1, 7)), "located at `)`");
        // In `delim`, `)` is expected after `(`; if `]` comes, E0005.
        let e = parse_with("fn main() {\n delim ( ]\n}", &SymbolHost).unwrap_err();
        assert_eq!(e.code, "E0005", "`]` where `)` is expected must be E0005: {}", e.message);
        assert!(e.message.contains("`)`"), "the message must name the expected `)`: {}", e.message);
        assert_eq!(e.span, Some(Span::new(2, 10)), "located at `]`");
    }

    #[test]
    fn address_suffix_chain() {
        // `&name` as before.
        assert!(matches!(ret("&x"), Expr::AddrOf(n, _) if n == "x"));
        let Expr::AddrOfPlace { place, span } = ret("&h.n") else { panic!("expected a place address") };
        assert_eq!(show(&place), "h.n");
        assert_eq!(span, Span::new(1, 20), "located at `&`");
        let Expr::AddrOfPlace { place, .. } = ret("&a[1].c[i + 2]") else { panic!("expected a place address") };
        assert_eq!(show(&place), "a[1].c[(Add i 2)]", "the whole suffix chain must be the base");
        // `&` is looser than a suffix and tighter than `as`.
        let Expr::Cast { expr, .. } = ret("&h.n as word") else { panic!("expected a cast") };
        assert!(matches!(*expr, Expr::AddrOfPlace { .. }));
        // `&a.f(..)` method calls are not in the core.
        assert_eq!(first_err("return &a.f(1)").code, "E0006");
    }

    // ---- M5 task 1: file id, `use`, `pub`, initialised statics ----

    #[test]
    fn span_file_id() {
        let src = "@sys\nuse a\npub static t[2] = [1, 2]\nstatic K: u64 = 7\nfn f(a: u8) -> u8 {\n let x = a + 1\n if x { return x }\n return -x\n}";
        let p = parse_with_file(src, &NoForms, 3).unwrap();
        let mut spans = vec![p.layers[0].1, p.uses[0].1, p.statics[0].span, p.statics[1].span];
        spans.extend(p.statics[0].init.as_ref().unwrap().iter().map(|(_, s)| *s));
        let f = &p.functions[0];
        spans.push(f.span);
        spans.extend(f.param_spans.iter().copied());
        spans.push(f.param_types[0].as_ref().unwrap().span());
        spans.push(f.ret.as_ref().unwrap().span());
        match &f.body[0] {
            Stmt::Let { span, value: Some(Expr::Binary { span: es, lhs, .. }), .. } => {
                spans.extend([*span, *es]);
                if let Expr::Name(_, ns) = &**lhs {
                    spans.push(*ns);
                }
            }
            d => panic!("expected let: {d:?}"),
        }
        match &f.body[1] {
            Stmt::If { span, then, .. } => {
                spans.push(*span);
                if let Stmt::Return { span, .. } = &then[0] {
                    spans.push(*span);
                }
            }
            d => panic!("expected if: {d:?}"),
        }
        assert!(spans.len() >= 14, "enough locations must be collected: {}", spans.len());
        for k in spans {
            assert_eq!(k.file, 3, "every location must carry file id 3: {k:?}");
        }
        // `parse` uses file 0.
        assert_eq!(parse(src).unwrap().functions[0].span.file, 0, "parse must give file 0");
        assert_eq!(Span::new(2, 5), Span { line: 2, col: 5, file: 0 }, "Span::new must give file 0");
        // Parse and lexical errors carry the file in their location too.
        let e = parse_with_file("fn f( {", &NoForms, 4).unwrap_err();
        assert_eq!(e.span.map(|s| s.file), Some(4), "a parser error must point at file 4");
        let e = parse_with_file("fn f() {\n let s = \"abc\n}", &NoForms, 5).unwrap_err();
        assert_eq!((e.code, e.span.map(|s| s.file)), ("E0002", Some(5)), "a lexer error must point at file 5");
    }

    #[test]
    fn use_line() {
        let p = parse("@sys\nuse a, b\nfn f() {}").unwrap();
        let names: Vec<&str> = p.uses.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["a", "b"], "the use list must be read");
        assert_eq!(p.uses[1].1, Span::new(2, 8), "each name's location must be its own place");
        assert!(parse("fn f() {}").unwrap().uses.is_empty(), "without use the list must be empty");
        assert!(parse("use a\n\nfn f() {}").unwrap().files.is_empty(), "a single file has an empty file table");
        // It may also be the first line of the file, without `@layer`.
        assert_eq!(parse("use a\nfn f() {}").unwrap().uses.len(), 1);
    }

    #[test]
    fn use_path_is_parsed() {
        let p = parse("use a/b/c, d\nfn f() {}").unwrap();
        let names: Vec<&str> = p.uses.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["a/b/c", "d"], "a path with directories must be a single item");
        assert_eq!(p.uses[0].1, Span::new(1, 5), "the path's location must be the start of its first part");
        assert_eq!(p.uses[1].1, Span::new(1, 12), "the second item's location must be its own place");
        // A comment after the path is free (if separated by a space).
        let p = parse("use third_party/foo // note\nfn f() {}").unwrap();
        assert_eq!(p.uses[0].0, "third_party/foo");
    }

    #[test]
    fn use_path_errors() {
        let cases = [
            ("use a/../b\n", Span::new(1, 7), "a `..` part"),
            ("use /a\n", Span::new(1, 5), "a leading `/`"),
            ("use a/\n", Span::new(1, 7), "a trailing `/`"),
            ("use a//b\n", Span::new(1, 6), "an empty part"),
            ("use a/, b\n", Span::new(1, 7), "`/` before a comma"),
            ("use a / b\n", Span::new(1, 7), "a space between parts"),
            ("use a/fn\n", Span::new(1, 7), "a keyword cannot be a part"),
            ("use a/3\n", Span::new(1, 7), "a number cannot be a part"),
        ];
        for (src, loc, why) in cases {
            let e = parse(src).unwrap_err();
            assert_eq!(e.code, "E0055", "{why}: {src:?} → {}", e.message);
            assert_eq!(e.span, Some(loc), "{why}: location");
        }
        assert!(parse("use a//b\n").unwrap_err().message.contains("empty"), "an empty part must be named as such");
    }

    #[test]
    fn use_in_the_wrong_place() {
        let cases = [
            ("fn f() {}\nuse a", "use after fn"),
            ("static b[4]\nuse a", "use after static"),
            ("use a\nuse b\nfn f() {}", "two use lines"),
            ("use\nfn f() {}", "empty use"),
            ("use a,\nfn f() {}", "trailing comma"),
            ("use a b\nfn f() {}", "a list without commas"),
            ("use fn\n", "a keyword cannot be a file name"),
            ("use 3\n", "a number cannot be a file name"),
            ("use a\n@sys\nfn f() {}", "use before @layer"),
            ("fn f() {\n use a\n}", "use in a body"),
        ];
        for (src, why) in cases {
            let e = parse(src).unwrap_err();
            assert_eq!(e.code, "E0055", "{why}: {src:?} → {}", e.message);
            assert!(e.span.is_some(), "{why}: must have a location");
        }
        assert_eq!(parse("fn f() {}\nuse a").unwrap_err().span, Some(Span::new(2, 1)), "located at `use`");
    }

    #[test]
    fn pub_fn_and_static() {
        let p = parse("pub fn f() {}\nfn g() {}\npub static t[4]\nstatic u[2]\npub static K: u64 = 1").unwrap();
        let fns: Vec<bool> = p.functions.iter().map(|f| f.public).collect();
        assert_eq!(fns, vec![true, false], "fn public flags");
        let sts: Vec<bool> = p.statics.iter().map(|s| s.public).collect();
        assert_eq!(sts, vec![true, false, true], "static public flags");
        assert_eq!(p.functions[0].span, Span::new(1, 5), "the fn location must be the `fn` word");
        let d = parse_with("pub fixed N: u32 4\nfixed M: u32 5\nfn main() { }", &FakeHost::default()).unwrap();
        let dec: Vec<bool> = d.decls.iter().map(|x| x.public).collect();
        assert_eq!(dec, vec![true, false], "decl public flags");
    }

    #[test]
    fn pub_in_the_wrong_place() {
        let cases = [
            ("fn f() {\n pub let x = 1\n}", "pub in a body"),
            ("pub @sys\nfn f() {}", "pub @layer"),
            ("pub pub fn f() {}", "double pub"),
            ("pub use a\nfn f() {}", "pub use"),
            ("pub\nfn f() {}", "pub at a line end"),
            ("pub x\n", "an unrecognised word"),
        ];
        for (src, why) in cases {
            let e = parse(src).unwrap_err();
            assert_eq!(e.code, "E0005", "{why}: {src:?} → {}", e.message);
        }
        assert_eq!(parse("fn pub() {}").unwrap_err().code, "E0005", "pub cannot be a name");
        assert_eq!(first_err("let use = 1").code, "E0005", "use cannot be a name");
    }

    #[test]
    fn pub_main() {
        let e = parse("pub fn main() {\n return 0\n}").unwrap_err();
        assert_eq!((e.code, e.span), ("E0062", Some(Span::new(1, 8))), "pub main is E0062, located at `main`");
    }

    #[test]
    fn initialised_static() {
        let p = parse("static t[4] = [1, 2, 255]\nstatic b[4]\nstatic z[2] = []").unwrap();
        let t = &p.statics[0];
        assert_eq!((t.size, t.ty.is_none(), t.init_expr.is_none()), (Some(4), true, true));
        let init = t.init.as_ref().expect("there must be an initial value");
        assert_eq!(init.iter().map(|(v, _)| *v).collect::<Vec<_>>(), vec![1, 2, 255], "items in order");
        assert_eq!(init[2].1, Span::new(1, 22), "an item's location is its own place");
        assert_eq!(p.statics[1].init, None, "a static without an initial value");
        assert_eq!(p.statics[2].init, Some(vec![]), "an empty list is valid: all zero");
        // The bounds check is in `lower`; the parser also reads a large number.
        assert_eq!(parse("static t[1] = [256]").unwrap().statics[0].init.as_ref().unwrap()[0].0, 256);
        for src in ["static t[4] = [x]", "static t[4] = 1", "static t[4] = [1,", "static t[4] = [1] 2", "static t[4] ="] {
            assert_eq!(parse(src).unwrap_err().code, "E0005", "{src:?}");
        }
    }

    #[test]
    fn typed_initial_value_is_read() {
        let p = parse("static K: [u32; 2] = [1, 2]\nstatic s: u64 = 5 + 1\nstatic n: u64").unwrap();
        match &p.statics[0].init_expr {
            Some(StaticInit::List(v, at)) => {
                assert_eq!(v.len(), 2, "two items");
                assert_eq!(*at, Span::new(1, 22), "the list location must be `[`");
            }
            d => panic!("expected a list initial value: {d:?}"),
        }
        assert!(matches!(&p.statics[1].init_expr, Some(StaticInit::Scalar(Expr::Binary { op: BinOp::Add, .. }))), "a scalar expression");
        assert_eq!(p.statics[2].init_expr, None, "a typed static without an initial value");
        assert!(p.statics.iter().all(|s| s.init.is_none()), "a typed static has no byte list");
        assert!(parse("static K: u8 = [1,]").is_ok(), "B1.5: a trailing comma is free");
        assert_eq!(parse("static K: u8 = [1,,]").unwrap_err().code, "E0005");
        assert_eq!(parse("static K: u8 =\n").unwrap_err().code, "E0005");
    }

    #[test]
    fn contract_provides_and_libs() {
        let f = contract_file("contract r {\n    keywords [region]\n    provides [heap, net]\n    libs [mem, a/b]\n    lower(f) { return f }\n}").unwrap();
        let c = &f.contract;
        assert_eq!(c.provides.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["heap", "net"]);
        assert_eq!(c.libs.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["mem", "a/b"], "libs must accept a path with directories");
        assert_eq!(c.libs[0].1, Span::new(4, 11), "a libs item's location must be its own place");
        assert!(contract_file("contract r { libs [] lower(f) { return f } }").unwrap().contract.libs.is_empty());
        assert_eq!(contract_file("contract r { libs [a//b] lower(f) { return f } }").unwrap_err().code, "E0055");
    }

    #[test]
    fn profile_parsing() {
        let p = parse_profile("// comment\nprofile web {\n    contracts [\n        region, types,\n    ]\n    forbid [net] // comment\n}\n").unwrap();
        assert_eq!(p.name, "web");
        assert_eq!(p.name_span, Span::new(2, 9));
        assert_eq!(p.contracts.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["region", "types"]);
        assert_eq!(p.forbid, vec![("net".to_string(), Span::new(6, 13))]);
        let empty = parse_profile("profile a {}").unwrap();
        assert!(empty.contracts.is_empty() && empty.forbid.is_empty(), "an empty profile is valid");
        for bad in [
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
            let e = parse_profile(bad).unwrap_err();
            assert_eq!(e.code, "E0075", "`{bad}` must be E0075: {}", e.message);
            assert!(e.span.is_some(), "`{bad}`: a syntax error must have a location");
        }
    }
}
