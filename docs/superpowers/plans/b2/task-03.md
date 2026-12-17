### Görev 3: Kaplar — `buf`, `list`, `map`

**Tasarım:** §6 · **Sözleşme:** 00-ortak (kap imzaları sabit)

**Dosyalar:** erkin-contracts dalında `lib/{buf,list,map}.erkin` (+ `lib/README.md` bölümü); erkin-lang'de `crates/uncle/tests/b2_kaplar.rs`. erkin-contracts'ta **kendi dalında çalış, push etme** (`paketler/erkin-contracts` alt modülünde bir dal aç; erkin-lang dalın alt modül işaretçisini o commit'e ilerletsin).

**Kurallar:**
- Kaplar bellekle yalnız `mem_alloc` ve büyümede `mem_grow` (00-ortak) üzerinden konuşur; `mem_free` çağırmaz (ana oturum kararı: büyümede eskiyi bırakmak bellek modelinin işi).
- **Test yolu:** Görev 2 (gerçek `mem`) paralel. Testler, test projesinin `src/mem.erkin`'inde basit sahte `mem_alloc` ve `mem_grow` (büyük bir `static` tampondan ileri giden ayırıcı; `mem_grow` yeni yer + kopya) ile koşar; kaplar `use mem` yapar (proje dosyası lib'i ezer — dizinli `use` kuralı).
- Sözlük: SipHash-1-3 (anahtar `getrandom`, ilk kullanımda); test için anahtarı sabitleyen `map_seed_for_test(k0, k1)` (yalnız testler için, belgede öyle yazılı). SipHash doğruluğu belirtimdeki test vektörleriyle (SipHash-2-4 vektörleri değil; 1-3 için başvuru: hesaplamayı Python ile bir kez üret, `KAYNAK` yorumunda yaz).
- Her test iki hedefte.

- [ ] **Adım 1: Başarısız testleri yaz**

```rust
#[test] fn buf_temel()               // append/push/len/text; 10 000 bayt büyüme; clear
#[test] fn list_temel()              // push/get/set/pop/len; 100 000 öğe
#[test] fn list_sinir_disi_durur()   // list_get(l, len) → stderr adıyla, çıkış 134, iki hedefte
#[test] fn map_temel()               // set/get/has/del/len; üzerine yazma
#[test] fn map_buyume_sira()         // 10 000 anahtar; map_key_at ekleme sırasını korur; silinenler atlanır
#[test] fn map_sil_sonra_ara()       // açık adreslemede silme mezar taşları doğru
#[test] fn map_u64_anahtar()
#[test] fn siphash_vektorleri()      // sabit anahtarla bilinen girdiler → bilinen özetler
#[test] fn kaplar_bellek_modelsiz()  // gerçek projede bellek kontratı yokken kap kullanımı → teşhis ipucu (Görev 1+2 birleşince; şimdilik #[ignore] değil, Görev 4'e not)
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 5: Commit** (iki depoda: erkin-contracts dalı "B2 Görev 3: buf, list, map"; erkin-lang dalı testler + alt modül işaretçisi).
