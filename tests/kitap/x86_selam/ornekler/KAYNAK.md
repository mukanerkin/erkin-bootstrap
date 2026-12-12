# x86_selam — örneklerin kaynağı

Başvuru: Kitap 08 (x86-64 assembly), Kısım 0 mini-proje `selam`.
`/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-0/selam_intel.asm` ve `selam_att.s`.
Derleme çıktıları scratchpad'de; kitap klasörüne dokunulmadı.

- `selam.cikti`, `selam.kod` (42):
  ```bash
  nasm -f elf64 selam_intel.asm -o si.o && ld si.o -o selam_intel && ./selam_intel > selam.cikti; echo $?   # 42
  as selam_att.s -o sa.o && ld sa.o -o selam_att && ./selam_att > att.out; echo $?                          # 42
  cmp selam.cikti att.out                                                                                    # aynı
  ```
  NASM/Intel ve GNU as/AT&T sürümleri bayt bayt aynı stdout'u ve aynı çıkış kodunu verdi; tek örnek ikisini de temsil eder.
