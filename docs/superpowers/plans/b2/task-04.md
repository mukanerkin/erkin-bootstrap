### Task 4: Book heap projects and the language definition — Stage 2 complete

**Design:** §7 · **Contract:** 00-shared

**Projects:** C `vektor` (vector), a word counter (Python `kelime-sayaci` or Zig `kelimeler`), Rust `log-analiz` (log-analysis) (the reference paths are in the inventory). `tests/books/<book>_<project>/`, `profile = web`, byte for byte identical to the reference output on both targets (the B1 layout, `SOURCE.md`).

**Extra:** Task 3's containers are tested with the real `mem` (not the fake); the `containers_without_memory_model` test; `docs/spec.md`: profiles (file, search, merging, `forbid`/`provides`, E0074–E0075), `libs`, `before_returns`, memory models and containers (point to erkin-contracts), the task index status. The erkin-contracts README is up to date.

- [ ] Freeze the reference outputs → red → ports → green; `cargo test` green, zero warnings, 5 stress rounds; `profile = none` binaries identical.
- [ ] **Commit** ("Stage 2 complete: memory and data structures, profiles"), in both repositories if needed.
