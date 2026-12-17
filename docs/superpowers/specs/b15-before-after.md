# Basamak 1.5 — önce / sonra

Tarih: 2026-12-12 · Tasarım: [b15-syntax-conveniences.md](b15-syntax-conveniences.md) §5 · Dil tanımı: [docs/spec.md](../../spec.md)

Basamak 1'de yazılan beş dosya grubu B1.5 özellikleriyle yeniden yazıldı: `tests/kitap/zig_chip8`,
`tests/kitap/ada_hesap`, `tests/kitap/c_sayac`, `lib/text.erkin`, `lib/args.erkin`. Aşağıdaki parçalar bu
dosyalardan alındı. "Önce" `e77a4c1`'deki, "sonra" bu basamağın son commit'indeki haldir.

**Davranış değişmedi.** Kitap koşucusunun bütün örnekleri, `zig_chip8`'in 19 `uncle test`'i ve `lib` testleri iki
hedefte (`x86_64-linux-elf`, `vm`) aynı sonucu verir. `uncle run tests/kitap/zig_chip8` iki hedefte de başvuru
`demo.cikti` ile bayt bayt aynı (sha256 `0878b4b7…a641`).

**İkililer.** Depodaki 78 projenin ikilisi önce ve sonra derlenip karşılaştırıldı. Yalnız yeniden yazılan üç projenin
ikilisi değişti (`match` ve `break` farklı kod üretir). `lib/text` ve `lib/args` yalnız karakter sabiti ve `const`
aldı; bunlar literal ile aynı ikiliyi ürettiği için kütüphaneyi kullanan bütün projelerin ikilileri bayt bayt aynı
kaldı.

## Karakter sabiti

`ada_hesap` — `Integer'Value` için rakam değeri (`ada_hesap.erkin`):

<table><tr><th>Önce</th><th>Sonra</th></tr><tr><td>

```erkin
fn rakam_degeri(c: u8) -> u64 {
    if c >= 48 && c <= 57 {
        return (c - 48) as u64
    }
    if c >= 65 && c <= 70 {
        return (c - 55) as u64
    }
    if c >= 97 && c <= 102 {
        return (c - 87) as u64
    }
    return 99
}
```

</td><td>

```erkin
fn rakam_degeri(c: u8) -> u64 {
    if c >= '0' && c <= '9' {
        return (c - '0') as u64
    }
    if c >= 'A' && c <= 'F' {
        return (c - 'A' + 10) as u64
    }
    if c >= 'a' && c <= 'f' {
        return (c - 'a' + 10) as u64
    }
    return 99
}
```

</td></tr></table>

`lib/args` — isimli argümanın ad karakterleri:

<table><tr><th>Önce</th><th>Sonra</th></tr><tr><td>

```erkin
return (c >= 97 && c <= 122) || (c >= 65 && c <= 90) || c == 95
```

</td><td>

```erkin
return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_'
```

</td></tr></table>

`zig_chip8` — ekranın piksel karakterleri (`ekran.erkin`): `32 // ' '`, `35 // '#'`, `10 // '\n'` yorumları gitti,
yerlerinde `' '`, `'#'`, `'\n'` yazıyor.

## `const`

`ada_hesap` — sabit döndüren fonksiyonlar:

<table><tr><th>Önce</th><th>Sonra</th></tr><tr><td>

```erkin
// 2^31: magnitüd sınırı (…).
fn SINIR() -> u64 {
    return 2147483648
}
…
    if a > (SINIR() + 1) / b {
        return SINIR() + 1
    }
```

</td><td>

```erkin
// 2^31: magnitüd sınırı (…).
const SINIR = 2147483648
…
    if a > (SINIR + 1) / b {
        return SINIR + 1
    }
```

</td></tr></table>

`zig_chip8` — boyutlar ve VF yazmacı (`cpu.erkin`). `pub const` başka dosyada da görünür: `ekran.erkin` `use cpu`
ile `EKRAN_G`/`EKRAN_Y`'yi kullanır, `rom.erkin`'in `DEMO_UZUNLUK`'u hem dizi boyutu hem `main`'de argüman.

<table><tr><th>Önce</th><th>Sonra</th></tr><tr><td>

```erkin
pub struct Cpu {
    bellek: [u8; 4096]
    …
    ekran: [u8; 2048]   // 64×32
…
    if n > 4096 - 0x200 { return 0 }
…
        c.v[15] = (t >> 8) as u8
```

</td><td>

```erkin
pub struct Cpu {
    bellek: [u8; BELLEK]
    …
    ekran: [u8; EKRAN_BOYUTU]
…
    if n > BELLEK - PROGRAM_BASI { return 0 }
…
        c.v[VF] = (t >> 8) as u8
```

</td></tr></table>

## Çok satırlı liste

`zig_chip8` — font tablosu (`cpu.erkin`). Önce 80 değer tek satırdaydı (505 karakter); rakam sınırını okumak için
saymak gerekiyordu.

<table><tr><th>Önce</th><th>Sonra</th></tr><tr><td>

```erkin
static FONT: [u8; 80] = [0xF0, 0x90, 0x90,
  0x90, 0xF0, 0x20, 0x60, 0x20, 0x20, 0x70,
  0xF0, 0x10, 0xF0, 0x80, 0xF0, 0xF0, …]
// (gerçekte tek satır)
```

</td><td>

```erkin
static FONT: [u8; FONT_BOYUTU] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0,   // 0
    0x20, 0x60, 0x20, 0x20, 0x70,   // 1
    0xF0, 0x10, 0xF0, 0x80, 0xF0,   // 2
    …
    0xF0, 0x80, 0xF0, 0x80, 0x80,   // F
]
```

</td></tr></table>

`zig_chip8` — demo ROM (`rom.erkin`). Önce komutların anlamı başlık yorumunda ayrıca yazılıydı; şimdi her komut kendi
satırında, yorumu yanında:

<table><tr><th>Önce</th><th>Sonra</th></tr><tr><td>

```erkin
//   6C02 VC = 2 (y) · 6B02 VB = 2 (x) · …
pub static DEMO_UZUNLUK: u64 = 44
pub static DEMO: [u8; 44] = [0x6C, 0x02, 0x6B,
  0x02, 0x6A, 0x00, 0xFA, 0x29, 0xDB, 0xC5, …]
// (gerçekte tek satır)
```

</td><td>

```erkin
pub const DEMO_UZUNLUK = 44
pub static DEMO: [u8; DEMO_UZUNLUK] = [
    0x6C, 0x02,     // VC = 2 (y)
    0x6B, 0x02,     // VB = 2 (x)
    0x6A, 0x00,     // VA = 0 (rakam)
    0xFA, 0x29,     // I = font(VA)
    …
    0x12, 0x2A,     // 0x22A: kendine atla (dur)
]
```

</td></tr></table>

## `match`

`zig_chip8` — opcode dağıtımı (`calistir`, kısaltılmış). 16 grubun hepsi bir kol; önceki son `else` artık açık
`0xF000` kolu. İç içe `match` (`0x0000`, `0xE000` grupları) de aynı biçimde.

<table><tr><th>Önce</th><th>Sonra</th></tr><tr><td>

```erkin
let grup: u64 = op & 0xF000
if grup == 0x0000 {
    if nn == 0xE0 {
        mem_set(&c.ekran, 0, 2048)
    } else if nn == 0xEE {
        c.sp = c.sp - 1
        c.pc = c.yigin[c.sp]
    }
} else if grup == 0x1000 {
    c.pc = nnn as u16
} else if grup == 0x3000 {
    if c.v[x] == nn { atla(c) }
…
} else {
    f_komutlari(c, x, nn)
}
```

</td><td>

```erkin
match op & 0xF000 {
    0x0000 => {
        match nn {
            0xE0 => { mem_set(&c.ekran, 0, EKRAN_BOYUTU) }
            0xEE => {
                c.sp = c.sp - 1
                c.pc = c.yigin[c.sp]
            }
        }
    }
    0x1000 => { c.pc = nnn as u16 }
    0x3000 => { if c.v[x] == nn { atla(c) } }
    …
    0xF000 => { f_komutlari(c, x, nn) }
}
```

</td></tr></table>

`ada_hesap` — işleçler (`hesapla`):

<table><tr><th>Önce</th><th>Sonra</th></tr><tr><td>

```erkin
if islem == 43 {
    v = a + b
} else if islem == 45 {
    v = a - b
} else if islem == 42 {
    v = a * b
} else if islem == 47 {
    if b == 0 {
        return CONSTRAINT_ERROR()
    }
    v = a / b
} else {
    return GECERSIZ_ISLEM()
}
```

</td><td>

```erkin
match islem {
    '+' => { v = a + b }
    '-' => { v = a - b }
    '*' => { v = a * b }
    '/' => {
        if b == 0 {
            return Sonuc.ConstraintError
        }
        v = a / b
    }
    _ => { return Sonuc.GecersizIslem }
}
```

</td></tr></table>

## `enum`

`ada_hesap` — `hesapla`'nın sonuç kodları (Ada'daki iki istisna ve başarı). Önce üç sabit fonksiyon ve `if h == …`
zinciri; şimdi bir `enum` ve `match`. Config: `contracts = [enum, match, types, while, for]`.

<table><tr><th>Önce</th><th>Sonra</th></tr><tr><td>

```erkin
fn TAMAM() -> u64 {
    return 0
}
fn CONSTRAINT_ERROR() -> u64 {
    return 1
}
fn GECERSIZ_ISLEM() -> u64 {
    return 2
}
…
let h: u64 = hesapla(a, islem, b, &sonuc)
if h == CONSTRAINT_ERROR() {
    print("Hata: sifira bolme ya da …")
    return 0
}
if h == GECERSIZ_ISLEM() {
    …
}
```

</td><td>

```erkin
enum Sonuc { Tamam, ConstraintError, GecersizIslem }
…
match hesapla(a, islem, b, &sonuc) {
    Sonuc.ConstraintError => {
        print("Hata: sifira bolme ya da …")
        return 0
    }
    Sonuc.GecersizIslem => {
        …
    }
}
```

</td></tr></table>

## `break` / `continue`

`c_sayac` — `fgets` karşılığı (`parca_oku`): `devam` bayrağı ve `else` girintisi gitti.

<table><tr><th>Önce</th><th>Sonra</th></tr><tr><td>

```erkin
let i: u64 = 0
let devam: u64 = 1
while devam && i + 1 < boyut {
    if doldur(g) == 0 {
        devam = 0
    } else {
        let c: u8 = g.buf[g.bas]
        g.bas = g.bas + 1
        out[i] = c
        i = i + 1
        if c == 10 {
            devam = 0
        }
    }
}
```

</td><td>

```erkin
let i: u64 = 0
while i + 1 < boyut {
    if doldur(g) == 0 {
        break
    }
    let c: u8 = g.buf[g.bas]
    g.bas = g.bas + 1
    out[i] = c
    i = i + 1
    if c == '\n' {
        break
    }
}
```

</td></tr></table>

`ada_hesap` — rakam dizisi okuma (`rakamlar`): bayrak gitti, iki kolun ortak `i[0] + 1` adımı bir kez yazılıyor.

<table><tr><th>Önce</th><th>Sonra</th></tr><tr><td>

```erkin
let devam: u64 = 1
while devam {
    let d: u64 = rakam_degeri(s[i[0]])
    if d < taban {
        …
        i[0] = i[0] + 1
    } else if s[i[0]] == 95 && rakam_degeri(s[i[0] + 1]) < taban {
        i[0] = i[0] + 1
    } else {
        devam = 0
    }
}
```

</td><td>

```erkin
while 1 {
    let d: u64 = rakam_degeri(s[i[0]])
    if d < taban {
        …
    } else if s[i[0]] != '_' || rakam_degeri(s[i[0] + 1]) >= taban {
        break
    }
    i[0] = i[0] + 1
}
```

</td></tr></table>

`zig_chip8` — sprite çizimi (`ciz`): kırpma koşulları döngü koşulundan ve iç `if`'ten çıkıp `break` oldu; dış döngü
`for` oldu (sayaç elle artmıyor). İç `break` yalnız iç `for`'dan çıkar.

<table><tr><th>Önce</th><th>Sonra</th></tr><tr><td>

```erkin
let satir: u64 = 0
while satir < n && py + satir < 32 {
    …
    for sutun in 0..8 {
        let ex: u64 = px + sutun
        if ex < 64 && ((bayt >> (7 - sutun)) & 1) == 1 {
            …
        }
    }
    satir = satir + 1
}
```

</td><td>

```erkin
for satir in 0..n {
    if py + satir >= EKRAN_Y { break }
    …
    for sutun in 0..8 {
        let ex: u64 = px + sutun
        if ex >= EKRAN_G { break }
        if ((bayt >> (7 - sutun)) & 1) == 1 {
            …
        }
    }
}
```

</td></tr></table>

`continue` bu beş dosyada yerini bulmadı: hiçbir döngüde "bu turu atla" deseni yoktu, zorla sokulmadı.

## Satır sayıları

`wc -l` (toplam) ve kod satırı (boş ve yalnız yorum olan satırlar hariç), önce → sonra:

| Dosya | `wc -l` | Kod satırı | Not |
|---|---|---|---|
| `zig_chip8/src/cpu.erkin` | 235 → 255 (+20) | 202 → 217 (+15) | font 1 → 18 satır; 8 `const`; `calistir` 57 → 48 satır |
| `zig_chip8/src/ekran.erkin` | 26 → 27 (+1) | 20 → 21 (+1) | `KARE_BOYUTU` const |
| `zig_chip8/src/rom.erkin` | 8 → 29 (+21) | 3 → 26 (+23) | ROM 1 → 24 satır, komut başına bir satır |
| `zig_chip8` toplam (5 dosya) | 293 → 335 (+42) | | |
| `ada_hesap/src/ada_hesap.erkin` | 243 → 230 (−13) | 205 → 191 (−14) | 4 sabit fonksiyon → 1 `enum` + 1 `const` |
| `c_sayac/src/c_sayac.erkin` | 103 → 106 (+3) | 83 → 83 (0) | 2 `const` eklendi, `devam` bayrağı ve `else` gitti |
| `lib/text.erkin` | 198 → 201 (+3) | 156 → 157 (+1) | `A_EKSI_ON` const ve yorumu |
| `lib/args.erkin` | 81 → 81 (0) | 60 → 60 (0) | yalnız karakter sabiti |
| **toplam** (9 dosya) | 918 → 953 (+35) | | |

Satır sayısı kazanç ölçüsü değil: CHIP-8'in +42 satırının 38'i tek satıra sıkışmış iki listenin açılmasıdır (font +17, `rom.erkin` +21).
Onlar dışında toplam −3 satır. Asıl kazanç okunuşta: sihirli sayıların çoğu ad aldı (`'0'`, `VF`, `BELLEK`), dağıtım tabloları
tek bakışta görülüyor, bayraklı döngüler düz okunuyor.

## Yeni özelliklerin yetmediği yerler (sonraki basamakların girdisi)

1. **Kaçış eksik:** `\r`, `\v`, `\f` (ve `\xNN`) yok. `c_sayac`'ın `isspace`'i `c >= '\t' && c <= 13` yazıyor.
2. **`const` hesap yapmıyor:** türetilmiş değerler elle hesaplanıp ayrıca yazılıyor ve kaynağıyla bağı kopuyor:
   `EKRAN_BOYUTU = 2048` (`EKRAN_G * EKRAN_Y`), `KARE_BOYUTU = 4128` (`EKRAN_Y * (EKRAN_G * 2 + 1)`),
   `lib/text`'te `A_EKSI_ON = 87` (`'a' - 10`; ifade olarak yazılsa çalışma anında toplanır, ikili değişirdi),
   `mem_set(&c.yigin as *u8, 0, 32)` (16 × 2). Derleme anı hesabı tasarımda basamak 5'te.
3. **Dizi boyutu sorgusu yok:** `FONT` ve `FONT_BOYUTU`, `DEMO` ve `DEMO_UZUNLUK` ayrı tutuluyor; `len(FONT)`
   gibi bir şey olsa ikinci ad gerekmezdi. `FONT_ADRES` tablosu (rakam × 5) hâlâ elle yazılı.
4. **`match` yalnız deyim:** değer üreten `match` yok. `ekran_ciz`'deki `let ch: u8 = ' '; if … { ch = '#' }` ve
   `hesapla`'da her kolda `v = …` ataması bunun için.
5. **Aralık deseni yok:** `rakam_degeri`, `bosluk_mu`, `harf` doğal olarak `'0'..'9' => …` biçiminde bir `match`
   olurdu; şimdi `if` zinciri olarak kaldı.
6. **`enum` tür değil, kapsayıcılık denetimi yok:** `hesapla` `-> u64` döner; CHIP-8'in 16 grubunun hepsinin
   kolda olduğunu ya da `Sonuc`'un her üyesinin ele alındığını derleyici söylemez.
7. **Kolda tek deyim için de `{ }`:** `0x1000 => { c.pc = nnn as u16 }`. Küçük ama 16 kolda tekrar ediyor.
8. **Sonsuz döngü:** `while 1 { … break … }` yazılıyor; ayrı bir `loop` yok. Şimdilik yeterli.
9. **Kapsam dışı bırakılanlar:** `zig_chip8/tests/*.erkin` (19 test) bu görevde yeniden yazılmadı; hâlâ tek satırlık
   ROM listeleri ve `2048`, `15` gibi sayılar içeriyor.
