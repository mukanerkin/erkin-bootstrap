### Görev 1: `&&` ve `||` çekirdekte

**Tasarım:** §12 (ilk madde)

**Dosyalar:** `crates/erkin_syntax/src/{lexer,ast,parser}.rs`, `crates/erkin_core/src/lower.rs`, `crates/erkin_meta/src/host.rs` (yalnız `BINOPS`), `crates/erkin_meta/src/program.rs` (yalnız işleç adı tablosu)

**Üretir:** `BinOp::LogAnd`, `BinOp::LogOr`; `meta.binary("&&", a, b)`; düğüm ağacında `op_eq(h, "&&")`.

**Kurallar:**
- **Lexer:** `&&` → `Op("&&")`, `||` → `Op("||")`, en uzun eşleşme.
- **Öncelik:** `||` en düşük, sonra `&&`, sonra mevcut karşılaştırma düzeyi. Karşılaştırmalar hâlâ zincirlenmez; `a < b && c < d` geçerlidir. `&&`/`||` soldan birleşir.
- **`lower`:** kısa devreli, sonuç 0 ya da 1. Yeni IR komutu yok; mevcut `Label`/`Jump`/`JumpIfZero` ile:
  - `a && b`: a; `JumpIfZero F`; b; `JumpIfZero F`; `PushInt 1`; `Jump E`; `F:` `PushInt 0`; `E:`
  - `a || b`: a; `JumpIfZero R`; `PushInt 1`; `Jump E`; `R:` b; `JumpIfZero F`; `PushInt 1`; `Jump E`; `F:` `PushInt 0`; `E:`
  - Etiketler fonksiyonun etiket sayacından alınır. Kontrat kodunda da aynı indirme geçerli (ortak `lower_fn`).
- `meta.binary` ve düğüm ağacı `&&`/`||` adlarını tanır.

- [ ] **Adım 1: Başarısız testleri yaz**

```rust
// lexer
#[test] fn mantiksal_belirtecler()     // "a&&b || c" → Op("&&"), Op("||"); "a & &x" → Op("&"), Op("&")
// parser
#[test] fn mantiksal_oncelik()         // "a || b && c < d" → LogOr(a, LogAnd(b, Lt(c, d)))
#[test] fn mantiksal_sol_birlesim()    // "a && b && c" → LogAnd(LogAnd(a,b), c)
// lower
#[test] fn ve_indirmesi()              // `a && b` → yukarıdaki komut dizisi (etiket numaralarıyla)
#[test] fn veya_indirmesi()
// uçtan uca (x86; M2 e2e düzeninde, uncle/tests altında küçük programlar)
#[test] fn kisa_devre_ve()             // 0 && yan_etkili() → yan etki olmadı (static sayaç 0)
#[test] fn kisa_devre_veya()           // 1 || yan_etkili() → yan etki olmadı
#[test] fn arguman_icinde_mantiksal()  // g(1, 2 > 1 && 3 > 2, 3) → doğru değerler; (0 || 1) && 1 → 1
// meta-VM
#[test] fn vm_mantiksal()              // kontrat yardımcısında && / || ile aynı sonuçlar (Vm ile)
// host
#[test] fn binary_mantiksal()          // meta.binary("&&", a, b) → BinOp::LogAnd
```

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Uygula.
- [ ] **Adım 4:** `cargo test` → PASS, sıfır uyarı.
- [ ] **Adım 5: Commit** ("M4-1b Görev 1: çekirdekte kısa devreli && ve ||").
