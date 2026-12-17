### Görev 1: Lexer operatörleri, AST ve parser

**Dosyalar:** `crates/erkin_syntax/src/{lexer,ast,parser,diag}.rs`

**Arayüzler:**
- Değiştir (`lexer.rs`):
  - `Tok`'a üç varyant eklenir: `LBracket`, `RBracket`, `Op(&'static str)`.
  - `Op` şu işaretleri taşır, en uzun eşleşme önce gelir: `== != <= >= << >> + - * & | ^ ~ < >`.
  - `=` `Tok::Eq` olarak kalır.
  - `/ % !` `Other(char)` olarak kalır.
- Değiştir (`ast.rs`). Var olan varyantlar aynen kalır:

```rust
pub struct Program { pub layers: Vec<(String, Span)>, pub statics: Vec<StaticDef>, pub functions: Vec<FnDef> }
pub struct StaticDef { pub name: String, pub size: u64, pub span: Span }
pub enum UnOp { Neg, Not }                       // -x, ~x
pub enum BinOp { Add, Sub, Mul, And, Or, Xor, Shl, Shr, Eq, Ne, Lt, Le, Gt, Ge }
// Stmt'e eklenenler:
If { cond: Expr, then: Vec<Stmt>, els: Option<Vec<Stmt>>, span: Span },  // `else if` → els = Some(vec![Stmt::If{..}])
Label { name: String, span: Span },
Goto { name: String, span: Span },
Raw { bytes: Vec<(u64, Span)>, clobbers: Vec<(String, Span)>, span: Span }, // aralık denetimi indirmede
// Expr'e eklenenler:
Unary { op: UnOp, expr: Box<Expr>, span: Span },
Binary { op: BinOp, lhs: Box<Expr>, rhs: Box<Expr>, span: Span },
AddrOf(String, Span),                             // &ad
```

Tüm yeni tiplere `#[derive(Debug, Clone, PartialEq)]` eklenir; `UnOp` ve `BinOp` ayrıca `Copy` olur.

- Değiştir (`diag.rs`): `00-shared.md` tablosundaki E0034–E0039 kurucuları eklenir. Kurucuları kullanan Görev 4'tür.
- **Öncelik merdiveni** (gevşekten sıkıya; her seviye sola bağlıdır):
  1. `compare`: `== != < <= > >=`. **Zincirlenmez**: `a < b < c` E0005 verir.
  2. `|`
  3. `^`
  4. `&`
  5. `<< >>`
  6. `+ -`
  7. `*`
  8. tekli `- ~ &ad`
  9. birincil: sayı, dize, ad, çağrı, `( ifade )`
- **Sözdizimi:**
  - `if <ifade> { ... } [else { ... } | else if ...]`. `else`, kapanan `}` ile aynı satırda olmalıdır.
  - `label ad`, `goto ad`.
  - `static ad[<tamsayı>]` yalnız üst seviyede yazılır. Boyut bir tamsayı literalidir.
  - `raw [<tamsayı>, ...] clobbers [<ad>, ...]` bir deyimdir. `clobbers` kısmı zorunludur; boş liste `clobbers []` serbesttir.
- `while` ya da `struct` gibi bilinmeyen anahtar kelimeler M1'deki gibi E0006 vermeye devam eder.

- [ ] **Adım 1: Başarısız testleri yaz** (`parser.rs` / `lexer.rs` testleri)

```rust
#[test] fn iki_karakterli_operatorler()     // "a<=b<<c" → Ident, Op("<="), Ident, Op("<<"), Ident
#[test] fn bolme_kontrat_ister()            // "fn main() { return 4 / 2 }" → E0006, mesaj "/" içerir
#[test] fn oncelik_carpma_toplamadan_once() // "1 + 2 * 3" → Binary{Add, 1, Binary{Mul,2,3}}
#[test] fn oncelik_kaydirma_ve_and()        // "a & b << 1" → Binary{And, a, Binary{Shl, b, 1}}
#[test] fn karsilastirma_zincirlenmez()     // "a < b < c" → E0005
#[test] fn tekli_eksi_ve_not()              // "-~x" → Unary{Neg, Unary{Not, x}}
#[test] fn adres_alma()                     // "&x" → AddrOf("x")
#[test] fn if_else_if_else()                // els = Some([If{..., els: Some([...])}])
#[test] fn label_goto()                     // "label top\ngoto top" → Label, Goto
#[test] fn static_ust_seviyede()            // "static buf[256]\nfn main(){}" → statics[0] == ("buf", 256)
#[test] fn static_govdede_reddedilir()      // fn içinde static → E0006
#[test] fn raw_clobbers_zorunlu()           // "raw [0x90]" → E0005, "clobbers" bekleniyordu
#[test] fn raw_ayristirilir()               // "raw [0x0f, 0x31] clobbers [rax, rdx]" → bytes [15, 49], clobbers [rax, rdx]
```

- [ ] **Adım 2:** `cargo test -p erkin_syntax` → FAIL.
- [ ] **Adım 3:** Uygula. Önceki M1 testleri değişmeden geçmeye devam etmeli; `operator_kontrat_ister` gibi artık geçerliliğini yitiren bir M1 testi varsa onu M2 anlamına göre güncelle ve commit mesajında belirt.
- [ ] **Adım 4:** `cargo test -p erkin_syntax` → PASS.
- [ ] **Adım 5: Commit** ("M2 Görev 1: operatörler, if, label/goto, static, raw sözdizimi"). Workspace'in geri kalanı bu commit'te derlenmeyebilir; Görev 2 onu düzeltir, iki commit art arda yapılır.
