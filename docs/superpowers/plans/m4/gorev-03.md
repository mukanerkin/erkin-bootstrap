### Görev 3: Kontratın `program` kancası: indirme ve yükleme

**Tasarım:** §5 (ilk üç madde)

**Dosyalar:** `crates/erkin_core/src/lower.rs` (yalnız `lower_contract` ve kontrat yolu), `crates/erkin_meta/src/load.rs`

**Tüketir:** `ContractDef.program_hook`, yeni AST (Görev 1); `LoadedContract.program_hook`, `lower_hook: Option` (Görev 2).

**Üretir:** `ContractIr.program_hook`; yükleyicinin `LoadedContract.program_hook`'u doldurması.

**Kurallar:**
- `program` kancası `parse`/`lower` gibi indirilir ve kalıtılır: yazılmamışsa `base`'inki kullanılır.
- `base.program(p)` → `base$program` çağrısı; `base`'de yoksa E0047.
- M3'teki "zincirin hiçbir yerinde `lower` yoksa E0045" kuralı şöyle olur: **`lower` ve `program`'ın ikisi de yoksa** E0045: "kontratın `lower` ya da `program` kancası yok".
- `as` çekirdek kelimesidir: `CORE_WORDS`'e eklenir; `keywords [as]` → E0043.
- Kontrat kodu da Görev 1'in `lower` kurallarına tabidir (ör. kontratta `a / b` → E0006). Kontrat kodunda `let ad[N]` çalışır.

- [ ] **Adım 1: Başarısız testleri yaz** (`lower.rs` testleri `parse_contract` ile, `load.rs` testleri geçici dizinde gerçek dosyalarla; M3'teki yardımcılarla)

```rust
#[test] fn program_kancasi_ir()          // program(p) { return 0 } → ContractIr.program_hook Some, lower_hook None
#[test] fn program_kancasi_kalitimi()    // alttaki program yazar, üstteki yalnız lower → program_hook alttakinden
#[test] fn base_program_cagrisi()        // base.program(p) → modülde base$program ve ona Call
#[test] fn base_program_yok_e0047()
#[test] fn ne_lower_ne_program_e0045()
#[test] fn yuklenen_program_kancasi()    // load_contracts → LoadedContract.program_hook Some
#[test] fn as_cekirdek_kelimesi()        // keywords [as] → E0043
#[test] fn kontratta_tampon()            // yardımcı fn içinde let t[16]; Vm ile çağrılınca store8/load8 çalışır
```

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Uygula.
- [ ] **Adım 4:** `cargo test` → PASS, sıfır uyarı.
- [ ] **Adım 5: Commit** ("M4 Görev 3: kontratların program kancası").
