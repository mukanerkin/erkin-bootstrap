### Görev 2: `lib/` — Erkin ile yazılmış küçük kütüphane

**Tasarım:** §3 · **Sözleşme:** 00-ortak (`lib/` imzaları sabittir)

**Dosyalar:** yeni `lib/{text,io,args,rand,time}.erkin`, `lib/README.md` (her modülün fonksiyonları, gereken kontratlar, örnek), yeni `crates/uncle/tests/b1_lib.rs`.

**Kurallar:**
- Her dosya `@sys`; `types`, `while`, `for` kontratlarıyla yazılır. Dosyanın başında bir yorum hangi kontratları istediğini yazar.
- İmzalar 00-ortak'taki gibi; ek `pub` fonksiyon serbest ama raporda listelenir. Özel yardımcılar `pub` olmaz.
- `io` ve `args` `text`'i `use` eder (dosyalar arası `use`; M5 kuralları).
- **Test yolu:** Görev 1 (dizinli `use` + `lib` kademesi) paralel geliştiriliyor. Bu görevde testler `lib/*.erkin` dosyalarını geçici bir projenin `src/` dizinine **kopyalayarak** M5'in çok dosyalı mekanizmasıyla koşturur; her test programı iki hedefte (`with target:vm` ve makine kodu) aynı sonucu vermeli. (Birleştirmeden sonra ana oturum testleri `UNCLE_LIB_DIR` ile koşturacak; kopyalama yardımcısı tek bir fonksiyonda olsun.)
- `args` testleri programı `with args:"input:a.txt, repeat:5, b"` gibi çalıştırır.
- `rand`/`time`: belirlenimci olmayan değerler için yalnız özellik denetlenir (`rng_below(r, 10) < 10`, iki `now_ns` artan, `rng_init(r, 42)` sonrası ilk üç değer elle hesaplanmış xorshift64* değerleri — kodun çıktısından kopyalanmaz).

- [ ] **Adım 1: Başarısız testleri yaz** (beklenen değerler elle hesaplanır)

```rust
#[test] fn text_str_len_eq_cmp()        // "" → 0; "abc" == "abc"; cmp("ab","abc") < 0
#[test] fn text_mem_copy_set_eq()
#[test] fn text_u64_to_dec_sinirlar()   // 0 → "0"; u64::MAX → "18446744073709551615"
#[test] fn text_i64_to_dec_sinirlar()   // i64::MIN → "-9223372036854775808"; -1 → "-1"
#[test] fn text_u64_to_base()           // (255, 16) → "ff"; (5, 2) → "101"; (0, 2) → "0"
#[test] fn text_dec_to_u64()            // "123" → 123; "18446744073709551616" → 0 (taşma); "12a" → 0; "" → 0
#[test] fn text_dec_to_i64()            // "-42" → -42; "-9223372036854775808" geçerli; "-" → 0
#[test] fn text_fixed_to_dec()          // (45000,2) "450.00"; (-5,2) "-0.05"; (7,0) "7"
#[test] fn io_print_ve_sayi()           // print/print_u64/print_i64/newline stdout'u
#[test] fn io_print_padded()            // ("ab", 5, 1) → "   ab"; ("ab", 5, 0) → "ab   "; genişlikten uzun dize kesilmez
#[test] fn io_line_reader()             // stdin "a\n\nbcd" → "a", "", "bcd", sonra -1
#[test] fn io_line_reader_uzun_satir()  // 5000 baytlık satır, max 100 → -2
#[test] fn io_file_open_read()          // geçici dosya içeriği okunur; olmayan dosya negatif
#[test] fn args_isimli_ve_isimsiz()     // input:a.txt, repeat:5, b → arg("input")="a.txt", arg("yok")=0, arg_pos(0)="b", arg_pos_count()=1
#[test] fn args_ayni_on_ek()            // "inputx:1" varken arg("input") 0 (tam ad eşleşmesi)
#[test] fn rand_xorshift_bilinen()      // rng_init(42) → ilk üç değer elle hesaplanmış
#[test] fn rand_below_aralikta()
#[test] fn time_monoton()
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 5: Commit** ("B1 Görev 2: Erkin ile yazılmış küçük kütüphane").
