### Task 5: Book projects and the language definition — Stage 4 complete

**Design:** §3 · **Contract:** 00-shared · **Needs:** Tasks 1–4

**Projects** (reference code under read-only `/projects/books/programlama-dilleri`): C `kitap-05-c/kod/gudum`, Python `kitap-03-python/kod/mikrograd` (`egit.py`), Go `kitap-02-go/kod/envanter`. `tests/books/<book>_<project>/` in the existing layout (`SOURCE.md`, reference `.out`, `.code` if the exit is not 0). Freeze the reference outputs by building and running the reference code with its own toolchain in a scratch directory (record the commands in `SOURCE.md`). Stdout byte for byte on both targets; an ulp-level mismatch is fixed in `lib/math`, not by loosening the test (design §3). Erkin code is English; only reference output stays in the original language.

**spec.md:** float literals, the `f*` built-ins, E0080/E0081, the `f64` type, the four libraries; task index status; erkin-contracts README up to date. Roadmap §8.1: step 4 ✅ with the design link.

- [ ] Freeze references → red → ports → green; `cargo test` green, zero warnings, 5 stress rounds; existing binaries identical.
- [ ] **Commit** ("Stage 4 complete: decimals"), in both repositories.
