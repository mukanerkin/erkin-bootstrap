# x86_dizi_topla — örneklerin kaynağı

Bu örneklerin hepsinde stdout boştur. Sonuç çıkış kodundadır (toplamın ya da okunan elemanın düşük 8 biti).
İsimsiz argümanlar diziyi verir; argüman yoksa kitaptaki `dd 10, 20, 30, 40, 50` kullanılır.

- `x86.cikti` (150): Kitap 08, Kısım 2 — `/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-2/topla.asm`
  ```bash
  nasm -f elf64 topla.asm -o t.o && ld t.o -o topla && ./topla; echo $?   # 150
  ```
- `x86_yedi.cikti` (24): kitabın 🟢 genişletmesi ("diziye iki eleman daha ekle"). `topla.asm`'nin scratchpad kopyasında
  yalnız veri satırı değişti:
  ```bash
  sed 's/dd 10, 20, 30, 40, 50/dd 10, 20, 30, 40, 50, 60, 70/' topla.asm > topla7.asm
  nasm -f elf64 topla7.asm -o t7.o && ld t7.o -o topla7 && ./topla7; echo $?   # 24 (= 280 mod 256)
  ```
- `riscv_indeks.cikti` (165): Kitap 10, Kısım 2 — `/projects/books/programlama-dilleri/kitap-10-assembly-riscv/kod/kisim-2/indeksleme.s`
  ```bash
  riscv64-linux-gnu-as indeksleme.s -o ix.o && riscv64-linux-gnu-ld ix.o -o indeks && qemu-riscv64 ./indeks; echo $?   # 165
  ```
- `riscv_yolculuk.cikti` (150, `yontem:isaretci`): Kitap 10, Kısım 1 — `/projects/books/programlama-dilleri/kitap-10-assembly-riscv/kod/kisim-1/yolculuk.s`
  (indeks yerine işaretçiyi ilerleterek)
  ```bash
  riscv64-linux-gnu-as yolculuk.s -o y.o && riscv64-linux-gnu-ld y.o -o yolculuk && qemu-riscv64 ./yolculuk; echo $?   # 150
  ```
- `arm64_kopya.cikti` (144, `islem:kopya`): Kitap 09, Kısım 2 — `/projects/books/programlama-dilleri/kitap-09-assembly-arm64/kod/kisim-2/kopya.s`
  (4 `quad`'ı kopyalar, `hedef[3]`'ü geri okuyup çıkış kodu yapar: 400 mod 256)
  ```bash
  aarch64-linux-gnu-as kopya.s -o k.o && aarch64-linux-gnu-ld k.o -o kopya && qemu-aarch64 ./kopya; echo $?   # 144
  ```
