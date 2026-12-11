//! AST'den çekirdek IR'a indirme: ad çözümleme ve katman denetimi.

use crate::config::{Config, Layer};
use crate::ir::*;
use erkin_syntax::ast::*;
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::span::Span;
use std::collections::HashMap;

/// Kullanıcı fonksiyonu olarak tanımlanamayan yerleşikler.
const BUILTINS: [&str; 2] = ["syscall", "len"];

pub fn lower(prog: &Program, cfg: &Config) -> Result<Module, Diagnostic> {
    check_layers(prog, cfg)?;
    // Geçici (Görev 4'e kadar): `static` henüz indirilmez; sessizce yok sayılmaz.
    if let Some(s) = prog.statics.first() {
        return Err(diag::not_in_core_yet("static", s.span));
    }

    // Önce bütün fonksiyon adlarını topla: çağrılar ileriye de bakabilir.
    let mut funcs: HashMap<&str, (FuncId, usize)> = HashMap::new();
    for (id, f) in prog.functions.iter().enumerate() {
        if BUILTINS.contains(&f.name.as_str()) || funcs.insert(&f.name, (id, f.params.len())).is_some() {
            return Err(diag::duplicate_name(&f.name, f.span));
        }
    }
    let main = match funcs.get("main") {
        Some(&(id, 0)) => id,
        Some(&(id, n)) => return Err(diag::arity("main", 0, n, prog.functions[id].span)),
        None => return Err(diag::missing_main()),
    };

    let mut strings: Vec<Vec<u8>> = Vec::new();
    let mut functions = Vec::new();
    for f in &prog.functions {
        functions.push(lower_fn(f, &funcs, &mut strings)?);
    }
    Ok(Module { functions, strings, statics: vec![], main, uses_args: false })
}

/// `cfg.layer ≥ kaynaktaki en yüksek @katman` kuralı.
fn check_layers(prog: &Program, cfg: &Config) -> Result<(), Diagnostic> {
    let mut highest: Option<(Layer, Span)> = None;
    for (name, span) in &prog.layers {
        let layer = Layer::parse(name).ok_or_else(|| diag::unknown_layer(name, *span))?;
        if highest.map_or(true, |(h, _)| layer > h) {
            highest = Some((layer, *span));
        }
    }
    match highest {
        Some((h, span)) if cfg.layer < h => Err(diag::layer_too_low(cfg.layer.name(), h.name(), span)),
        _ => Ok(()),
    }
}

struct FnCx<'a> {
    funcs: &'a HashMap<&'a str, (FuncId, usize)>,
    strings: &'a mut Vec<Vec<u8>>,
    params: HashMap<String, u32>,
    locals: HashMap<String, u32>,
    body: Vec<Inst>,
}

fn lower_fn(
    f: &FnDef,
    funcs: &HashMap<&str, (FuncId, usize)>,
    strings: &mut Vec<Vec<u8>>,
) -> Result<Function, Diagnostic> {
    let mut params = HashMap::new();
    for (i, p) in f.params.iter().enumerate() {
        if params.insert(p.clone(), i as u32).is_some() {
            return Err(diag::duplicate_name(p, f.span));
        }
    }
    let mut cx = FnCx { funcs, strings, params, locals: HashMap::new(), body: Vec::new() };
    for stmt in &f.body {
        cx.stmt(stmt)?;
    }
    if cx.body.last() != Some(&Inst::Return) {
        cx.body.push(Inst::PushInt(0));
        cx.body.push(Inst::Return);
    }
    Ok(Function {
        name: f.name.clone(),
        params: f.params.len() as u32,
        locals: cx.locals.len() as u32,
        labels: 0,
        body: cx.body,
    })
}

impl FnCx<'_> {
    fn stmt(&mut self, s: &Stmt) -> Result<(), Diagnostic> {
        match s {
            Stmt::Let { name, value, span } => {
                if self.params.contains_key(name) || self.locals.contains_key(name) {
                    return Err(diag::duplicate_name(name, *span));
                }
                // Değer önce indirilir: `let x = x` yeni `x`'i görmemeli.
                self.expr(value)?;
                let slot = self.locals.len() as u32;
                self.locals.insert(name.clone(), slot);
                self.body.push(Inst::StoreLocal(slot));
            }
            Stmt::Assign { name, value, span } => {
                self.expr(value)?;
                if let Some(&i) = self.params.get(name) {
                    self.body.push(Inst::StoreParam(i));
                } else if let Some(&i) = self.locals.get(name) {
                    self.body.push(Inst::StoreLocal(i));
                } else {
                    return Err(diag::unknown_name(name, *span));
                }
            }
            Stmt::Return { value, .. } => {
                self.expr(value)?;
                self.body.push(Inst::Return);
            }
            Stmt::Expr(e) => {
                self.expr(e)?;
                self.body.push(Inst::Drop);
            }
            // Geçici kollar (Görev 4'e kadar): sessizce yok sayılmaz.
            Stmt::If { span, .. } => return Err(diag::not_in_core_yet("if", *span)),
            Stmt::Label { span, .. } => return Err(diag::not_in_core_yet("label", *span)),
            Stmt::Goto { span, .. } => return Err(diag::not_in_core_yet("goto", *span)),
            Stmt::Raw { span, .. } => return Err(diag::not_in_core_yet("raw", *span)),
        }
        Ok(())
    }

    fn expr(&mut self, e: &Expr) -> Result<(), Diagnostic> {
        match e {
            Expr::Int(v, _) => self.body.push(Inst::PushInt(*v)),
            Expr::Str(bytes, _) => {
                let id = self.intern(bytes);
                self.body.push(Inst::PushStr(id));
            }
            Expr::Name(name, span) => {
                if let Some(&i) = self.params.get(name) {
                    self.body.push(Inst::LoadParam(i));
                } else if let Some(&i) = self.locals.get(name) {
                    self.body.push(Inst::LoadLocal(i));
                } else {
                    return Err(diag::unknown_name(name, *span));
                }
            }
            Expr::Call { name, args, span } => self.call(name, args, *span)?,
            // Geçici kollar (Görev 4'e kadar).
            Expr::Unary { span, .. } => return Err(diag::not_in_core_yet("tekli işleç", *span)),
            Expr::Binary { span, .. } => return Err(diag::not_in_core_yet("ikili işleç", *span)),
            Expr::AddrOf(_, span) => return Err(diag::not_in_core_yet("&", *span)),
        }
        Ok(())
    }

    fn call(&mut self, name: &str, args: &[Expr], span: Span) -> Result<(), Diagnostic> {
        match name {
            "len" => match args {
                [Expr::Str(bytes, _)] => self.body.push(Inst::PushInt(bytes.len() as u64)),
                [_] => return Err(diag::len_needs_string(span)),
                _ => return Err(diag::arity("len", 1, args.len(), span)),
            },
            "syscall" => {
                if args.is_empty() {
                    return Err(diag::arity("syscall", 1, 0, span));
                }
                // İlk argüman sistem çağrısı numarasıdır; geri kalanı en fazla 6.
                let k = args.len() - 1;
                if k > 6 {
                    return Err(diag::too_many_syscall_args(k, span));
                }
                for a in args {
                    self.expr(a)?;
                }
                self.body.push(Inst::Syscall { args: k as u8 });
            }
            _ => {
                let &(func, arity) = self.funcs.get(name).ok_or_else(|| diag::unknown_name(name, span))?;
                if args.len() != arity {
                    return Err(diag::arity(name, arity, args.len(), span));
                }
                for a in args {
                    self.expr(a)?;
                }
                self.body.push(Inst::Call { func, args: arity as u32 });
            }
        }
        Ok(())
    }

    /// Aynı içerikli dizeler tek `StrId` paylaşır.
    fn intern(&mut self, bytes: &[u8]) -> StrId {
        if let Some(i) = self.strings.iter().position(|s| s == bytes) {
            return i;
        }
        self.strings.push(bytes.to_vec());
        self.strings.len() - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erkin_syntax::parser::parse;

    fn lower_src(src: &str) -> Result<Module, Diagnostic> {
        lower(&parse(src).unwrap(), &Config::default())
    }

    fn code_of(src: &str) -> &'static str {
        lower_src(src).unwrap_err().code
    }

    #[test]
    fn merhaba_ir() {
        let src = "@metal\n\nfn main() {\n    let msg = \"merhaba, dünya\\n\"\n    syscall(1, 1, msg, len(\"merhaba, dünya\\n\"))\n    return 0\n}\n";
        let m = lower_src(src).unwrap();
        assert_eq!(m.main, 0);
        assert_eq!(m.strings, vec!["merhaba, dünya\n".as_bytes().to_vec()]);
        let f = &m.functions[0];
        assert_eq!((f.params, f.locals), (0, 1));
        assert_eq!(
            f.body,
            vec![
                Inst::PushStr(0),
                Inst::StoreLocal(0),
                Inst::PushInt(1),
                Inst::PushInt(1),
                Inst::LoadLocal(0),
                Inst::PushInt(16),
                Inst::Syscall { args: 3 },
                Inst::Drop,
                Inst::PushInt(0),
                Inst::Return,
            ]
        );
    }

    #[test]
    fn if_henuz_indirilmez() {
        let e = lower_src("fn main() { if 1 { } }").unwrap_err();
        assert_eq!(e.code, "E0006");
        assert!(e.message.contains("if"), "mesaj `if` içermeli: {}", e.message);
    }

    #[test]
    fn yeni_yapilar_henuz_indirilmez() {
        for src in [
            "fn main() { return 1 + 2 }",
            "fn main() { return -1 }",
            "fn main() { let x = 1\n return &x }",
            "fn main() {\nlabel a\n}",
            "fn main() {\ngoto a\n}",
            "fn main() { raw [0x90] clobbers [] }",
            "static b[4]\nfn main() { }",
        ] {
            assert_eq!(code_of(src), "E0006", "{src}");
        }
    }

    #[test]
    fn tanimsiz_ad() {
        assert_eq!(code_of("fn main() { return x }"), "E0007");
        assert_eq!(code_of("fn main() { x = 1 }"), "E0007");
    }

    #[test]
    fn tanimsiz_fonksiyon() {
        assert_eq!(code_of("fn main() { return g(1) }"), "E0007");
    }

    #[test]
    fn arity() {
        assert_eq!(code_of("fn f(a){return a} fn main(){return f(1,2)}"), "E0009");
    }

    #[test]
    fn yinelenen_let() {
        assert_eq!(code_of("fn main() {\n let x = 1\n let x = 2\n}"), "E0008");
    }

    #[test]
    fn parametreyle_ayni_adli_let() {
        assert_eq!(code_of("fn f(a) {\n let a = 1\n}\nfn main() { }"), "E0008");
    }

    #[test]
    fn yinelenen_fonksiyon_ve_parametre() {
        assert_eq!(code_of("fn f() { }\nfn f() { }\nfn main() { }"), "E0008");
        assert_eq!(code_of("fn f(a, a) { }\nfn main() { }"), "E0008");
    }

    #[test]
    fn yerlesik_fonksiyon_olarak_tanimlanamaz() {
        assert_eq!(code_of("fn syscall() { }\nfn main() { }"), "E0008");
        assert_eq!(code_of("fn len(a) { }\nfn main() { }"), "E0008");
    }

    #[test]
    fn main_yok() {
        assert_eq!(code_of("fn f() { }"), "E0010");
    }

    #[test]
    fn katman_dusuk() {
        let p = parse("@sys\nfn main() { }").unwrap();
        let e = lower(&p, &Config::default()).unwrap_err();
        assert_eq!(e.code, "E0011");
        assert_eq!(e.span.map(|s| s.line), Some(1));
    }

    #[test]
    fn katman_yeterli_ve_bilinmeyen() {
        let p = parse("@sys\nfn main() { }").unwrap();
        let cfg = Config { layer: Layer::App, ..Config::default() };
        assert!(lower(&p, &cfg).is_ok(), "config app iken @sys kabul edilmeli");
        assert_eq!(code_of("@kernel\nfn main() { }"), "E0012");
    }

    #[test]
    fn syscall_yedi_arguman() {
        assert_eq!(code_of("fn main() { syscall(1, 1, 2, 3, 4, 5, 6, 7) }"), "E0014");
        // nr + 6 argüman serbest.
        assert!(lower_src("fn main() { syscall(1, 1, 2, 3, 4, 5, 6) }").is_ok());
    }

    #[test]
    fn syscall_nr_zorunlu() {
        assert_eq!(code_of("fn main() { syscall() }"), "E0009");
    }

    #[test]
    fn ortuk_return_sifir() {
        let m = lower_src("fn main() { }").unwrap();
        assert_eq!(m.functions[0].body, vec![Inst::PushInt(0), Inst::Return]);
    }

    #[test]
    fn acik_return_sona_ek_almaz() {
        let m = lower_src("fn main() { return 5 }").unwrap();
        assert_eq!(m.functions[0].body, vec![Inst::PushInt(5), Inst::Return]);
    }

    #[test]
    fn ayni_dize_tek_kayit() {
        let m = lower_src("fn main() {\n let a = \"a\"\n let b = \"a\"\n}").unwrap();
        assert_eq!(m.strings.len(), 1, "aynı içerikli dizeler tek kayıt olmalı");
        assert_eq!(&m.functions[0].body[..4], &[Inst::PushStr(0), Inst::StoreLocal(0), Inst::PushStr(0), Inst::StoreLocal(1)]);
    }

    #[test]
    fn len_yalniz_dize_sabiti() {
        assert_eq!(code_of("fn main() { let s = \"a\"\n len(s) }"), "E0013");
        assert_eq!(code_of("fn main() { len(1) }"), "E0013");
        assert_eq!(code_of("fn main() { len() }"), "E0009");
    }

    #[test]
    fn len_bayt_sayar_ve_dize_eklemez() {
        let m = lower_src("fn main() { return len(\"ü\") }").unwrap();
        assert_eq!(m.functions[0].body, vec![Inst::PushInt(2), Inst::Return]);
        assert!(m.strings.is_empty(), "len dize havuzuna girmemeli");
    }

    #[test]
    fn parametre_ve_cagri() {
        let m = lower_src("fn f(a, b) { return b }\nfn main() { return f(3, 7) }").unwrap();
        assert_eq!(m.functions[0].params, 2);
        assert_eq!(m.functions[0].body, vec![Inst::LoadParam(1), Inst::Return]);
        assert_eq!(
            m.functions[1].body,
            vec![Inst::PushInt(3), Inst::PushInt(7), Inst::Call { func: 0, args: 2 }, Inst::Return]
        );
        assert_eq!(m.main, 1, "main ikinci fonksiyon");
    }

    #[test]
    fn atama_yerel_ve_parametre() {
        let m = lower_src("fn f(a) {\n let x = 5\n x = 9\n a = x\n return a\n}\nfn main() { }").unwrap();
        assert_eq!(
            m.functions[0].body,
            vec![
                Inst::PushInt(5), Inst::StoreLocal(0),
                Inst::PushInt(9), Inst::StoreLocal(0),
                Inst::LoadLocal(0), Inst::StoreParam(0),
                Inst::LoadParam(0), Inst::Return,
            ]
        );
        assert_eq!(m.functions[0].locals, 1);
    }

    #[test]
    fn let_kendi_degerinde_gorunmez() {
        assert_eq!(code_of("fn main() { let x = x }"), "E0007");
    }

    #[test]
    fn deyim_cagrisi_sonucu_atar() {
        let m = lower_src("fn g() { return 1 }\nfn main() { g() }").unwrap();
        assert_eq!(
            m.functions[1].body,
            vec![Inst::Call { func: 0, args: 0 }, Inst::Drop, Inst::PushInt(0), Inst::Return]
        );
    }
}
