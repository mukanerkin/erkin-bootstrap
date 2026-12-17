# rust_library — source of the examples

Reference: `/projects/books/programlama-dilleri/kitap-01-rust/kisim-7-modulerlik/mini-proje-kutuphane.md`; the four `rust` blocks were extracted to a scratchpad, in order, as `src/lib.rs`,
`src/sayim.rs`, `src/donusum.rs`, `src/main.rs`. Build:
`rustc --edition 2021 --crate-type lib --crate-name metin_araclari src/lib.rs -o libmetin_araclari.rlib`, then
`rustc --edition 2021 src/main.rs --extern metin_araclari=libmetin_araclari.rlib -o kutuphane`.
The outputs and the `metin:` argument name are reference data from the (Turkish) book and are kept verbatim.

- `book.out`: `./kutuphane` (the book's `main.rs`). The same as the output in the book text.

For the extra examples the book's library was used **unchanged**; only, instead of `main.rs`, a shell that takes the text from the
`metin:<value>` argument (`harness.rs`, the same five lines as the book's `main`) was built:
`rustc --edition 2021 harness.rs --extern metin_araclari=libmetin_araclari.rlib -o harness`. Run without arguments, the shell
gives output byte for byte identical to `kutuphane` (checked). The port reads the same `metin:` argument.

- `turkish.out`: `./harness $'metin:  çok   GÜZEL  şehir\tışık '` (leading/trailing spaces, a tab, Turkish letters).
- `dotted_i.out`: `./harness 'metin:istanbul İZMİR iĞdır'` (Rust's Unicode rule: `i` → `I`, and a lower-cased `İ`
  inside a word becomes `i` + U+0307).
- `empty.out`: `./harness 'metin:'`.
- `latin.out`: `./harness 'metin:ÇAĞDAŞ öykü Ömer café ÉCOLE'`.
- `latin_table.out`: `./harness "metin:AA BB … ſſ"`; the command is the same as the argument in `latin_table.args`. Every word is
  the same letter written twice (the first is upper-cased, the second lower-cased); the letters are ASCII, `µ`, U+00C0–U+017F (`×` and `÷`
  excluded). The port's upper/lower-case table is verified with this output (`ß` → `SS`, `ŉ` → `ʼN`, `ſ` → `S`, `ÿ` → `Ÿ`, `µ` → `Μ` included).
