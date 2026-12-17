### Task 2: `region`, `alloc`, `lib/mem`, profiles

**Design:** §5 · **Contract:** 00-shared

**Files:** on the erkin-contracts branch `contracts/{region,alloc}.erkin`, `lib/mem.erkin`, `profiles/{web,aerospace}.erkin`, and an introduction of each in `profiles/{web,aerospace}.md` (user decision: what it is for, what it brings, what it forbids, an example `config.erkin`), the README; in erkin-lang `crates/uncle/tests/b2_memory.rs`. **On its own branch, do not push.**

**Rules:** design §5. `region` lower: `let r = mem_region_open()`, the body `before_returns(body, close)`, `mem_region_close(r)` at the end; a `break`/`continue` left unbound in the body (one that would go to an outer loop) and a `goto` out are E0045. `lib/mem.erkin` is design §5; region chunks are `mmap`, the manual allocator has size classes + big ones directly. Wrong use (a double free, freeing region memory, closing a region that is not innermost, allocating outside a region when only `region` exists) writes to stderr by name and exits 134 — the same on both targets.
`mem_grow` is as in 00-shared: in region memory new space + a copy, for hand-allocated memory it gives the old one back (the containers call only this).

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn region_basic()                  // allocate 1 MB inside a region, write, read; exit 0
#[test] fn region_return_closes()          // return from inside a region; the next region reuses the same address (the no-leak measure)
#[test] fn region_nested()
#[test] fn region_break_outward_e0045()
#[test] fn region_outside_alloc_halts()    // region only; mem_alloc outside → 134 + message
#[test] fn alloc_free_reuse()
#[test] fn alloc_double_free_halts()
#[test] fn mem_grow_two_models()           // in a region the old content is copied; in the manual model the old block can be reused
#[test] fn profile_web_works()             // profile = web; region + containers (once Task 3 merges — in this task with region)
#[test] fn profile_aerospace_rejects()     // profile = aerospace + contracts [region] → E0074
#[test] fn vm_memory_error_e0067()         // reading through an old pointer after the region closed → E0067 on the VM (if the region was munmapped)
```

- [ ] **Step 2:** See it red. **Step 3:** Implement. **Step 4:** `cargo test` green, zero warnings, 5 stress rounds.
- [ ] **Step 5: Commit** (in both repositories).
