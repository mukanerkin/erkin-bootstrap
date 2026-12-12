### Görev 2: uncle — program argümanları ve test başlıkları

**Tasarım:** §3 · **Sözleşme:** 00-ortak (uncle)

**Dosyalar:** `crates/uncle/src/{cli,build,test,main}.rs`; testler `crates/uncle/tests/b0_uncle.rs` (geçici dizinlerde gerçek projeler).

**Kurallar:**
- `uncle run <kaynak> [as ad] [with ...] [-- arg ...]`: `--`'den sonraki her şey (boş dahil) programın argümanıdır; `argv(0)` ikilinin yoludur (bugünkü gibi). `--` başka komutlarda E0021 benzeri mevcut CLI hatası. Yardım metni güncellenir.
- `uncle test` başlıkları (mevcut `beklenen-cikis`, `beklenen-stdout` yanında, aynı kaçışlarla):
  - `// argumanlar: a b c` → boşlukla bölünür (kaçış çözüldükten sonra boşluk ayırır; `\x20` gerekmez, tek argümanda boşluk desteklenmez — raporda belirt).
  - `// girdi: …` → stdin'e yazılır; yoksa stdin boş kalır (bugün de `Command::output()` stdin'i miras vermez; bu davranış korunur ve testle sabitlenir).
  - `// hedef: x86_64-linux-elf` ya da `vm` → testin koşacağı hedef(ler)i sınırlar. Bu görevde yalnız makine kodu koşar: `hedef: vm` olan test bu görevde **koşmaz ve raporda "vm hedefi Görev 3'te" diye listelenir** (sessizce geçmez). Başka değer: test başarısız, mesaj başlığı anar.
  - Aynı başlık iki kez: test başarısız, mesaj başlığı anar.
- Bu görev VM'e dokunmaz (Görev 1 paralel); `target` config'i de Görev 3'ün.

- [ ] **Adım 1: Başarısız testleri yaz**

```rust
#[test] fn run_argumanlari_gecer()        // `uncle run p -- a bc` → program argc 3, argv(2) "bc" (çıkış koduyla doğrula)
#[test] fn run_bos_arguman_listesi()      // `uncle run p --` → argc 1
#[test] fn compile_cift_tire_reddedilir() // `uncle compile p -- a` → hata, çıkış 2
#[test] fn test_argumanlar_basligi()      // `// argumanlar: x yz` + beklenen-cikis argc → geçer
#[test] fn test_girdi_basligi()           // `// girdi: abc\n` + cat benzeri program + beklenen-stdout "abc\n" → geçer
#[test] fn test_girdi_yoksa_stdin_bos()   // read(0, ..) 0 döner → beklenen-cikis 0
#[test] fn test_hedef_basligi()           // `// hedef: x86_64-linux-elf` geçer; `// hedef: arm` başarısız ve mesajda `hedef`
#[test] fn test_hedef_vm_listelenir()     // `// hedef: vm` → koşmaz; test raporunda kullanıcıya dönük not ("vm hedefi henüz yok"), sessiz geçmez
#[test] fn test_cift_baslik()             // iki `// girdi:` → başarısız, mesajda başlık adı
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 5: Commit** ("B0 Görev 2: uncle run argümanları ve test başlıkları").
