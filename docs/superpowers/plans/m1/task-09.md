### Task 9: IR → machine code and `_start`

**Files:**
- Create: `crates/erkin_x86_64/src/codegen.rs`
- Modify: `crates/erkin_x86_64/src/lib.rs`. `pub fn compile(module: &Module) -> Vec<u8>` (ELF bytes) is exposed here.

**Interfaces:**
- Consumes: `erkin_core::ir::*`, `Asm`, `layout`, `write_elf`
- Note from the back end: the headers are 0xB0 bytes; `layout(text_len).text_vaddr` = `BASE + 0xB0`. Since `_start` is at the start of the text, this value is passed to `write_elf` as `entry`. Two segments are written even when rodata is empty.
- Note from the front end: a `main` with parameters is rejected with E0009 during lowering (`_start` passes no arguments).
- Produces: `pub fn compile(module: &erkin_core::ir::Module) -> Vec<u8>`
- **Calling convention** (design §5, the engineer's proposal):
  - Arguments are evaluated left to right and pushed. The caller cleans up after the return with `add rsp, 8*n`.
  - The return value is in `rax`.
  - Parameter `i` (0-based, n parameters): `[rbp + 16 + 8*(n-1-i)]`.
  - Local `j`: `[rbp - 8*(j+1)]`.
  - Frame size is `8*locals`, rounded up to 16. If it is zero, no `sub` is emitted.
- **Stack model:** every `Push*` puts its result in `rax` and does `push rax`. `Return` = `pop rax; leave; ret`.
- **Syscall:**
  - For k arguments the `pop` order is: first `a(k-1)`, …, `a0`, and last `nr → rax`.
  - The argument registers in order are `rdi, rsi, rdx, r10, r8, r9`.
  - Then `syscall; push rax`.
- **Strings:**
  - Written into rodata in order, each ending with NUL.
  - `PushStr` = `lea rax,[rip+d]`. `d` is patched in two passes: first the text, then the addresses.
- **`_start`** is at the start of the text and is exactly:

  ```
  call main
  mov rdi, rax
  mov rax, 60
  syscall
  ```

  Its bytes: `E8 rel32` · `48 89 C7` · `48 B8 3C 00 00 00 00 00 00 00` · `0F 05`. Saving `argc`/`argv` is left to M2.

- [ ] **Step 1: Write the tests.** These are end-to-end tests with real execution. Build the chain source → `erkin_syntax::parse` → `erkin_core::lower` → `compile`. `erkin_syntax` is added by path to the `[dev-dependencies]` of `erkin_x86_64`. Write the output to a temporary file, `chmod 755` it and run it.

```rust
#[test] fn return_42_exit_code()                // fn main(){return 42} → exit 42
#[test] fn hello_world_stdout()                 // the design §5 program → stdout "hello, world\n", exit 0
#[test] fn parameter_order()                    // fn f(a,b){return b} fn main(){return f(3,7)} → 7
#[test] fn local_assignment()                   // let x = 5 / x = 9 / return x → 9
#[test] fn nested_call_keeps_stack()            // fn g(a){return a} fn f(a,b){return g(b)} and the main body ON TWO LINES: `f(1,2)` / `return f(4,5)` → 5 (statements end at the end of a line; two statements on one line is E0005)
#[test] fn start_bytes()                        // the first byte at the ELF's entry address is E8, followed by 48 89 C7 48 B8 3C…
```

- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.
- [ ] **Step 5: Commit** ("M1: code generator and _start").
