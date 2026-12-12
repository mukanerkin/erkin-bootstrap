### Görev 1: `contracts/types.erkin` — tamsayı türleri

**Tasarım:** §6.1, §6.2, §6.4, §7 · **Sözleşme:** 00-ortak "Tür kuralları"

**Dosyalar:** yeni `contracts/types.erkin`; yeni `crates/uncle/tests/m42_temel.rs`; yeni `tests/m42/temel/` altında küçük projeler. **Rust kaynağına dokunulmaz.**

**Kurallar:**
- Kontrat iskeleti: `@metal`, `contract types { uses [while, for] program(p) { .. } }`.
- **Geçiş 1:** kökün çocuklarından `fn`'leri bul; her biri için parametre türleri listesi ve dönüş türü bir `map`'e (anahtar: fonksiyon adı düğümü) yazılır. Katman denetimi (türsüz parametre/dönüş) burada.
- **Geçiş 2:** her `fn` için ad tablosu (`map`) kurulur; parametreler türleriyle girer. Gövde gezilir:
  - ifadenin türü alttan üste hesaplanır (`kind`/`op` ile dağıtım; yardımcı fonksiyon başına bir sorumluluk: `type_of_expr`, `unify`, `convert`, `wrap`, `lower_binop` gibi);
  - gerekiyorsa düğüm `replace` ile çevrilir (`replace`'ten sonra aynı tutamaç yeni düğümü gösterir; bkz. spec);
  - `let`/param/fn tür işaretleri `set_type(h, 0)` ile silinir, `cast` düğümü çevrilip yerine konur.
- Türler kontrat içinde küçük sayı kodlarıyla tutulur (ör. 1 `u8` … 8 `i64`, 9 `word`, 10 literal); bit genişliği ve işaret yardımcı fonksiyonlarla.
- Literal türü "henüz bağlanmamış" olarak taşınır, bağlam gelince sınır denetimiyle bağlanır.
- Kod okunur kalsın: her yardımcının başında Türkçe bir satırlık yorum, dosya başında kontratın akışını anlatan kısa açıklama.

- [ ] **Adım 1: Başarısız temel testleri yaz** (`m42_temel.rs`; `tests/m4` düzeni: `UNCLE_CONTRACTS_DIR=<repo>/contracts`, geçici `ERKIN_HOME`, kopya dizin)

```rust
#[test] fn u8_basa_sarar()            // @metal: let x: u8 = 255; x = x + 1; return x → 0
#[test] fn i8_basa_sarar()            // let y: i8 = 127; y = y + 1; return y as u8 → 128
#[test] fn u32_dondurme()             // rotr(0x80000001 as u32, 1) → 0xC0000000; çıkışa (r >> 24) → 192
#[test] fn isaretli_karsilastirma()   // let a: i32 = -1; a < 1 → 1 (işaretsizde 0 olurdu)
#[test] fn isaretli_bolme()           // let a: i32 = -7; (a / 2) as u8 → 253 (−3); (a % 2) as u8 → 255 (−1)
#[test] fn genisletme_ortuk()         // let a: u8 = 200; let b: u32 = a; return b → 200
#[test] fn daraltma_teshis()          // let a: u64 = 1; let b: u32 = a → E0045, "u64", "u32", "as", konum değer
#[test] fn sys_tursuz_parametre()     // @sys, fn f(a) -> u64 → E0045, "a", "tür"
#[test] fn bayt_ozdes_types()         // türsüz program: contracts=[] ile [types] → aynı ikili
```

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Kontratı yaz. Meta API'de eksik bulursan dur ve PM'e sor.
- [ ] **Adım 4:** `cargo test` (workspace) → PASS, sıfır uyarı; 5 stres turu.
- [ ] **Adım 5:** Kontratın adım sayısını ölç: temel projelerin en büyüğünde `types` kancasının kaç adım koştuğunu (geçici bir sayaçla ya da `call_limited` sınırını daraltarak) rapora yaz.
- [ ] **Adım 6: Commit** ("M4-2 Görev 1: types kontratı, tamsayı türleri").
