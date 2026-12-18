### Task 3: `lib/math`, `lib/fmt_f64`, `lib/mt19937`

**Design:** §2.3 · **Contract:** 00-shared · **Needs:** Task 2

**Files:** erkin-contracts (local branch, no push): `lib/math.erkin`, `lib/fmt_f64.erkin`, `lib/mt19937.erkin`, `lib/README.md`. erkin-lang: tests in `crates/uncle/tests/b4_libs.rs`.

Expected values are derived independently of the implementation (IEEE tables, a hand calculation, or a value printed by a reference implementation the builder runs once, e.g. CPython / C with glibc, with the command recorded in a test comment). Never copy the implementation's own output.

- [ ] **Step 1: Failing tests**
```rust
#[test] fn math_basics()        // floor/ceil/trunc/fmod/f64_abs on ±0, ±x.5, negative, huge
#[test] fn math_trig()          // sin/cos/tan/atan/atan2 at 0, ±π/6, ±π/2, all four atan2 quadrants, signed zeros: within 1 ulp of reference
#[test] fn math_exp_log_tanh()  // exp(0)=1, exp(1), exp(-745) underflow, exp(710)=inf, log(1)=0, tanh(±20)=±1: within 1 ulp
#[test] fn pow_int_exact()      // pow_int(2.0, 10) = 1024.0; pow_int(x, 2) == x*x bits; negative exponent
#[test] fn fixed_matches_printf()  // f64_to_fixed for 0.125 (.2 → "0.12", ties to even), 2.675 (.2 → "2.67"), -0.0, 1e21, inf, nan, 0.1 (.20); sign flag "+0.500"
#[test] fn mt19937_python_seed_42() // first 5 random() and uniform(-1,1) values equal CPython's random.seed(42) (bits)
#[test] fn unused_libs_change_nothing() // programs that do not `use` them keep identical binaries
```
- [ ] **Step 2:** red. **Step 3:** implement. **Step 4:** green, zero warnings, 5 stress rounds, both targets.
- [ ] **Step 5: Commit** in both repositories.
