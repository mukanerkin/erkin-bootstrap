# Step 4.6 — Lean code generation — Implementation plan (shared part)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks.

**Goal:** Erkin is the fastest row of `bench/run.sh` with `MODE=O0` (hand-written assembly included) without an
optimiser, and not worse with `MODE=O2`, by making the direct translation in `crates/erkin_x86_64/src/codegen.rs`
lean.

**Design (single source):** [b46-lean-codegen.md](../../specs/b46-lean-codegen.md), including the *Decisions taken
for the plan* section. The language today: `docs/spec.md`. The IR: `crates/erkin_core/src/ir.rs` (stack based).

## General constraints

`CLAUDE.md` applies as is (no `unsafe`, zero crates, W^X, encoder bytes from the Intel manual, TDD). The `vm`
target and `crates/erkin_core` semantics do not change. One heavy command at a time (11 GB RAM).

**Acceptance shared by every task:** stdout and exit code of every program under `tests/`, `examples/`, `bench/`
identical to before on both targets (measure: build all with the previous commit's `uncle` and the new one, run,
compare); every bench binary not larger; `cargo test` green, 0 warnings, 5 stress rounds. Report the
`MODE=O0` and `MODE=O2` bench tables before and after.

## Task order and status

| Task | Content | Status |
|---|---|---|
| 1 | Operand cache: immediates, memory operands, short encodings, compare+branch fusion | done (`50f4237`) |
| 2 | Register arguments for Erkin calls; frame entry stores; leaner call sequence | done (`948198b`) |
| 3 | Bench round: measure both modes, fix remaining hot spots within the allowed rewrites, update `bench/README.md` and `docs/universality.md` | pending |
