# Erkin dil tanımı (M1)

Bu belge dilin **bugünkü** halini anlatır. Gerekçeler ve gelecek plan için
[tasarım belgesine](superpowers/specs/uncle-design/README.md) bakın (§5 çekirdek dil: `05-cekirdek-dil.md`, §6 uncle: `06-uncle.md`).
Burada olmayan her şey M1'de **teşhisle reddedilir**; sessizce yok sayılmaz.

## Kaynak ve proje

- Proje: `src/<ad>.erkin` (giriş), `src/config.erkin`, `tests/*.erkin`.
- `config.erkin`: `layer`, `target = x86_64-linux-elf`, `profile = none`, `contracts = []`.
- Dosyanın başında en fazla bir `@metal | @sys | @app | @script` satırı. Config katmanı,
  kaynaktaki en yüksek katmandan küçük olamaz (E0011). `uncle compile ... with -layer:X` config'i ezer.
- Yorum: `//` satır sonuna kadar. Deyimler satır sonuyla biter; aynı satırda iki deyim E0005.

## Sözdizimi (M1 alt kümesi)

```
fn ad(p1, p2) { ... }      // fonksiyon; main parametresiz olmalı
let x = ifade              // yerel tanımı
x = ifade                  // atama
return ifade
ifade                      // ifade deyimi
```

İfadeler: tamsayı (ondalık, `0x…`, `0b…`; u64 sınırı), dize (`"…"`; kaçışlar `\n \t \\ \" \0`),
ad, çağrı. Yerleşikler:

- `syscall(nr, a0..a5)`: Linux syscall, dönüş değeri `rax` (en çok 6 argüman, E0014).
- `len("…")`: dize sabitinin **bayt** sayısı (`len("ü")` = 2). Yalnız dize sabiti alır (E0013).

`if`, operatörler, `load*` vb. M2'de gelir; şimdilik E0006/E0005 ile reddedilir.
Tek değer türü 64 bit işaretsiz tamsayıdır; dize değeri rodata adresidir (NUL ile biter).

## Üretilen kod (x86-64 Linux, ELF64)

- Çağrı biçimi: argümanlar soldan sağa push edilir, çağıran `add rsp, 8*n` ile temizler, dönüş `rax`.
  Parametre `i` (n parametre): `[rbp + 16 + 8*(n-1-i)]`; yerel `j`: `[rbp - 8*(j+1)]`.
  Çerçeve `8*locals`, 16'ya yuvarlanır.
- Syscall: argümanlar sırayla `rdi, rsi, rdx, r10, r8, r9`; numara `rax`.
- `_start` (metnin başı, 20 bayt): `call main; mov rdi, rax; mov rax, 60; syscall`
  = `E8 rel32` `48 89 C7` `48 B8 3C 00 00 00 00 00 00 00` `0F 05`. `main`'in dönüşü çıkış kodudur.
- ELF: 64 baytlık başlık + 2 program başlığı (0xB0 bayt), metin giriş adresi `0x4000B0`.
  Metin segmenti `R|X`, rodata segmenti `R` sayfa sınırında. **Hiçbir segment hem yazılabilir hem
  çalıştırılabilir değildir (W^X).** Section header yoktur.

## uncle komutları

| Komut | Davranış |
|---|---|
| `uncle new <ad>` | Proje iskeleti (merhaba dünya + test) |
| `uncle compile <kaynak> [to d] [as ad] [with -layer:X]` | `target/<ad>` (ya da `to`) |
| `uncle run <kaynak> [as ad] [with ...]` | `cache/<ad>`'a derler, çalıştırır; çıkış kodu programınki (sinyal: 128+sinyal) |
| `uncle test <kaynak>` | `tests/*.erkin`; başlıklar `// beklenen-cikis: N` (zorunlu), `// beklenen-stdout: …` |

Çıkış kodları: teşhis 2; `uncle test`'te başarısız test 1. Teşhiste stdout boş kalır ve çıktı dosyası
yazılmaz (eski çıktı da korunur). Çıktı geçici dosyaya yazılıp `rename` edilir.

## Teşhis kodları

Tek kaynak: `crates/erkin_syntax/src/diag.rs`. Biçim: `hata[KOD]: mesaj` + `  --> yol:satır:sütun`.

| Kod | Anlamı |
|---|---|
| E0001 | beklenmeyen karakter |
| E0002 | kapanmamış dize |
| E0003 | bilinmeyen kaçış |
| E0004 | sayı 64 bite sığmıyor |
| E0005 | sözdizimi: beklenen ≠ bulunan |
| E0006 | çekirdekte olmayan sözcük (kontrat gerektirir) |
| E0007 | tanımsız ad |
| E0008 | ad zaten tanımlı |
| E0009 | argüman sayısı uyuşmuyor |
| E0010 | `main` yok |
| E0011 | config katmanı kaynaktan düşük |
| E0012 | tanınmayan katman |
| E0013 | `len` dize sabiti dışında |
| E0014 | syscall'a 6'dan fazla argüman |
| E0020 | bilinmeyen config anahtarı |
| E0021 | geçersiz config değeri / `with` seçeneği / `run`'a `to` |
| E0022 | `contracts` boş olmalı (M3) |
| E0030 | G/Ç hatası |
| E0031 | giriş dosyası yok |
| E0032 | geçersiz proje adı |
| E0033 | yol zaten var |
