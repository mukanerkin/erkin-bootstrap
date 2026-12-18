# rust_plugin — source of the examples

Reference: `/projects/books/programlama-dilleri/kitap-01-rust/kisim-8-idiomatik/mini-proje-plugin.md`; the code is the single `rust` block in the book text (`src/main.rs`),
extracted to a scratchpad. Build: `rustc --edition 2021 main.rs -o hat`.

- `pipeline.out`: `./hat`, frozen from that build. It equals the "Run" ("Çalıştır") output in the book text except for the blank line
  `println!("\nSonuç…")` really prints (the book text omits it); reference data from the (Turkish) book, kept verbatim.
