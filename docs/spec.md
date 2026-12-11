# Erkin dil tanımı (M2)

Bu belge dilin **bugünkü** halini anlatır. Gerekçeler ve gelecek plan için
[tasarım belgesine](superpowers/specs/uncle-design/README.md) bakın (§5 çekirdek dil: `05-cekirdek-dil.md`, §6 uncle: `06-uncle.md`).
Burada olmayan her şey **teşhisle reddedilir**; sessizce yok sayılmaz.

## Kaynak ve proje

- Proje: `src/<ad>.erkin` (giriş), `src/config.erkin`, `tests/*.erkin`.
- `config.erkin`: `layer`, `target = x86_64-linux-elf`, `profile = none`, `contracts = []`.
- Dosyanın başında en fazla bir `@metal | @sys | @app | @script` satırı. Config katmanı,
  kaynaktaki en yüksek katmandan küçük olamaz (E0011). `uncle compile ... with -layer:X` config'i ezer.
- Yorum: `//` satır sonuna kadar. Deyimler satır sonuyla biter; aynı satırda iki deyim E0005.

## Sözdizimi (M2 çekirdeği)

Anahtar kelimeler: `fn let return if else label goto static raw clobbers`.

```
static buf[256]            // üst seviye; BSS'te bayt tamponu, ad = adres
fn ad(p1, p2) { ... }      // fonksiyon; main parametresiz olmalı
let x = ifade              // yerel tanımı
x = ifade                  // atama
return ifade
if c { ... }               // c != 0 doğrudur
if c { ... } else { ... }  // `else` kapanan `}` ile aynı satırda
if c { ... } else if d { ... } else { ... }
label top                  // etiket: fonksiyon kapsamlı
goto top                   // ileri ya da geri; if bloğundan dışarı atlamak serbest
raw [0x0f, 0x31] clobbers [rax, rdx]   // ham bayt; clobbers zorunlu
ifade                      // ifade deyimi
```

Döngü yapısı çekirdekte yoktur; döngüler `label`/`goto`/`if` ile kurulur (kontrat M3'te gelir).
`while`, `for` vb. E0006 ile reddedilir.

### İfadeler ve öncelik

Tamsayı (ondalık, `0x…`, `0b…`; u64 sınırı), dize (`"…"`; kaçışlar `\n \t \\ \" \0`), ad,
çağrı, `&ad`, parantez. Operatör önceliği, **düşükten yükseğe**:

| Seviye | Operatörler | Not |
|---|---|---|
| 1 | `== != < <= > >=` | **zincirlenmez** (`a < b < c` E0005); 0/1 üretir |
| 2 | `\|` | |
| 3 | `^` | |
| 4 | `&` | |
| 5 | `<< >>` | |
| 6 | `+ -` | |
| 7 | `*` | |
| 8 | tekli `-` `~` `&ad` | en sıkı |

Aynı seviyede soldan birleşir. Bu C'den farklıdır: karşılaştırma en düşüktür, bu yüzden
`a & 1 == 0` ifadesi `(a & 1) == 0` demektir. `/`, `%`, `!` çekirdekte yoktur (E0006; kontrat gerektirir).
Çekirdek optimizasyon yapmaz: sabit katlama yoktur, `2 + 3` çalışma anında toplanır
(`len("…")` dize sabitinin özelliğidir, istisna değildir).

### Anlamlar

- Tek değer türü 64 bit tamsayıdır; dize değeri rodata adresidir (NUL ile biter).
- **İşaretsiz anlam:** `+ - * & | ^ ~ - >> << < <= > >=` hepsi işaretsizdir.
  `(0 - 1) < 1` sonucu **0**'dır (0 - 1 = 2^64 - 1). İşaretli olanlar adla yazılır:
  `slt(a,b)`, `sle(a,b)`, `sar(a,n)`, `sdiv(a,b)`, `srem(a,b)`. `slt(0 - 1, 1)` sonucu **1**'dir.
- Karşılaştırma `cmp` + `setcc` ile 0/1 üretir, dal yaymaz.
- **Kaydırma maskesi:** miktar x86 kuralıyla 64'e göre maskelenir (`n & 63`): `1 << 64 == 1`,
  `1 << 65 == 2`. `>>` mantıksaldır (`(1 << 63) >> 63 == 1`); aritmetik olanı `sar`'dır.
- **Sıfıra bölme:** `udiv urem sdiv srem` çalışma anında 0'a bölünce CPU tuzağı (SIGFPE) olur;
  derleyici denetlemez. `uncle run` bunu **136** (128+8) çıkış koduyla raporlar.
- `load8/16/32/64(adr)` küçük-sonlu okur ve **sıfırla genişletir** (`load8` bir 0xFF baytını 255 yapar).
  `store8/16/32/64(adr, v)` `v`'nin düşük baytlarını yazar ve **değer üretmez**; ifade içinde kullanımı E0034.
- `&x` yerelin (ya da parametrenin) yığın adresidir. `static` adı zaten adrestir: atanamaz, `&` alınamaz (E0036).

### Yerleşik adlar

Anahtar kelime değildir ama kullanıcı fonksiyonu ya da değişken olarak tanımlanamaz (E0008):
`syscall len load8 load16 load32 load64 store8 store16 store32 store64 udiv urem sdiv srem sar slt sle argc argv`.

- `syscall(nr, a0..a5)`: Linux syscall, dönüş `rax` (en çok 6 argüman, E0014).
- `len("…")`: dize sabitinin **bayt** sayısı (`len("ü")` = 2). Yalnız dize sabiti alır (E0013).
- `argc()`: komut satırı argüman sayısı (program adı dahil, boş çağrıda 1).
- `argv(i)`: `i`. argümanın NUL ile biten dizesinin adresi.
- `raw [b, …] clobbers [r, …]`: baytlar olduğu gibi gömülür (0..=255, aksi E0037). Bozulan yazmaçlar
  bildirilir; bilinmeyen ya da `rsp`/`rbp` E0038 (çerçeve onlara dayanır).
- `static ad[N]`: N sıfırdan büyük tamsayı literali (E0039); BSS'te sıfırlı.

## Üretilen kod (x86-64 Linux, ELF64)

- Çağrı biçimi: argümanlar soldan sağa push edilir, çağıran `add rsp, 8*n` ile temizler, dönüş `rax`.
  Parametre `i` (n parametre): `[rbp + 16 + 8*(n-1-i)]`; yerel `j`: `[rbp - 8*(j+1)]`.
  Çerçeve `8*locals`, 16'ya yuvarlanır.
- Syscall: argümanlar sırayla `rdi, rsi, rdx, r10, r8, r9`; numara `rax`.
- **`_start`'ın iki biçimi** (metnin başı). `main`'in dönüşü çıkış kodudur.
  - Argümansız (`argc`/`argv` kullanılmıyorsa; 20 bayt):
    `call main; mov rdi, rax; mov rax, 60; syscall`
    = `E8 rel32` `48 89 C7` `48 B8 3C 00 00 00 00 00 00 00` `0F 05`.
  - Argümanlı (`argc`/`argv` kullanılıyorsa; başa 13 bayt eklenir, toplam 33): önce başlangıç `rsp`'yi
    BSS'teki 8 baytlık yuvaya saklar:
    `mov rax, rsp` = `48 89 E0`; `lea rcx, [rip+disp32]` = `48 8D 0D disp32`; `mov [rcx], rax` = `48 89 01`;
    ardından yukarıdaki dört komut (`E8 rel32` …). `argc()` yuvadan `rsp`'yi okuyup `[rsp]`'yi,
    `argv(i)` `[rsp + 8 + 8*i]`'yi alır.
- **ELF:** 64 baytlık başlık + her zaman 3 program başlığı yuvası (0xE8 bayt), metin giriş adresi `0x4000E8`
  (BSS yokken üçüncü yuva boştur: metnin adresi BSS'e bağlı olmasın diye). Metin `R|X`, rodata `R`
  sayfa sınırında. `static` ya da `argc`/`argv` varsa üçüncü segment **BSS** (`R|W`, dosyada yer tutmaz,
  bellekte sıfırlı); rodatanın bittiği yerden sonraki 0x1000 sınırında başlar.
  **Hiçbir segment hem yazılabilir hem çalıştırılabilir değildir (W^X).** Section header yoktur.
- **BSS düzeni:** `static`'ler tanım sırasıyla, her biri 8'e yukarı yuvarlanmış boyutla art arda;
  `argc`/`argv` kullanılıyorsa en sonda 8 baytlık `rsp` yuvası. Boyut `0x1000`'e yuvarlanmadan
  `p_memsz` olarak yazılır.

## uncle komutları

| Komut | Davranış |
|---|---|
| `uncle new <ad>` | Proje iskeleti (merhaba dünya + test) |
| `uncle compile <kaynak> [to d] [as ad] [with -layer:X]` | `target/<ad>` (ya da `to`) |
| `uncle run <kaynak> [as ad] [with ...]` | `cache/<ad>`'a derler, çalıştırır; çıkış kodu programınki (sinyal: 128+sinyal) |
| `uncle check <kaynak> [with ...]` | Derler ama çıktı yazmaz; başarıda `sorun yok: <ad>`, çıkış 0 |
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
| E0034 | `store*` değer üretmez, ifadede kullanılamaz |
| E0035 | tanımsız etiket |
| E0036 | `static` adı atanamaz ve `&` alınamaz |
| E0037 | `raw` baytı 0..=255 olmalı |
| E0038 | `clobbers`'ta bilinmeyen yazmaç ya da `rsp`/`rbp` |
| E0039 | `static` boyutu sıfır olamaz |
