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
