# M4-1 — Türler için çekirdek altyapı — Uygulama Planı (ortak bölüm)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** Çekirdeğin tür işaretlerini ve yeni ifade biçimlerini **okuyup** anlamlandırmadan AST'te tutması, `let ad[N]` yığın tamponu, kontratların `program(prog)` kancası ve onun meta AST API'si. M4-2 (`types` kontratı) bunun üzerine yazılacak.

**Tasarım (onaylı, tek kaynak):** [m4-turler.md](../../specs/m4-turler.md) — bu plan §4, §5, §8 ve §9'daki M4-1'i uygular. Görev dosyaları § numaralarına atıf yapar; **görevinle ilgili bölümleri** oku. M3 tasarımı ([m3-kontrat-motoru.md](../../specs/m3-kontrat-motoru.md)) geçerliliğini korur.

**Mimari:**
- Parser yeni biçimleri AST'e koyar (`TypeExpr`, `Field`, `Index`, `Cast`, `Div`/`Rem`, `Set`, `LetBuf`, `Decl`).
- `program` kancaları, parse bittikten sonra **düğüm ağacı** üzerinde koşar: `Program` tutamaçlı düğümlere çevrilir, kanca onları gezip `replace` ile değiştirir, sonra ağaç yeniden `Program`'a döner.
- `lower` kancalardan sonra kalan her çekirdek dışı düğümü adıyla reddeder.
- `let ad[N]` yeni IR komutu gerektirmez: ardışık yerel yuvalara iner (Görev 1).
- Bağımlılık yönü değişmez: `uncle → erkin_meta → erkin_core → erkin_syntax`.

## Genel Kısıtlar

M1–M3'ün kısıtları aynen geçerli (`CLAUDE.md` ve [../m3/00-ortak.md](../m3/00-ortak.md)):
- sıfır dış crate, `unsafe` yok
- kod İngilizce; yorum, test ve teşhis Türkçe; teşhis metinleri yalnız `diag.rs`'te
- teşhiste çıkış kodu 2, stdout boş, dosya yazılmaz
- W^X; kontrat kodu ikiliye girmez
- TDD: önce test, başarısız olduğu **görülür**
- birleştirme öncesi `cargo test -q -- --test-threads=64` en az 5 tur

M4-1'e özgü:
- **Mevcut testler değişebilir** yalnız şu iki durumda, raporda listelenerek:
  (1) uygulama kodunda `a.b` artık E0006 değil, `Field` olarak okunur;
  (2) `/` ve `%` artık `Tok::Other` değil `Tok::Op`'tur. Teşhis kodları (E0006) korunur.
- **Teşhis kodları:** E0052–E0054 yeni. Sahipleri: Görev 1. Görev 2 yalnız E0045 kodlu yeni bir kurucu ekler.
- **Adım sınırı:** öbür kancalar 10M (`STEP_LIMIT`), `program` kancası 200M (`PROGRAM_STEP_LIMIT`).

## Paylaşılan arayüzler (sözleşme)

Paralel oturumlar bu imzaların üzerine kurar. Değiştirmek gerekiyorsa **dur ve PM'e sor.**

```rust
// erkin_syntax::ast  (Görev 1)
pub enum TypeExpr { Name(String, Span), Ptr(Box<TypeExpr>, Span), Array(Box<TypeExpr>, u64, Span) }
pub struct FnDef { pub name: String, pub params: Vec<String>,
    pub param_types: Vec<Option<TypeExpr>>,   // params ile aynı uzunluk
    pub ret: Option<TypeExpr>, pub body: Vec<Stmt>, pub span: Span }
pub struct StaticDef { pub name: String, pub size: Option<u64>, pub ty: Option<TypeExpr>, pub span: Span } // tam biri Some
Stmt::Let { name: String, ty: Option<TypeExpr>, value: Option<Expr>, span: Span }  // value None ⇒ ty Some
Stmt::LetBuf { name: String, size: u64, span: Span }        // let ad[N]
Stmt::Set { place: Expr, value: Expr, span: Span }          // place: Field | Index
Expr::Field { base: Box<Expr>, name: String, span: Span }
Expr::Index { base: Box<Expr>, index: Box<Expr>, span: Span }
Expr::Cast { expr: Box<Expr>, ty: TypeExpr, span: Span }
BinOp::Div, BinOp::Rem                                       // ast::BinOp'a eklenir
pub struct Decl { pub keyword: String, pub contract: String, pub form: Form, pub span: Span }
pub enum Form { Int(u64, Span), Name(String, Span), Expr(Expr), Type(TypeExpr), List(Vec<Form>, Span), Block(Vec<Stmt>, Span) }
// Program'a eklenen alan:
pub decls: Vec<Decl>
// ContractDef'e eklenen alan:
pub program_hook: Option<FnDef>                              // `program(p) { }`, tek parametre

// erkin_syntax::parser  (Görev 1)
pub trait FormHost {
    fn owns(&self, word: &str) -> Option<String>;
    fn expand(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic>;
    /// Üst seviye biçim. Varsayılan: Err(diag::no_contract_for(word, at)).
    fn expand_decl(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Decl, Diagnostic> { .. }
}
impl Cursor<'_, '_> { pub fn parse_type(&mut self) -> Result<TypeExpr, Diagnostic>; }

// erkin_core::ir  (Görev 2) — MetaFn'e eklenenler; from_name adı ve arity
Is "is" 2 · ChildCount "child_count" 1 · Child "child" 2 · IntValue "int_value" 1 ·
NameEq "name_eq" 2 · OpEq "op_eq" 2 · TypeOf "type_of" 1 · SetType "set_type" 2 ·
Replace "replace" 2 · Layer "layer" 0 ·                         // yalnız program kancasında
Map "map" 0 · MapGet "map_get" 2 · MapSet "map_set" 3 · MapHas "map_has" 2 ·
Load "load" 2 · Store "store" 3 · ParseType "parse_type" 1 · LetBuf "let_buf" 2 · StaticBuf "static_buf" 2

// erkin_meta::contract  (Görev 2)
pub struct LoadedContract { .., pub lower_hook: Option<FuncId>, pub program_hook: Option<FuncId>, .. }

// erkin_meta::vm  (Görev 2)
pub const PROGRAM_STEP_LIMIT: u64 = 200_000_000;
impl Vm { pub fn call_limited(&mut self, func: FuncId, args: &[u64], host: &mut dyn MetaHost, limit: u64) -> Result<u64, Diagnostic>; }
// call(..) = call_limited(.., STEP_LIMIT)

// erkin_core::lower  (Görev 3)
pub struct ContractIr { pub module: Module, pub parse_hook: Option<FuncId>,
    pub lower_hook: Option<FuncId>, pub program_hook: Option<FuncId> }

// erkin_meta::program  (Görev 4)
/// `set` içinde exposed olan ve program kancası bulunan kontratları set sırasıyla koşturur.
/// layer: 0 @metal, 1 @sys, 2 @app, 3 @script.
pub fn run_program_hooks(set: &ContractSet, prog: Program, layer: u64) -> Result<Program, Diagnostic>
```

Tasarım §5'teki `items(p)` ayrı fonksiyon olmadı: kökün (`program`) çocuklarıdır. `span_of` gereksiz çıktı: `meta.error(h, ..)` konumu zaten düğümden alır.

### Düğüm ağacı (Görev 4 uygular, M4-2 tüketir)

`is(h, "tür")` için tür adları ve `child(h, i)` sırası. "ad" sütunu `name_eq` ile, "sayı" `int_value` ile, "işleç" `op_eq` ile okunur; "tür" `type_of` ile okunur, `set_type` ile değişir.

| Tür adı | Kaynak | Çocuklar | ad / sayı / işleç / tür |
|---|---|---|---|
| `program` | `Program` | decl'ler, sonra static'ler, sonra fn'ler | — |
| `fn` | `FnDef` | 0: `list` (param'lar), 1: `block` (gövde) | ad; tür = dönüş |
| `param` | parametre | — | ad; tür |
| `static` | `StaticDef` | — | ad; sayı = boyut (türlüyse 0); tür |
| `decl` | `Decl` | 0: biçim (aşağıda) | ad = kelime |
| `block` · `list` | blok, `Form::List` | öğeler | — |
| `let` | `Let` | 0: değer (yoksa çocuk yok) | ad; tür |
| `let_buf` | `LetBuf` | — | ad; sayı = boyut |
| `assign` | `Assign` | 0: değer | ad |
| `set` | `Set` | 0: yer, 1: değer | — |
| `return` · `expr_stmt` | | 0: ifade | — |
| `if` | `If` | 0: koşul, 1: `block`, 2: `block` (else varsa) | — |
| `label` · `goto` | | — | ad |
| `raw` | `Raw` | — (opak) | — |
| `int` · `str` · `name` · `addr` | | — | sayı / — / ad / ad |
| `call` | `Call` | argümanlar | ad |
| `unary` · `binary` | | 0 (,1): işlenenler | işleç (`-` `~` / `+` … `/` `%`) |
| `field` | `Field` | 0: taban | ad = alan |
| `index` | `Index` | 0: taban, 1: indeks | — |
| `cast` | `Cast` | 0: ifade | tür = hedef |
| `type_name` · `type_ptr` · `type_array` | `TypeExpr` | ptr/array: 0: eleman | ad / — / sayı = N |

`Form` düğümleri: `Int` → `int`, `Name` → `name`, `Expr` → ifade düğümü, `Type` → tür düğümü, `List` → `list`, `Block` → `block`.

**`replace(h, x)` kuralları:**
- `x` bir düğüm tutamacı ya da kurucuyla yapılmış bir öğe olabilir. Kurucuyla yapılan düğümler `h`'nin konumunu alır; `child` ile alınan düğümler kendi konumlarını korur.
- `x = 0`: deyim, `decl`, `static` silinir. Silme ve `block` ile değiştirme **kanca sürerken indeks kaydırmaz**: düğüm boş/dolu bir `block` olur, düzleştirme ağaç `Program`'a dönerken yapılır.
- Tür uyuşmazlığı (ifade yerine deyim, ifadeyi silmek …) E0050.

## İnceleme Odağı

1. **`.` belirsizliği.** Kontrat dosyasında `meta.x(..)`/`base.x(..)` eskisi gibi; uygulamada `a.b` artık `Field`; `0..10` hâlâ aralık. → Görev 1.
2. **Atama ve indeks.** `x[i] = v` `Set`; `x[i]` deyim olarak `expr_stmt`; `let ad[N]` ve `static ad[N]` tampon; `-x as u32` = `(-x) as u32`; `/` ve `%` `*` ile aynı öncelikte. → Görev 1.
3. **Tampon.** `let buf[4096]` hem x86'da hem meta-VM'de çalışır, döngüde her geçişte yeniden sıfırlanır, adresi 8'e hizalıdır. → Görev 1 ve Görev 5.
4. **Kanca sürerken ağaç kararlılığı.** Silme ve blokla değiştirme indeksleri kaydırmaz; aynı düğüm tutamacı iki yere konursa ikisi de doğru kopyalanır. → Görev 4.
5. **Konumlar.** `program` kancasının kurduğu koddaki `lower` hatası doğru satırı gösterir; kalan çekirdek dışı düğümlerin teşhisi kendi konumunu taşır. → Görev 4 ve Görev 5.

## Görev dizini ve dalgalar

| # | Dosya | Konu | Alan | Bağlı | Dalga |
|---|---|---|---|---|---|
| 1 | [gorev-01.md](gorev-01.md) | lexer, AST, parser, `program(p)` ayrıştırma, `lower`'ın kalanları reddetmesi, `let ad[N]` | `erkin_syntax`, `erkin_core/lower.rs` (uygulama yolu) | — | ✅ ana dalda |
| 2 | [gorev-02.md](gorev-02.md) | `MetaFn` eklemeleri, `call_limited`, `LoadedContract` alanları, `map`/`load`/`store` | `erkin_core/ir.rs`, `erkin_meta/{vm,host,contract,expand,load}.rs` | — | ✅ ana dalda |
| 3 | [gorev-03.md](gorev-03.md) | `lower_contract` ve yükleyicide `program` kancası, `as` çekirdek kelimesi | `erkin_core/lower.rs` (kontrat yolu), `erkin_meta/load.rs` | 1, 2 | ✅ ana dalda |
| 4 | [gorev-04.md](gorev-04.md) | düğüm ağacı, `run_program_hooks`, program kancası meta fonksiyonları, `expand_decl`, `parse_type` | `erkin_meta/{program,host,expand}.rs` | 1, 2 | ✅ ana dalda |
| 5 | [gorev-05.md](gorev-05.md) | uncle entegrasyonu, e2e projeleri, `docs/spec.md` | `uncle`, `tests/m4/`, `docs` | 3, 4 | ✅ M4-1 tamam |

Dalga 1'de Görev 1 ve 2 farklı crate'lere dokunur; Görev 2 yalnız mevcut AST'i kullanır. Dalga 2'de Görev 3 ve 4 `erkin_meta`'da farklı dosyalardadır (`load.rs` ↔ `program.rs`/`host.rs`/`expand.rs`).

**Dalga 1'den not (PM):** `Cursor::expect_symbol("=")` artık çalışır (`=` ayrı belirteç `Tok::Eq`'dur). Uygulama yolunun `lower` kuralları kontrat kodunda da geçerli (ortak `lower_fn`).

**Dalga 2'den not (PM) — düğüm ağacı sözleşmesine eklenenler** (Görev 4'ün kararları; M4-2 bunlara dayanır):
- Adı olan her düğüm (`let`, `param`, `fn`, `call`, `name`, `field` …) `name_eq`'te, ad bekleyen kurucularda ve `map_*` anahtarında adıyla kullanılır.
- `is(0, ..)` 0 döner; düğüm olmayan tutamaç E0050.
- `set_type(static, T)` boyutu kaldırır (`static`'te boyut ile türden tam biri olur).
- Program kancasının `new_name`/`new_label` ürettiği adlar `$<kontrat>$p…` önekini alır.
- Kurucuyla yapılan öğe geçici konumla doğar, `replace` edildiği düğümün konumunu alır; yerleştirilen düğüm her seferinde derin kopyalanır.
