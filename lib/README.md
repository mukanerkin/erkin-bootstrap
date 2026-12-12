# `lib/` — uncle ile gelen Erkin kütüphanesi

Erkin ile yazılmış küçük bir kütüphane (Basamak 1, tasarım §3). Hiçbir projeye kendiliğinden
girmez; `use text` yazan dosya kullanır. Modül adları dosya adlarıdır.

**Gereken kontratlar:** her dosya `@sys` katmanında, `types`, `while` ve `for` kontratlarıyla
yazılmıştır. Kütüphaneyi kullanan proje `config.erkin`'de bunları listeler:

```
layer = sys
contracts = [types, while, for]
```

Yazılmazsa uncle E0006/E0052 teşhisini ipucuyla verir.

**`enum` ve `match` ile (B1.5).** Kütüphane `enum`/`match` kullanmaz; proje kendi kodunda kullanıyorsa bu
kontratları `types`'tan **önce** listeler (yoksa `types` `Ad.Uye`'yi yapı alanı sanar ve E0045 ile sırayı
söyler):

```
contracts = [enum, match, types, while, for]
```

Kütüphanenin kendisi B1.5'te yalnız karakter sabiti (`'-'`, `'0'`) ve `const` ile yeniden yazıldı; bunlar
literal ile aynı ikiliyi ürettiği için kütüphaneyi kullanan projelerin ikilileri değişmedi.

**Ortak kurallar.** Dizeler NUL ile biten bayt dizileridir (`*u8`); uzunluklar bayt sayısıdır
(`"ü"` iki bayt). Tampona yazan fonksiyonlar sonuna NUL koyar ve NUL hariç uzunluğu döner;
tamponun büyüklüğü çağıranın işidir (aşağıdaki alt sınırlar). Ad alanı olmadığı için adlar
öneklidir (`str_`, `mem_`, `line_`, `arg_`, `rng_`).

## `text` — dizeler, bellek, sayı ↔ metin

| Fonksiyon | Anlamı |
|---|---|
| `str_len(s: *u8) -> u64` | NUL'a kadar bayt sayısı |
| `str_eq(a: *u8, b: *u8) -> u64` | aynıysa 1, değilse 0 |
| `str_cmp(a: *u8, b: *u8) -> i64` | işaretsiz bayt karşılaştırması: <0, 0, >0; ön ek kısa olan küçük |
| `mem_copy(dst: *u8, src: *u8, n: u64) -> u64` | baştan sona kopyalar, `n` döner |
| `mem_set(dst: *u8, v: u8, n: u64) -> u64` | `n` baytı `v` yapar, `n` döner |
| `mem_eq(a: *u8, b: *u8, n: u64) -> u64` | ilk `n` bayt aynıysa 1 (`n = 0` → 1) |
| `u64_to_dec(v: u64, buf: *u8) -> u64` | ondalık; buf ≥ 21 |
| `i64_to_dec(v: i64, buf: *u8) -> u64` | işaretli ondalık; buf ≥ 21 |
| `u64_to_base(v: u64, base: u64, buf: *u8) -> u64` | taban 2..16, küçük harf; buf ≥ 65; taban dışı → boş dize, 0 |
| `dec_to_u64(s: *u8, n: u64, out: *u64) -> u64` | ilk `n` bayt; 1 geçerli, 0 boş/rakam dışı/taşma (`out`'a dokunmaz) |
| `dec_to_i64(s: *u8, n: u64, out: *i64) -> u64` | başta bir `-` kabul; `+` yok |
| `fixed_to_dec(v: i64, digits: u64, buf: *u8) -> u64` | sabit nokta: (45000, 2) → `450.00`, (-5, 2) → `-0.05`; buf ≥ digits + 23 |

## `io` — yazma, satır okuma, dosya (`use text`)

| Fonksiyon | Anlamı |
|---|---|
| `print(s: *u8) -> u64` | stdout'a NUL'lu dize; yazılan bayt sayısı |
| `print_n(s: *u8, n: u64) -> u64` | ilk `n` bayt |
| `eprint(s: *u8) -> u64` | stderr'e |
| `print_u64(v: u64) -> u64`, `print_i64(v: i64) -> u64` | ondalık sayı |
| `print_padded(s: *u8, width: u64, right: u64) -> u64` | boşlukla `width`'e doldurur; `right = 1` sağa yaslar; uzun dize kesilmez |
| `newline() -> u64` | `\n` |
| `struct LineReader` | satır okuyucu (≈4 KiB, 4096 baytlık arabellek); alanları okuyucuya özel |
| `line_init(r: *LineReader, fd: u64) -> u64` | kurar |
| `line_next(r: *LineReader, out: *u8, max: u64) -> i64` | satır uzunluğu (`\n` hariç, NUL'lu yazar); -1 dosya sonu; -2 satır `max − 1`'den uzun (ilk `max − 1` bayt yazılır, satırın kalanı atlanır) |
| `file_open_read(path: *u8) -> i64` | fd ya da -errno |
| `file_close(fd: u64) -> u64` | 0 ya da -errno |

Satır sonu olmayan son satır normal satır olarak döner; okuma hatası dosya sonu sayılır.

## `args` — isimli ve isimsiz argümanlar (`use text`)

uncle `args:"input:a.txt, repeat:5, b"` öğelerini olduğu gibi argv'ye geçirir. İsimli argüman
`ad:değer`'dir; `ad` bir tanımlayıcıdır (harf ya da `_` ile başlar; harf, rakam, `_`), değer ilk
`:`'dan sonraki her şeydir (boş olabilir, `:` içerebilir). Başka her argüman isimsizdir. Ad tam
eşleşir (`inputx:1` `arg("input")`'u karşılamaz); aynı ad iki kezse ilki geçerlidir.

| Fonksiyon | Anlamı |
|---|---|
| `arg(name: *u8) -> *u8` | değer, yoksa 0 |
| `arg_has(name: *u8) -> u64` | 1/0 |
| `arg_pos(i: u64) -> *u8` | `i`. isimsiz argüman (0'dan), yoksa 0 |
| `arg_pos_count() -> u64` | isimsiz argüman sayısı |

## `rand` — tohum ve PRNG

xorshift64* (`x ^= x >> 12; x ^= x << 25; x ^= x >> 27`, çıktı `x · 0x2545F4914F6CDD1D`).
Kriptografik değildir.

| Fonksiyon | Anlamı |
|---|---|
| `struct Rng { s: u64 }` | durum |
| `rng_init(r: *Rng, seed: u64) -> u64` | `seed = 0` ise sabit sıfır olmayan tohum (0x9E3779B97F4A7C15) |
| `rng_seed_os() -> u64` | `getrandom`'dan 8 bayt; başarısızsa 0 |
| `rng_next(r: *Rng) -> u64` | sıradaki değer |
| `rng_below(r: *Rng, n: u64) -> u64` | [0, n), yansız (reddetmeyle); `n = 0` → 0 |

## `time` — saatler

| Fonksiyon | Anlamı |
|---|---|
| `now_ns() -> u64` | CLOCK_MONOTONIC, nanosaniye (yalnız farkları anlamlı) |
| `wall_secs() -> u64` | CLOCK_REALTIME, Unix saniyesi |

## Örnek

```
// src/selam.erkin
@sys
use io, args

fn main() -> u64 {
    let ad: *u8 = arg("name")
    if ad == 0 {
        eprint("kullanım: name:<ad>\n")
        return 1
    }
    print("Merhaba, ")
    print(ad)
    newline()
    return 0
}
```

```bash
uncle run selam with args:"name:Thomas"
```

Bütün fonksiyonlar iki hedefte (`x86_64-linux-elf` ve `vm`) aynı davranır; kullandıkları sistem
çağrıları (`read`, `write`, `open`, `close`, `clock_gettime`, `getrandom`) meta-VM'de taklit edilir.
Testler: `crates/uncle/tests/b1_lib.rs`.
