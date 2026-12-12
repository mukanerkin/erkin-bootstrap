# c_cli — örneklerin kaynağı

Başvuru: `/projects/books/programlama-dilleri/kitap-05-c/kod/selamla/selamla.c` (Kısım 0 mini-projesi).
Derleme (scratchpad'de): `gcc -std=c2x -Wall -Wextra -Werror selamla.c -o selamla`.

- `kullanim.cikti`, `kullanim.kod`: `(exec -a c_cli ./selamla)`; argümansız, çıkış 1. Kullanım satırı
  `argv[0]`'ı basar; Erkin'de `argv(0)` uncle'ın `cache/` yoludur, bu yüzden başvuru `argv[0] = c_cli` ile
  koşturuldu ve port adı sabit `c_cli` yazar.
- `uc_isim.cikti`: `./selamla Mukan Erkin Dünya`.
- `bosluklu.cikti`: `./selamla "Ada Lovelace" Thomas` (uncle'da `{{Ada Lovelace}}` tek argümandır).
