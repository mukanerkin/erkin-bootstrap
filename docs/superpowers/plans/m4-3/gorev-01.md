### Görev 1: Yapılar, diziler, işaretçiler

**Tasarım:** §6.3, §6.4 · **Sözleşme:** 00-ortak "Rust eklemesi" ve "Tür kuralları"

**Dosyalar:**
- Ayrı commit (Rust): `crates/erkin_syntax/src/parser.rs` (`Cursor::peek_symbol`, `skip_newlines`, `expect_symbol` küme genişlemesi), `crates/erkin_core/src/ir.rs` (iki `MetaFn`), `crates/erkin_meta/src/host.rs` (iki meta işlevi).
- Kontrat commit'i: `contracts/types.erkin`; yeni `crates/uncle/tests/m43_temel.rs`, `tests/m43/temel/`.

**Kurallar:**
- Rust eklemesi TDD ile, önce kırmızı görülen parser ve host testleriyle (`peek_symbol` tüketmez; `expect_symbol("}")`; `skip_newlines`).
- Kontratta tür temsili serbest (ör. 100'den büyük kodlar bir tanım tablosunun indeksi: tür sınıfı, eleman türü, N, yapı tanımı). Tür adını mesaja yazan tek bir yardımcı olsun (`*u8`, `[u32; 64]`, `Ad`).
- `parse` kancası yalnız `struct` bildirimini okur: `Form` = `[ad, [[alan, tür], …]]`. Yerleşim ve doğrulama `program` kancasında.
- `program` kancası sırası: (0) bildirimler → yapı tablosu (ad, alan listesi, ofsetler, boyut, hiza), bildirim silinir; (1) statik'ler (türlü static → `static_buf`); (2) imzalar; (3) gövdeler.
- M4-2'nin "M4-3'te gelecek" teşhisleri kaldırılır; yerlerine bu görevin davranışı gelir. M4-2 testleri (`m42`, `m42_temel`) bu iki teşhisi bekleyen testler dışında değişmeden geçmeli; değişenleri raporda gerekçesiyle listele.

- [ ] **Adım 1: Başarısız temel testleri yaz** (`m43_temel.rs`)

```rust
#[test] fn yapi_yerlesimi()          // struct S { a: u8, b: u32, c: u16 }; let s: S; s.b = 7; load32(&s as word + 4) → 7; boyut 12 bir static_buf ile doğrulanır
#[test] fn ic_ice_yapi_ve_dizi()     // struct In { x: u16, y: [u8; 3] } struct Out { a: u8, i: In, z: u32 } → i@2, i.y@4, z@8; o.i.y[2] = 9 okunur
#[test] fn isaretli_alan_okuma()     // struct T { v: i8 }; t.v = -3; (t.v as i64) < 0 → 1
#[test] fn isaretci_ile_alan()       // let p: *S = &s; p.b = 5; s.b → 5
#[test] fn dizi_ve_isaretci_indeks() // let a: [u32; 4]; a[2] = 11; let q: *u32 = &a; q[2] → 11; (q + 2)[0] → 11
#[test] fn turlu_static()            // static say: u32; say = say + 1 iki kez → 2; static tab: [u16; 8]; tab[7] = 3
#[test] fn degersiz_skaler_let()     // let x: u32; return x → 0
#[test] fn dize_u8_isaretci()        // @sys: let s: *u8 = "ab"; s[1] as u64 → 98
#[test] fn bilinmeyen_alan_teshis()  // h.yok → E0045, "yok", yapı adı, konum field düğümü
#[test] fn app_isaretci_aritmetigi() // @app: p + 1 → E0045 "@app"; p[1] geçer
```

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Rust eklemesini yap ve ayrı commit'le ("M4-3: struct gövdesi için ayrıştırma araçları").
- [ ] **Adım 4:** Kontratı yaz. Meta API'de başka eksik bulursan dur ve PM'e sor.
- [ ] **Adım 5:** `cargo test` (workspace) → PASS, sıfır uyarı; 5 stres turu; en büyük temel programda kancanın adım sayısını ölç.
- [ ] **Adım 6: Commit** ("M4-3 Görev 1: types kontratına yapılar, diziler ve işaretçiler").
