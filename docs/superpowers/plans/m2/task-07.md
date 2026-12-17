### Görev 7: Uçtan uca programlar, sınır testleri ve dil tanımı

**Dosyalar:**
- Oluştur: `tests/e2e/tests/{fib,fakt,isaretsiz,kaydirma,genislik,etiket,if_else}.erkin`
- Oluştur: `examples/cat/src/{cat,config}.erkin` (bir uncle projesi)
- Oluştur: `crates/uncle/tests/m2.rs`
- Değiştir: `docs/spec.md`, `docs/superpowers/plans/m2/00-shared.md` (görev dizininin durum sütunu)

**İçerik.** Programlar **yalnız çekirdekle** yazılır: döngü `label` / `goto` / `if` ile kurulur.

| Dosya | Ne yapar | `beklenen-cikis` |
|---|---|---|
| `fib.erkin` | döngüyle `fib(10)` | 55 |
| `fakt.erkin` | özyinelemeli `fakt(5)` | 120 |
| `isaretsiz.erkin` | `(0 - 1) < 1` sonucu 0, `slt(0 - 1, 1)` sonucu 1 → `a * 10 + b` döndürür | 1 |
| `kaydirma.erkin` | `(1 << 64) + ((1 << 63) >> 63)` | 2 |
| `genislik.erkin` | `static b[8]` · `store64(b, 0)` · `store8(b, 0xFF)` · `load64(b)` | 255 |
| `etiket.erkin` | ileri `goto` bir bloğu atlar, geri `goto` 3 kez döner, sonuç sayaç | 3 |
| `if_else.erkin` | `else if` zinciri, üç daldan doğrusu | 2 |

**`examples/cat`:**
- `argc() > 1` ise `argv(1)` dosyasını `open` (syscall 2, `O_RDONLY`) ile açar, değilse stdin'i (fd 0) kullanır.
- 4096 baytlık `static buf[4096]` üzerinden `read` (0) ve `write` (1) ile kopyalar, `close` (3) eder.
- Açılamazsa (negatif dönüş) çıkış kodu 1 olur.

**`crates/uncle/tests/m2.rs`:**

```rust
#[test] fn e2e_projesi_m2_ile_gecer()     // uncle test tests/e2e → çıkış 0, "12/12 geçti"
#[test] fn cat_dosyayi_basar()            // uncle compile examples/cat to <tmp>; <tmp>/cat <geçici dosya> → stdout dosyanın baytlarıyla aynı (UTF-8 ve 10 KB'lık içerik)
#[test] fn cat_stdin()                    // stdin'den "abc" → stdout "abc"
#[test] fn cat_olmayan_dosya_cikis_1()
#[test] fn sifira_bolme_136()             // geçici proje: return udiv(1, 0) → uncle run çıkışı 136
```

**`docs/spec.md` güncellemesi:**
- §5 tablosunun tamamı yazılır.
- Öncelik merdiveni yazılır.
- İşaretsiz anlam, kaydırma maskesi ve sıfıra bölme (136) açıklanır.
- `_start`'ın iki biçimi (argümanlı ve argümansız) bayt bayt yazılır.
- BSS düzeni anlatılır.
- E0034–E0039 tabloya eklenir.

- [ ] **Adım 1:** Testleri ve programları yaz, `cargo test -p uncle --test m2` ile çalıştır. Bu görev önceki görevlerin birleşimini sınar. Bir test başarısız olursa hatayı **en küçük düzeltme ve onu gösteren bir birim testiyle** ilgili crate'te düzelt, raporunda ayrıca belirt.
- [ ] **Adım 2:** `cargo test` (tüm workspace) yeşil, `cargo build` sıfır uyarı.
- [ ] **Adım 3: Elle doğrulama.** Çıktıyı commit mesajına yaz:

```bash
cargo build --release
U=$PWD/target/release/uncle
$U compile examples/cat to /tmp/m2 && /tmp/m2/cat README.md | head -3 && echo merhaba | /tmp/m2/cat
$U check examples/cat; echo "check=$?"
```

- [ ] **Adım 4:** `docs/spec.md` ve görev dizinini güncelle.
- [ ] **Adım 5: Commit** ("M2 tamam: fib, fakt, cat ve sınır testleri; dil tanımı").
