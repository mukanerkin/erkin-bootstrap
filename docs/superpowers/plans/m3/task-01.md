### Görev 1: Nokta işleçleri, nitelikli çağrılar, kontrat dosyası parser'ı, teşhisler

**Tasarım:** §3, §9

**Dosyalar:** `crates/erkin_syntax/src/{lexer,ast,parser,diag}.rs`

**Üretir:**
- `00-shared.md`'deki `Expr::QualCall`, `ContractFile`, `ContractDef`, `ExtendsTarget` tipleri.
- `parse_contract`. Bu görevde gövde içi biçim devretmesi henüz yoktur; `host` parametresi alınır ama Görev 2'ye kadar yalnız imzada durur.
- `Program.expansions` alanı. Bu görevde hep boş kalır.

**Kurallar:**
- **Lexer:**
  - `..` → `Op("..")`, tek `.` → `Op(".")`. En uzun eşleşme önce gelir.
  - `0..10` ifadesi `Int(0)`, `Op("..")`, `Int(10)` olarak okunur.
- **Uygulama kodu (`parse` / `parse_with`):**
  - `meta.x(...)` ya da `base.x(...)` görülürse E0040.
  - Uygulama kodunda başka herhangi bir `.` E0006 verir.
  - Üst seviyede `contract` görülürse E0040.
- **Kontrat dosyası (`parse_contract`):**
  - İzin verilen yapılar: `@katman` satırları, ardından **tam bir** `contract <ad> [extends <ad> | extends "<yol>"] { ... }` bildirimi. Fazlası ya da eksiği E0005.
  - Gövdedeki öğeler herhangi bir sırada gelebilir:
    - `keywords [a, b]`
    - `uses [a, b]`
    - `parse(p) { }`
    - `lower(p) { }`
    - `fn ad(..) { }`
  - `parse` ve `lower` tam olarak **bir** parametre alır, aksi halde E0009. Her biri en fazla bir kez yazılabilir, aksi halde E0008.
  - İfade içinde `meta.<ad>(...)` ve `base.<ad>(...)` `QualCall` olarak okunur. `<ad>` bir anahtar kelime de olabilir (`meta.return`, `meta.let`).
  - `meta.`/`base.` dışında bir nitelik (`foo.bar()`) E0006 verir.
- **Teşhisler:**
  - E0040, E0043, E0044, E0046–E0050 için kurucular eklenir. Metinleri tasarım §9'dan alınır.
  - `no_contract_for(word, span)` kurucusu eklenir. Kodu E0006'dır. Mesaj: "`<w>` sözdizimini tanıyan bir kontrat yok; config.erkin'deki `contracts` listesine eklemeyi unuttun mu?"
  - E0046 kurucusu aranan yolların listesini alır: `contract_not_found(name, &[String], span)`.

- [ ] **Adım 1: Başarısız testleri yaz**

```rust
#[test] fn iki_nokta_operator()           // "0..10" → Int(0), Op(".."), Int(10)
#[test] fn uygulamada_meta_reddedilir()    // parse("fn main() { meta.int(1) }") → E0040
#[test] fn uygulamada_nokta_reddedilir()   // "a.b" → E0006
#[test] fn kontrat_tam_bicim()             // tasarım §3'teki for örneği (yorumsuz hali) → name "for", keywords [for], uses [while], parse_hook Some, lower_hook Some
#[test] fn kontrat_extends_ad_ve_yol()     // `extends while` → Name; `extends "v/x.erkin"` → Path
#[test] fn kontrat_meta_return_anahtar()   // lower gövdesinde `return meta.return(meta.int(0))` → QualCall{ns:"meta", name:"return"}
#[test] fn kontrat_iki_lower()             // E0008
#[test] fn kontrat_hook_iki_parametre()    // `lower(a, b) {}` → E0009
#[test] fn kontrat_dosyasinda_iki_contract() // E0005
#[test] fn kontrat_yabanci_nitelik()        // `foo.bar()` → E0006
```

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Uygula.
- [ ] **Adım 4:** `cargo test -p erkin_syntax` → PASS. M1 ve M2 testleri değişmeden geçmeli.
- [ ] **Adım 5: Commit** ("M3 Görev 1: nokta işleçleri ve kontrat dosyası sözdizimi").
