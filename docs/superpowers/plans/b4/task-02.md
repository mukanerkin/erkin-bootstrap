### Task 2: The `f64` type in the `types` contract

**Design:** §2.2 · **Contract:** 00-shared · **Needs:** Task 1

**Files:** the `types` contract (`contracts/types.erkin` in erkin-lang), tests in `crates/uncle/tests/b4_types_f64.rs`.

- [ ] **Step 1: Failing tests**
```rust
#[test] fn f64_arith_translates()          // let x: f64 = 1.5; let y = x * 2.0 - 0.5; result bits checked, both targets
#[test] fn int_literal_in_f64_context()    // let x: f64 = 2 → 2.0; 9007199254740993 (2^53+1) → diagnostic
#[test] fn float_literal_in_int_context()  // let n: u64 = 1.5 → diagnostic
#[test] fn no_implicit_int_f64()           // let x: f64 = n (n: u64) → diagnostic suggesting `as f64`
#[test] fn unary_minus_flips_sign()        // -x bits for 1.5, 0.0 (→ -0.0) and NaN
#[test] fn comparisons_and_not_equal_nan() // a > b, a >= b swap; NaN != NaN is 1; NaN == NaN is 0
#[test] fn bad_ops_on_f64()                // % & | ^ ~ << >> on f64 → diagnostics
#[test] fn as_conversions()                // (-3 as i64) as f64; 2.9 as u8 = 2; (1 << 63) as f64 correctly rounded; -2.5 as i64 = -2
#[test] fn f64_in_struct_and_array()       // struct V { x: f64, y: f64 } and [f64; 4], load/store through pointers
#[test] fn const_pi()                      // const PI = 3.141592653589793 used in f64 maths
```
- [ ] **Step 2:** red. **Step 3:** implement. **Step 4:** green, zero warnings, 5 stress rounds, existing binaries identical.
- [ ] **Step 5: Commit.**
