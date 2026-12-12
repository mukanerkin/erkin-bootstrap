# c_sayac — örneklerin kaynağı

Başvuru: `/projects/books/programlama-dilleri/kitap-05-c/kod/sayac/sayac.c` (Kısım 5). Derleme:
`gcc -std=c2x -Wall -Wextra -Werror sayac.c -o sayac`. Her örnek `./sayac < <ad>.girdi` ile üretildi.

- `metin.cikti`: Türkçe harfli, boş satırlı, sekmeli metin (karakter = bayt, `ü` iki bayt).
- `bos.cikti`: boş girdi.
- `sonsuz.cikti`: satır sonu olmayan tek satır (`fgets` onu da satır sayar).
- `uzun.cikti`: 355 baytlık bir satır + kısa satır. `fgets(satir, 256, …)` uzun satırı 255'lik parçalara böler:
  her parça ayrı "satır" sayılır, sınırdaki kelime iki kez sayılır (3 satır, 53 kelime). Port bu davranışı taşır.
- `nul.cikti`: ilk satırda NUL baytı; `satiri_isle` NUL'da durduğu için satırın kalanı sayılmaz.
- `bosluklar.cikti`: `isspace`'in altı karakteri (`\t \n \v \f \r` ve boşluk).
