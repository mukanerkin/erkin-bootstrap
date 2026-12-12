### Görev 2: Kontratlar — `break`/`continue`, `match`, `enum`

**Tasarım:** §4 · **Sözleşme:** 00-ortak

**Dosyalar:** `contracts/{while,for}.erkin` (değişir), yeni `contracts/{match,enum}.erkin`, yeni `crates/uncle/tests/b15_kontrat.rs`.

**İki aşama:** (a) `match` ve `enum` Görev 1'den bağımsızdır, hemen başlar (desen olarak tamsayı literali ve `-literal`; karakter sabiti ve `const` Görev 1 birleşince kendiliğinden literal olarak gelir). (b) `break`/`continue` Görev 1'in `Stmt::Break`/`Continue` ve `meta.bind_jumps`'ına dayanır: ana oturum Görev 1'i main'e aldıktan sonra bu oturuma "main'i dalına al" diye bildirir; o zamana kadar (a)'yı bitir ve commit'le.

**Kurallar:**
- **`while`:** `lower` gövdeyi `bind_jumps(govde, done, top)` ile bağlar. **`for`:** `bind_jumps(govde, done, artir)`; `artir` etiketi sayacı artıran deyimden hemen önce (yani `continue` sayacı artırıp koşula döner). Mevcut davranış ve ikililer (`break` kullanılmayan döngüler) bayt bayt aynı kalmalı: `bind_jumps` hiçbir şey bulmazsa üretilen kod değişmez; `for`'daki ek etiket kullanılmıyorsa da ikili aynı kalmalı (etiket koda bayt eklemez — doğrula).
- **`match`:** tasarım §4. Desen sözdizimi denetimi kontratta (literal, `-literal`, ad, `Ad.Uye`); ifade bir kez hesaplanır (`new_name`); kollar `if`/`goto` zinciri; düşme yok. Teşhisler E0045.
- **`enum`:** tasarım §4. `parse` kancası `Ad { A, B = 5, C }` (çok satırlı); `program` kancası `field(name(Ad), Uye)` düğümlerini `int` ile değiştirir, bildirimi siler. `pub enum` görünürlüğü `file_of`/`is_pub`/`uses_file` ile (`types`'taki yapılar gibi). Sıra: `[enum, types]`. `[types, enum]` sırasında kullanıcı sessiz yanlış değer görmemeli — `types`'ın vereceği teşhis yeterliyse testle sabitle, değilse ana oturuma sor.
- Kontrat kancalarında yeni meta API gerekirse dur ve sor.

- [ ] **Adım 1: Başarısız testleri yaz** (her program iki hedefte)

```rust
// (a) match ve enum
#[test] fn match_temel()              // match x { 1, 2 => {…} 3 => {…} _ => {…} } → doğru kol; x bir kez hesaplanır (yan etkili çağrı bir kez)
#[test] fn match_varsayilansiz()      // eşleşmeyen → hiçbir kol koşmaz
#[test] fn match_negatif_desen()      // -1 deseni
#[test] fn match_hatalari()           // aynı desen iki kez, _ sonda değil, boş match → E0045
#[test] fn enum_degerleri()           // enum R { A, B, C = 5, D } → 0, 1, 5, 6
#[test] fn enum_match_ile()           // match r { R.A => … R.C => … }
#[test] fn enum_cok_dosya()           // pub enum a.erkin'de, use a; özel enum başka dosyadan teşhis
#[test] fn enum_hatalari()            // bilinmeyen üye, aynı üye iki kez, aynı değer iki kez → E0045
#[test] fn enum_types_sirasi()        // [enum, types] çalışır; [types, enum] → anlaşılır teşhis
// (b) break / continue (Görev 1 birleşince)
#[test] fn while_break()
#[test] fn while_continue()
#[test] fn for_continue_sayaci_artirir() // for i in 0..5 { if i == 2 { continue } topla } → 0+1+3+4
#[test] fn ic_ice_break()             // iç döngünün break'i yalnız içten çıkar
#[test] fn match_icinde_break()       // döngü içindeki match kolunda break dış döngüden çıkar
#[test] fn break_kullanmayan_dongu_bayt_ozdes() // tests/m3, tests/m43/sha256 ikilileri değişmez
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu; eski ikililer bayt bayt aynı.
- [ ] **Adım 5: Commit** ("B1.5 Görev 2: break/continue, match ve enum kontratları"); (a) ve (b) ayrı commit olabilir.
