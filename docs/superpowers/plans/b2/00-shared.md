# Stage 2 — Memory and data structures, profiles — Implementation plan (shared part)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The profile mechanism (`profile`, `forbid`, `provides`), `libs` in the contract header, `meta.before_returns`; in `erkin-contracts` the `region`/`alloc` memory models, `lib/mem`, the containers (`buf`, `list`, `map`) and the `web`/`aerospace` profiles; heap projects from the books.

**Design (approved, single source):** [b2-memory-and-data-structures.md](../../specs/b2-memory-and-data-structures.md). The language as it is today: `docs/spec.md`.

## General constraints

`CLAUDE.md` applies as is. In addition:
- **Byte identity:** every existing program that uses `profile = none` (M1–M5, B0, B1, B1.5, books) produces a byte-for-byte identical binary; the B0 cross-scan and the book runner stay green.
- **Two targets:** every new Erkin program gives the same result on the `x86_64-linux-elf` and `vm` targets.
- **Two repositories:** uncle changes live in `erkin-lang`; contracts, libraries and profiles live in `erkin-contracts` (the submodule `packages/erkin-contracts` in erkin-lang). A task that touches erkin-contracts works on its own branch and **does not push**; the main session does the merge (the submodule pointer advances then). Tests live in erkin-lang, through the submodule path.
- The syntax is as in design §3–§5; if another form is needed, stop and ask.

## Shared interfaces (contract)

```text
// uncle + core (Task 1)
config:   profile = <name> | none      with profile:<name>
profile:  profile <name> { contracts [..]  forbid [..] }   // <project>/src/profiles, $ERKIN_HOME/profiles, <uncle>/profiles | UNCLE_PROFILES_DIR
contract: contract x { provides [heap]  libs [mem]  … }    // ContractDef.provides, ContractDef.libs
meta:     MetaFn::BeforeReturns "before_returns" 2         // before_returns(block, stmt) → 0; in every hook; does not enter inner fns
check:    a `profile <name> → <file>` line
E0074     forbidden capability: the profile, contract and capability names are in the message
E0075     profile not found (the searched paths) or a syntax error in the profile file
libs:     in the code a contract opens, the pub names of the libs modules are visible; not visible in user files (unless they `use` them)
```

```erkin
// erkin-contracts (Task 2: region/alloc/mem; Task 3: containers)
// lib/mem.erkin
pub fn mem_alloc(n: u64) -> *u8              // zeroed, 8-aligned; from the active region if there is one
pub fn mem_free(p: *u8) -> u64               // only hand-allocated; region memory or a double free → halts by name (134)
pub fn mem_grow(p: *u8, old_n: u64, new_n: u64) -> *u8  // grow: in a region new space + a copy (the old one goes with the region), in the manual model it gives the old one back; mem_alloc if p is 0
pub fn mem_region_open() -> u64              // handle
pub fn mem_region_close(r: u64) -> u64       // halts by name if r is not the innermost (134)
// lib/buf.erkin
pub fn buf_new() -> *Buf
pub fn buf_append(b: *Buf, p: *u8, n: u64) -> u64
pub fn buf_push(b: *Buf, c: u8) -> u64
pub fn buf_len(b: *Buf) -> u64
pub fn buf_text(b: *Buf) -> *u8              // NUL-terminated
pub fn buf_clear(b: *Buf) -> u64
// lib/list.erkin
pub fn list_new() -> *List
pub fn list_push(l: *List, v: u64) -> u64
pub fn list_get(l: *List, i: u64) -> u64     // out of bounds → halts by name (134)
pub fn list_set(l: *List, i: u64, v: u64) -> u64
pub fn list_len(l: *List) -> u64
pub fn list_pop(l: *List) -> u64             // halts if empty
// lib/map.erkin   (key: NUL-terminated text; map_*_u64 for a number key)
pub fn map_new() -> *Map
pub fn map_set(m: *Map, k: *u8, v: u64) -> u64
pub fn map_get(m: *Map, k: *u8) -> u64       // 0 if absent
pub fn map_has(m: *Map, k: *u8) -> u64
pub fn map_del(m: *Map, k: *u8) -> u64
pub fn map_len(m: *Map) -> u64
pub fn map_key_at(m: *Map, i: u64) -> *u8    // insertion order; i < map_len
pub fn map_set_u64(m: *Map, k: u64, v: u64) -> u64 · map_get_u64 · map_has_u64 · map_del_u64
// profiles/web.erkin: contracts [region, types, while, for]
// profiles/aerospace.erkin: contracts [types, while, for]  forbid [heap]
```

## Review focus

1. **`return` closes the region on every path:** a `return` inside a nested `if`, a `return` in a `match` arm; a `break` out of the region is diagnosed. → Task 1, 2.
2. **Profile merging:** the profile + config + `with` order; the same contract written twice; `profile = none` binaries identical. → Task 1.
3. **`forbid` through chains:** a `provides [heap]` that arrives via `uses`/`extends` is caught too. → Task 1.
4. **Map safety and correctness:** lookup after deletion, insertion order across growth, overwriting the same key; SipHash test vectors (from the specification). → Task 3.
5. **Memory errors by name:** double free, freeing region memory, an out-of-bounds list index, allocating outside a region; E0067 on the VM. → Task 2, 3.

## Task index and waves

| # | File | Subject | Area | Depends on | Wave | Status |
|---|---|---|---|---|---|---|
| 1 | [task-01.md](task-01.md) | Profiles, `provides`/`forbid`, `libs`, `before_returns`, E0074–E0075 | `erkin_core/config.rs`, `erkin_syntax/{parser,ast,diag}.rs`, `erkin_meta/{load,host,expand}.rs`, `erkin_core/ir.rs` (MetaFn), `uncle/src/{build,sources}.rs`, tests `crates/uncle/tests/b2_profile.rs` | — | 1 | done |
| 3 | [task-03.md](task-03.md) | Containers: `buf`, `list`, `map` (SipHash) | erkin-contracts `lib/{buf,list,map}.erkin`; tests `crates/uncle/tests/b2_containers.rs` (with a fake `mem_alloc` in the test project) | — | 1 | done |
| 2 | [task-02.md](task-02.md) | `region`, `alloc`, `lib/mem`, the `web`/`aerospace` profiles | erkin-contracts `contracts/{region,alloc}.erkin`, `lib/mem.erkin`, `profiles/`; tests `crates/uncle/tests/b2_memory.rs` | 1 | 2 | done |
| 4 | [task-04.md](task-04.md) | Book heap projects, testing the containers with real memory, `docs/spec.md` | `tests/books/`, `docs` | 1, 2, 3 | 3 | done |
