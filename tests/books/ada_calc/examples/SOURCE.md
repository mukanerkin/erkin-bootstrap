# ada_calc — örneklerin kaynağı

Başvuru: `/projects/books/programlama-dilleri/kitap-06-ada/kod/hesap/` (`src/main.adb`, `hesap.gpr`; Kısım 5), scratchpad'e kopyalanıp
`gprbuild -q -P hesap.gpr` ile derlendi (`-gnat2022 -gnata -gnatwa`). Her örnek `./main <args>` ile üretildi;
`.args`'taki her öğe bir argümandır (başvuruya aynı öğeler ayrı argv girdileri olarak verildi).

| Örnek | Argümanlar | Ne gösterir |
|---|---|---|
| `underscore.out` | `1_000, *, 3` | rakamlar arası `_` (Ada literali) |
| `div.out` | `17, /, 5` | tamsayı bölme |
| `div_negative.out` | `-17, /, 5` | bölme sıfıra doğru keser |
| `bad_underscore.out` | `1__0, +, 1` | art arda `_` geçersiz → dış işleyici + kullanım |
| `mul.out` | `6, *, 7` | çarpma |
| `sub.out` | `7, -, 12` | negatif sonuç: `Integer'Image` boşluksuz `-` |
| `four_args.out` | `1, +, 2, 3` | argüman sayısı ≠ 3 → kullanım |
| `min_div.out` | `-2147483648, /, -1` | −2³¹ / −1 taşar |
| `invalid_second.out` | `1, +, abc` | üçüncü argüman sayı değil |
| `invalid_op.out` | `3, x, 4` | bilinmeyen işlem |
| `invalid_number.out` | `abc, +, 1` | ilk argüman sayı değil → dış işleyici + kullanım |
| `two_args.out` | `1, 2` | argüman sayısı ≠ 3 → kullanım |
| `signed.out` | `+5, -, 07` | baştaki `+`, baştaki sıfır |
| `op_first_letter.out` | `3, +x, 4` | işlem argümanın ilk karakteridir; çıktı ilk karakteri yazar |
| `usage.out` | `(yok)` | argümansız → kullanım, çıkış 0 |
| `negative_exp.out` | `2E-1, +, 1` | tamsayıda negatif üs geçersiz |
| `div_by_zero.out` | `1, /, 0` | sıfıra bölme → `Constraint_Error` |
| `out_of_range.out` | `2147483648, +, 0` | 2³¹ `Integer`'a sığmaz → `'Value` hatası |
| `out_of_base.out` | `8#8#, +, 1` | 8 tabanında `8` rakamı geçersiz |
| `based.out` | `16#FF#, +, 2#1010#E2` | tabanlı literal ve üs (`16#FF#`, `2#1010#E2`) |
| `overflow.out` | `2147483647, +, 1` | toplama taşması (32 bit `Integer`) |
| `add.out` | `10, +, 5` | toplama; negatif olmayan `Integer'Image` başında boşluk |
| `long_literal.out` | 300 sıfır + `7`, `*`, `6` | 300 baştaki sıfırlı literal (uzunluk sınırı yok) |
| `exp.out` | `1E3, /, 16:a:` | üs `1E3`, `#` yerine `:` ayraçlı tabanlı literal |

Bütün örneklerde çıkış kodu 0'dır (başvuru her durumda `return` ile ya da işleyiciden normal döner).
