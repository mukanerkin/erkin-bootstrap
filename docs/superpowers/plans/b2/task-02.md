### Görev 2: `region`, `alloc`, `lib/mem`, profiller

**Tasarım:** §5 · **Sözleşme:** 00-ortak

**Dosyalar:** erkin-contracts dalında `contracts/{region,alloc}.erkin`, `lib/mem.erkin`, `profiles/{web,aerospace}.erkin` ve her birinin tanıtımı `profiles/{web,aerospace}.md` (kullanıcı kararı: neye yarar, ne getirir, neyi yasaklar, örnek `config.erkin`), README; erkin-lang'de `crates/uncle/tests/b2_bellek.rs`. **Kendi dalında, push etme.**

**Kurallar:** tasarım §5. `region` lower: `let r = mem_region_open()`, gövde `before_returns(govde, close)`, sonda `mem_region_close(r)`; gövdede bağlanmamış kalan `break`/`continue` (dış döngüye gidecek olan) ve dışarı `goto` E0045. `lib/mem.erkin` tasarım §5; bölge parçaları `mmap`, elle ayırıcı boyut sınıfları + büyükler doğrudan. Hatalı kullanım (çift free, bölge belleğini free, en içte olmayan bölgeyi kapatma, yalnız `region` varken bölge dışında ayırma) stderr'e adıyla ve çıkış 134 — iki hedefte aynı.
`mem_grow` 00-ortak'taki gibi: bölge belleğinde yeni yer + kopya, elle ayrılmışta eskiyi geri verir (kaplar yalnız bunu çağırır).

- [ ] **Adım 1: Başarısız testleri yaz**

```rust
#[test] fn region_temel()                 // region içinde 1 MB ayır, yaz, oku; çıkış 0
#[test] fn region_return_kapatir()        // bölge içinden return; sonraki bölge aynı adresi yeniden kullanır (sızıntı yok ölçüsü)
#[test] fn region_ic_ice()
#[test] fn region_break_disari_e0045()
#[test] fn region_disinda_ayirma_durur()  // yalnız region; dışarıda mem_alloc → 134 + mesaj
#[test] fn alloc_free_yeniden_kullanim()
#[test] fn alloc_cift_free_durur()
#[test] fn mem_grow_iki_model()          // bölgede eski içerik kopyalanır; elle modelde eski blok yeniden kullanılabilir
#[test] fn profil_web_calisir()           // profile = web; region + kaplar (Görev 3 birleşince — bu görevde region ile)
#[test] fn profil_aerospace_reddeder()    // profile = aerospace + contracts [region] → E0074
#[test] fn vm_bellek_hatasi_e0067()       // bölge kapandıktan sonra eski işaretçiden okuma → VM'de E0067 (bölge munmap edildiyse)
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 5: Commit** (iki depoda).
