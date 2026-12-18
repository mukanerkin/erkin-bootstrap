### Task 4: Book projects and the language definition — Stage 3 complete

**Design:** §3 · **Contract:** 00-shared · **Needs:** Tasks 1–3

**Projects** (reference code under read-only `/projects/books/programlama-dilleri`): Ada `kitap-06-ada/kod/{durummakinesi,siralama,ikiliarama,raykilit}`, Rust `mini-proje-plugin` (find the path in the inventory). `tests/books/<book>_<project>/`, the existing book-port layout (`SOURCE.md`, reference `.out`, `expected-exit`). Freeze the reference outputs once from the reference code (if a toolchain is missing, transcribe the output printed in the book chapter and say so in `SOURCE.md`). Stdout byte for byte on both targets; where Ada's failure exit differs, `expected-exit` is 134 and `SOURCE.md` says why. Erkin code is English; only reference output data stays in the original language.

**spec.md:** `&f`, `call`, E0076–E0079, function types, `dbc`, the memory-model record; task index status; erkin-contracts README up to date. Roadmap §8.1: step 3 ✅ with the design link and commit.

- [ ] Freeze references → red → ports → green; `cargo test` green, zero warnings, 5 stress rounds; existing binaries identical.
- [ ] **Commit** ("Stage 3 complete: function pointers and design by contract"), in both repositories if needed.
