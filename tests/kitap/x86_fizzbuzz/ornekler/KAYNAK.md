# x86_fizzbuzz — örneklerin kaynağı

Üç kitabın FizzBuzz'ı tek portta; `son:` üst sınırı, `yontem:sayac` RISC-V'nin bölmesiz yöntemini seçer.

- `x86_15.cikti`: Kitap 08, Kısım 4 —
  `/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-4/fizzbuzz.asm`
  ```bash
  nasm -f elf64 fizzbuzz.asm -o fb.o && ld fb.o -o fizzbuzz && ./fizzbuzz > x86_15.cikti   # çıkış 0
  ```
- `arm64_20.cikti` (`son:20`): Kitap 09, Kısım 4 —
  `/projects/books/programlama-dilleri/kitap-09-assembly-arm64/kod/kisim-4/fizzbuzz.s`
  ```bash
  aarch64-linux-gnu-as fizzbuzz.s -o fba.o && aarch64-linux-gnu-ld fba.o -o fb_arm && qemu-aarch64 ./fb_arm > arm64_20.cikti   # çıkış 0
  ```
- `riscv_20.cikti` (`son:20, yontem:sayac`): Kitap 10, Kısım 4 (M genişletmesi olmadan, sayaçlarla) —
  `/projects/books/programlama-dilleri/kitap-10-assembly-riscv/kod/kisim-4/fizzbuzz.s`
  ```bash
  riscv64-linux-gnu-as fizzbuzz.s -o fbr.o && riscv64-linux-gnu-ld fbr.o -o fb_rv && qemu-riscv64 ./fb_rv > riscv_20.cikti   # çıkış 0
  ```
  ARM64 ve RISC-V çıktıları bayt bayt aynıdır (`cmp`).
