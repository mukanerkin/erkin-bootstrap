# sample_hello — source of the examples

This project is independent of the books: it is the proof for the book runner (`crates/uncle/tests/books.rs`).
There is no reference code; the expected outputs were written by hand from the program's definition.

- `hello.out`: with `args:Dünya`; the name comes from the first argument. Exit code 6 = the byte length of "Dünya" (`ü` is two bytes).
- `with_stdin.out`: no arguments, stdin `Erkin\nfazla satır\n`; the name comes from the first line. Exit code 5.
