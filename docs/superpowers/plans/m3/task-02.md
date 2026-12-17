### Görev 2: Ayrıştırmayı devretme (FormHost, Cursor) ve config'te kontrat başvuruları

**Tasarım:** §5, §6 (adım 2), §7 (`declared`)

**Dosyalar:**
- `crates/erkin_syntax/src/parser.rs`
- `crates/erkin_core/src/config.rs`

**Üretir:** `00-shared.md`'deki `FormHost`, `Cursor`, `NoForms`, `parse_with` ve `ContractRef`.

**Kurallar — parser:**
- **Devretme:**
  - Deyim başında bir `Ident(w)` görülür ve `host.owns(w)` `Some(kontrat)` döndürürse, kelime tüketilir.
  - Ardından `host.expand(w, kelime_span, &mut Cursor)` çağrılır. Dönen `Vec<Stmt>`, çevreleyen deyim listesine **yerinde** eklenir.
  - `Program.expansions`'a `(kelime_span, kontrat)` kaydı eklenir.
- **Sahipsiz kelime:**
  - `owns` `None` döndürüyorsa, ve kelime çekirdek kelimesi değilse, ve arkasından gelen şey bir atama ya da çağrı değilse, `no_contract_for` (E0006, ipuçlu) verilir.
  - Örnek: `while x {` → E0006 + ipucu.
- **Ad yasağı:** Kelime tablosundaki adlar `let`, `fn` ya da `static` adı olamaz (E0008). Kontrol `owns` ile yapılır.
- **`Cursor`:**
  - Parser'a `&mut` erişimi sarar. Yöntemleri ortak sözleşmededir.
  - `parse_block`, `{ ... }` bloğunu **aynı** `FormHost` ile okur. Böylece iç biçimler de açılır; iç içe genişletme bu sayede çalışır.
  - `expect_symbol("..")` bir `Op("..")` token'ı bekler.
- **`declared(ad)`:** açılmakta olan fonksiyonda **o ana kadar** görülmüş adlarda doğru döner:
  - parametreler;
  - parser'ın okuduğu `let`'ler;
  - genişletmelerden dönen deyimlerdeki `let`'ler; `if` gövdeleri dahil, özyinelemeli olarak taranır.
- **`parse_contract`'ta devretme:** `parse_contract(src, host)` kancaların ve yardımcıların gövdelerini aynı `host` ile okur. Bu, `uses [while]` için gerekiyor.

**Kurallar — config:**
- `contracts = [while, for, "vendor/x.erkin"]` → `Vec<ContractRef>`. Çıplak ad `Name`, tırnaklı değer `Path` olur.
- Aynı başvurunun tekrarı E0008.
- E0022 kaldırılır: kurucusu da, onu kullanan kod da. Eski `kontrat_listesi_bos_olmali` testi yeni anlama göre güncellenir; commit mesajında belirtilir.

- [ ] **Adım 1: Başarısız testleri yaz.** Testlerde, `while` kelimesini sahiplenen ve gövdeyi bir `if`'e çeviren sahte bir `FormHost` kullanılır.

```rust
#[test] fn sahipsiz_while_ipuclu()            // parse("fn main() {\n while 1 { }\n}") → E0006, mesaj "contracts" içerir
#[test] fn devretme_yerinde_acar()             // sahte host: `while c { B }` → [If{cond:c, then:B}]; çevredeki deyimler sırasını korur
#[test] fn ic_ice_devretme()                    // `while a { while b { return 1 } }` → iç içe If
#[test] fn expansions_kaydi()                   // program.expansions == [(span_of_while, "while")]
#[test] fn declared_parametre_ve_let()          // host expand içinde cur.declared("x") → `fn f(x)` için true, `let y` öncesinde y false, sonrasında true
#[test] fn declared_genisletmeden_donen_let()   // ilk genişletme `let i = 0` döndürür → ikinci genişletmede declared("i") == true
#[test] fn kelime_tablosundaki_ad_let_olamaz()  // `let while = 1` (host while'ı sahipleniyor) → E0008
#[test] fn expect_symbol_iki_nokta()            // cur.expect_symbol("..") "0..10" üzerinde başarılı
#[test] fn config_kontrat_ad_ve_yol()           // `contracts = [while, "v/x.erkin"]` → [Name("while"), Path("v/x.erkin")]
#[test] fn config_kontrat_tekrari()             // E0008
```

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Uygula.
- [ ] **Adım 4:** `cargo test` (workspace) → PASS, sıfır uyarı.
- [ ] **Adım 5: Commit** ("M3 Görev 2: ayrıştırmayı kontrata devretme ve config başvuruları").
