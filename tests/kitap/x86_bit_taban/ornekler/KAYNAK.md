# x86_bit_taban — örneklerin kaynağı

Üç başvuru rutini, `rutin:` ile seçilir; çevrilecek sayı `sayi:` (ondalık, `0x…` ya da `0b…`).
Kitaptaki sabitten başka sayılar için başvurunun scratchpad kopyasında **yalnız sabit satırı** `sed` ile değişti
(komutlarda `$v`), sonra derlenip çalıştırıldı.

- `rutin:popcount` — Kitap 08, Kısım 3: `/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-3/popcount.asm`.
  Stdout boş, çıkış kodu = 1 bit sayısı (64 bit `rbx`).
  ```bash
  sed "s/mov rbx, 0b10110101/mov rbx, $v/" popcount.asm > pc.asm
  nasm -f elf64 pc.asm -o pc.o && ld pc.o -o pc && ./pc; echo $?
  ```
  `popcount_b5.cikti` (`0b10110101`, kitaptaki; 5), `popcount_ff.cikti` (`0xFF`; 8), `popcount_0.cikti` (`0x0`; 0),
  `popcount_32.cikti` (`0xFFFFFFFF`; 32) — üçü kitabın 🟢 genişletmesi — ve `popcount_64.cikti` (`0xFFFFFFFFFFFFFFFF`; 64).
- `rutin:tohex` — Kitap 08, Kısım 3: `.../kod/kisim-3/tohex.asm`. 32 bitlik `eax`'ı `0x` + 8 büyük harf hex hanesiyle yazar.
  ```bash
  sed "s/mov eax, 0xDEADBEEF/mov eax, $v/" tohex.asm > th.asm
  nasm -f elf64 th.asm -o th.o && ld th.o -o th && ./th > tohex.cikti   # çıkış 0
  ```
  `tohex_deadbeef.cikti` (`0xDEADBEEF`, kitaptaki), `tohex_abcd.cikti` (`0x0000ABCD`; baştaki sıfırlar).
- `rutin:bitler` — Kitap 10, Kısım 3: `/projects/books/programlama-dilleri/kitap-10-assembly-riscv/kod/kisim-3/bitler.s`.
  Baytın 8 haneli ikilik gösterimi + `\n`; çıkış kodu = o bayttaki 1 bit sayısı.
  ```bash
  sed "s/li   t0, 0xAB /li   t0, $v /" bitler.s > bit.s
  riscv64-linux-gnu-as bit.s -o b.o && riscv64-linux-gnu-ld b.o -o bit && qemu-riscv64 ./bit > bitler.cikti; echo $?
  ```
  `riscv_bitler_ab.cikti` (`0xAB`, kitaptaki; `10101011`, 5), `riscv_bitler_5.cikti` (`0x5`; `00000101`, 2).
