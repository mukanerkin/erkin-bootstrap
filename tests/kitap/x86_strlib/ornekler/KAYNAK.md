# x86_strlib — örneklerin kaynağı

Başvuru: Kitap 08, Kısım 6 mini-proje `strlib`:
`/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-6/strlib.asm` (elle `strlen`, `strcpy`,
`memcmp`; test sürücüsü `strlen(kaynak)`'ı çıkış kodu yapar). Kitaptaki `memcpy` Kitap 09'un `metinisle.s`'inden gelir.

- `temel.cikti` (15): `nasm -f elf64 -g -F dwarf strlib.asm -o sl.o && ld sl.o -o strlib && ./strlib; echo $?` → stdout boş, 15.
- `bos.cikti` (0, `kaynak:`) ve `tek.cikti` (1, `kaynak:X`): kitabın 🟢 genişletmesi. Scratchpad kopyasında yalnız
  `kaynak:` satırı değişti: `sed 's/kaynak: db "Merhaba, dunya!", 0/kaynak: db 0/'` (ve `db "X", 0`); çıkış kodu 0 ve 1.
- `goster` örnekleri: kitabın "diğer ikisini gdb'de doğrula" adımı. Port `goster` argümanıyla `hedef`'i (strcpy
  sonucu) ve `memcmp` sonucunu (`r15`) satır satır yazar. Beklenen çıktı başvurunun gdb'sinden, son
  `mov rax, 60` satırında (strlib.asm:26) durularak alındı:
  ```bash
  gdb -q -batch -ex 'break strlib.asm:26' -ex run -ex 'printf "%s\n", (char*)&hedef' -ex 'printf "%d\n", $r15' ./strlib | tail -2
  ```
  - `goster.cikti` (15): kitaptaki program → `Merhaba, dunya!`, `-1`.
  - `goster_tek.cikti` (1, `goster, kaynak:X`): `kaynak: db "X", 0` kopyası → `X`, `-1`.
  - `goster_esit.cikti` (15, `goster, esit2:abc`): `sed 's/esit2:  db "abd", 0/esit2:  db "abc", 0/'` → `0`.
  - `goster_isaret.cikti` (15, `goster, esit1:abA, esit2:abç`): `esit1: db "abA", 0`, `esit2: db "abç", 0` kopyası →
    `126`. `'A'` (0x41) − 0xC3 baytı 8 bitte `sub al, bl` ile 0x7E olur, `movsx` +126 yapar (32 bitlik fark −130 olurdu).
- `arm64_metin.cikti` (0, `metin`): Kitap 09, Kısım 6 —
  `/projects/books/programlama-dilleri/kitap-09-assembly-arm64/kod/kisim-6/metinisle.s` (strlen + memcpy, kopyayı yazar)
  ```bash
  aarch64-linux-gnu-as metinisle.s -o m.o && aarch64-linux-gnu-ld m.o -o metin && qemu-aarch64 ./metin > arm64_metin.cikti   # çıkış 0
  ```
