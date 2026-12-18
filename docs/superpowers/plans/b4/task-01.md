### Task 1: Core float literals and `f*` built-ins

**Design:** §2.1 · **Contract:** 00-shared

**Files:** `crates/erkin_syntax/src/{lexer,parser,diag}.rs`, `crates/erkin_core/src/{lower,ir}.rs`, `crates/erkin_x86_64/src/{encode,codegen}.rs`, the VM that runs user IR, tests in `crates/uncle/tests/b4_float.rs` and the encoder unit tests.

- [ ] **Step 1: Failing tests**
```rust
#[test] fn encode_sse2()                     // movq xmm0,rax; movq rax,xmm0; addsd/subsd/mulsd/divsd/sqrtsd xmm0,xmm1; ucomisd; cvtsi2sd; cvttsd2si — bytes from the Intel manual
#[test] fn float_literal_bits()              // 1.5 → 0x3FF8000000000000, 0.1 → 0x3FB999999999999A, 6.02e23, 1.0e-3 (expected bits computed by hand / IEEE tables)
#[test] fn float_literal_malformed_e0080()   // 1.  .5  1e5  1.e5  1e999
#[test] fn float_literal_not_here_e0081()    // raw [1.5], match pattern 1.5, byte static initializer
#[test] fn arith_both_targets()              // fadd(0.1, 0.2) bits = 0x3FD3333333333334; fdiv(1.0, 0.0) = +inf; fsqrt(2.0) bits
#[test] fn compare_and_nan()                 // flt/fle/feq incl. NaN (fdiv(0.0,0.0)) → 0; feq(0.0, -0.0) = 1
#[test] fn nan_bits_identical()              // fsub(inf, inf) on both targets = 0xFFF8000000000000; NaN input propagates quieted
#[test] fn itof_ftoi()                       // itof(-3) = -3.0; ftoi(-2.7) = -2; ftoi(NaN), ftoi(1e300) = 0x8000000000000000, both targets
#[test] fn builtins_reserved_e0008()         // fn fadd() {} → E0008 (one per name)
#[test] fn existing_binaries_identical()     // the existing byte-identity suites stay green
```
- [ ] **Step 2:** see red. **Step 3:** implement. **Step 4:** `cargo test` green, zero warnings, 5 stress rounds.
- [ ] **Step 5: Commit.**
