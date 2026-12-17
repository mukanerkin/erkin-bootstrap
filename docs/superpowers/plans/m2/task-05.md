### Görev 5: `uncle check`

**Dosyalar:** `crates/uncle/src/{cli,main,build}.rs`, `crates/uncle/tests/cli.rs`

**Arayüzler:**
- `cli.rs`: `Command::Check(BuildArgs)`. Biçim `uncle check <kaynak> [with -anahtar:değer ...]`. `to` ya da `as` verilirse ayrıştırma hatası olur: "`check` çıktı üretmez".
- `build.rs`: `pub fn check(args: &BuildArgs) -> i32`. M1'deki `build_file` ile aynı yolu izler (proje çözme, config, `with -layer`, parse, `lower`), ama **kod üretmez ve hiçbir dosya ya da dizin yazmaz**. Ortak kısmı `build_file`'dan bir yardımcıya ayır; davranışı iki kez yazma.
- Başarıda stdout'a tek satır: `sorun yok: <proje adı>`, çıkış 0. Teşhiste M1 biçimiyle stderr'e yazılır, çıkış 2.
- `HELP` metnine `check` satırı eklenir.

- [ ] **Adım 1: Başarısız testleri yaz** (`tests/cli.rs`)

```rust
#[test] fn check_temiz_proje()        // uncle new p; uncle check p → çıkış 0, stdout "sorun yok: p", p/target ve p/cache YOK
#[test] fn check_hata_konumlu()       // kaynağa "goto yok" yaz → çıkış 2, stderr "E0035" ve ":satır:sütun"
#[test] fn check_to_kabul_etmez()     // "check p to x" → çıkış 2
#[test] fn help_check_icerir()
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** `cargo test -p uncle` → PASS.
- [ ] **Adım 5: Commit** ("M2 Görev 5: uncle check").
