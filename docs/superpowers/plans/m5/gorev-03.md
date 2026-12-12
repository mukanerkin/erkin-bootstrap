### Görev 3: uncle — çok dosyalı projeler

**Tasarım:** §2 (Kurallar, Mimari), §5 · **Sözleşme:** 00-ortak

**Dosyalar:** `crates/uncle/src/{build,main,test}.rs` (gerekirse yeni `crates/uncle/src/sources.rs`), `crates/erkin_core/src/lower.rs` (yalnız `StaticDef.init` → `ir::Static.init`).

**Kurallar:**
- **Bulma:** `src/*.erkin` (`config.erkin` hariç); `src/contracts/` dizini atlanır; başka alt dizin ya da `.erkin` dışı dosya E0063. Dosya adı modül adıdır; tanımlayıcı değilse E0063. Sıra belirlenimci: giriş dosyası 0, diğerleri ada göre.
- **Ayrıştırma:** her dosya `parse_with_file(src, expander, i)` ile.
- **`use`:** olmayan dosya E0056 (aranan yol), kendini E0057.
- **Birleştirme:** özel `fn`/`static` adları `$<modül>$<ad>` olur (bildirim adları değişmez; 00-ortak dalga 2 notu); çağrılar ve ad başvuruları dosyanın görünürlüğüne göre çözülür (kendi özel adları, kendi `pub` adları, `use` ettiği dosyaların `pub` adları). E0058/E0059/E0060/E0061/E0062 kuralları tasarım §2'deki gibi. Kontrat genişletmelerinin ürettiği `$..` adları dokunulmaz. `Program.files` doldurulur.
- **Sıra:** bulma → her dosyayı ayrıştırma → birleştirme + görünürlük → `run_program_hooks` → katman kuralı (dosya başına: config katmanı ≥ her dosyanın katmanı, E0011) → `lower`.
- **Teşhis yolu:** her teşhis `span.file`'a göre doğru dosyanın yoluyla basılır; kontrat genişletmesi ve `program` kancası teşhisleri dahil. M3'teki "(`<kontrat>` kontratının açtığı kodda)" notu korunur.
- **Tek dosya:** birleştirme hiçbir adı değiştirmez; ikili bayt bayt aynı.
- **`uncle test`:** `tests/x.erkin` dosya 0 (giriş) olarak, `use` ettiği `src/` dosyalarıyla birlikte derlenir; `src/<proje>.erkin`'in `main`'i dahil edilmez (o dosya `use` edilirse `main` atlanır, diğer adları görünür).
- **`lower`:** `StaticDef.init` → `ir::Static.init` aktarımı dalga 1 birleştirmesinde yapıldı (`4c69104`); bu görevde `lower.rs`'e dokunma, yalnız uçtan uca testi yaz.

- [ ] **Adım 1: Başarısız testleri yaz** (`crates/uncle/tests/m5_kaynak.rs`, geçici dizinlerde gerçek projeler)

```rust
#[test] fn iki_dosya_pub_cagri()        // a.erkin pub fn; giriş use a; çağırır → doğru çıkış
#[test] fn ayni_ozel_ad_iki_dosyada()   // iki dosyada fn yardimci farklı değer döndürür → ikisi de doğru
#[test] fn use_edilmemis_e0058()        // ipucu "use a"; yol a değil çağıranın dosyası; konum çağrı
#[test] fn ozel_ad_e0059()
#[test] fn pub_cakisma_e0060()          // mesajda iki konum
#[test] fn belirsiz_ad_e0061()
#[test] fn olmayan_dosya_e0056() · fn kendini_use_e0057() · fn main_baska_dosyada_e0062()
#[test] fn taninmayan_dosya_e0063()     // src/notlar.txt ve src/alt/ → E0063
#[test] fn teshis_dogru_dosyada()       // b.erkin'deki sözdizimi hatası → yol src/b.erkin
#[test] fn dosya_basina_katman()        // config metal, bir dosya @sys → E0011
#[test] fn test_dosyasi_use()           // tests/t.erkin use a → a'nın pub fonksiyonu sınanır, uncle test geçer
#[test] fn tek_dosya_bayt_ozdes()       // M2/M3/M4 örnek projeleri: ikili değişmez
#[test] fn ilk_degerli_static_uctan_uca() // static t[4] = [5, 6, 7, 8]; load8(t + 3) → 8
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 5: Commit** ("M5 Görev 3: uncle çok dosyalı projeleri derler").
