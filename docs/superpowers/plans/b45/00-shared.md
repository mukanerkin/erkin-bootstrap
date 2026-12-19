# Step 4.5 — Core consolidation — Implementation plan (shared part)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks.

**Goal:** dead-code elimination on both targets, and `while`/`for`/`break`/`continue`/`match`/`enum`/types always on with no config.

**Design (single source):** [b45-core-consolidation.md](../../specs/b45-core-consolidation.md). The language today: `docs/spec.md`.

## General constraints

`CLAUDE.md` applies as is. Two repositories: uncle in `erkin-lang`; libraries/profiles in `erkin-contracts` (submodule; local branch, never push). Stdout of every program and book port is unchanged; binaries are byte-identical except where dead code is removed.

## Task order and status

| Task | Content | Status |
|---|---|---|
| 1 | Dead-code elimination (reachability from the entry, both targets) | done (`6f207f2`) |
| 2 | Everyday contracts embedded and always on; config/profile migration; new diagnostic; selective `use math { … }` | done (`b76c087`) |
| 3 | The standard library ships inside `uncle` (design §1.4) | done (`0183311`) |
| 4 | Type inference for locals and results in `@sys`; untyped `@metal` code is `word` (design §1.5) | done (`abc3386`) |
| 5 | Qualified calls `math.sqrt(x)` (design §1.6) | done (`0b25f2b`) |
| 6 | Profiles as bundles, part 1: more keys, official profiles embedded (design §1.7) | done (`b62fc91`) |
| 7 | Official optional contracts (`erkin-contracts/contracts`) embedded, so `profile = aerospace` works with no install (design §1.8) | done (`c16666d`) |

Stage 4 Task 5 (book ports) follows Task 2, so the ports are written without `contracts` lines.
