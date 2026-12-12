### Görev 2: Arka uç — ilk değerli static

**Tasarım:** §3 · **Sözleşme:** 00-ortak `ir::Static.init`

**Dosyalar:** `crates/erkin_core/src/ir.rs`, `crates/erkin_x86_64/src/{elf,codegen,lib}.rs`, `crates/erkin_meta/src/vm.rs`; `Static` kurulan yerlerde mekanik `init: None`.

**Kurallar:**
- `Static.init: Option<Vec<u8>>`; `Some(v)` ise `v.len() <= size`, kalan baytlar sıfır.
- **ELF:** ilk değerli en az bir static varsa yeni bir **veri segmenti** (`PT_LOAD`, `R|W`, dosyadan yüklenen). Yer: rodata'dan sonra, sayfa hizalı; BSS veri segmentinden sonra gelir. İlk değerli static'ler veri segmentinde tanım sırasıyla (her biri 8'e yuvarlanır), ilk değersizler BSS'te kalır. Program başlığı yuvası sayısı gerektiği kadar artar; **ilk değerli static yoksa düzen ve baytlar bugünküyle birebir aynı**.
- W^X: veri segmenti çalıştırılamaz.
- **Meta-VM:** `Vm::load` static yerleşiminde ilk değerleri belleğe kopyalar.
- `spec.md`'deki ELF düzeni bölümü bu görevde güncellenmez (Görev 5); değişikliği raporda yaz.

- [ ] **Adım 1: Başarısız testleri yaz** (beklenen ELF alanları ELF64 belirtiminden elle hesaplanır, koddan kopyalanmaz)

```rust
#[test] fn ilk_degersiz_duzen_ayni()   // init None'lı modül → ikili, değişiklikten önceki beklenen baytlarla aynı (mevcut elf testleri)
#[test] fn veri_segmenti_basliklari()  // bir ilk değerli static → PT_LOAD R|W, p_filesz = yuvarlanmış boyut, p_offset/p_vaddr hizalı
#[test] fn veri_ve_bss_birlikte()      // ilk değerli + ilk değersiz → üç ayrı segment, BSS veri segmentinden sonra
#[test] fn ilk_deger_okunur_x86()      // static t[8] init [1..8] → main load8(t + 7) → çıkış 8 (çalıştırılarak)
#[test] fn ilk_deger_yazilabilir_x86() // store8(t, 9); load8(t) → 9
#[test] fn ilk_deger_vm()              // Vm: aynı modül → load8(t + 7) == 8
#[test] fn wx_korunur()                // hiçbir segment hem W hem X değil
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 5: Commit** ("M5 Görev 2: ilk değerli static için veri segmenti").
