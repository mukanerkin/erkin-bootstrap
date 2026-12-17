### Görev 3: Teşhis metinleri `diag.rs`'te, hız ölçümü, dil tanımı

**Tasarım:** §12 (üçüncü ve dördüncü madde)

**Dosyalar:** `crates/erkin_syntax/src/diag.rs`, `crates/erkin_meta/src/*.rs`, `crates/erkin_core/src/lower.rs`, `docs/spec.md`, `docs/superpowers/plans/m4-interim/00-shared.md` (durum sütunu)

**Tüketir:** Görev 1 ve 2 ana dalda.

**Kurallar — teşhis temizliği:**
- `diag::contract_error(contract, "<serbest metin>", ..)` ve `diag::bad_handle(.., "<serbest açıklama>", ..)` çağrılarının hepsi (bugün ~15 yer: `vm.rs`, `host.rs`, `expand.rs`, `program.rs`, `lower.rs`) `diag.rs`'te **adlı kuruculara** dönüşür. Örnek: `diag::contract_error(c, "işaretli bölme taşması", None)` → `diag::meta_signed_div_overflow(c)`.
- `meta.error(h, "mesaj")`'ın kullanıcıdan gelen metni ve `format!` ile yalnız veri (ad, sayı) eklenen metinler kurucuya **argüman** olarak geçer; metnin sabit kısmı `diag.rs`'te durur.
- Kodlar ve görünen metinler kelimesi kelimesine aynı kalır. `contract_error` genel kurucusu yalnız `meta.error` için kalabilir.
- Denetim: `grep -n 'contract_error(\|bad_handle(' crates/erkin_meta crates/erkin_core` çıktısında Türkçe sabit metin kalmaz.

**Kurallar — hız ölçümü:**
- `crates/erkin_meta/src/vm.rs`'e `#[ignore]` işaretli `olcum_adim_hizi` testi: sabit bir döngüyü (ör. 50M adım) koşturur, geçen süreyi `std::time::Instant` ile ölçer ve "meta-VM: N adım, T sn, S milyon adım/sn" satırını basar. Assert yalnız doğruluk içindir (sonuç değeri), süre için değil.
- Koşturma komutu `docs/spec.md`'ye yazılır: `cargo test --release -p erkin_meta olcum_adim_hizi -- --ignored --nocapture`.

**Kurallar — `docs/spec.md`:**
- `&&`/`||` sözdizimi ve öncelik tablosu; "`/ % !` çekirdekte yok" cümlesi "`!` çekirdekte yok" olur.
- Meta API tablosuna `kind`, `kind_code`, `op`, `op_code`, `map_keys`, `parent`; düğüm türü ve işleç kodu tabloları (00-ortak'tan).
- Hız ölçümü komutu.

- [ ] **Adım 1:** Mevcut teşhis testlerinin mesaj içeriğini denetlediğini doğrula; denetlemeyen ama taşınan her metin için önce kırmızı görülen bir mesaj testi ekle (yeni kurucunun adıyla).
- [ ] **Adım 2:** Taşı. Her adımda `cargo test` yeşil kalsın.
- [ ] **Adım 3:** Ölçüm testini yaz; debug ve release'te bir kez koştur, sonuçları rapora yaz.
- [ ] **Adım 4:** `docs/spec.md`'yi güncelle, görev dizinini güncelle.
- [ ] **Adım 5:** `cargo test` yeşil, sıfır uyarı; `cargo test -q -- --test-threads=64` en az 5 tur.
- [ ] **Adım 6: Commit** ("M4-1b tamam: teşhis metinleri diag.rs'te, meta-VM hız ölçümü").
