### Görev 1: Sözdizimi — `Span.file`, `use`, `pub`, ilk değerli static

**Tasarım:** §2, §3, §5 · **Sözleşme:** 00-ortak

**Dosyalar:** `crates/erkin_syntax/src/{span,lexer,ast,parser,diag}.rs`; diğer crate'lerde yalnız derlemeyi koruyan mekanik `Span` uyarlaması (`Span { line, col }` → `Span::new(line, col)` ya da `file: 0`).

**Kurallar:**
- `Span.file` eklenir; `parse_with_file(src, host, file)` her konuma onu yazar; `parse`/`parse_with` dosya 0 kullanır. Kontrat dosyaları dosya 0'la ayrıştırılmaya devam eder.
- `use a, b`: dosya başında, `@katman` satırından sonra, en fazla bir satır; başka yerde E0055. Tanımlayıcı listesi; boş liste E0055.
- `pub` yalnız üst seviyede `fn`, `static` ve üst seviye kontrat bildiriminin önünde; başka yerde E0005. `pub main` → E0062 (parser verebilir).
- `static ad[N] = [b0, b1, ...]` → `StaticDef.init`; öğe tamsayı literali, sınır denetimi `lower`'da (E0064). `static ad: T = 5` → `StaticInit::Scalar`, `static ad: T = [a, b]` → `StaticInit::List` (`StaticDef.init_expr`; kontrat yoksa E0052: tür işareti kalmış). Düğüm ağacında `static` düğümünün 0. çocuğu ilk değerdir (`erkin_meta/src/program.rs`'te dönüşümü bu görev ekler; yalnız ağaç ↔ AST dönüşümü).
- `use` ve `pub` anahtar kelime olur (`KEYWORDS`, load.rs `CORE_WORDS` Görev 4'e değil, burada: `erkin_meta/src/load.rs`'e yalnız bu iki kelimeyi ekle).
- `diag.rs`: E0055–E0064 kurucuları (metinler tasarım §5 ve 00-ortak tablosundan; E0060 iki konum alır: ikincisi mesajda `dosya:satır:sütun` olarak).
- `lower`: `StaticDef.init` → `ir::Static.init` (Görev 2'nin alanı paralel ekleniyor; bu görevde IR'a dokunma, init'i yalnız denetle ve E0064'ü ver; IR'a aktarma Görev 3'te).

- [ ] **Adım 1: Başarısız testleri yaz**

```rust
#[test] fn span_dosya_kimligi()        // parse_with_file(.., 3) → bütün konumlarda file == 3
#[test] fn use_satiri()                // "@sys\nuse a, b\nfn f() {}" → uses [a, b]
#[test] fn use_yanlis_yerde()          // fn'den sonra use → E0055; iki use → E0055; "use" tek başına → E0055
#[test] fn pub_fn_ve_static()          // public bayrakları
#[test] fn pub_yanlis_yerde()          // fn içinde pub → E0005
#[test] fn pub_main()                  // E0062
#[test] fn ilk_degerli_static()        // static t[4] = [1, 2, 255] → init 3 öğe
#[test] fn ilk_deger_sinir()           // lower: 256 → E0064; 5 öğe N=4 → E0064
#[test] fn turlu_ilk_deger_okunur()    // static K: [u32; 2] = [1, 2] → init_expr Some
#[test] fn yeni_teshis_kodlari()       // E0055..E0064 kurucuları doğru kodla
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu; mevcut e2e ikilileri değişmemeli.
- [ ] **Adım 5: Commit** ("M5 Görev 1: dosya kimlikli konum, use, pub ve ilk değerli static sözdizimi").
