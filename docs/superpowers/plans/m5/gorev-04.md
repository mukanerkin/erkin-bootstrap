### Görev 4: Meta ve `types` — dosya başına katman, iç önek, türlü ilk değer, `pub struct`

**Tasarım:** §2 (Mimari), §3 · **Sözleşme:** 00-ortak

**Dosyalar:** `crates/erkin_core/src/ir.rs` (yalnız `MetaFn::LayerOf`), `crates/erkin_meta/src/{program,host}.rs`, `contracts/types.erkin`; testler `erkin_meta` birim testleri ve `crates/uncle/tests/m5_types.rs` (tek dosyalı projelerle; çok dosya Görev 3'ün işi, ona güvenme).

**Kurallar:**
- **`layer_of(h)`:** düğümün dosyasının katmanı: `Program.files[span.file].layer` (yoksa config katmanı, yani `run_program_hooks`'a verilen değer). `Program.files` boşsa (tek dosya) `layer()` ile aynı. İki modda da çalışır (genişletmede `h` arenadaki düğüm).
- **İç önek gizleme:** `{ad}` ve `name_text`, `$<modül>$<ad>` biçimli adlarda yalnız `<ad>`'ı gösterir. Kontrat genişletmelerinin ürettiği `$<kontrat>$L3` gibi adlar bu kurala girmez (yalnız iki `$` ile başlayan ve modül adı içeren biçim; kural: `$` ile başlayıp ikinci `$`'tan sonrası `L`/`v`/`p` + rakam değilse kırp — kesin kuralı birim testle sabitle).
- **`types` kontratı:**
  - Katman denetimi `meta.layer()` yerine her `fn` için `meta.layer_of(fn)`.
  - `static ad: T = ..` (`static` düğümünün 0. çocuğu, 00-ortak): `T` tamsayı ise ilk değer `Scalar` literal (ya da `-literal`) olmalı ve sığmalı; `[T; N]` ise `List`: öğe sayısı ≤ N, her öğe `T`'ye sığan literal. Küçük sonlu baytlara çevrilir ve `meta.static_data(ad, boyut, bayt_listesi)` ile kurulan düğüm `replace` edilir. `MetaFn::StaticData` ve host karşılığı bu görevde eklenir. Yapı ilk değeri ve dize ilk değeri teşhis ("M5'te yok").
  - `pub struct`: `Decl.public` görünürlüğü kontratın yapı tablosuna yazılır; başka dosyadan özel yapıya başvuru teşhis (çok dosya testi Görev 5'te).

- [ ] **Adım 1: Başarısız testleri yaz**

```rust
#[test] fn layer_of_dosya_katmani()     // Program.files [metal, sys]; ikinci dosyadaki fn → 1
#[test] fn layer_of_tek_dosya()         // files boş → layer() değeri
#[test] fn ic_onek_gizlenir()           // {ad} "$nesne$yardimci" → "yardimci"; "$while$L3" olduğu gibi
#[test] fn turlu_ilk_deger_u32_dizi()   // static K: [u32; 2] = [0x01020304, 5] → baytlar [4,3,2,1,5,0,0,0]; load32(K) → 0x01020304
#[test] fn turlu_ilk_deger_skaler()     // static s: u16 = 300 → s okunur 300
#[test] fn turlu_ilk_deger_sigmaz()     // static b: u8 = 256 → E0045, konum literal
#[test] fn turlu_ilk_deger_fazla_oge()  // [u8; 2] = [1, 2, 3] → E0045
#[test] fn yapi_ilk_degeri_yok()        // E0045 "M5'te yok"
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 5: Commit** ("M5 Görev 4: dosya başına katman, türlü ilk değerli static").
