# ada_calc — source of the examples

Reference: `/projects/books/programlama-dilleri/kitap-06-ada/kod/hesap/` (`src/main.adb`, `hesap.gpr`; Part 5), copied to a scratchpad and
built with `gprbuild -q -P hesap.gpr` (`-gnat2022 -gnata -gnatwa`). Every example was produced with `./main <args>`;
every item in `.args` is one argument (the same items were given to the reference as separate argv entries).
The outputs are reference data from the (Turkish) book program and are kept verbatim.

| Example | Arguments | What it shows |
|---|---|---|
| `underscore.out` | `1_000, *, 3` | `_` between digits (an Ada literal) |
| `div.out` | `17, /, 5` | integer division |
| `div_negative.out` | `-17, /, 5` | division truncates toward zero |
| `bad_underscore.out` | `1__0, +, 1` | consecutive `_` is invalid → outer handler + usage |
| `mul.out` | `6, *, 7` | multiplication |
| `sub.out` | `7, -, 12` | a negative result: `Integer'Image` prints `-` without a space |
| `four_args.out` | `1, +, 2, 3` | argument count ≠ 3 → usage |
| `min_div.out` | `-2147483648, /, -1` | −2³¹ / −1 overflows |
| `invalid_second.out` | `1, +, abc` | the third argument is not a number |
| `invalid_op.out` | `3, x, 4` | an unknown operation |
| `invalid_number.out` | `abc, +, 1` | the first argument is not a number → outer handler + usage |
| `two_args.out` | `1, 2` | argument count ≠ 3 → usage |
| `signed.out` | `+5, -, 07` | a leading `+`, a leading zero |
| `op_first_letter.out` | `3, +x, 4` | the operation is the first character of the argument; the output prints the first character |
| `usage.out` | `(none)` | no arguments → usage, exit 0 |
| `negative_exp.out` | `2E-1, +, 1` | a negative exponent is invalid for an integer |
| `div_by_zero.out` | `1, /, 0` | division by zero → `Constraint_Error` |
| `out_of_range.out` | `2147483648, +, 0` | 2³¹ does not fit in `Integer` → a `'Value` error |
| `out_of_base.out` | `8#8#, +, 1` | the digit `8` is invalid in base 8 |
| `based.out` | `16#FF#, +, 2#1010#E2` | a based literal and an exponent (`16#FF#`, `2#1010#E2`) |
| `overflow.out` | `2147483647, +, 1` | addition overflow (32-bit `Integer`) |
| `add.out` | `10, +, 5` | addition; a non-negative `Integer'Image` starts with a space |
| `long_literal.out` | 300 zeros + `7`, `*`, `6` | a literal with 300 leading zeros (no length limit) |
| `exp.out` | `1E3, /, 16:a:` | the exponent `1E3`, a based literal with `:` as the delimiter instead of `#` |

The exit code is 0 in every example (the reference returns normally, with `return` or from the handler, in every case).
