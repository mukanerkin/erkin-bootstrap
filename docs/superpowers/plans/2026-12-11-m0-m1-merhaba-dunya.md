# M0 + M1 — İskelet ve Merhaba Dünya — Uygulama Planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** `uncle` CLI'ı kurmak ve tasarımdaki merhaba dünya programını LLVM, assembler, linker ya da libc kullanmadan, doğrudan x86-64 Linux ELF64'e derleyip çalıştırmak.

**Mimari:** Cargo workspace, dört crate:
- `erkin_syntax`: konum, teşhis, lexer, AST, parser
- `erkin_core`: config, yığın tabanlı çekirdek IR, AST→IR indirme
- `erkin_x86_64`: komut kodlayıcı, ELF yazıcı, IR→makine kodu
- `uncle`: CLI

Bağımlılık yönü tek yönlüdür: `uncle → erkin_x86_64 → erkin_core → erkin_syntax`.

**Teknoloji:** Rust 2021 (rustc 1.94), yalnız `std`, sıfır dış crate.

**Tasarım belgesi:** [docs/superpowers/specs/2026-12-11-uncle-design.md](../specs/2026-12-11-uncle-design.md). Bu plan oradan türetilir; uygulayıcı ikisini birlikte okur. Belgede §5 çekirdek dili, §6 uncle'ı, §8 yol haritasını anlatır.

## Genel Kısıtlar

- Hiçbir dış crate yok: `Cargo.toml`'larda `[dependencies]` yalnız workspace içi yollar.
- Tanımlayıcılar, dosya adları, crate adları **İngilizce**. Yorumlar, belge yorumları (`///`, `//!`), commit mesajları, teşhis metinleri **Türkçe**.
- Test fonksiyonlarının adları ASCII Türkçe (`bos_main_sifir_ile_cikar`); assert mesajları tam Türkçe.
- Teşhis biçimi: `hata[E0001]: <mesaj>` ardından `  --> <yol>:<satır>:<sütun>` (konum varsa). Teşhis olursa çıkış kodu **2**, stdout boş, çıktı dosyası **yazılmaz**.
- Tüm teşhis metinleri `erkin_syntax/src/diag.rs` içindeki kurucu fonksiyonlarda durur. Başka hiçbir yerde metin yazılmaz.
- Üretilen ELF'te hiçbir segment hem yazılabilir hem çalıştırılabilir olamaz (W^X).
- Sessizlik yasağı: tanınmayan her şey adıyla reddedilir.
- Commit mesajları Türkçe, gerekçeli, sonunda `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Kapsam: M1'in çekirdek alt kümesi

M1 tasarım §5 tablosunun yalnız şu kısmını uygular. Geri kalanı M2'de gelir.

- `@metal|@sys|@app|@script` satırı
- `fn ad(p1, p2) { ... }`
- `let x = ifade`
- `x = ifade`
- `return ifade`
- ifade deyimi
- ifadeler: tamsayı (ondalık, `0x`, `0b`), dize, ad, çağrı
- yerleşikler: `syscall(n, a0..a5)` ve `len("...")`
- kullanıcı fonksiyonuna çağrı

Bu alt kümenin dışında kalan her şey (`if`, operatörler, `load*` vb.) parser'da **teşhisle** reddedilir. Sessizce yok sayılmaz.

## İnceleme Odağı

Hiçbir görevin ana akışının kendiliğinden sınamadığı, kullanıcıyı en çok ısıracak beş durum. Her birinin testi ilgili göreve eklendi.

1. **UTF-8 dize:** `len("merhaba, dünya\n")` **16** olmalı (karakter değil bayt sayısı). Test Görev 4'te.
2. **Kaçış dizileri:** `\n \t \\ \" \0` çözülür. Bilinmeyen kaçış (`\q`) teşhis verir, olduğu gibi bırakılmaz. Test Görev 4'te.
3. **Taşan sayı:** `18446744073709551616` (u64::MAX+1) teşhis verir. `0xFFFFFFFFFFFFFFFF` kabul edilir. Test Görev 4'te.
4. **Proje yolu `.` veya sonda `/`:** proje adı kanonik dizin adından alınır. Test Görev 10'da.
5. **Hatalı kaynakta çıktı kalmaz:** kapanmamış dize ya da eksik `}` için satır:sütun teşhisi, çıkış 2, ve `target/` altında **dosya oluşmaz**. Önceki derlemeden kalan dosya da silinmez, ama üzerine yazılmaz. Test Görev 10'da.

---

### Görev 1: Workspace iskeleti ve `uncle help`

**Dosyalar:**
- Oluştur: `Cargo.toml` (workspace, `members = ["crates/*"]`, `resolver = "2"`)
- Oluştur: `crates/erkin_syntax/{Cargo.toml,src/lib.rs}`
- Oluştur: `crates/erkin_core/{Cargo.toml,src/lib.rs}`
- Oluştur: `crates/erkin_x86_64/{Cargo.toml,src/lib.rs}`
- Oluştur: `crates/uncle/{Cargo.toml,src/main.rs,src/cli.rs}`
- Oluştur: `crates/uncle/tests/cli.rs`
- Oluştur: `.gitignore` (`target/`, `cache/` — her seviyede)
- Oluştur: `README.md` (iki paragraf: ne olduğu, nasıl derlenip çalıştırılacağı)
- Oluştur: `CLAUDE.md` (≤40 satır: dil kuralı, teşhis kuralı, "ölçmeden çalışıyor denmez", `cargo test` ritüeli, belgelerin yeri)

**Arayüzler:**
- Üretir:
  - `uncle::cli::Command` enum: `Help`, `New { name: String }`, `Compile(BuildArgs)`, `Run(BuildArgs)`, `Test { source: PathBuf }`
  - `BuildArgs { source: PathBuf, to: Option<PathBuf>, as_name: Option<String>, with: Vec<(String, String)> }`
  - `pub fn parse_args(args: &[String]) -> Result<Command, String>`
- Komut biçimi tasarım §6'dakiyle aynı: `compile <kaynak> [to <dizin>] [as <ad>] [with -k:v ...]`. `to`, `as` ve `with` herhangi bir sırada gelebilir, her biri en fazla bir kez. `with`'ten sonraki her kelime `-anahtar:değer` biçiminde olmalı.

- [ ] **Adım 1: Başarısız testleri yaz** (`crates/uncle/src/cli.rs` içinde `#[cfg(test)]`)

```rust
#[test] fn compile_dort_bicim() {
    assert_eq!(parse_args(&s(&["compile","x"])), Ok(Command::Compile(BuildArgs{source:"x".into(),to:None,as_name:None,with:vec![]})));
    // "compile x to y as z with -os:linux" → to=Some("y"), as_name=Some("z"), with=[("os","linux")]
    // "compile x as z" → yalnız as_name
}
#[test] fn bilinmeyen_komut_reddedilir() { assert!(parse_args(&s(&["derle","x"])).unwrap_err().contains("derle")); }
#[test] fn with_bicimsiz_deger_reddedilir() { assert!(parse_args(&s(&["compile","x","with","os"])).is_err()); }
#[test] fn bos_arguman_help_dir() { assert_eq!(parse_args(&[]), Ok(Command::Help)); }
```

`crates/uncle/tests/cli.rs`:

```rust
#[test] fn help_cikis_sifir_ve_komutlari_listeler() {
    let o = Command::new(env!("CARGO_BIN_EXE_uncle")).arg("help").output().unwrap();
    assert!(o.status.success());
    let out = String::from_utf8(o.stdout).unwrap();
    for k in ["new","compile","run","test","help"] { assert!(out.contains(k)); }
}
#[test] fn bilinmeyen_komut_cikis_iki() { /* "uncle derle" → status.code()==Some(2), stderr "derle" içerir */ }
```

- [ ] **Adım 2: Çalıştır, başarısız olduğunu gör.** `cargo test -p uncle` → derleme hatası ya da FAIL.
- [ ] **Adım 3: Uygula.**
  - `parse_args` elle yazılır.
  - `main.rs`, `Help` için Türkçe yardım metnini stdout'a basar.
  - Ayrıştırma hatasında `hata: <mesaj>` stderr'e gider, çıkış kodu 2 olur.
  - Diğer komutlar bu görevde `todo!()` değil, `hata: '<komut>' henüz uygulanmadı` + çıkış 2 verir. Sessizlik yasağı.
- [ ] **Adım 4:** `cargo test` → hepsi PASS, `cargo build` sıfır uyarı.
- [ ] **Adım 5: Commit** — `git add -A && git commit` (mesaj: "M0: workspace iskeleti ve uncle help").

---

### Görev 2: Konum, teşhis kataloğu ve config

**Dosyalar:**
- Oluştur: `crates/erkin_syntax/src/span.rs`, `crates/erkin_syntax/src/diag.rs`
- Oluştur: `crates/erkin_core/src/config.rs`

**Arayüzler:**
- Üretir (`erkin_syntax::span`):
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub struct Span { pub line: u32, pub col: u32 }`
  - Satır ve sütun 1 tabanlıdır. Sütun **karakter** sayar, bayt değil.
- Üretir (`erkin_syntax::diag`):
  - `pub struct Diagnostic { pub code: &'static str, pub message: String, pub span: Option<Span> }`
  - `impl Diagnostic { pub fn render(&self, path: &str) -> String }`
  - Katalog = bu modüldeki `pub fn` kurucular. Her biri tek bir kod döndürür. Bu planın kullandığı kodlar şunlar; sonraki görevler yalnız bunları çağırır, yenisini eklerse buraya ekler:

| Kod | Kurucu | Mesaj (Türkçe, öz) |
|---|---|---|
| E0001 | `unexpected_char(c, span)` | beklenmeyen karakter `c` |
| E0002 | `unterminated_string(span)` | kapanmamış dize |
| E0003 | `unknown_escape(c, span)` | bilinmeyen kaçış `\c` |
| E0004 | `number_overflow(text, span)` | sayı 64 bite sığmıyor |
| E0005 | `expected(what, found, span)` | `what` bekleniyordu, `found` bulundu |
| E0006 | `not_in_core_yet(word, span)` | `word` çekirdekte yok; bir kontrat gerektirir |
| E0007 | `unknown_name(name, span)` | tanımsız ad |
| E0008 | `duplicate_name(name, span)` | ad zaten tanımlı |
| E0009 | `arity(name, expected, found, span)` | argüman sayısı uymuyor |
| E0010 | `missing_main()` | `main` fonksiyonu yok |
| E0011 | `layer_too_low(config, found, span)` | config katmanı kaynaktakinden düşük |
| E0012 | `unknown_layer(name, span)` | tanınmayan katman |
| E0013 | `len_needs_string(span)` | `len` yalnız dize sabiti alır |
| E0014 | `too_many_syscall_args(n, span)` | syscall en fazla 6 argüman alır |
| E0020 | `config_unknown_key(key, span)` | bilinmeyen config anahtarı |
| E0021 | `config_bad_value(key, value, span)` | geçersiz değer |
| E0022 | `contracts_not_yet(span)` | kontrat motoru M3'te gelecek; `contracts` boş olmalı |
| E0030 | `io(path, err)` | dosya okunamadı/yazılamadı |
| E0031 | `project_entry_missing(path)` | giriş dosyası yok |

- Üretir (`erkin_core::config`):
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)] pub enum Layer { Metal, Sys, App, Script }`. Sıra tasarım §4.5.1'deki gibi.
  - `impl Layer { pub fn parse(s: &str) -> Option<Layer> }`
  - `pub struct Config { pub layer: Layer, pub target: String, pub profile: String, pub contracts: Vec<String> }`
  - Varsayılanlar: `Metal`, `"x86_64-linux-elf"`, `"none"`, boş.
  - `pub fn parse_config(text: &str) -> Result<Config, Diagnostic>`

- [ ] **Adım 1: Başarısız testleri yaz.**

```rust
// diag.rs
#[test] fn render_konumlu() {
    let d = unknown_name("x", Span{line:3,col:7});
    assert_eq!(d.render("src/a.erkin"), "hata[E0007]: tanımsız ad: `x`\n  --> src/a.erkin:3:7\n");
}
// config.rs
#[test] fn tam_config() {
    let c = parse_config("layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = []\n// yorum\n").unwrap();
    assert_eq!(c.layer, Layer::Sys);
}
#[test] fn bos_config_varsayilanlar() { assert_eq!(parse_config("").unwrap().layer, Layer::Metal); }
#[test] fn bilinmeyen_anahtar() { assert_eq!(parse_config("arch = x").unwrap_err().code, "E0020"); }
#[test] fn hedef_yalniz_x86_64_linux_elf() { assert_eq!(parse_config("target = arm64").unwrap_err().code, "E0021"); }
#[test] fn profil_yalniz_none() { assert_eq!(parse_config("profile = rocket").unwrap_err().code, "E0021"); }
#[test] fn kontrat_listesi_bos_olmali() { assert_eq!(parse_config("contracts = [while]").unwrap_err().code, "E0022"); }
#[test] fn katman_sirasi() { assert!(Layer::Metal < Layer::Sys && Layer::App < Layer::Script); }
```

- [ ] **Adım 2:** `cargo test -p erkin_syntax -p erkin_core` → FAIL.
- [ ] **Adım 3: Uygula.**
  - Config dilbilgisi satır tabanlıdır: `anahtar = değer`, `anahtar = [a, b]`, `//` yorumu, boş satır.
  - Bu ayrıştırıcı lexer'dan bağımsız, küçük ve elle yazılır. Config M3'te tam Erkin olunca lexer'a taşınır.
- [ ] **Adım 4:** testler PASS.
- [ ] **Adım 5: Commit** ("M0: teşhis kataloğu ve config").

---

### Görev 3: `uncle new`

**Dosyalar:**
- Oluştur: `crates/uncle/src/new.rs`
- Değiştir: `crates/uncle/src/main.rs` (komutu bağla)
- Test: `crates/uncle/tests/cli.rs`

**Arayüzler:**
- Üretir: `pub fn create_project(parent: &Path, name: &str) -> Result<PathBuf, Diagnostic>`
- Oluşturduğu dosyalar:
  - `<ad>/src/<ad>.erkin`: tasarım §5'teki merhaba dünya, kelimesi kelimesine
  - `<ad>/src/config.erkin`: `layer = metal`, `target = x86_64-linux-elf`, `profile = none`, `contracts = []`
  - `<ad>/tests/merhaba.erkin`: aynı program, başında `// beklenen-cikis: 0` ve `// beklenen-stdout: merhaba, dünya\n`
  - `<ad>/src/contracts/` (boş dizin)
- Ad kuralı: `[a-z0-9_-]+`, en az bir karakter. Hedef dizin zaten varsa teşhis verilir, **hiçbir şey ezilmez**.

- [ ] **Adım 1: Testleri yaz.** Geçici dizin olarak `std::env::temp_dir()` altında süreç kimliğiyle benzersiz bir dizin kullan.

```rust
#[test] fn new_proje_iskeleti_olusturur()   // dört yol var mı, config içeriği parse_config ile geçerli mi
#[test] fn new_var_olan_dizini_ezmez()        // ikinci çağrı çıkış 2, ilk dosyanın içeriği aynı
#[test] fn new_gecersiz_ad_reddedilir()       // "Merhaba Dünya" → çıkış 2
```

- [ ] **Adım 2:** FAIL.
- [ ] **Adım 3:** Uygula. `uncle new` çalışma dizininde oluşturur.
- [ ] **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M0: uncle new").

---

### Görev 4: Lexer

**Dosyalar:**
- Oluştur: `crates/erkin_syntax/src/lexer.rs`

**Arayüzler:**
- Üretir:
  - `#[derive(Debug, Clone, PartialEq)] pub enum Tok { Ident(String), Int(u64), Str(Vec<u8>), At, LParen, RParen, LBrace, RBrace, Comma, Eq, Newline, Other(char), Eof }`
  - `pub struct Token { pub tok: Tok, pub span: Span }`
  - `pub fn lex(src: &str) -> Result<Vec<Token>, Diagnostic>`
- `Other(char)`: operatör karakterleri gibi M1'in tanımadığı noktalama. Lexer bunları reddetmez; parser `E0006` ile adıyla reddeder. Böylece M2'de lexer değişmeden operatör eklenir.
- Kurallar:
  - Ardışık `Newline`'lar teke indirilir.
  - `//` satır sonuna kadar atlanır.
  - Tanımlayıcı `[A-Za-z_][A-Za-z0-9_]*`. ASCII dışı tanımlayıcı karakteri `E0001` verir.
  - Dize içeriği UTF-8 baytlarıdır.

- [ ] **Adım 1: Testleri yaz.** İnceleme Odağı 1–3 bunlardır.

```rust
#[test] fn utf8_dize_bayt_uzunlugu() { assert_eq!(str_of(r#""merhaba, dünya\n""#).len(), 16); }
#[test] fn kacislar() { assert_eq!(str_of(r#""a\n\t\\\"\0""#), b"a\n\t\\\"\0".to_vec()); }
#[test] fn bilinmeyen_kacis() { assert_eq!(lex(r#""\q""#).unwrap_err().code, "E0003"); }
#[test] fn kapanmamis_dize_konumlu() { let e = lex("\n  \"abc").unwrap_err(); assert_eq!((e.code, e.span), ("E0002", Some(Span{line:2,col:3}))); }
#[test] fn sayilar() { /* "42 0x2A 0b101010 0xFFFFFFFFFFFFFFFF" → 42,42,42,u64::MAX */ }
#[test] fn tasan_sayi() { assert_eq!(lex("18446744073709551616").unwrap_err().code, "E0004"); }
#[test] fn yorum_ve_satir_sonu() { /* "a // x\n\n\nb" → Ident(a), Newline, Ident(b), Eof */ }
#[test] fn operator_other_olur() { /* "a + b" içinde Tok::Other('+') */ }
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: lexer").

---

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

---

### Görev 6: Çekirdek IR ve indirme (ad çözümleme, katman denetimi)

**Dosyalar:**
- Oluştur: `crates/erkin_core/src/ir.rs`, `crates/erkin_core/src/lower.rs`

**Arayüzler:**
- Tüketir: `erkin_syntax::ast::*`, `Config`, `Layer`
- Üretir (`ir.rs`). Yığın tabanlı ve hedeften bağımsızdır; her komut değer yığınını tasarım §5'teki anlamla değiştirir:

```rust
pub type FuncId = usize;
pub type StrId = usize;
pub struct Module { pub functions: Vec<Function>, pub strings: Vec<Vec<u8>>, pub main: FuncId }
pub struct Function { pub name: String, pub params: u32, pub locals: u32, pub body: Vec<Inst> }
pub enum Inst {
    PushInt(u64),              // → v
    PushStr(StrId),            // → adres
    LoadLocal(u32),            // → v
    StoreLocal(u32),           // v →
    LoadParam(u32),            // → v
    StoreParam(u32),           // v →
    Call { func: FuncId, args: u32 },  // a0..an-1 → dönüş
    Syscall { args: u8 },      // nr a0..ak-1 → dönüş   (args = k, 0..=6)
    Drop,                      // v →
    Return,                    // v → (fonksiyondan çıkar)
}
```

- Üretir: `pub fn lower(prog: &Program, cfg: &Config) -> Result<Module, Diagnostic>`
- Kurallar:
  - Katman denetimi: her `@ad` için `Layer::parse` başarısızsa `E0012`. `cfg.layer < en yüksek` ise `E0011`.
  - Ad çözümleme: önce parametreler, sonra yereller. Aynı fonksiyonda ikinci `let x` ya da parametreyle aynı adda `let` → `E0008`. İki aynı adlı fonksiyon da `E0008`.
  - `syscall` ve `len` yerleşiktir ve kullanıcı fonksiyonu olarak tanımlanamaz (`E0008`).
  - `len("...")` indirme anında `PushInt(bayt sayısı)` olur. Argüman dize sabiti değilse `E0013`.
  - Aynı içerikli dizeler tek `StrId` paylaşır.
  - Fonksiyon gövdesi `Return` ile bitmiyorsa sonuna `PushInt(0), Return` eklenir.

- [ ] **Adım 1: Testleri yaz.**

```rust
#[test] fn merhaba_ir()           // main gövdesi: PushStr(0), StoreLocal(0), PushInt(1), PushInt(1), LoadLocal(0), PushInt(16), Syscall{args:3}, Drop, PushInt(0), Return
#[test] fn tanimsiz_ad()          // E0007
#[test] fn tanimsiz_fonksiyon()   // E0007
#[test] fn arity()                // "fn f(a){return a} fn main(){return f(1,2)}" → E0009
#[test] fn yinelenen_let()        // E0008
#[test] fn main_yok()             // E0010
#[test] fn katman_dusuk()         // config Metal, kaynakta @sys → E0011
#[test] fn katman_bilinmeyen()    // @kernel → E0012
#[test] fn syscall_yedi_arguman() // E0014
#[test] fn ortuk_return_sifir()   // "fn main() { }" → [PushInt(0), Return]
#[test] fn ayni_dize_tek_kayit()  // iki "a" → strings.len()==1
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: çekirdek IR ve indirme").

---

### Görev 7: x86-64 komut kodlayıcı

**Dosyalar:**
- Oluştur: `crates/erkin_x86_64/src/encode.rs`

**Arayüzler:**
- Üretir:
  - `#[derive(Clone, Copy)] pub enum Reg { Rax, Rcx, Rdx, Rbx, Rsp, Rbp, Rsi, Rdi, R8, R9, R10, R11 }` (donanım numarası sırasıyla)
  - `pub struct Asm { pub code: Vec<u8> }` ve şu metotlar. Her biri tek bir komut yayar:

| Metot | Komut | Beklenen bayt (Intel SDM) |
|---|---|---|
| `mov_imm64(Rax, v)` | `mov r64, imm64` | `48 B8 +v(8)` · R8 için `49 B8` |
| `mov_rr(Rdi, Rax)` | `mov rdi, rax` | `48 89 C7` |
| `push(Rax)` / `push(Rbp)` / `push(R8)` | `push r64` | `50` / `55` / `41 50` |
| `pop(Rdi)` / `pop(R10)` | `pop r64` | `5F` / `41 5A` |
| `mov_load_rbp(Rax, d)` | `mov rax, [rbp+d32]` | `48 8B 85 +d(4)` |
| `mov_store_rbp(d, Rax)` | `mov [rbp+d32], rax` | `48 89 85 +d(4)` |
| `lea_rip(Rax) -> usize` | `lea rax, [rip+d32]` | `48 8D 05 00 00 00 00`; disp32 alanının ofsetini döndürür |
| `call_rel32() -> usize` | `call rel32` | `E8 00 00 00 00`; disp ofsetini döndürür |
| `sub_rsp_imm32(n)` | `sub rsp, imm32` | `48 81 EC +n(4)` |
| `add_rsp_imm32(n)` | `add rsp, imm32` | `48 81 C4 +n(4)` |
| `mov_rr(Rbp, Rsp)` | `mov rbp, rsp` | `48 89 E5` |
| `leave()` · `ret()` · `syscall()` | | `C9` · `C3` · `0F 05` |
| `patch_rel32(at, target)` | disp = target − (at+4) | — |

- [ ] **Adım 1: Testleri yaz.** Tablonun her satırı için bir test. Beklenen baytlar tablodan, yani kılavuzdan gelir; kodlayıcının çıktısından kopyalanmaz.

```rust
#[test] fn mov_imm64_rax() { let mut a = Asm::new(); a.mov_imm64(Reg::Rax, 0x1122334455667788); assert_eq!(a.code, [0x48,0xB8,0x88,0x77,0x66,0x55,0x44,0x33,0x22,0x11]); }
#[test] fn pop_r10_rex_b() { /* [0x41,0x5A] */ }
#[test] fn patch_rel32_geri_atlama() { /* at=1, target=0 → disp = -5 → FB FF FF FF */ }
// ... tablonun geri kalanı
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula (REX.W + REX.B hesabı, ModRM). **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: x86-64 kodlayıcı").

---

### Görev 8: ELF64 yazıcı (W^X)

**Dosyalar:**
- Oluştur: `crates/erkin_x86_64/src/elf.rs`

**Arayüzler:**
- Üretir:
  - `pub const BASE: u64 = 0x400000;`
  - `pub struct Layout { pub text_vaddr: u64, pub rodata_vaddr: u64 }`
  - `pub fn layout(text_len: usize) -> Layout`. Metin, başlıklarla birlikte ilk sayfada başlar. Rodata, metnin bittiği yerden sonraki 0x1000 sınırına hizalanır, hem dosyada hem bellekte.
  - `pub fn write_elf(text: &[u8], rodata: &[u8], entry: u64) -> Vec<u8>`
- Yapı: ELF64, `ET_EXEC`, `EM_X86_64` (0x3E), iki `PT_LOAD`:
  - metin: `PF_R|PF_X` (5)
  - rodata: `PF_R` (4)
  - `p_align` 0x1000
  - section header yok (`e_shnum = 0`)

- [ ] **Adım 1: Testleri yaz.**

```rust
#[test] fn elf_kimligi()       // ilk 4 bayt 7F 45 4C 46, EI_CLASS=2, EI_DATA=1, e_type=2, e_machine=0x3E
#[test] fn iki_segment_wx_yok() // e_phnum=2; bayraklar [5,4]; hiçbir segmentte (flags & 2 != 0 && flags & 1 != 0) yok
#[test] fn rodata_hizali()      // rodata p_offset % 0x1000 == 0 ve p_vaddr - p_offset == BASE
#[test] fn giris_adresi()       // e_entry == verilen entry
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: ELF64 yazıcı, W^X").

---

### Görev 9: IR → makine kodu ve `_start`

**Dosyalar:**
- Oluştur: `crates/erkin_x86_64/src/codegen.rs`
- Değiştir: `crates/erkin_x86_64/src/lib.rs`. `pub fn compile(module: &Module) -> Vec<u8>` (ELF baytları) burada açılır.

**Arayüzler:**
- Tüketir: `erkin_core::ir::*`, `Asm`, `layout`, `write_elf`
- Üretir: `pub fn compile(module: &erkin_core::ir::Module) -> Vec<u8>`
- **Çağrı biçimi** (tasarım §5, mühendis önerisi):
  - Argümanlar soldan sağa değerlendirilip push edilir. Çağıran, dönüşten sonra `add rsp, 8*n` ile temizler.
  - Dönüş değeri `rax`'tadır.
  - Parametre `i` (0 tabanlı, n parametre): `[rbp + 16 + 8*(n-1-i)]`.
  - Yerel `j`: `[rbp - 8*(j+1)]`.
  - Çerçeve boyutu `8*locals`, 16'ya yuvarlanır. Sıfırsa `sub` yayılmaz.
- **Yığın modeli:** her `Push*` sonucu `rax`'a koyup `push rax` yapar. `Return` = `pop rax; leave; ret`.
- **Syscall:**
  - k argüman için `pop` sırası: önce `a(k-1)`, …, `a0`, en son `nr → rax`.
  - Argüman yazmaçları sırayla `rdi, rsi, rdx, r10, r8, r9`.
  - Sonra `syscall; push rax`.
- **Dizeler:**
  - Rodata'ya sırayla, her biri NUL ile biterek yazılır.
  - `PushStr` = `lea rax,[rip+d]`. `d`, iki geçişle yamalanır: önce metin, sonra adresler.
- **`_start`** metnin başındadır ve tam olarak şudur:

  ```
  call main
  mov rdi, rax
  mov rax, 60
  syscall
  ```

  Baytları: `E8 rel32` · `48 89 C7` · `48 B8 3C 00 00 00 00 00 00 00` · `0F 05`. `argc`/`argv` saklama M2'ye kalır.

- [ ] **Adım 1: Testleri yaz.** Gerçek çalıştırmalı uçtan uca testlerdir. Kaynaktan `erkin_syntax::parse` → `erkin_core::lower` → `compile` zinciri kurulur. `erkin_syntax`, `erkin_x86_64`'ün `[dev-dependencies]`'ine yol olarak eklenir. Çıktıyı geçici dosyaya yaz, `chmod 755` yap ve çalıştır.

```rust
#[test] fn return_42_cikis_kodu()                // fn main(){return 42} → çıkış 42
#[test] fn merhaba_dunya_stdout()                // tasarım §5 programı → stdout "merhaba, dünya\n", çıkış 0
#[test] fn parametre_sirasi()                    // fn f(a,b){return b} fn main(){return f(3,7)} → 7
#[test] fn yerel_atama()                         // let x = 5 / x = 9 / return x → 9
#[test] fn ic_ice_cagri_yigini_bozmaz()          // fn g(a){return a} fn f(a,b){return g(b)} fn main(){ f(1,2) return f(4,5) } → 5
#[test] fn start_baytlari()                      // ELF'in giriş adresindeki ilk 1 bayt E8, ardından 48 89 C7 48 B8 3C…
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: kod üretici ve _start").

---

### Görev 10: `uncle compile` — boru hattını bağla

**Dosyalar:**
- Oluştur: `crates/uncle/src/build.rs`
- Değiştir: `crates/uncle/src/main.rs`

**Arayüzler:**
- Tüketir: `parse`, `parse_config`, `lower`, `erkin_x86_64::compile`, `BuildArgs`
- Üretir:
  - `pub struct Project { pub root: PathBuf, pub name: String }`
  - `pub fn resolve_project(source: &Path) -> Result<Project, Diagnostic>`. `canonicalize` yapar; ad = son yol bileşeni.
  - `pub fn build_file(entry: &Path, config: &Path) -> Result<Vec<u8>, (PathBuf, Diagnostic)>`. Teşhisle birlikte, teşhisin ait olduğu dosyanın yolunu döndürür.
  - `pub fn compile(args: &BuildArgs) -> Result<PathBuf, ()>`. Teşhisi kendisi stderr'e basar.
- Kurallar:
  - Giriş `<root>/src/<name>.erkin`. Yoksa `E0031`.
  - Çıktı `to` ya da `<root>/target/`, ad `as` ya da `<name>`. Linux'ta uzantı yok, izin 0755.
  - `with` anahtarları M1'de: `-layer:X` config'i ezer. Başka herhangi bir anahtar `E0021` verir.
  - **Çıktı yalnız başarıda yazılır.** Önce geçici `.<ad>.tmp` dosyasına yazılır, sonra `rename` edilir.
  - Teşhiste yol, kullanıcının verdiği köke göreli basılır.

- [ ] **Adım 1: Testleri yaz** (`crates/uncle/tests/cli.rs`). İnceleme Odağı 4–5 bunlardır.

```rust
#[test] fn new_sonra_compile_sonra_calistir()  // uncle new p; uncle compile p → p/target/p var, çalışınca stdout "merhaba, dünya\n"
#[test] fn nokta_ile_derleme()                  // current_dir(p) ile "compile ." → p/target/p
#[test] fn sonda_egik_cizgi()                   // "compile p/" → ad "p"
#[test] fn to_ve_as()                           // "compile p to <tmp>/out as z" → <tmp>/out/z
#[test] fn hatali_kaynakta_cikti_yok()          // src'ye kapanmamış dize yaz → çıkış 2, stderr "E0002" ve ":satır:sütun", target/p yok
#[test] fn hatali_kaynak_eski_ciktiyi_ezmez()   // önce başarılı derle, sonra boz, tekrar derle → eski dosya baytları aynı
#[test] fn with_layer_ezer()                    // kaynakta @sys, config metal → E0011; "with -layer:sys" ile başarılı
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: uncle compile").

---

### Görev 11: `uncle run`

**Dosyalar:**
- Değiştir: `crates/uncle/src/build.rs`, `crates/uncle/src/main.rs`

**Arayüzler:**
- Üretir: `pub fn run(args: &BuildArgs) -> i32`. Dönen değer, çalıştırılan programın çıkış kodudur.
- Kurallar:
  - Tasarım §6'ya göre derleme çıktısı `<root>/cache/<ad>`'a gider. `to` verilirse `E0021` ("run çıktı dizini almaz").
  - Program stdin/stdout/stderr devralınarak çalıştırılır.
  - uncle'ın çıkış kodu, programın çıkış kodudur. Program sinyalle ölürse `128 + sinyal`.
  - Derleme teşhisinde 2 döner ve program çalıştırılmaz.

- [ ] **Adım 1: Testleri yaz.**

```rust
#[test] fn run_stdout_ve_cikis()     // uncle run p → stdout "merhaba, dünya\n", çıkış 0, p/cache/p var, p/target yok
#[test] fn run_cikis_kodunu_tasir()  // main return 7 → uncle çıkışı 7
#[test] fn run_hatada_calistirmaz()  // bozuk kaynak → çıkış 2, stdout boş
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: uncle run").

---

### Görev 12: `uncle test`, uçtan uca test projesi ve dil tanımı

**Dosyalar:**
- Oluştur: `crates/uncle/src/test.rs`
- Değiştir: `crates/uncle/src/main.rs`
- Oluştur: `tests/e2e/src/e2e.erkin`, `tests/e2e/src/config.erkin`
- Oluştur: `tests/e2e/tests/{merhaba,cikis_kodu,parametreler,yereller,utf8_len}.erkin`
- Oluştur: `crates/uncle/tests/e2e.rs`
- Oluştur: `docs/spec.md`. Dilin **bugünkü** tanımıdır: M1 alt kümesi, çağrı biçimi, `_start` baytları, teşhis kodları tablosu. Tasarım belgesine bağlantı verir.

**Arayüzler:**
- Üretir: `pub fn test(source: &Path) -> i32`
- Kurallar:
  - `<root>/tests/*.erkin` ad sırasıyla bulunur.
  - Her dosya, projenin config'iyle tek başına bir program olarak derlenir. Çıktı `<root>/cache/tests/<dosya>`'ya yazılır.
  - Başlık yorumları:
    - `// beklenen-cikis: N`: zorunlu.
    - `// beklenen-stdout: ...`: isteğe bağlı. Değerdeki `\n` kaçışları çözülür.
  - `beklenen-cikis` başlığı eksikse o dosya **başarısız** sayılır. Sessizce geçilmez.
  - Çıktı biçimi, dosya başına `ok   <ad>` ya da `HATA <ad>: <neden>`. Sonunda `<geçen>/<toplam> geçti`.
  - Hepsi geçerse çıkış 0, değilse 1, derleme teşhisi varsa 2.

- [ ] **Adım 1: Testleri yaz.**

```rust
// crates/uncle/tests/e2e.rs
#[test] fn e2e_projesi_gecer()               // uncle test tests/e2e → çıkış 0, stdout "5/5 geçti"
#[test] fn yanlis_beklenti_basarisiz()       // geçici projede beklenen-cikis: 1 ama program 0 döner → çıkış 1, "HATA"
#[test] fn beklenti_basligi_zorunlu()        // başlıksız dosya → çıkış 1
```

`tests/e2e/tests/utf8_len.erkin`, `len("ü")` değerini çıkış kodu olarak döndürür ve `// beklenen-cikis: 2` taşır.

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula; `docs/spec.md`'yi yaz. **Adım 4:** `cargo test` hepsi PASS, sıfır uyarı.
- [ ] **Adım 5: Doğrulama.** Elle şunları çalıştır ve çıktıyı commit mesajına yaz:

```bash
cargo build --release
cd "$(mktemp -d)" && /z/erkin-lang/target/release/uncle new merhaba && /z/erkin-lang/target/release/uncle run merhaba; echo "cikis=$?"
```

Beklenen: `merhaba, dünya` ve `cikis=0`.

- [ ] **Adım 6: Commit** ("M1 tamam: uncle test, e2e projesi, dil tanımı").
