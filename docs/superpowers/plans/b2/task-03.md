### Task 3: Containers — `buf`, `list`, `map`

**Design:** §6 · **Contract:** 00-shared (the container signatures are fixed)

**Files:** on the erkin-contracts branch `lib/{buf,list,map}.erkin` (+ a section in `lib/README.md`); in erkin-lang `crates/uncle/tests/b2_containers.rs`. In erkin-contracts **work on your own branch, do not push** (open a branch in the `packages/erkin-contracts` submodule; erkin-lang advances the submodule pointer to that commit).

**Rules:**
- The containers talk to memory only through `mem_alloc` and, on growth, `mem_grow` (00-shared); they do not call `mem_free` (main-session decision: leaving the old block behind on growth is the memory model's business).
- **Test route:** Task 2 (the real `mem`) runs in parallel. The tests run with a simple fake `mem_alloc` and `mem_grow` in the test project's `src/mem.erkin` (an allocator that advances through a large `static` buffer; `mem_grow` is new space + a copy); the containers do `use mem` (the project file overrides the lib — the indexed `use` rule).
- The map: SipHash-1-3 (the key from `getrandom`, on first use); for tests a `map_seed_for_test(k0, k1)` that fixes the key (for tests only, documented as such). SipHash correctness is checked with the test vectors in the specification (not the SipHash-2-4 vectors; for 1-3 the reference: generate the computation once with Python and write it in the `SOURCE` comment).
- Every test on both targets.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn buf_basic()                // append/push/len/text; growth to 10 000 bytes; clear
#[test] fn list_basic()               // push/get/set/pop/len; 100 000 items
#[test] fn list_out_of_bounds_halts() // list_get(l, len) → stderr by name, exit 134, on both targets
#[test] fn map_basic()                // set/get/has/del/len; overwriting
#[test] fn map_growth_order()         // 10 000 keys; map_key_at keeps the insertion order; deleted ones are skipped
#[test] fn map_delete_then_lookup()   // with open addressing the deletion tombstones are right
#[test] fn map_u64_key()
#[test] fn siphash_vectors()          // with a fixed key, known inputs → known digests
#[test] fn containers_without_memory_model()  // in a real project with no memory contract, using a container → a diagnostic hint (once Task 1+2 merge; not #[ignore] for now, a note for Task 4)
```

- [ ] **Step 2:** See it red. **Step 3:** Implement. **Step 4:** `cargo test` green, zero warnings, 5 stress rounds.
- [ ] **Step 5: Commit** (in both repositories: the erkin-contracts branch "B2 Task 3: buf, list, map"; the erkin-lang branch the tests + the submodule pointer).
