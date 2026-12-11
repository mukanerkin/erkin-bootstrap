# M3 — Kontrat Motoru — Uygulama Planı (ortak bölüm)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** Kontratları derleme anında koşturan meta-VM'i, meta API'yi ve agnostik parser'ı kurmak. Ardından `while` ile `for`'u çekirdekten çıkarıp kurulumla gelen kontratlar olarak yazmak.

**Tasarım (onaylı, tek kaynak):** [m3-kontrat-motoru.md](../../specs/m3-kontrat-motoru.md). Görev dosyaları oradaki § numaralarına atıf yapar; **görevinle ilgili bölümleri** oku.

**Mimari:**
- Yeni crate: `erkin_meta`. İçinde meta-VM, kontrat yükleme ve genişletici (expander) bulunur. `erkin_core`'a bağlıdır.
- Kontrat kaynağı uygulama koduyla aynı yoldan geçer: parse → `lower` → `ir::Module`. VM bu IR'ı yorumlar.
- Parser, kelime tablosundaki bir kelimeyi gördüğünde ayrıştırmayı `FormHost` trait'i üzerinden genişleticiye devreder. Dönen çekirdek deyimler yerinde açılır.
- Bağımlılık yönü:
  ```
  uncle → erkin_meta → erkin_core → erkin_syntax
  uncle → erkin_x86_64 → erkin_core
  ```

## Genel Kısıtlar

M1 ve M2'nin kısıtları aynen geçerli. Kaynak: [../m1/00-ortak.md](../m1/00-ortak.md) "Genel Kısıtlar" bölümü ve `CLAUDE.md`.
- sıfır dış crate
- kod İngilizce; yorum, test ve teşhis Türkçe
- teşhiste çıkış kodu 2 ve dosya yazılmaz
- teşhis metinleri yalnız `diag.rs`'te durur
- W^X
- TDD: önce test yazılır ve başarısız olduğu **görülür**

M3'e özgü:
- **Kontrat kodu ikiliye asla girmez.** Kod üretici `Inst::Meta`'yı görürse `unreachable!` ile durur. Uygulama kodunda `meta.` E0040 ile reddedildiği için bu kola ulaşılamaz.
- **Teşhis kodları E0040–E0050.** Anlamları tasarım §9'dadır. Kurucuların sahipleri:
  - Görev 1 (A oturumu): E0040, E0043, E0044, E0046–E0050 ve E0006'nın ipuçlu biçimi
  - Görev 3 (B oturumu): E0041, E0042, E0045

  İki oturum `diag.rs`'e paralel ekleme yapıyor. Birleştirmede oluşacak satır çakışmasını PM çözer.
- **Kurulum dizini** testlerde `UNCLE_CONTRACTS_DIR` ile verilir. Kullanıcı dizini `ERKIN_HOME` ile verilir. Testler bu değişkenleri yalnız **alt sürece** (`Command::env`) geçirir. Kendi süreç ortamını değiştirmez, çünkü paralel testlerde bu yarış doğurur.

## Paylaşılan arayüzler (sözleşme)

Paralel oturumlar bu imzaların üzerine kurar. Değiştirmek gerekiyorsa **dur ve PM'e sor.**

```rust
// erkin_syntax::ast  (Görev 1)
Expr::QualCall { ns: String, name: String, args: Vec<Expr>, span: Span }   // ns: "meta" | "base"
pub struct ContractFile { pub layers: Vec<(String, Span)>, pub contract: ContractDef }
pub struct ContractDef {
    pub name: String, pub extends: Option<(ExtendsTarget, Span)>,
    pub keywords: Vec<(String, Span)>, pub uses: Vec<(String, Span)>,
    pub parse_hook: Option<FnDef>, pub lower_hook: Option<FnDef>,  // FnDef.name "parse" / "lower", tek parametre
    pub helpers: Vec<FnDef>, pub span: Span,
}
pub enum ExtendsTarget { Name(String), Path(String) }
// Program'a eklenen alan:
pub expansions: Vec<(Span, String)>      // (kelimenin kaynak konumu, kontrat adı) — Görev 2 doldurur

// erkin_syntax::parser  (Görev 1–2)
pub fn parse_contract(src: &str, host: &dyn FormHost) -> Result<ContractFile, Diagnostic>
pub fn parse_with(src: &str, host: &dyn FormHost) -> Result<Program, Diagnostic>
pub fn parse(src: &str) -> Result<Program, Diagnostic>          // = parse_with(src, &mut NoForms)
pub struct NoForms;                                              // impl FormHost: owns → false
pub trait FormHost {
    fn owns(&self, word: &str) -> Option<String>;               // sahiplenen kontratın adı
    // &self: iç içe genişletmede aynı host'a expand sürerken yeniden girilir.
    // Değişen durum Cell/RefCell'de tutulur; cur çağrılırken hiçbir RefCell ödüncü açık kalmaz.
    fn expand(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic>;
}
pub struct Cursor<'a, 'h> { /* parser'a &mut */ }
impl Cursor<'_, '_> {
    pub fn parse_expr(&mut self) -> Result<Expr, Diagnostic>;
    pub fn parse_block(&mut self) -> Result<Vec<Stmt>, Diagnostic>;     // iç biçimleri de açar
    pub fn parse_ident(&mut self) -> Result<(String, Span), Diagnostic>;
    pub fn expect_word(&mut self, w: &str) -> Result<(), Diagnostic>;   // E0005
    pub fn expect_symbol(&mut self, s: &str) -> Result<(), Diagnostic>; // Op(s) bekler; E0005
    pub fn peek_word(&self, w: &str) -> bool;
    pub fn declared(&self, name: &str) -> bool;                         // tasarım §7 `declared`
    pub fn span(&self) -> Span;
}

// erkin_core::config  (Görev 2)
pub enum ContractRef { Name(String, Span), Path(String, Span) }
pub contracts: Vec<ContractRef>                                    // Config alanı; E0022 kalkar

// erkin_core::ir  (Görev 3)
Inst::Meta { func: MetaFn, args: u32 }                             // args → dönüş değeri
pub enum MetaFn { ParseExpr, ParseBlock, ParseIdent, ExpectWord, ExpectSymbol, PeekWord, Declared,
    Int, Name, Binary, Call, Let, Assign, ExprStmt, Label, Goto, IfNotGoto, Return,
    Block, BlockPush, NewLabel, NewName, List, ListPush, ListGet, ListLen, Error }
impl MetaFn { pub fn from_name(s: &str) -> Option<MetaFn>; pub fn arity(self) -> u32 }
// from_name: snake_case adlar ("parse_expr", "if_not_goto", "return", ...) — tasarım §7

// erkin_meta::contract  (Görev 3 — yalnız veri tipleri)
pub struct LoadedContract {
    pub name: String,
    pub chain: Vec<PathBuf>,             // [kendisi, alttaki, ...]
    pub module: erkin_core::ir::Module,  // kancalar + yardımcılar (+ base'in fonksiyonları)
    pub parse_hook: Option<FuncId>,      // None → varsayılan biçim (tasarım §3)
    pub lower_hook: FuncId,
    pub keywords: Vec<String>,
    pub layers: Vec<(String, Span)>,
}
pub struct ContractSet {
    pub contracts: Vec<LoadedContract>,
    pub keywords: HashMap<String, usize>, // TÜM yüklü kontratların kelimeleri
    pub exposed: Vec<bool>,               // config'te listelenmiş mi (yalnız `uses` ile gelen → false)
}

// erkin_meta::expand  (Görev 5)
impl<'c> Expander<'c> { pub fn new(set: &'c ContractSet, only_exposed: bool) -> Result<Expander<'c>, Diagnostic> }

// erkin_meta::vm  (Görev 3)
pub const STEP_LIMIT: u64 = 10_000_000;
pub trait MetaHost { fn call(&mut self, f: MetaFn, args: &[u64], mem: &Memory) -> Result<u64, Diagnostic>; }
pub struct Memory { .. }  impl Memory { pub fn read_cstr(&self, addr: u64) -> Result<Vec<u8>, Diagnostic>; }
pub struct Vm { .. }
impl Vm {
    pub fn load(module: Module, contract: &str) -> Result<Vm, Diagnostic>;   // E0041 taraması
    pub fn call(&mut self, func: FuncId, args: &[u64], host: &mut dyn MetaHost) -> Result<u64, Diagnostic>;
}
```

## İnceleme Odağı

1. **İç içe genişletme.** `for` gövdesinde `while` olabilir. `parse_block`, genişletmenin içinden çağrılan parser'ı yeniden kullanır; reentrancy bozulmamalı. → Görev 5 ve Görev 6.
2. **Aynı fonksiyonda iki `for i` döngüsü.** `declared` hem parser'ın kendi gördüğü `let`'leri hem de **genişletmeden dönen** `let`'leri hesaba katmalı. → Görev 2 ve Görev 6.
3. **Hijyen.** `new_name` ve `new_label` ile üretilen adlar kullanıcının adlarıyla ve birbirleriyle çakışmaz. İki ayrı `while`'ın etiketleri de çakışmamalı. → Görev 5 ve Görev 6.
4. **Bayt özdeşliği.** Kullanılmayan bir kontrat listelenmiş olsa da ikili bayt bayt aynı kalır. → Görev 6.
5. **Gölgeleme görünürlüğü ve zincir.** Proje, kullanıcı ve kurulum katmanlarının üçü birden: `extends` zinciri ve `base.lower`. → Görev 4 ve Görev 6.

## Görev dizini ve dalgalar

| # | Dosya | Konu | Alan | Bağlı | Dalga |
|---|---|---|---|---|---|
| 1 | [gorev-01.md](gorev-01.md) | `.`/`..`, `meta.`/`base.` çağrıları, kontrat dosyası parser'ı, teşhisler | `erkin_syntax` | — | ✅ ana dalda |
| 2 | [gorev-02.md](gorev-02.md) | `FormHost`/`Cursor`, devretme, `declared`, `expansions`; config `ContractRef` | `erkin_syntax/parser.rs`, `erkin_core/config.rs` | 1 | ✅ ana dalda |
| 3 | [gorev-03.md](gorev-03.md) | `Inst::Meta`, `MetaFn`, `erkin_meta` crate'i: tipler + VM; ELF sıfır segment | `erkin_core/ir.rs`, `erkin_meta`, `erkin_x86_64` | — | ✅ ana dalda |
| 4 | [gorev-04.md](gorev-04.md) | kontratı IR'a indirme, arama, `extends`/`base`, `uses` sırası, kelime tablosu | `erkin_core/lower.rs`, `erkin_meta/load.rs` | 1–3 | ✅ ana dalda |
| 5 | [gorev-05.md](gorev-05.md) | meta API (host), tutamaç arenası, genişletici (`FormHost` uygulaması) | `erkin_meta/host.rs`, `expand.rs` | 1–3 | ✅ ana dalda |
| 6 | [gorev-06.md](gorev-06.md) | uncle entegrasyonu, `contracts/while.erkin`, `for.erkin`, e2e, spec | `uncle`, `contracts/`, `docs` | 4, 5 | ✅ 3 · E (bu dalda) |
