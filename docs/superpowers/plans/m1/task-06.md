### Görev 6: Çekirdek IR ve indirme (ad çözümleme, katman denetimi)

**Dosyalar:**
- Oluştur: `crates/erkin_core/src/ir.rs`, `crates/erkin_core/src/lower.rs`

**Arayüzler:**
- Tüketir: `erkin_syntax::ast::*`, `Config`, `Layer`
- Üretir (`ir.rs`). Yığın tabanlı ve hedeften bağımsızdır; her komut değer yığınını tasarım §5'teki anlamla değiştirir:

```rust
pub type FuncId = usize;
pub type StrId = usize;
pub struct Module { pub functions: Vec<Function>, pub strings: Vec<Vec<u8>>, pub main: FuncId }
pub struct Function { pub name: String, pub params: u32, pub locals: u32, pub body: Vec<Inst> }
pub enum Inst {
    PushInt(u64),              // → v
    PushStr(StrId),            // → adres
    LoadLocal(u32),            // → v
    StoreLocal(u32),           // v →
    LoadParam(u32),            // → v
    StoreParam(u32),           // v →
    Call { func: FuncId, args: u32 },  // a0..an-1 → dönüş
    Syscall { args: u8 },      // nr a0..ak-1 → dönüş   (args = k, 0..=6)
    Drop,                      // v →
    Return,                    // v → (fonksiyondan çıkar)
}
```

- Üretir: `pub fn lower(prog: &Program, cfg: &Config) -> Result<Module, Diagnostic>`
- Kurallar:
  - Katman denetimi: her `@ad` için `Layer::parse` başarısızsa `E0012`. `cfg.layer < en yüksek` ise `E0011`.
  - Ad çözümleme: önce parametreler, sonra yereller. Aynı fonksiyonda ikinci `let x` ya da parametreyle aynı adda `let` → `E0008`. İki aynı adlı fonksiyon da `E0008`.
  - `syscall` ve `len` yerleşiktir ve kullanıcı fonksiyonu olarak tanımlanamaz (`E0008`).
  - `len("...")` indirme anında `PushInt(bayt sayısı)` olur. Argüman dize sabiti değilse `E0013`.
  - Aynı içerikli dizeler tek `StrId` paylaşır.
  - Fonksiyon gövdesi `Return` ile bitmiyorsa sonuna `PushInt(0), Return` eklenir.

- [ ] **Adım 1: Testleri yaz.**

```rust
#[test] fn merhaba_ir()           // main gövdesi: PushStr(0), StoreLocal(0), PushInt(1), PushInt(1), LoadLocal(0), PushInt(16), Syscall{args:3}, Drop, PushInt(0), Return
#[test] fn tanimsiz_ad()          // E0007
#[test] fn tanimsiz_fonksiyon()   // E0007
#[test] fn arity()                // "fn f(a){return a} fn main(){return f(1,2)}" → E0009
#[test] fn yinelenen_let()        // E0008
#[test] fn main_yok()             // E0010
#[test] fn katman_dusuk()         // config Metal, kaynakta @sys → E0011
#[test] fn katman_bilinmeyen()    // @kernel → E0012
#[test] fn syscall_yedi_arguman() // E0014
#[test] fn ortuk_return_sifir()   // "fn main() { }" → [PushInt(0), Return]
#[test] fn ayni_dize_tek_kayit()  // iki "a" → strings.len()==1
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: çekirdek IR ve indirme").
