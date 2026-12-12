### Görev 1: Profiller, `provides`/`forbid`, `libs`, `before_returns`

**Tasarım:** §4, §5 (`libs`, `before_returns`) · **Sözleşme:** 00-ortak

**Kurallar:** tasarım §4 ve §5'teki gibi. Ek ayrıntılar:
- `config.erkin`'de `profile` artık her tanımlayıcı adı kabul eder; profil yoksa E0075. `profile = none` bugünkü gibi hiçbir şey getirmez.
- Profil dosyası kontrat dosyası gibi ayrıştırılır (kendi küçük sözdizimi; `contracts`, `forbid` kelime listeleri, çok satır serbest, yorum serbest). Bilinmeyen anahtar, iki `profile` bloğu, dosya adı ≠ profil adı E0075.
- `provides [..]`, `libs [..]` kontrat başlığında `keywords`/`uses` gibi; `extends` ile kalıtılır (ekleme).
- `forbid` denetimi kontrat kümesi çözüldükten sonra (`uses`/`extends` dahil), kancalardan önce; E0074 konumsuz ya da config'teki `profile` değerinin konumunda.
- `libs`: modüller dizinli `use` aramasıyla (src → ERKIN_HOME/lib → kurulum) bulunur, dosya tablosuna eklenir. Görünürlük: açılan koddaki (kontrat genişletmesinden doğan; `Span` ya da genişletme kaydıyla ayırt edilir) adlar `libs` modüllerinin `pub` adlarını görür; kullanıcının yazdığı kod görmez (E0058 yine çıkar, `use mem` ipucuyla).
- `meta.before_returns(blok, deyim)`: bloktaki (iç içe bloklar dahil, iç `fn` hariç) her `return e` → `{ let t = e; deyim; return t }`; `return` değersizse `{ deyim; return }`. Üretilen ad `new_name` gibi `$` içerir.
- `uncle check`: `profil <ad> → <dosya>` satırı (kontrat satırlarından önce).

- [ ] **Adım 1: Başarısız testleri yaz**

```rust
#[test] fn profil_none_degismez()            // profile = none → eski ikililer bayt bayt aynı (birkaç proje)
#[test] fn profil_kontrat_getirir()          // src/profiles/p.erkin contracts [while]; config contracts [] → while çalışır
#[test] fn profil_config_birlesir()          // profil [while] + config [for] → ikisi; aynı kontrat iki kez → bir kez
#[test] fn with_profil_ezer()                // with profile:q
#[test] fn profil_arama_sirasi()             // proje > ERKIN_HOME > UNCLE_PROFILES_DIR; check satırı
#[test] fn profil_bulunamadi_e0075()         // aranan yollar mesajda
#[test] fn profil_sozdizimi_e0075()          // bilinmeyen anahtar, ad ≠ dosya adı
#[test] fn forbid_dogrudan_e0074()           // forbid [heap], contracts [k] (k provides [heap]) → E0074, üç ad mesajda
#[test] fn forbid_uses_zinciri_e0074()       // k2 uses [k] ya da extends k
#[test] fn provides_kalitilir()
#[test] fn libs_acilan_kodda_gorunur()       // kontrat lower `mem_x()` çağrısı üretir, libs [m]; kullanıcı use etmeden derlenir
#[test] fn libs_kullaniciya_gorunmez()       // kullanıcı kodu doğrudan mem_x() → E0058 (use ipucu)
#[test] fn before_returns_birim()            // blok: if c { return 1 } return 2 → her return'den önce deyim
#[test] fn before_returns_ic_fn_e_girmez()
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu; eski ikililer bayt bayt aynı.
- [ ] **Adım 5: Commit** ("B2 Görev 1: profiller, provides/forbid, libs ve before_returns").
