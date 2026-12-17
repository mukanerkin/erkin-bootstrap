# c_counter — örneklerin kaynağı

Başvuru: `/projects/books/programlama-dilleri/kitap-05-c/kod/sayac/sayac.c` (Kısım 5). Derleme:
`gcc -std=c2x -Wall -Wextra -Werror sayac.c -o sayac`. Her örnek `./sayac < <ad>.in` ile üretildi.

- `text.out`: Türkçe harfli, boş satırlı, sekmeli metin (karakter = bayt, `ü` iki bayt).
- `empty.out`: boş girdi.
- `no_newline.out`: satır sonu olmayan tek satır (`fgets` onu da satır sayar).
- `long.out`: 355 baytlık bir satır + kısa satır. `fgets(satir, 256, …)` uzun satırı 255'lik parçalara böler:
  her parça ayrı "satır" sayılır, sınırdaki kelime iki kez sayılır (3 satır, 53 kelime). Port bu davranışı taşır.
- `nul.out`: ilk satırda NUL baytı; `satiri_isle` NUL'da durduğu için satırın kalanı sayılmaz.
- `spaces.out`: `isspace`'in altı karakteri (`\t \n \v \f \r` ve boşluk).
