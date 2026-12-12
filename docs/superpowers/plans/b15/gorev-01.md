### Görev 1: Çekirdek — karakter sabiti, çok satırlı liste, `const`, `break`/`continue` okuma

**Tasarım:** §3, §4 (`break`/`continue` çekirdek tarafı) · **Sözleşme:** 00-ortak

**Dosyalar:** `crates/erkin_syntax/src/{lexer,parser,ast,diag}.rs`, `crates/erkin_core/src/{lower,ir}.rs`, `crates/erkin_meta/src/{program,host,expand}.rs` (düğüm türleri, `bind_jumps`), `crates/uncle/src/sources.rs` (çok dosyada `const` çözümü ve görünürlük).

**Kurallar:**
- **Karakter sabiti:** lexer `'…'`'yi `Tok::Int` olarak verir (değer baytın kendisi). Kaçışlar dizedekiler + `\'`. E0071 durumları tasarım §3'teki gibi; konum açılış tırnağı.
- **Çok satırlı liste:** çekirdeğin okuduğu köşeli parantezli listelerde (`static` ilk değeri — boyutlu ve türlü —, `raw`, `clobbers`) `[` sonrasında, `,` sonrasında ve `]` öncesinde satır sonları atlanır; sondaki virgül serbest. Kontrat `parse` kancalarının okuduğu biçimler değişmez (onlar `skip_newlines` kullanır).
- **`const`:** üst seviye `const AD = değer` ve `pub const`; AST'te yeni bir bildirim. Değer kuralları ve E0072 tasarım §3'teki gibi. Çözüm **kancalardan önce**: ifadede ad → `Expr::Int`; `static ad[N]`/`let ad[N]` ve `[T; N]`'de boyut olarak ad (parser artık burada tamsayı literali ya da ad kabul eder). Tek dosyada da çok dosyada da aynı yerde (birleştirme sırasında, görünürlük M5 kurallarıyla). Tanımlar silinir; kontratlar `const` görmez. Kontrat dosyasında `const` E0072. Atama/`&` E0036.
- **`break`/`continue`:** çekirdek anahtar kelimeleri (`KEYWORDS`, `erkin_meta/src/load.rs` `CORE_WORDS`); `Stmt::Break(Span)`, `Stmt::Continue(Span)`; düğüm ağacında `break`/`continue` türleri (kod 31, 32; `kind_code`). `lower`'a ulaşırsa E0073 (ipucu `while`/`for`).
- **`meta.bind_jumps(blok, kir, devam)`:** bloktaki (iç içe bloklar ve `if` gövdeleri dahil) her `break`'i `goto kir`, `continue`'yu `goto devam` ile değiştirir; dönüş 0. Genişletme kipinde (lower kancası) ve program kipinde çalışır. İç döngünün `lower`'ı önce çalıştığı için onun deyimleri zaten `goto` olmuştur; `bind_jumps` yalnız kalanları görür.
- Bu görev `contracts/`'a dokunmaz (Görev 2).

- [ ] **Adım 1: Başarısız testleri yaz** (beklenen değerler ASCII tablosundan ve tasarımdan elle)

```rust
#[test] fn karakter_sabiti_deger()          // 'a' → 97, '\n' → 10, '\'' → 39, '\\' → 92, '"' → 34, '\0' → 0, ' ' → 32
#[test] fn karakter_sabiti_hatalari()       // '' , 'ab', 'a (kapanmamış), 'ü' → E0071, konum tırnak; '\q' → E0003
#[test] fn karakter_sabiti_dizeyi_bozmaz()  // "it's" dizesi değişmez
#[test] fn karakter_sabiti_types_literal()  // let c: u8 = 'a' geçer; let d: u8 = 'a' + 200 gibi taşma literal kuralına uyar
#[test] fn cok_satirli_static_liste()       // static t[4] = [\n 1,\n 2, // yorum\n 3,\n] → init [1,2,3]
#[test] fn cok_satirli_raw()                // raw [\n 0x90,\n] clobbers [\n rax\n]
#[test] fn liste_disinda_satir_sonu()       // let x = 1\n+ 2 → bugünkü davranış (E0005 ya da iki deyim) değişmez
#[test] fn const_ifadede()                  // const W = 64; return W → 64; ikili `return 64` ile bayt bayt aynı
#[test] fn const_boyut()                    // const N = 16; static b[N]; let t[N]; static a: [u8; N] (types ile) → boyutlar 16
#[test] fn const_zinciri_ve_dongu()         // const A = 5, const B = A → 5; const A = B, const B = A → E0072
#[test] fn const_deger_kurali()             // const X = 1 + 2 → E0072; const fn içinde → E0072
#[test] fn const_atama_ve_adres()           // W = 3, &W → E0036 (mesajda const)
#[test] fn const_cok_dosya()                // a.erkin pub const K = 7; giriş use a; K → 7; özel const başka dosyadan E0059; iki dosyada aynı özel const çakışmaz
#[test] fn break_continue_okunur()          // parser AST'te Stmt::Break/Continue; düğüm ağacında kind 31/32
#[test] fn break_dongu_disinda_e0073()      // kontratsız `break` → E0073, ipucunda while
#[test] fn bind_jumps_birim()               // meta testi: blok [if c { break } , continue] → goto kir / goto devam
#[test] fn eski_ikililer_degismez()         // mevcut e2e/B0/kitap testleri yeşil (ayrı test değil; raporda)
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu; eski ikililer bayt bayt aynı.
- [ ] **Adım 5: Commit** ("B1.5 Görev 1: karakter sabiti, çok satırlı liste, const, break/continue okuma").
