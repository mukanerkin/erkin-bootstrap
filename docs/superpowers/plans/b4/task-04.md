### Task 4: `lib/decimal` — money

**Design:** §2.3 (decimal) · **Contract:** 00-shared · **Needs:** Task 2 (no `f64` used; it needs only today's integer types)

**Files:** erkin-contracts (local branch, no push): `lib/decimal.erkin`, `lib/README.md`. erkin-lang: tests in `crates/uncle/tests/b4_decimal.rs`.

- [ ] **Step 1: Failing tests**
```rust
#[test] fn parse_and_print()        // "12.5" → 125000; "-0.0001"; "1,5" and "1.23456" → error code; dec_to_str(…, 2) = "12.50"
#[test] fn add_sub_exact()          // 0.1 + 0.2 == 0.3 exactly
#[test] fn mul_div_round_half_away()// 2.50 * 0.18 rounded to 2 places = 0.45; 1.005 round 2 = 1.01; -1.005 → -1.01; 10 / 3 = 3.3333
#[test] fn overflow_exits_134()     // dec_mul near the range limit → stderr "decimal error: mul overflow", exit 134, both targets
#[test] fn div_by_zero_exits_134()  // "decimal error: div division by zero"
```
- [ ] **Step 2:** red. **Step 3:** implement. **Step 4:** green, zero warnings, 5 stress rounds, both targets.
- [ ] **Step 5: Commit** in both repositories.
