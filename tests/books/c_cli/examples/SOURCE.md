# c_cli — source of the examples

Reference: `/projects/books/programlama-dilleri/kitap-05-c/kod/selamla/selamla.c` (the Part 0 mini-project).
Build (in a scratchpad): `gcc -std=c2x -Wall -Wextra -Werror selamla.c -o selamla`.
The outputs are reference data from the (Turkish) book program and are kept verbatim.

- `usage.out`, `usage.code`: `(exec -a c_cli ./selamla)`; no arguments, exit 1. The usage line prints
  `argv[0]`; in Erkin `argv(0)` is uncle's `cache/` path, so the reference was run with `argv[0] = c_cli`
  and the port prints the fixed name `c_cli`.
- `three_names.out`: `./selamla Mukan Erkin Dünya`.
- `with_spaces.out`: `./selamla "Ada Lovelace" Thomas` (in uncle `{{Ada Lovelace}}` is a single argument).
