### Görev 1: Çekirdek yeni biçimleri okur; `lower` kalanları reddeder; `let ad[N]`

**Tasarım:** §4, §8

**Dosyalar:** `crates/erkin_syntax/src/{lexer,ast,parser,diag}.rs`, `crates/erkin_core/src/lower.rs` (uygulama yolu: `lower`). Derlemeyi korumak için `erkin_meta/src/host.rs`'teki `expr_span` gibi kapsamlı `match`'lere yalnız yeni kollar eklenir.

**Üretir:** `00-shared.md`'deki bütün `erkin_syntax::ast` tipleri, `FormHost::expand_decl` (varsayılan gövdeli), `Cursor::parse_type`, `ContractDef.program_hook`, E0052–E0054 kurucuları.

**Kurallar — lexer:**
- `:` → `Op(":")`, `;` → `Op(";")`, `->` → `Op("->")` (en uzun eşleşme), `/` → `Op("/")`, `%` → `Op("%")`. `!` `Other` kalır.

**Kurallar — parser (uygulama ve kontrat dosyası aynı):**
- `let ad = e` · `let ad: T = e` · `let ad: T` · `let ad[N]` (N tamsayı literali; değilse E0039). `let ad` tek başına E0005.
- `static ad[N]` · `static ad: T`.
- `fn f(a: T, b) -> T { }`: her parametre için `param_types`'a `Some`/`None`.
- Tür ifadesi: `ad` · `*T` · `[T; N]`.
- İfade öncelikleri (yüksekten alçağa): birincil + sonek (`.ad`, `[e]`, çağrı) → tekli (`-` `~` `&`) → `as T` (soldan, tekrarlanabilir) → `* / %` → `+ -` → kaydırma → `& ^ |` → karşılaştırma (mevcut sıranın içine `as` ve `/ %` eklenir; mevcut düzeyler değişmez).
- `.`: kontrat dosyasında `meta.`/`base.` önceki gibi `QualCall`. Başka her `.ad` `Field`. Uygulama kodunda `meta.x(..)` hâlâ E0040.
- Deyim: ifade okunur; ardından `=` gelirse: hedef `Name` → `Assign`, `Field`/`Index` → `Set`, başka bir şey → E0005. `=` yoksa `Stmt::Expr`.
- `as` çekirdek anahtar kelimesi olur (`KEYWORDS`'e eklenir): ad olarak kullanılamaz.
- Üst seviyede `host.owns(kelime)` doğruysa `host.expand_decl(..)` çağrılır, dönen `Decl` `Program.decls`'e girer ve `expansions`'a `(konum, kontrat)` eklenir.
- Kontrat dosyası: `program(p) { }`, `parse`/`lower` ile aynı kurallar (tek parametre E0009, ikinci kez E0008).
- `Cursor::parse_type` tür ifadesi okur; `Cursor::expect_symbol(":")` yeni belirteçlerle çalışır.
- `declared` `LetBuf` adlarını da görür.

**Kurallar — `lower` (yalnız uygulama yolu; kontrat yolu Görev 3'te):** kalan çekirdek dışı her şey, gezinme sırasında ilk rastlanan, kendi konumuyla reddedilir:
- `Let.ty`, `param_types[i]`, `FnDef.ret`, `StaticDef.ty` → **E0052** `type_without_contract(span)`: "tür işaretini anlamlandıran bir kontrat yok; config.erkin'deki `contracts` listesine `types` eklemeyi unuttun mu?"
- `Field`, `Index`, `Cast`, `Set` → **E0053** `form_without_contract(kind, span)`; `kind` ∈ {"`.` alan erişimi", "`[]` indeks", "`as` dönüşümü"}; aynı ipucu.
- `BinOp::Div`/`Rem` → E0006, yeni kurucu `op_without_contract(op, span)`: "`/` işlecini anlamlandıran bir kontrat yok; … `types` …".
- `Program.decls` boş değilse → **E0054** `decl_without_program(keyword, contract, span)`: "`<kelime>` bildirimi `<kontrat>` kontratının `program` kancası tarafından işlenmedi".
- **`LetBuf`:** `k = ⌈N/8⌉` ardışık yerel yuva ayrılır (i … i+k−1). `ad`'ın değeri en düşük adres, yani `AddrLocal(i+k−1)`. Bildirim noktasında k yuvanın hepsine 0 yazılır. `ad = ..` ve `&ad` → E0036; E0036 metni "`ad` bir `static` ya da tampon; adı zaten adrestir: atanamaz ve `&` alınamaz" olur.

- [ ] **Adım 1: Başarısız testleri yaz**

```rust
// lexer
#[test] fn yeni_belirtecler()           // ": ; -> / %" → Op(":"), Op(";"), Op("->"), Op("/"), Op("%"); "a-b" hâlâ Op("-")
// parser
#[test] fn let_turlu()                  // "let x: u32 = 5" → Let{ty: Some(Name("u32")), value: Some(Int 5)}
#[test] fn let_degersiz_turlu()         // "let h: Header" → value None
#[test] fn let_tampon()                 // "let b[16]" → LetBuf{size:16}; "let b[n]" → E0039
#[test] fn tur_ifadeleri()              // "*u8", "[u32; 64]", "*[u8; 4]"
#[test] fn fn_imzasi_turlu()            // "fn f(a: u32, b) -> u64" → param_types [Some, None], ret Some
#[test] fn static_turlu()               // "static s: u32" → size None, ty Some
#[test] fn alan_ve_indeks()             // "h.count", "x[i].a", "p[0][1]"
#[test] fn set_deyimi()                 // "h.count = 5", "x[i] = v" → Set; "f() = 1" → E0005
#[test] fn as_onceligi()                // "-x as u32 * 2" → Binary(Mul, Cast(Unary Neg x), 2)
#[test] fn bolme_onceligi()             // "a + b / c % d" → Add(a, Rem(Div(b,c), d))
#[test] fn as_ad_olamaz()               // "let as = 1" → E0005
#[test] fn ust_seviye_bildirim()        // test host'u "sabit" kelimesini sahiplenir → Program.decls[0].keyword == "sabit", expansions dolu
#[test] fn kontratta_program_kancasi()  // "program(p) { return 0 }" → program_hook Some; iki kez → E0008; iki parametre → E0009
#[test] fn kontratta_meta_hala_qualcall()
// lower
#[test] fn tur_isareti_e0052()          // let, parametre, dönüş, static için ayrı ayrı; konum işaretin konumu
#[test] fn alan_indeks_as_e0053()       // üç biçim, mesaj biçimin adını içerir
#[test] fn bolme_e0006_ipuclu()         // mesaj "types" içerir
#[test] fn bildirim_e0054()
#[test] fn tampon_indirme()             // let b[12] → 2 yuva, Name(b) → AddrLocal(i+1), iki StoreLocal 0
#[test] fn tampon_atanamaz()            // b = 1 → E0036; &b → E0036
```

Ayrıca bir uçtan uca birim test (`erkin_x86_64` bağımlılığı varsa oradaki test yardımcılarıyla, yoksa `uncle/tests` içinde küçük bir program): `let b[16]` içine `store8(b+15, 7)` ve `load8(b+15)` → 7, `load64(b)` → 0.

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Uygula. Mevcut testlerden değişenleri raporda listele (00-ortak'taki iki istisna dışında değişen test olmamalı).
- [ ] **Adım 4:** `cargo test` (workspace) → PASS, sıfır uyarı; M2/M3 e2e testleri geçmeye devam eder.
- [ ] **Adım 5: Commit** ("M4 Görev 1: çekirdek tür işaretlerini ve yeni biçimleri okur").
