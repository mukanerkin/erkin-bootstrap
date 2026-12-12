### Görev 2: Kör test takımı

**Tasarım:** §1 (madde 3–6) · **Sözleşme:** 00-ortak "Tür kuralları" ve "Teşhisler" tablosu

**Dosyalar:** yeni `crates/uncle/tests/m42.rs`; yeni `tests/m42/<proje>/` projeleri (`tests/m42/temel/` Görev 1'indir, dokunma).

**Kural:** `contracts/types.erkin`'i **görmeden**, yalnız sözleşmeden test yaz. Her beklenen değeri sözleşmeden elle hesapla ve testin yanına bir satırlık Türkçe gerekçe yaz (ör. `// 0x80 → i8: −128; as u8 → 128`). Görev 1 paralel yazıldığı için testlerin çoğu bu görevde **kırmızı kalır**; bu beklenen durumdur. Testin kendisinin doğru olduğunu, kontrat olmadan beklenen biçimde düştüğünü görerek denetle (ör. `/` için E0006, tür işareti için E0052).

**Kapsam (en az; her madde ayrı test):**

| Grup | Örnekler |
|---|---|
| Sarma | her dar tür için üst ve alt sınırda `+ - *`, tekli `-`, `~`, `<<` |
| İşaretli | `< <= > >=` dört işleç × `i8/i32/i64`; `/ %` negatiflerle; `>>` → `sar` |
| Kaydırma maskesi | `let x: u32 = 1; x << 33` → 2; `u8`'de `<< 9` → 2 |
| `as` | dar↔geniş, işaretli↔işaretsiz tablosu (en az 12 satır), `word` ile |
| Örtük dönüşüm | izin verilen 3 genişletme yolu; reddedilen 4 yol (daraltma, işaret değişimi, `u32 → i32`, `@sys`'te `word → u64`) |
| Literal | 255/256 `u8`; −128/−129 `i8`; `-1` → `u8`; `0xFFFFFFFF` `u32` olur, `i32` olmaz |
| Karşılaştırma sonucu | `@sys`'te `fn f(a: u32) -> u64 { return a < 3 }` derlenir |
| Yerleşikler | `load8` sonucu `u8` (`let x: u8 = load8(b)` olur; `let y: i8 = load8(b)` teşhis); `syscall` `i64` |
| Çağrılar | argüman ve dönüş denetimi; türsüz `@metal` fonksiyonu `word` döner |
| Katman | aynı türsüz fonksiyon `@metal`'de geçer, `@sys`'te parametre ve dönüş teşhisi; `main`'de dönüş türü `@sys`'te zorunlu |
| Teşhis konumları | tablodaki her sınıf için satır:sütun |
| Bayt özdeşliği | türsüz, döngülü, çağrılı bir program `[]` ve `[types, while, for]` ile aynı ikili |
| Kontratsız | `contracts = []` iken türlü program E0052 (M4-1 davranışı korunur) |

Çıkış kodu 0–255 ile sınırlı; büyük değerleri parçalayarak (`>> 24`, `& 255`) ya da birkaç ayrı programla doğrula.

- [ ] **Adım 1:** Projeleri ve testleri yaz.
- [ ] **Adım 2:** Testleri koştur; her testin kontratsız düşüşünün beklenen nedenle olduğunu raporda grup grup yaz.
- [ ] **Adım 3:** `cargo build` sıfır uyarı. (`cargo test` bu görevde kırmızı olabilir; yalnız `m42.rs` dışındaki testlerin yeşil kaldığını göster.)
- [ ] **Adım 4: Commit** ("M4-2 Görev 2: types kontratı için kör test takımı").
