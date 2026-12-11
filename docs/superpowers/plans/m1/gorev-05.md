### Görev 5: AST ve parser

**Dosyalar:**
- Oluştur: `crates/erkin_syntax/src/ast.rs`, `crates/erkin_syntax/src/parser.rs`

**Arayüzler:**
- Tüketir: `lex`, `Token`, `Tok`, `diag::*`
- Üretir (`ast.rs`):

```rust
pub struct Program { pub layers: Vec<(String, Span)>, pub functions: Vec<FnDef> }
pub struct FnDef { pub name: String, pub params: Vec<String>, pub body: Vec<Stmt>, pub span: Span }
pub enum Stmt {
    Let { name: String, value: Expr, span: Span },
    Assign { name: String, value: Expr, span: Span },
    Return { value: Expr, span: Span },
    Expr(Expr),
}
pub enum Expr {
    Int(u64, Span),
    Str(Vec<u8>, Span),
    Name(String, Span),
    Call { name: String, args: Vec<Expr>, span: Span },
}
```

- Üretir: `pub fn parse(src: &str) -> Result<Program, Diagnostic>` (lex'i kendisi çağırır)
- Kurallar:
  - Üst seviyede yalnız `@ad` ve `fn` olabilir. Başka bir kelime `E0006` verir. Örnek: `while`, `if`, `struct` → "çekirdekte yok; bir kontrat gerektirir".
  - Gövde içinde deyimler `Newline` ya da `}` ile biter.
  - `let`, `return`, `fn` M1'in tek anahtar kelimeleridir.
  - İfade içinde `Other(c)` görülürse `E0006` verilir, kelime olarak `c` gösterilir.

- [ ] **Adım 1: Testleri yaz.**

```rust
#[test] fn merhaba_dunya_ayristirilir()    // tasarım §5 programı → 1 fn, 3 deyim, layers=[("metal",..)]
#[test] fn parametreli_fonksiyon()          // "fn f(a, b) { return a }"
#[test] fn eksik_kapanis_konumlu()          // "fn main() {\n  return 0\n" → E0005, span satır 3
#[test] fn while_kontrat_ister()            // "fn main() {\n while x { }\n}" → E0006, mesaj "while" içerir
#[test] fn operator_kontrat_ister()         // "fn main() { return 1 + 2 }" → E0006
#[test] fn ust_seviye_ifade_reddedilir()    // "let x = 1" üst seviyede → E0006
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula (özyinelemeli iniş). **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: AST ve parser").
