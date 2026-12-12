### Görev 2: Meta API: `kind`, `op`, `map_keys`, `parent`

**Tasarım:** §12 (ikinci madde)

**Dosyalar:** `crates/erkin_core/src/ir.rs`, `crates/erkin_meta/src/{host,program}.rs`

**Üretir:** 00-ortak'taki altı `MetaFn` ve kod tabloları.

**Kurallar:** 00-ortak "Kurallar" bölümü. Ek olarak:
- Kod tabloları **tek yerde** tanımlanır (ör. `program.rs`'te `const KINDS: [&str; 30]` ve `const OPS: [&str; 19]`); `is`/`op_eq` de aynı tabloyu kullanır.
- `Item::Map` ekleme sırasını tutmalı: `HashMap` yanında anahtar sırası için bir `Vec` (ya da eşdeğeri). `map_get`/`map_has` davranışı değişmez.
- `parent` için düğüm ağacı her düğümün üst düğümünü tutar; `replace` ve derin kopyalama bu bağı doğru kurar.
- Görev 1 paralelde `&&`/`||` ekliyor; `OPS` tablosunda 17 ve 18 numaraları şimdiden `&&` ve `||` olarak yer alır (ayrıştırma Görev 1'in işi).

- [ ] **Adım 1: Başarısız testleri yaz** (elle yazılmış IR ile, M4-1 Görev 4'teki gibi)

```rust
#[test] fn yeni_metafn_adlari()          // from_name("kind") arity 1, "map_keys" arity 1, "parent" arity 1
#[test] fn kind_kodlari_tablo()          // fn → 2, binary → 24, type_array → 30; kind(0) == 0
#[test] fn kind_code_ve_kind_ayni()      // kind(h) == kind_code("binary"); kind_code("yok") → E0045
#[test] fn kurulan_ogenin_turu()         // kind(meta.int(5)) == 18 (genişletme modunda da)
#[test] fn op_kodlari()                  // "/" → 15, tekli "-" → 2, "~" → 19; op(int düğümü) → E0050
#[test] fn map_keys_ekleme_sirasi()      // set c, a, b, sonra a'ya yeniden set → [c, a, b]; Text anahtar Name tutamacı
#[test] fn map_keys_belirlenimci()       // 100 anahtar, iki ayrı çalıştırma → aynı sıra
#[test] fn parent_zinciri()              // binary'nin üstü return, onun üstü block, onun üstü fn, onun üstü program, onun üstü 0
#[test] fn parent_replace_sonrasi()      // replace edilen düğümün üstü aynı kalır
#[test] fn parent_genislemede_yasak()    // E0045 (meta_program_only)
```

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Uygula.
- [ ] **Adım 4:** `cargo test` → PASS, sıfır uyarı.
- [ ] **Adım 5: Commit** ("M4-1b Görev 2: meta API'ye kind, op, map_keys ve parent").
