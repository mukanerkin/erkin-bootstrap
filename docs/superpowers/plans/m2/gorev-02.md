### Görev 2: IR tipleri ve geçici kollar

**Amaç:** Dalga 2'deki iki oturumun (indirme ve kod üretici) paralel yazabilmesi için IR **sözleşmesini** önceden sabitlemek. Bu görev davranış eklemez.

**Dosyalar:**
- `crates/erkin_core/src/ir.rs`
- `crates/erkin_core/src/lower.rs`: yalnız geçici kollar
- `crates/erkin_x86_64/src/codegen.rs`: yalnız geçici kol

**Arayüzler — üretir (`ir.rs`).** Yığın etkisi `önce → sonra` biçiminde yazılmıştır:

```rust
pub type LabelId = u32;
pub type StaticId = usize;
pub struct Module { pub functions: Vec<Function>, pub strings: Vec<Vec<u8>>, pub statics: Vec<Static>, pub main: FuncId, pub uses_args: bool }
pub struct Static { pub name: String, pub size: u64 }
pub struct Function { pub name: String, pub params: u32, pub locals: u32, pub labels: u32, pub body: Vec<Inst> }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Width { W8, W16, W32, W64 }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum BinOp {
    Add, Sub, Mul, And, Or, Xor, Shl, Shr, Sar,
    Eq, Ne, Ult, Ule, Ugt, Uge, Slt, Sle,
    Udiv, Urem, Sdiv, Srem,
}
// Inst'e eklenenler (M1 varyantları aynen kalır):
Bin(BinOp),          // a b → (a op b)       b üstte
Neg, Not,            // a → -a / !a (bit tersi)
Load(Width),         // adr → değer          (sıfırla genişletir)
Store(Width),        // adr v →              (değer bırakmaz)
AddrLocal(u32),      // → yerelin adresi
AddrParam(u32),      // → parametrenin adresi
AddrStatic(StaticId),// → static'in adresi
Label(LabelId),      // (yığın değişmez)
Jump(LabelId),
JumpIfZero(LabelId), // c →   c == 0 ise atlar
Argc,                // → argc
Argv,                // i → argv[i] (NUL ile biten dizenin adresi)
Raw(Vec<u8>),        // (yığın değişmez) baytlar olduğu gibi yayılır
```

**Geçici kollar.** Sessizlik yasağı bunlar için de geçerlidir:
- `lower.rs`: yeni AST varyantları görülürse `diag::not_in_core_yet(<yapının adı>, span)` döner. Örnek: `if` için `"if"`. Böylece Görev 4'e kadar dil, M1 davranışıyla tutarlı kalır.
- `lower.rs`: `Module` kurulurken `statics: vec![]` ve `uses_args: false` verilir; her `Function` için `labels: 0`.
- `codegen.rs`: `match` yeni `Inst` varyantları için tek bir kol alır: `other => unreachable!("M2: {other:?} için kod üretimi Görev 6'da")`. `lower` bu varyantları henüz üretmediği için bu kola ulaşılamaz.

- [ ] **Adım 1:** `ir.rs` tiplerini ekle. Tüm varyantlara `#[derive(Debug, Clone, PartialEq)]` (M1'deki gibi).
- [ ] **Adım 2:** Geçici kolları ekle. `cargo build` sıfır uyarı vermeli, `cargo test` (tüm workspace) M1'deki gibi yeşil kalmalı.
- [ ] **Adım 3: Test ekle** (`lower.rs`): `if_henuz_indirilmez` → `"fn main() { if 1 { } }"` lower'da E0006 verir, mesajda "if" geçer.
- [ ] **Adım 4:** `cargo test` → PASS.
- [ ] **Adım 5: Commit** ("M2 Görev 2: IR sözleşmesi ve geçici kollar").
