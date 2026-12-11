### Görev 4: İndirme (lower)

**Dosyalar:** `crates/erkin_core/src/lower.rs`. Görev 2'nin geçici kolları kaldırılır.

**Arayüzler:**
- Tüketir: Görev 1'in AST'si, Görev 2'nin IR'ı, `diag::*` (E0034–E0039 dahil).
- `lower(prog, cfg) -> Result<Module, Diagnostic>` imzası değişmez.

**Kurallar:**
- **Adlar:**
  - Tek bir ad alanı vardır: fonksiyonlar, static'ler, yerleşikler, parametreler ve yereller.
  - Aynı ad iki kez tanımlanırsa `E0008`. Bir yerel, bir static'i gölgeleyemez.
  - Etiketlerin ayrı bir ad alanı vardır ve fonksiyon kapsamlıdır.
- **Static:**
  - `static ad[N]` → `Static { name, size: N }`. `N == 0` ise `E0039`.
  - Static adını okumak `AddrStatic`'tir.
  - Static adına atama yapmak ya da `&static` yazmak `E0036`.
- **`&ad`:** yerel için `AddrLocal`, parametre için `AddrParam`. Tanımsız ad `E0007`.
- **Operatörler** (`ast::BinOp` → `ir::BinOp`): `Lt→Ult`, `Le→Ule`, `Gt→Ugt`, `Ge→Uge`. Diğerleri aynı adla eşlenir.
- **İfade sırası:** önce sol, sonra sağ değerlendirilir, ardından `Bin(op)`. Tekli `-` `Neg` olur, `~` `Not` olur.
- **Yerleşikler:** her birinin argüman sayısı denetlenir (`E0009`).

| Yerleşik | Arg | IR |
|---|---|---|
| `load8/16/32/64(a)` | 1 | `a`, `Load(W..)` |
| `store8/16/32/64(a, v)` | 2 | `a`, `v`, `Store(W..)`. **Yalnız ifade deyimi olarak** kullanılabilir; değer beklenen yerde `E0034`. İfade deyimi olduğunda arkasına `Drop` eklenmez |
| `udiv urem sdiv srem slt sle sar` | 2 | `a`, `b`, `Bin(..)` |
| `argc()` | 0 | `Argc`, `uses_args = true` |
| `argv(i)` | 1 | `i`, `Argv`, `uses_args = true` |

- **`if`:**
  - else varsa: `cond, JumpIfZero(Le), then.., Jump(Lend), Label(Le), els.., Label(Lend)`
  - else yoksa: `cond, JumpIfZero(Lend), then.., Label(Lend)`
  - Etiket kimlikleri fonksiyon başına `0..labels` aralığında verilir.
- **`label` / `goto`:**
  - Kullanıcı etiketleri de aynı `LabelId` uzayından alınır.
  - İleri atlama için önce tüm gövde taranıp etiketler toplanır.
  - Tanımsız etiket `E0035`. Aynı fonksiyonda yinelenen etiket `E0008`.
- **`raw`:**
  - Bayt > 255 ise `E0037`.
  - `clobbers` içindeki her ad şu kümede olmalıdır: `rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15`. `rsp`, `rbp` ya da bilinmeyen bir ad `E0038` verir.
  - Sonuç `Raw(bytes)` olur.
- **Örtük `return 0`:** gövdenin son komutu `Return` değilse `PushInt(0), Return` eklenir (M1 kuralı; son komut `Jump` ya da `Label` olsa da).

- [ ] **Adım 1: Başarısız testleri yaz** (IR dizisini doğrudan karşılaştıran testler)

```rust
#[test] fn toplama_ir()                 // "return 1 + 2" → PushInt(1), PushInt(2), Bin(Add), Return
#[test] fn kucuktur_isaretsiz()          // "a < b" → Bin(Ult)
#[test] fn slt_yerlesik()                // "slt(a, b)" → Bin(Slt)
#[test] fn if_else_ir()                  // etiketli dizinin tam hali (yukarıdaki şablon)
#[test] fn ileri_goto()                  // "goto son\nlabel son" → Jump(0), Label(0)
#[test] fn tanimsiz_etiket()             // E0035
#[test] fn yinelenen_etiket()            // E0008
#[test] fn static_okuma_adres()          // "static b[8] fn main(){ return b }" → AddrStatic(0)
#[test] fn static_atama_reddedilir()     // "b = 1" → E0036
#[test] fn static_sifir_boyut()          // E0039
#[test] fn store_ifade_icinde()          // "let x = store8(b, 1)" → E0034
#[test] fn store_deyim_drop_yok()        // "store8(b, 1)" → ..., Store(W8) ve ardından Drop YOK
#[test] fn adres_alma_yerel()            // "let x = 1\nreturn &x" → AddrLocal(0)
#[test] fn argv_uses_args()              // module.uses_args == true
#[test] fn raw_rsp_reddedilir()          // E0038
#[test] fn raw_bayt_araligi()            // "raw [256] clobbers []" → E0037
#[test] fn yerlesik_adi_static_olamaz()  // "static load8[1]" → E0008
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** `cargo test -p erkin_core` → PASS.
- [ ] **Adım 5: Commit** ("M2 Görev 4: çekirdeğin tamamı IR'a iniyor").

**Dalga 1'den notlar (PM):**
- `lower.rs` hem `ast::*` hem `ir::*`'ı glob ile alıyor; iki modülde de `BinOp` var → `ast::BinOp` / `ir::BinOp` diye nitele.
- Parser, fonksiyon gövdesindeki `static`'i E0006 ile reddediyor (yeni kod yok); bunu değiştirme.
- Görev 2'nin geçici E0006 kollarını (`if_henuz_indirilmez`, `yeni_yapilar_henuz_indirilmez` testleri dahil) kaldır; o testler bu görevin gerçek testleriyle değişir.
