### Görev 1: IR konumları ve VM program kipi

**Tasarım:** §4, §5 · **Sözleşme:** 00-ortak

**Dosyalar:** `crates/erkin_core/src/{ir,lower}.rs`, yeni `crates/erkin_meta/src/run.rs` (+ `lib.rs`'te `pub mod run`), gerekirse `crates/erkin_meta/src/vm.rs`'ten ortak parçaların (ikili işlem değerlendirme, bellek) paylaşıma açılması, `crates/erkin_syntax/src/diag.rs`; `ir::Function` kurulan diğer yerlerde mekanik `spans` uyarlaması.

**Kurallar:**
- **`Function.spans`:** `body` ile aynı uzunluk; `lower` her komuta onu doğuran ifade/deyimin konumunu yazar (bir `emit` yardımcısı önerilir). Kod üretici okumaz; **mevcut bütün ikililer bayt bayt aynı** kalmalı.
- **Program kipi** (`run_program`): kontrat kipiyle aynı komut anlamları (`vm.rs`'teki `eval_bin` vb. paylaşılabilir; kontrat kipinin davranışı ve testleri değişmez).
  - `Raw` → yüklemede E0065 (çalışmadan önce, konum `raw`).
  - `Argc`/`Argv` → `args` VM belleğinde NUL'lu dizeler; `argv(0)` program adı (args[0]).
  - `Syscall` → tasarım §4 tablosu; `open` bayrakları ve `mmap` biçimi VM'de denetlenir; başka numara/bayrak/biçim E0066.
  - Bellek: veri (dizeler + static'ler, ilk değerler kopyalı), çerçeveler, `mmap` bölgeleri ayrı canlı aralıklar; aralık dışı her erişim E0067. Dönen çerçeve ve `munmap` edilen bölge geçersizleşir. 0 ve `GUARD` altı her zaman geçersiz.
  - Çerçeve belleği toplamı 8 MiB'ı aşarsa E0069. Program kipinde adım sınırı yok.
  - Sıfıra bölme / `sdiv(MIN, -1)` → E0068.
  - Teşhis konumu = hatalı komutun `spans` konumu; fonksiyon adı iç önek gizlenmiş.
- `RealIo`: std ile gerçek stdin/stdout/stderr, dosyalar (fd 3'ten), saat, rastgelelik (`/dev/urandom` okuması std ile; dış crate yok); `capture_stdout` kipinde stdout belleğe.
- `diag.rs`: E0065–E0070 kurucuları ve `yeni_teshis_kodlari` benzeri test.

- [ ] **Adım 1: Başarısız testleri yaz** (beklenen değerler tasarım ve spec'teki anlamlardan elle; VM çıktısından kopyalanmaz)

```rust
#[test] fn spans_body_ile_ayni_uzunlukta()   // lower edilen her fonksiyonda spans.len() == body.len()
#[test] fn spans_dogru_satiri_gosterir()      // 3. satırdaki `return load8(0)` komutlarının konumu satır 3
#[test] fn ikililer_degismez()                // mevcut kodlayıcı/e2e testleri yeşil kalır (ayrı test gerekmez; raporda belirt)
#[test] fn vm_merhaba_stdout()                // write(1, "merhaba\n", 8) → SahteIo stdout "merhaba\n", çıkış 0
#[test] fn vm_cikis_kodu_ve_exit()            // return 7 → 7; syscall(60, 3) → 3; exit kodu düşük 8 bit (300 → 44)
#[test] fn vm_argv()                          // args ["p", "abc"] → argc 2, load8(argv(1)+2) == 'c'
#[test] fn vm_ilk_degerli_static()            // static t[4] = [5,6,7,8]; load8(t+3) → 8
#[test] fn vm_sinir_disi_okuma_e0067()        // load64(16 + çok büyük) → E0067, konum satırı ve fonksiyon adı mesajda
#[test] fn vm_donen_cerceve_gecersiz()        // yerel adresini döndüren fn; çağıran o adresten okur → E0067
#[test] fn vm_sifira_bolme_e0068()            // udiv(1, 0) → E0068
#[test] fn vm_yigin_tasti_e0069()             // sonsuz özyineleme → E0069
#[test] fn vm_raw_e0065_yuklemede()           // raw içeren modül, raw'a hiç ulaşılmasa da → E0065
#[test] fn vm_bilinmeyen_syscall_e0066()      // syscall(39) → E0066, mesajda 39
#[test] fn vm_open_read_close()               // SahteIo dosyası; open/read/close doğru baytlar
#[test] fn vm_open_bilinmeyen_bayrak_e0066()  // O_DIRECTORY → E0066, bayrak mesajda
#[test] fn vm_mmap_anonim()                   // mmap(0, 4096, 3, 0x22, -1, 0) → yazılıp okunur; munmap sonrası erişim E0067
#[test] fn vm_ic_onek_gizli()                 // `$a$topla` adlı fonksiyonda hata → mesajda `topla`
#[test] fn kontrat_kipi_degismez()            // kontrat kodunda syscall hâlâ E0041 (mevcut test yeşil)
#[test] fn yeni_teshis_kodlari_b0()           // E0065..E0070 kurucuları doğru kodla
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu; e2e ikilileri değişmemeli.
- [ ] **Adım 5: Commit** ("B0 Görev 1: IR konumları ve VM program kipi").
