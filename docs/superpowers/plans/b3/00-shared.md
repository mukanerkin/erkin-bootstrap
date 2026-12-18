# Stage 3 — Identity: function pointers and design by contract — Implementation plan (shared part)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a minimal indirect call in the core (`&f`, `call(p, …)`), function types in the `types` contract, the `dbc` package (`pre`/`post`/`assert`/`invariant`), the allocator interface for containers, and the Ada design-by-contract book projects + the `raykilit` capstone + the Rust plugin pipeline.

**Design (single source):** [b3-identity.md](../../specs/b3-identity.md). The language as it is today: `docs/spec.md`.

## General constraints

`CLAUDE.md` applies as is. In addition:
- **Byte identity:** every existing program and book port produces a byte-for-byte identical binary; the B0 cross-scan and the book runner stay green.
- **Two targets:** every new Erkin program gives the same result on `x86_64-linux-elf` and `vm`, except where the design says the VM diagnoses what native leaves undefined (E0076, E0077).
- **Two repositories:** uncle changes in `erkin-lang`; `dbc`, `lib/mem`, containers and profiles in `erkin-contracts` (submodule `packages/erkin-contracts`). Work on a local branch in the submodule, point the submodule at it, **never push**.
- The syntax is exactly design §2; if another form is needed, stop and ask.

## Shared interfaces (contract)

```text
// core (Task 1)
&f            expr; f a function name visible here → its address (u64). Not assignable.
call(p, a..)  built-in; indirect call, result = the callee's result. `call` is a reserved built-in name (E0008).
IR            Inst::CallIndirect { args: u32 }   // p a0..an-1 → result (p is pushed first)
x86           call r64 = FF /2 (encoder test bytes from the Intel manual)
E0076         vm: call to an address that is not a function start (address in the message)
E0077         vm: call with n arguments to a function that takes m (function name, n, m in the message)

// types contract (Task 2)
type          fn(T1, …, Tn) -> R  |  fn(T1, …, Tn)
check         &f : the type of f's signature; call(p, …) checked like a direct call
sugar         p(x) → call(p, x) when p is a local/param of fn type; fields/elements use call(s.f, x)

// dbc package (Task 3), erkin-contracts/contracts/dbc.erkin
pre e | post e | assert e | invariant e      // statement words; `result` inside post
E0078         pre/post not at the start of the function body
E0079         `result` in a function with no result, or a local named `result` clashes with post's `result`
violation     stderr: "contract violation: <kind> failed in <fn> at <file>:<line>: <expr text>\n", exit 134

// lib/mem (Task 3)
struct MemModel { alloc: fn(u64) -> *u8, grow: fn(*u8, u64, u64) -> *u8, free: fn(*u8) -> u64 }
pub fn mem_use_model(m: *MemModel) -> u64     // containers allocate through the active model
```

## Task order and status

| Task | Content | Status |
|---|---|---|
| 1 | Core: `&f`, `call`, IR, x86 `FF /2`, VM + E0076/E0077 | done (`e7cc2c4`) |
| 2 | `types`: function types, checking, `p(x)` sugar | done (`a5e3959`) |
| 3 | `dbc` package, `aerospace` adds `dbc`; `lib/memmodel` model record | done (`15f693f`) |
| 4 | Book ports + spec.md — Stage 3 complete | done (`0422e9f`: `ada_state_machine`, `ada_binary_search`, `ada_interlocking`, `rust_plugin`; `ada_sorting` already covered `siralama`) |
