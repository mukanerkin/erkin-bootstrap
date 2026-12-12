# Erkin ve uncle — tasarım: §6 uncle araç zinciri · §7 Depo yapısı

> Onaylı tasarım belgesinin bir bölümü. Dizin: [README.md](README.md)

## 6. uncle — araç zinciri

**Komut biçimi** (kullanıcı kararı; B0'da isimli biçime geçti, bkz. `b0-guvenlik-agi.md` §3):

```
uncle compile <kaynak> [to:<dizin>] [as:<ad>] [with anahtar:değer (and|,) anahtar:değer ...]
uncle run . as:ornek with layer:sys and args:"input:girdi.txt, repeat:5"
```

- `<kaynak>` bir proje dizinidir (`.` dahil); giriş noktası
  `<dizin>/src/<dizin-adı>.erkin`, ayarlar `<dizin>/src/config.erkin`.
- Ad = `as:` verilmişse o, yoksa proje adı. Uzantıyı hedef OS'un kuralına göre
  uncle ekler.
- Varsayılan çıktı dizini `target/`.

**Alt komutlar ve aşaması**

| Komut | İşi | Aşama |
|---|---|---|
| `uncle help` | yardım | M0 |
| `uncle new <ad>` | proje iskeleti oluşturur | M0 |
| `uncle compile` | derler | M1 |
| `uncle run` | derler (`cache/`), çalıştırır | M1 — *mühendis önerisi:* ilk aşamada native derle-çalıştır; eski projedeki "kaynağı VM'de yorumla" anlamı meta-VM olgunlaşınca (`@script`) eklenir |
| `uncle test` | `tests/` altındaki programları derleyip beklenenle karşılaştırır | M1 |
| `uncle check` | kod üretmeden yalnız teşhis | M2 |
| `uncle doc` | koddaki belge bloklarından Markdown üretir | sonra |

**Proje düzeni** (kullanıcı kararı):

```
proje/
├─ src/
│  ├─ proje.erkin
│  ├─ config.erkin
│  └─ contracts/          projeye özel kontratlar
├─ tests/                 ← uncle test
├─ target/                ← uncle compile
├─ cache/                 ← uncle run
└─ docs/                  ← uncle doc
```

**Kurulum düzeni:** `uncle` ikilisinin yanında (ya da `~/.uncle/`) `contracts/`
ve `profiles/` dizinleri. Örnek kontratlar buradadır, hiçbir projeye
kendiliğinden girmez.

**Resmi paketler (2026-12-13 kararı):** kurulumla yalnız temel döngü ve tür
kontratları gelir (`while`, `for`, `types`). Çekirdek dışı resmi kontratlar
(`match`, `enum`, sonra HTTP, PostgreSQL, model kontratları…) ve Erkin ile
yazılmış kütüphane (`lib/`) ayrı `erkin-contracts` deposundadır. Depo
`contracts/` ve `lib/` dizinleriyle kullanıcı kademesinin düzenindedir:
`git clone https://github.com/mukanerkin/erkin-contracts.git ~/.erkin` (ya da
`ERKIN_HOME`) hepsini kurar. erkin-lang deposunda `paketler/erkin-contracts`
git submodule'üdür.

**`uncle test` biçimi — mühendis önerisi:** `tests/` altındaki her `.erkin`
dosyası bir programdır; beklentisini başındaki yorumda yazar:

```erkin
// beklenen-cikis: 0
// beklenen-stdout: merhaba, dünya\n
```

## 7. Depo yapısı — mühendis önerisi

```
erkin-lang/
├─ Cargo.toml              workspace
├─ crates/
│  ├─ uncle/               CLI (bin) — alt komutlar
│  ├─ erkin_syntax/        lexer, parser, genel AST, kaynak konumları
│  ├─ erkin_core/          çekirdek AST + IR, doğrulama, teşhis kataloğu
│  ├─ erkin_meta/          meta-VM + meta API + kontrat yükleme (M3)
│  └─ erkin_x86_64/        komut kodlayıcı, ELF64 yazıcı
├─ contracts/              kurulumla gelen kontratlar (while, for, types)
├─ paketler/erkin-contracts/  resmi paketler (git submodule): match, enum, lib/
├─ profiles/               örnek profiller (M5+)
├─ tests/                  uçtan uca testler (Erkin programları)
└─ docs/
   ├─ spec.md              dilin bugünkü tanımı
   └─ superpowers/specs/   tasarım belgeleri
```

Belge sayısı bilerek az: `README.md`, `docs/spec.md`, tasarım belgeleri ve
kısa bir `CLAUDE.md` (çalışma kuralları). Plan ve durum `git log` ile birlikte
yaşar; ayrı günlük tutulmaz.
