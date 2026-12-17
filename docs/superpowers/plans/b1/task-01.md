### Görev 1: Dizinli modüller, kütüphane araması, kitap örnek koşucusu

**Tasarım:** §2, §4 · **Sözleşme:** 00-ortak

**Dosyalar:** `crates/erkin_syntax/src/parser.rs` (`use_list`), gerekirse `diag.rs` (mevcut E0055/E0056/E0063 metinlerinin genişletilmesi), `crates/uncle/src/{sources,build,main}.rs`, yeni `crates/uncle/tests/b1_moduller.rs` ve `crates/uncle/tests/kitap.rs`, `crates/uncle/tests/b0.rs` (yalnız `tests/kitap/`'ı tarama dışı bırakıp kitap koşucusuna devretmek, açık bir kuralla), `docs/spec.md` (Çok dosyalı projeler bölümü).

**Kurallar:**
- `use` öğesi: `ad ('/' ad)*`; lexer `/`'ı bölme belirteci olarak verir, parser `use` satırında birleştirir. `..`, boş parça, baştaki/sondaki `/` E0055.
- Bulma: `src/` özyinelemeli; alt dizin serbest; `src/contracts/` atlanır; `.erkin` dışı dosya ve tanımlayıcı olmayan dosya/dizin adı E0063. Modül adı `src/`'ye göreli yol (uzantısız, `/` ayraçlı). Sıra belirlenimci: giriş 0, ötekiler yola göre.
- Dış modüller: `use` ile proje içinde bulunamayan yol, tasarım §2'deki sırayla `lib` kademelerinde aranır (kontrat aramasındaki `SearchPaths` düzeni örnek alınır; ortam: `ERKIN_HOME`, `HOME`, `UNCLE_LIB_DIR`). Bulunan dosya dosya tablosuna eklenir (yalnız ulaşılınca, geçişli). Hiçbirinde yoksa E0056, aranan bütün yollar mesajda.
- İç önek `$<modül>$<ad>` modül yolu `/` içerse de çalışır; kullanıcı görmez.
- Teşhis: proje dosyası `src/a/b.erkin`, dış dosya mutlak yol.
- `uncle check`: her dış modül için `modül <yol> → <dosya>` satırı (kontrat satırlarından sonra).
- `uncle test`: test dosyasının `use`'ları da aynı aramayla.
- **Kitap koşucusu** `kitap.rs`: `tests/kitap/*/ornekler/` altındaki her örneği (00-ortak düzeni) iki hedefte `uncle run <proje> [with args:"…"]` ile, `.girdi` stdin'e verilerek koşturur; stdout `.cikti` ile, çıkış kodu `.kod` (yoksa 0) ile aynı olmalı; rapor proje/örnek/hedefi adlandırır. `.cikti`'siz örnek, tanınmayan uzantı ya da `ornekler/`'i olmayan `tests/kitap/` projesi test hatası. Bu görev bir **örnek port** ekler: `tests/kitap/ornek_selam/` (kitaptan bağımsız, iki örnekli) — koşucunun kanıtı; Görev 3–5 gerçek portları ekler.

- [ ] **Adım 1: Başarısız testleri yaz**

```rust
#[test] fn use_yolu_ayristirilir()         // parser: `use a/b/c, d` → uses ["a/b/c", "d"]
#[test] fn use_yolu_hatalari()             // `use a/../b`, `use /a`, `use a/`, `use a//b` → E0055
#[test] fn alt_dizinli_proje()             // src/third_party/foo/bar.erkin pub fn; giriş `use third_party/foo/bar` çağırır → doğru çıkış (iki hedef)
#[test] fn alt_dizin_dosyasi_hata_yolu()   // src/a/b.erkin'de sözdizimi hatası → yol .../src/a/b.erkin
#[test] fn lib_kademesi()                  // UNCLE_LIB_DIR=<geçici>/lib, lib/yardim.erkin; projede yok → kullanılır
#[test] fn proje_lib_i_ezer()              // aynı yol projede ve lib'de → projedeki; uncle check `modül yardim → …/src/yardim.erkin`
#[test] fn erkin_home_lib_once()           // ERKIN_HOME/lib ile UNCLE_LIB_DIR ikisinde de var → ERKIN_HOME
#[test] fn bulunamayan_modul_e0056()       // mesajda üç aranan yol
#[test] fn kullanilmayan_lib_derlenmez()   // lib'de sözdizimi hatalı başka dosya varken proje derlenir
#[test] fn lib_dosyasinin_use_u()          // lib/a.erkin `use b` → lib/b.erkin bulunur
#[test] fn lib_hata_mutlak_yol()           // lib dosyasındaki tür hatası → mutlak yol
#[test] fn taninmayan_dosya_hala_e0063()   // src/notlar.txt → E0063; src/alt-dizin/ (tanımlayıcı değil) → E0063
#[test] fn kitap_kosucusu_ornek()          // tests/kitap/ornek_selam iki hedefte geçer
#[test] fn kitap_kosucusu_eksik_cikti()    // geçici bir kitap dizininde .cikti'siz örnek → koşucu hata verir
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu; M1–M5/B0 ikilileri bayt bayt aynı; B0 çapraz taraması yeşil.
- [ ] **Adım 5:** `docs/spec.md` Çok dosyalı projeler: dizinli `use`, arama sırası, proje kazanır, `uncle check` satırı, `src/` alt dizinleri.
- [ ] **Adım 6: Commit** ("B1 Görev 1: dizinli modüller, kütüphane araması, kitap koşucusu").
