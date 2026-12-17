### Görev 4: Düğüm ağacı, `run_program_hooks`, üst seviye biçimler

**Tasarım:** §4 (üst seviye biçimler), §5, §7

**Dosyalar:** yeni `crates/erkin_meta/src/program.rs`; `crates/erkin_meta/src/{host,expand,lib}.rs`

**Tüketir:** yeni AST, `FormHost::expand_decl`, `Cursor::parse_type` (Görev 1); `MetaFn` eklemeleri, `call_limited`, `PROGRAM_STEP_LIMIT`, `LoadedContract.program_hook`, `Item::Map` (Görev 2).

**Üretir:** `erkin_meta::program::run_program_hooks`; `Expander`'ın `expand_decl`'i; `parse_type`, `let_buf`, `static_buf` meta fonksiyonları.

**Kurallar — düğüm ağacı:** 00-ortak'taki "Düğüm ağacı" tablosu ve `replace` kuralları **sözleşmedir**; M4-2'nin `types` kontratı ona göre yazılacak.
- `Program` → düğümler → kanca → düğümler → `Program`. Kanca değiştirmediyse dönen `Program` girdiyle `==` olmalı.
- Düğüm tutamaçları M3'teki gibi `TAG | indeks`. Kurucular (`int`, `binary`, `call`, `let`, …) argüman olarak düğüm tutamacı da kabul eder.
- `child(h, i)`: `i ≥ child_count(h)` → E0050. `is(h, "bilinmeyen")` → E0045.
- `type_of(h)`: `let`/`param`/`static`/`fn`/`cast` dışında E0050; tür yoksa 0. `set_type(h, 0)` türü siler (`cast`'te 0 E0050).
- `layer()`: `run_program_hooks`'a verilen değer.
- Kontratlar `set` sırasıyla, yalnız `exposed[i]` ve `program_hook.is_some()` olanlar; her biri öncekinin çıktısını görür. Her kanca için ayrı arena, ayrı `Vm::load`.
- Adım sınırı `PROGRAM_STEP_LIMIT`.
- Teşhis konumu: `meta.error(h, ..)` düğümün konumu. Kancanın kurduğu düğümler `replace` ettikleri düğümün konumunu alır.

**Kurallar — üst seviye biçimler (`Expander::expand_decl`):**
- Kontratın `parse` kancası **zorunlu**; yoksa E0045: "`<kelime>` üst seviyede kullanıldı ama `<kontrat>` kontratının `parse` kancası yok".
- `parse`'ın döndürdüğü öğe `Form`'a çevrilir: tutamaç olmayan sayı → `Form::Int`, `Name` → `Form::Name`, `Expr` → `Form::Expr`, tür → `Form::Type`, `List` → `Form::List` (öğeleri özyinelemeli), `Block` → `Form::Block`. Başka öğe türü E0050.
- `Decl.span` kelimenin konumu, `Decl.contract` sahibin adı.

**Kurallar — yeni kurucular (iki modda da):**
- `parse_type(cur)` → `Item::Type(TypeExpr)` (yeni arena girdisi).
- `let_buf(ad, n)` → `Stmt::LetBuf`; `static_buf(ad, n)` → `static` düğümü (`size: Some(n)`, `ty: None`; genişletme modunda E0045, çünkü deyim değildir).

- [ ] **Adım 1: Başarısız testleri yaz.** Kontrat modülleri, M3 Görev 5'teki gibi **elle yazılmış IR** ile kurulur (Görev 3'e güvenilmez).

```rust
#[test] fn degismeyen_program_ayni()       // boş program kancası → çıktı == girdi (decl'siz program)
#[test] fn bolmeyi_udive_cevir()           // kanca fn'leri gezer, binary "/" → call udiv; sonuç AST'te Call
#[test] fn cocuk_sirasi_tablosu()          // fn → [list, block]; if → [koşul, block, block]; set → [yer, değer]
#[test] fn silme_indeks_kaydirmaz()        // 3 deyimli blokta 0. deyim silinir; child(blok, 2) hâlâ 3. deyim; dönüşte 2 deyim
#[test] fn blokla_degistir_duzlestirir()   // deyim → iki deyimli blok → dönüşte 3+1 deyim
#[test] fn ayni_dugum_iki_yerde()          // child ile alınan ifade iki yere konur → iki doğru kopya
#[test] fn ifade_yerine_deyim_e0050()
#[test] fn bilinmeyen_dugum_turu_e0045()
#[test] fn tur_oku_ve_sil()                // let x: u32 → type_of → type_name "u32"; set_type(h, 0) → ty None
#[test] fn decl_formu_ve_silme()           // parse kancalı "sabit X = 42" decl'i → program kancası decl'i siler, Name X'leri int 42 yapar
#[test] fn decl_parse_yok_e0045()
#[test] fn katman_degeri()                 // layer() == verilen değer
#[test] fn program_adim_siniri()           // sonsuz döngü → E0042 (test için limit parametreli iç fonksiyon kullanılabilir)
#[test] fn kurulan_dugum_konumu()          // replace ile kurulan int'in span'i eski düğümünki
#[test] fn let_buf_kurucu()                // let_buf("t", 16) → Stmt::LetBuf
```

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Uygula. Görev 2'nin `// Görev 4` işaretli yer tutucularını kaldır.
- [ ] **Adım 4:** `cargo test` → PASS, sıfır uyarı.
- [ ] **Adım 5: Commit** ("M4 Görev 4: program kancası için düğüm ağacı ve üst seviye biçimler").
