# ada_hesap — örneklerin kaynağı

Başvuru: `/projects/books/programlama-dilleri/kitap-06-ada/kod/hesap/` (`src/main.adb`, `hesap.gpr`; Kısım 5), scratchpad'e kopyalanıp
`gprbuild -q -P hesap.gpr` ile derlendi (`-gnat2022 -gnata -gnatwa`). Her örnek `./main <args>` ile üretildi;
`.args`'taki her öğe bir argümandır (başvuruya aynı öğeler ayrı argv girdileri olarak verildi).

| Örnek | Argümanlar | Ne gösterir |
|---|---|---|
| `alt_cizgi.cikti` | `1_000, *, 3` | rakamlar arası `_` (Ada literali) |
| `bol.cikti` | `17, /, 5` | tamsayı bölme |
| `bol_negatif.cikti` | `-17, /, 5` | bölme sıfıra doğru keser |
| `bozuk_alt_cizgi.cikti` | `1__0, +, 1` | art arda `_` geçersiz → dış işleyici + kullanım |
| `carp.cikti` | `6, *, 7` | çarpma |
| `cikar.cikti` | `7, -, 12` | negatif sonuç: `Integer'Image` boşluksuz `-` |
| `dort_arguman.cikti` | `1, +, 2, 3` | argüman sayısı ≠ 3 → kullanım |
| `en_kucuk_bol.cikti` | `-2147483648, /, -1` | −2³¹ / −1 taşar |
| `gecersiz_ikinci.cikti` | `1, +, abc` | üçüncü argüman sayı değil |
| `gecersiz_islem.cikti` | `3, x, 4` | bilinmeyen işlem |
| `gecersiz_sayi.cikti` | `abc, +, 1` | ilk argüman sayı değil → dış işleyici + kullanım |
| `iki_arguman.cikti` | `1, 2` | argüman sayısı ≠ 3 → kullanım |
| `isaretli.cikti` | `+5, -, 07` | baştaki `+`, baştaki sıfır |
| `islem_ilk_harf.cikti` | `3, +x, 4` | işlem argümanın ilk karakteridir; çıktı ilk karakteri yazar |
| `kullanim.cikti` | `(yok)` | argümansız → kullanım, çıkış 0 |
| `negatif_us.cikti` | `2E-1, +, 1` | tamsayıda negatif üs geçersiz |
| `sifira_bol.cikti` | `1, /, 0` | sıfıra bölme → `Constraint_Error` |
| `sinir_disi.cikti` | `2147483648, +, 0` | 2³¹ `Integer`'a sığmaz → `'Value` hatası |
| `taban_disi.cikti` | `8#8#, +, 1` | 8 tabanında `8` rakamı geçersiz |
| `tabanli.cikti` | `16#FF#, +, 2#1010#E2` | tabanlı literal ve üs (`16#FF#`, `2#1010#E2`) |
| `tasma.cikti` | `2147483647, +, 1` | toplama taşması (32 bit `Integer`) |
| `topla.cikti` | `10, +, 5` | toplama; negatif olmayan `Integer'Image` başında boşluk |
| `uzun_literal.cikti` | 300 sıfır + `7`, `*`, `6` | 300 baştaki sıfırlı literal (uzunluk sınırı yok) |
| `us.cikti` | `1E3, /, 16:a:` | üs `1E3`, `#` yerine `:` ayraçlı tabanlı literal |

Bütün örneklerde çıkış kodu 0'dır (başvuru her durumda `return` ile ya da işleyiciden normal döner).
