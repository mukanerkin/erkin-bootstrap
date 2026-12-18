# Stage 4 — Decimals: `f64` in the core, money as a library — Implementation plan (shared part)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** float literals and `f*` built-ins in the core (SSE2 on x86-64, bit-identical on the VM), the `f64` type in the `types` contract, the libraries `math`, `fmt_f64`, `mt19937` and `decimal`, and the book ports `gudum` (C), `mikrograd` (Python) and `envanter` (Go).

**Design (single source):** [b4-decimals.md](../../specs/b4-decimals.md). The language as it is today: `docs/spec.md`.

## General constraints

`CLAUDE.md` applies as is. In addition:
- **Byte identity:** every existing program and book port produces a byte-for-byte identical binary; the B0 cross-scan and the book runner stay green.
- **Two targets, same bits:** every float result on `vm` is bit-identical to `x86_64-linux-elf`, NaNs included (design §2.1).
- **Two repositories:** uncle changes in `erkin-lang`; libraries in `erkin-contracts` (submodule `packages/erkin-contracts`). Work on a local branch in the submodule, point the submodule at it, **never push**.
- Each new library is its own file (design §2.3); `lib/rand.erkin` and `lib/text.erkin` are not touched.
- The syntax is exactly design §2; if another form is needed, stop and ask.

## Shared interfaces (contract)

```text
// core (Task 1)
float literal   digits.digits[e[+-]digits] → correctly rounded binary64 bits (Rust f64::from_str)
E0080           malformed or out-of-range float literal (1.  .5  1e5  1.e5  1e999)
E0081           float literal not allowed here (raw, byte static initializer, match pattern)
fadd fsub fmul fdiv (a,b) · fsqrt(a) · flt fle feq (a,b) → 0/1, NaN → 0
itof(i)         signed i64 → binary64
ftoi(x)         binary64 → i64, truncating; NaN/out of range → 0x8000000000000000
IR              one Inst per built-in (names left to the builder); reserved names (E0008)
vm NaN          non-NaN inputs → 0xFFF8000000000000; NaN input → first NaN operand, quieted

// types contract (Task 2)
type f64        literal rules, translation, `as` exactly design §2.2

// erkin-contracts libraries (Tasks 3–4)
lib/math.erkin      PI, sqrt, f64_abs, floor, ceil, trunc, fmod, sin, cos, tan, atan, atan2, exp, log, tanh, pow_int(x: f64, n: i64)
lib/fmt_f64.erkin   f64_to_fixed(x: f64, digits: u64, buf: *u8) -> u64   // byte count; printf("%.*f")
                    plus sign-flag and width helpers (names left to the builder, documented in the README)
lib/mt19937.erkin   struct Mt; mt_seed_u32(m: *Mt, seed: u32) (Python seed of a small int), mt_random(m) -> f64, mt_uniform(m, a: f64, b: f64) -> f64
lib/decimal.erkin   Dec = i64 count of 1/10000; dec_parse(s: *u8, n: u64, out: *i64) -> u64, dec_to_str(d: i64, places: u64, buf: *u8) -> u64,
                    dec_add dec_sub dec_mul dec_div (i64, i64) -> i64, dec_cmp(a, b) -> i64, dec_round(d: i64, places: u64) -> i64
                    rounding: half away from zero; errors: stderr "decimal error: <op> overflow|division by zero\n", exit 134
```

## Task order and status

| Task | Content | Status |
|---|---|---|
| 1 | Core: float literal, `f*` built-ins, IR, x86 SSE2, VM bit-identity, E0080/E0081 | done (`5466109`) |
| 2 | `types`: `f64` type, literals, translation, `as` | done (`fed1d56`) |
| 3 | `lib/math`, `lib/fmt_f64`, `lib/mt19937` (+ the `f64` condition diagnostic in `types`) | done (`f85aab3`) |
| 4 | `lib/decimal` | done (commit id: the main session fills it in at merge) |
| 5 | Book ports + spec.md — Stage 4 complete | pending (after 3, 4) |
