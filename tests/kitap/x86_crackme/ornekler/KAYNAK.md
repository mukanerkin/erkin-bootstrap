# x86_crackme — örneklerin kaynağı

Başvuru: Kitap 08, Kısım 11 mini-proje `crackme` (yazma kısmı; analiz gdb/objdump dersidir, portlanmaz):
`/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-11/crackme.c`.

```bash
gcc -O0 -g -no-pie crackme.c -o crackme
./crackme < <ad>.girdi > <ad>.cikti; echo $?
```

Her `<ad>.cikti` aynı adlı `.girdi` ile üretildi; çıkış kodu `bos` dışında 0.

| Örnek | Girdi | Not |
|---|---|---|
| `dogru.cikti` | `Sim_Sala_Bim\n` | kitaptaki doğru parola |
| `yanlis.cikti` | `deneme\n` | kitaptaki yanlış deneme |
| `bos.cikti` | boş stdin | `fgets` NULL → `return 1` (çıkış 1); `Parola: ` yine yazılır |
| `bos_satir.cikti` | `\n` | boş dize |
| `satirsonsuz.cikti` | `Sim_Sala_Bim` (satır sonu yok) | doğru |
| `fazla.cikti` | `Sim_Sala_Bim\nfazla satir\n` | yalnız ilk satır |
| `uzatilmis.cikti` | `Sim_Sala_Bimx\n` | önek eşleşmesi yetmez |
| `uzun.cikti` | 100 × `A` + `\n` | `fgets` 63 bayt alır |
| `kesik.cikti` | 63 × `B` + `Sim_Sala_Bim\n` | parola 64. bayttan sonra: okunmaz |
| `nul.cikti` | `Sim_Sala_Bim\0zz\n` | `strcmp` NUL'da durur: doğru |
| `crlf.cikti` | `Sim_Sala_Bim\r\n` | yalnız `\n` atılır: yanlış |
