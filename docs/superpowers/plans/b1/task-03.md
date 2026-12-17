### Görev 3: Kitap portları — üst düzey diller (13 proje)

**Tasarım:** §4 · **Sözleşme:** 00-ortak (örnek düzeni, `lib/` imzaları)

**Projeler** (envanter "`BUGUN` ile yapılabilecekler" madde numarası; temsilci ilk sırada, envanter tablosunda başvuru yolu):

| # | Proje | Dizin |
|---|---|---|
| 1 | Selamlama CLI (C `mini-proje-cli`) | `tests/kitap/c_cli` |
| 6 | Diziyi yerinde ters çevirme (C `ters-cevir`) | `tests/kitap/c_ters_cevir` |
| 8 | Bayrak maskesi (C `bayraklar`) | `tests/kitap/c_bayraklar` |
| 10 | `wc` benzeri sayaç (C `sayac`) | `tests/kitap/c_sayac` |
| 11 | Durum makinesi (Rust `durum-makinesi` turnike) | `tests/kitap/rust_durum_makinesi` |
| 12 | Sayı satırı toplayıcı (Zig `arac`, tamsayı) | `tests/kitap/zig_arac` |
| 13 | Halka tampon (C `ring-buffer`) | `tests/kitap/c_ring_buffer` |
| 14 | Kesir tipi (Python `kesir`) | `tests/kitap/py_kesir` |
| 15 | Hesap makinesi CLI (Ada `hesap`) | `tests/kitap/ada_hesap` |
| 16 | Sözleşmeli sıralama + ikili arama (Ada `siralama`) | `tests/kitap/ada_siralama` |
| 17 | Taşma güvenli `aralik` + testler (C `test`) | `tests/kitap/c_aralik` (`uncle test` testleri de) |
| 18 | Envanter raporu (Go `envanter`, kuruş tamsayı) | `tests/kitap/go_envanter` |
| 20 | Çok dosyalı metin kütüphanesi (Rust `kutuphane`) | `tests/kitap/rust_kutuphane` (dizinli `use` ile) |

**Kurallar:**
- Her proje 00-ortak örnek düzeninde; `ornekler/KAYNAK.md` başvuru yolunu ve çıktıyı üreten komutu (ya da kitap metnindeki yeri) yazar. Başvuru kodu derlenecekse çıktılar scratchpad'e; kitap klasörüne dokunulmaz.
- Başvuru çıktısı **önce** üretilip dondurulur, sonra Erkin portu yazılır (TDD: önce kırmızı — port yokken koşucu başarısız).
- `lib/` kullanılır (`use text, io, args`); eksik yardımcı projede yazılır, raporda listelenir. `lib/`'e dokunulmaz.
- Dil özelliği gerekirse (bugünkü Erkin'le yazılamıyorsa) dur ve sor. Başvurunun dile özgü süsü (Ada `Pre/Post`, Python işleç aşırı yükleme) davranışı koruyarak elle yazılır; port dosyasının başındaki yorum neyin nasıl uyarlandığını söyler.
- Kendi dizinlerin dışında yalnız rapor; Görev 4 ve 5 paralel olarak başka `tests/kitap/` dizinlerinde çalışıyor.

- [ ] **Adım 1:** Her proje için başvuru çıktılarını üret ve dondur; koşucunun kırmızı olduğunu gör.
- [ ] **Adım 2:** Portları yaz; her örnek iki hedefte yeşil.
- [ ] **Adım 3:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 4: Commit** ("B1 Görev 3: üst düzey kitap projelerinin Erkin sürümleri"). Raporda: her projenin örnek sayısı, uyarlamalar, `lib/`'e taşınmaya aday yardımcılar.
