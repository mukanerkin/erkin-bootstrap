### Task 3: `Inst::Meta`, the `erkin_meta` crate (types and VM), ELF zero-segment fix

**Design:** §2, §8, §10

**Files:**
- `crates/erkin_core/src/ir.rs`: `Inst::Meta`, `MetaFn`
- `crates/erkin_x86_64/src/codegen.rs`: a single `unreachable!` arm
- `crates/erkin_x86_64/src/elf.rs`: zero-segment fix
- New: `crates/erkin_meta/{Cargo.toml, src/lib.rs, src/contract.rs, src/vm.rs}`
- `crates/erkin_syntax/src/diag.rs`: only the E0041, E0042 and E0045 constructors

**Produces:** `Inst::Meta`, `MetaFn` (`from_name`, `arity`), `LoadedContract`, `ContractSet`, `Vm`, `Memory`, `MetaHost` and `STEP_LIMIT` from `00-shared.md`.

**Rules — VM:**
- **IR coverage:** it interprets the whole M2 IR.
  - Arithmetic and comparison semantics are **the same** as the x86 code generator's: unsigned; shifts masked to 64; `Sdiv`/`Srem` truncate toward zero.
  - `Load` zero-extends.
- **Memory:** a linear `Vec<u8>` that grows as needed.
  - Layout: strings (NUL-terminated), statics (aligned to 8), call frames.
  - Locals and parameters live in memory; that is why `AddrLocal` and `AddrParam` work.
  - Address 0 is invalid. An out-of-bounds access gives E0045: "contract invalid memory address: …".
- **`Vm::load` scan:** if the module contains `Syscall`, `Raw`, `Argc` or `Argv`, it returns E0041.
  - The IR has no location information. The diagnostic carries the contract name and the function name.
- **`Vm::call(func, args, host)`:** places the arguments with the M1 calling convention and gives the return value.
  - The step counter is reset on every `call`. If `STEP_LIMIT` is exceeded → E0042.
- **`Meta { func, args }`:** takes `args` values from the stack (the first argument deepest), calls `host.call(func, &values, &mem)` and pushes the result.
- **Division by zero** gives E0045, with the contract name. The process must not crash.
- **`erkin_meta/src/contract.rs`:** types only. Loading is written in Task 4.

**Rules — ELF:** if `rodata_len == 0`, no `PT_LOAD` is written for rodata.
- 3 slots are still reserved for program headers; `e_phnum` shows the real count.
- The BSS address does not change: the same alignment rule is applied when rodata is empty.

- [ ] **Step 1: Write the failing tests** (`erkin_meta/src/vm.rs`)

Build the IR by hand. Use a fake host that records calls as the `MetaHost`.

```rust
#[test] fn returns_sum()                    // f(): 2+3 → call → 5
#[test] fn param_and_local()                // f(a,b): let x = a - b; return x → call(f,[10,3]) → 7
#[test] fn unsigned_and_signed()            // Ult(MAX,1)=0, Slt(MAX,1)=1, Shl(1,64)=1, Sdiv(-17,5)=-3
#[test] fn recursion()                      // fact(5) → 120
#[test] fn loop_label()                     // counter 0..10 with label/jump → 10
#[test] fn static_and_address()             // store8/load64 width (the M2 scenario) → 255
#[test] fn string_read_by_host()            // PushStr → Meta(ExpectWord, 2): the host reads "in" with mem.read_cstr
#[test] fn meta_argument_order()            // the arguments of Meta(Binary,3) reach the host in the order [op, a, b]
#[test] fn syscall_rejected_at_load()       // E0041
#[test] fn step_limit()                     // infinite loop → E0042, test < 5 s
#[test] fn divide_by_zero_e0045()
#[test] fn invalid_address_e0045()          // load64(0)
#[test] fn metafn_name_and_arity()          // from_name("if_not_goto") == Some(IfNotGoto), arity 2; from_name("nope") == None
```

For ELF (`elf.rs`):

```rust
#[test] fn no_segment_when_rodata_empty()   // write_elf(t, &[], 0, e) → e_phnum == 1
#[test] fn rodata_empty_bss_present()       // write_elf(t, &[], 64, e) → e_phnum == 2, [R E, RW]
```

- [ ] **Step 2:** Run the tests and see them fail.
- [ ] **Step 3:** Implement. In `Cargo.toml`, `erkin_meta` depends only on `erkin_core` and `erkin_syntax`; like the other crates it carries `license.workspace = true` and `repository.workspace = true`.
- [ ] **Step 4:** `cargo test` (workspace) → PASS, zero warnings. The M2 e2e tests must keep passing.
- [ ] **Step 5: Commit** ("M3 Task 3: meta-VM and the Meta instruction").
