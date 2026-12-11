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
