### Task 2: IR types and temporary arms

**Purpose:** Fix the IR **contract** in advance so the two wave-2 sessions (lowering and the code generator) can write in parallel. This task adds no behaviour.

**Files:**
- `crates/erkin_core/src/ir.rs`
- `crates/erkin_core/src/lower.rs`: temporary arms only
- `crates/erkin_x86_64/src/codegen.rs`: temporary arm only

**Interfaces — produces (`ir.rs`).** The stack effect is written as `before → after`:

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
// Added to Inst (the M1 variants stay as they are):
Bin(BinOp),          // a b → (a op b)       b on top
Neg, Not,            // a → -a / !a (bitwise not)
Load(Width),         // addr → value         (zero-extends)
Store(Width),        // addr v →             (leaves no value)
AddrLocal(u32),      // → address of the local
AddrParam(u32),      // → address of the parameter
AddrStatic(StaticId),// → address of the static
Label(LabelId),      // (stack unchanged)
Jump(LabelId),
JumpIfZero(LabelId), // c →   jumps if c == 0
Argc,                // → argc
Argv,                // i → argv[i] (address of a NUL-terminated string)
Raw(Vec<u8>),        // (stack unchanged) the bytes are emitted as they are
```

**Temporary arms.** The no-silence rule applies to these too:
- `lower.rs`: if a new AST variant is seen, it returns `diag::not_in_core_yet(<name of the construct>, span)`. Example: `"if"` for `if`. This keeps the language consistent with M1 behaviour until Task 4.
- `lower.rs`: when building `Module`, pass `statics: vec![]` and `uses_args: false`; `labels: 0` for every `Function`.
- `codegen.rs`: the `match` gets a single arm for the new `Inst` variants: `other => unreachable!("M2: code generation for {other:?} is in Task 6")`. Because `lower` does not produce these variants yet, the arm is unreachable.

- [ ] **Step 1:** Add the `ir.rs` types. All variants get `#[derive(Debug, Clone, PartialEq)]` (as in M1).
- [ ] **Step 2:** Add the temporary arms. `cargo build` must give zero warnings, and `cargo test` (the whole workspace) must stay green as in M1.
- [ ] **Step 3: Add a test** (`lower.rs`): `if_not_lowered_yet` → `"fn main() { if 1 { } }"` gives E0006 in lower, and the message contains "if".
- [ ] **Step 4:** `cargo test` → PASS.
- [ ] **Step 5: Commit** ("M2 Task 2: IR contract and temporary arms").
