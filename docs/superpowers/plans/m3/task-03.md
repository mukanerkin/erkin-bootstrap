### Görev 3: `Inst::Meta`, `erkin_meta` crate'i (tipler ve VM), ELF sıfır segment düzeltmesi

**Tasarım:** §2, §8, §10

**Dosyalar:**
- `crates/erkin_core/src/ir.rs`: `Inst::Meta`, `MetaFn`
- `crates/erkin_x86_64/src/codegen.rs`: tek bir `unreachable!` kolu
- `crates/erkin_x86_64/src/elf.rs`: sıfır segment düzeltmesi
- Yeni: `crates/erkin_meta/{Cargo.toml, src/lib.rs, src/contract.rs, src/vm.rs}`
- `crates/erkin_syntax/src/diag.rs`: yalnız E0041, E0042 ve E0045 kurucuları

**Üretir:** `00-shared.md`'deki `Inst::Meta`, `MetaFn` (`from_name`, `arity`), `LoadedContract`, `ContractSet`, `Vm`, `Memory`, `MetaHost` ve `STEP_LIMIT`.

**Kurallar — VM:**
- **IR kapsamı:** M2 IR'ının tamamını yorumlar.
  - Aritmetik ve karşılaştırma anlamları x86 kod üreticisiyle **aynıdır**: işaretsiz; kaydırma 64'e göre maskelenir; `Sdiv`/`Srem` sıfıra doğru keser.
  - `Load` sıfırla genişletir.
- **Bellek:** doğrusal bir `Vec<u8>`, gerektikçe büyür.
  - Düzen: dizeler (NUL ile biten), static'ler (8'e hizalı), çağrı çerçeveleri.
  - Yereller ve parametreler bellekte durur; bu yüzden `AddrLocal` ve `AddrParam` çalışır.
  - Adres 0 geçersizdir. Sınır dışı erişim E0045 verir: "kontrat geçersiz bellek adresi: …".
- **`Vm::load` taraması:** modülde `Syscall`, `Raw`, `Argc` ya da `Argv` varsa E0041 döner.
  - IR'da konum bilgisi yoktur. Teşhis kontrat adını ve fonksiyon adını taşır.
- **`Vm::call(func, args, host)`:** argümanları M1 çağrı biçimiyle yerleştirir ve dönüş değerini verir.
  - Adım sayacı her `call`'da sıfırlanır. `STEP_LIMIT` aşılırsa E0042.
- **`Meta { func, args }`:** yığından `args` kadar değer alır (ilk argüman en derinde), `host.call(func, &değerler, &mem)` çağırır ve sonucu yığına koyar.
- **Sıfıra bölme** E0045 verir, kontrat adıyla. Süreç çökmemeli.
- **`erkin_meta/src/contract.rs`:** yalnız tipler. Yükleme Görev 4'te yazılır.

**Kurallar — ELF:** `rodata_len == 0` ise rodata için `PT_LOAD` yazılmaz.
- Program başlıkları için 3 yuva yine ayrılır, `e_phnum` gerçek sayıyı gösterir.
- BSS adresi değişmez: rodata boşken de aynı hizalama kuralı uygulanır.

- [ ] **Adım 1: Başarısız testleri yaz** (`erkin_meta/src/vm.rs`)

IR'ı elle kur. `MetaHost` olarak çağrıları kaydeden bir sahte host kullan.

```rust
#[test] fn toplama_dondurur()            // f(): 2+3 → call → 5
#[test] fn parametre_ve_yerel()          // f(a,b): let x = a - b; return x → call(f,[10,3]) → 7
#[test] fn isaretsiz_ve_isaretli()       // Ult(MAX,1)=0, Slt(MAX,1)=1, Shl(1,64)=1, Sdiv(-17,5)=-3
#[test] fn ozyineleme()                  // fakt(5) → 120
#[test] fn dongu_etiket()                // label/jump ile 0..10 sayaç → 10
#[test] fn static_ve_adres()             // store8/load64 genişlik (M2 senaryosu) → 255
#[test] fn dize_hosta_okunur()           // PushStr → Meta(ExpectWord, 2): host mem.read_cstr ile "in" okur
#[test] fn meta_arguman_sirasi()         // Meta(Binary,3) argümanları host'a [op, a, b] sırasıyla gelir
#[test] fn syscall_yuklemede_reddedilir() // E0041
#[test] fn adim_siniri()                  // sonsuz döngü → E0042, test < 5 sn
#[test] fn sifira_bolme_e0045()
#[test] fn gecersiz_adres_e0045()         // load64(0)
#[test] fn metafn_ad_ve_arity()           // from_name("if_not_goto") == Some(IfNotGoto), arity 2; from_name("yok") == None
```

ELF için (`elf.rs`):

```rust
#[test] fn rodata_bossa_segment_yok()     // write_elf(t, &[], 0, e) → e_phnum == 1
#[test] fn rodata_bos_bss_var()           // write_elf(t, &[], 64, e) → e_phnum == 2, [R E, RW]
```

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Uygula. `Cargo.toml`'da `erkin_meta` yalnız `erkin_core` ve `erkin_syntax`'a bağlı olsun; diğer crate'ler gibi `license.workspace = true` ve `repository.workspace = true` taşısın.
- [ ] **Adım 4:** `cargo test` (workspace) → PASS, sıfır uyarı. M2'nin e2e testleri geçmeye devam etmeli.
- [ ] **Adım 5: Commit** ("M3 Görev 3: meta-VM ve Meta komutu").
