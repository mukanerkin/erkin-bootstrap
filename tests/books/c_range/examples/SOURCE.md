# c_range — source of the examples

Reference: `/projects/books/programlama-dilleri/kitap-05-c/kod/dogrula/` (`aralik.h`, `aralik.c`, `test_aralik.c`; Part 9). The Makefile's `test`
target: `gcc -std=c2x -Wall -Wextra -Werror aralik.c test_aralik.c -o test`.

- `test_range.out`: `./test`; 13 checks, exit 0. The port makes the same checks in the same order.
  The same checks also live under `tests/*.erkin` as `uncle test` tests.
