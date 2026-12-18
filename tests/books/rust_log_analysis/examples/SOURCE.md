# rust_log_analysis — source of the examples

Reference: `/projects/books/programlama-dilleri/kitap-01-rust/kisim-5-koleksiyonlar/mini-proje-log-analiz.md`; the
`rust` block was extracted as `src/main.rs`, the plain block as `app.log` (also the project's `app.log`). Build:
`rustc -O --edition 2021 src/main.rs -o log_analiz`.

- `app.out`: `./log_analiz app.log`, exit 0. The output text is reference data from the (Turkish) book and is kept
  verbatim (including the emoji).
- `default.out`: `./log_analiz` with no argument (the program falls back to `app.log`); same bytes.
