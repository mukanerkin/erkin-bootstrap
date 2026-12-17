//! Basamak 2, Görev 3: kaplar — `lib/{buf,list,map}.erkin` (erkin-contracts).
//!
//! Kaplar bellekle yalnız `mem_alloc` ve `mem_grow` üzerinden konuşur. Gerçek `lib/mem` (Görev 2)
//! henüz yokken testler, projenin kendi `src/mem.erkin`'inde sahte bir ayırıcıyla koşar: büyük bir
//! `static` tampondan ileri giden ayırıcı, `mem_grow` = yeni yer + kopya. Dizinli `use` kuralında
//! proje dosyası kütüphanedekini ezer, bu yüzden kapların `use mem`'i bu dosyayı bulur. Sahte
//! dosyada `mem_free` yoktur: kaplar onu çağırsaydı derleme düşerdi.
//!
//! Her program iki hedefte (`x86_64-linux-elf` ve `vm`) koşar; çıkış kodu, stdout ve stderr aynı
//! olmalı ve beklentiyi tutmalıdır. Beklenen değerler elle hesaplandı (gerekçesi yanlarında);
//! kodun çıktısından kopyalanmadı.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

mod common;

fn temp_dir(tag: &str) -> PathBuf {
    // Sayaç, aynı etiketi seçen iki testin dizinlerini ayırır.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b2kap-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Sahte bellek: 32 MiB'lık sıfırlı `static` tampondan ileri giden ayırıcı (8 hizalı). Taşarsa
/// adıyla 134 ile durur. `mem_grow` her zaman yeni yer ayırıp eskiyi kopyalar (eskisi bırakılır).
const SAHTE_MEM: &str = r#"@sys
use io, text

const SAHTE_BOYUT = 33554432

static sahte: [u8; SAHTE_BOYUT]
static sahte_ust: u64

pub fn mem_alloc(n: u64) -> *u8 {
    let yuvarla: u64 = (n + 7) & ~7
    if sahte_ust + yuvarla > SAHTE_BOYUT {
        eprint("sahte mem: tampon doldu\n")
        syscall(231, 134)
    }
    let p: *u8 = &sahte[sahte_ust]
    sahte_ust = sahte_ust + yuvarla
    return p
}

pub fn mem_grow(p: *u8, old_n: u64, new_n: u64) -> *u8 {
    let q: *u8 = mem_alloc(new_n)
    if p != 0 {
        mem_copy(q, p, old_n)
    }
    return q
}
"#;

/// `<geçici>/p` projesi: `src/p.erkin` = `main`, `src/mem.erkin` = sahte bellek; kaplar
/// `$ERKIN_HOME/lib`'den (`packages/erkin-contracts/lib`).
fn proje(tag: &str, main: &str) -> PathBuf {
    let p = temp_dir(tag).join("p");
    std::fs::create_dir_all(p.join("src")).unwrap();
    std::fs::write(p.join("src/p.erkin"), main).unwrap();
    std::fs::write(p.join("src/mem.erkin"), SAHTE_MEM).unwrap();
    let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [types, while, for]\n";
    std::fs::write(p.join("src/config.erkin"), cfg).unwrap();
    p
}

/// `uncle run p with target:<hedef>`, projenin üst dizininde, stdin boş.
fn calistir(p: &Path, hedef: &str) -> Output {
    let kok = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let contracts = std::fs::canonicalize(kok.join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(p.parent().unwrap())
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", common::packages())
        .env_remove("UNCLE_LIB_DIR")
        .args(["run", "p", "with", &format!("target:{hedef}")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

/// İki hedefte koşar; çıkış kodları, stdout ve stderr aynı olmalı. Makine kodunun sonucunu döner.
fn iki_hedef(tag: &str, main: &str) -> Output {
    let p = proje(tag, main);
    let m = calistir(&p, "x86_64-linux-elf");
    let v = calistir(&p, "vm");
    assert_eq!(m.status.code(), v.status.code(), "makine kodu ile vm farklı çıkış kodu:\n{}\n---\n{}", out(&m), out(&v));
    assert_eq!(m.stdout, v.stdout, "makine kodu ile vm farklı stdout:\n{}\n---\n{}", out(&m), out(&v));
    assert_eq!(m.stderr, v.stderr, "makine kodu ile vm farklı stderr:\n{}\n---\n{}", out(&m), out(&v));
    m
}

/// Başarılı program: çıkış 0, stderr boş; stdout döner.
fn kos(tag: &str, main: &str) -> String {
    let o = iki_hedef(tag, main);
    assert_eq!(o.status.code(), Some(0), "program 0 ile çıkmalı: {}", out(&o));
    assert!(o.stderr.is_empty(), "stderr boş olmalı: {}", out(&o));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// Durması gereken program: çıkış 134, stdout ve stderr beklenen.
fn durur(tag: &str, main: &str, stdout: &str, stderr: &str) {
    let o = iki_hedef(tag, main);
    assert_eq!(o.status.code(), Some(134), "program 134 ile durmalı: {}", out(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), stdout, "durmadan önceki stdout");
    assert_eq!(String::from_utf8_lossy(&o.stderr), stderr, "hata mesajı adıyla stderr'e yazılmalı");
}

// ---------------------------------------------------------------- buf

#[test]
fn buf_temel() {
    let s = kos(
        "buf",
        r#"@sys
use io, text, buf

fn main() -> u64 {
    let b: *Buf = buf_new()
    print_u64(buf_len(b))
    print("[")
    print(buf_text(b))
    print("] ")
    print_u64(buf_append(b, "merhaba", 7))
    print(" ")
    print_u64(buf_push(b, ' '))
    print(" ")
    print_u64(buf_append(b, "dünya", len("dünya")))
    print(" ")
    print(buf_text(b))
    print(" ")
    print_u64(buf_clear(b))
    print_u64(buf_len(b))
    print("[")
    print(buf_text(b))
    print("] ")
    // 10 000 bayt, tek tek: ikiye katlayarak büyür, içerik ve sondaki NUL korunur.
    for i in 0..10000 {
        buf_push(b, ('a' + i % 26) as u8)
    }
    let t: *u8 = buf_text(b)
    let ok: u64 = 1
    for i in 0..10000 {
        if t[i] != 'a' + i % 26 {
            ok = 0
        }
    }
    if t[10000] != 0 {
        ok = 0
    }
    print_u64(ok)
    print(" ")
    print_u64(buf_len(b))
    print(" ")
    print(t + 9997)
    // Büyük parça tek seferde: 10 000 + 5000 bayt.
    let parca: [u8; 5000]
    mem_set(&parca, 'z', 5000)
    print(" ")
    print_u64(buf_append(b, &parca, 5000))
    t = buf_text(b)
    print(" ")
    print_u64(str_len(t))
    print(" ")
    print(t + 14998)
    newline()
    return 0
}
"#,
    );
    // Boş tampon: uzunluk 0, metin "" (NUL'lu). Ekleyen fonksiyonlar yeni uzunluğu döner:
    // "merhaba" 7, ' ' 8, "dünya" (ü iki bayt → 6) 14. buf_clear 0 döner, uzunluk 0.
    // 10 000 bayt: i. bayt 'a' + i mod 26; 9997 mod 26 = 13 → "nop" (son üç bayt).
    // 5000 'z' eklenince 15 000; sondaki iki bayt "zz", str_len NUL'a kadar 15 000.
    assert_eq!(s, "0[] 7 8 14 merhaba dünya 00[] 1 10000 nop 15000 15000 zz\n", "buf sonuçları");
}

// ---------------------------------------------------------------- list

#[test]
fn list_temel() {
    let s = kos(
        "list",
        r#"@sys
use io, list

fn main() -> u64 {
    let l: *List = list_new()
    print_u64(list_len(l))
    print(" ")
    print_u64(list_push(l, 7))
    print(" ")
    print_u64(list_pop(l))
    print(" ")
    for i in 0..100000 {
        list_push(l, i * 3)
    }
    print_u64(list_len(l))
    let ok: u64 = 1
    for i in 0..100000 {
        if list_get(l, i) != i * 3 {
            ok = 0
        }
    }
    print(" ")
    print_u64(ok)
    print(" ")
    print_u64(list_set(l, 5, 77))
    print_u64(list_get(l, 5))
    print(" ")
    print_u64(list_get(l, 6))
    print(" ")
    print_u64(list_pop(l))
    print(" ")
    print_u64(list_len(l))
    print(" ")
    print_u64(list_get(l, 99998))
    newline()
    return 0
}
"#,
    );
    // Boş liste 0; list_push yeni uzunluğu döner (1); list_pop son öğeyi (7) döner.
    // 100 000 öğe i·3; list_set 0 döner, sonra get 77; komşu 6·3 = 18 bozulmaz.
    // pop son öğe 99 999·3 = 299 997, uzunluk 99 999, son öğe 99 998·3 = 299 994.
    assert_eq!(s, "0 1 7 100000 1 077 18 299997 99999 299994\n", "list sonuçları");
}

#[test]
fn list_sinir_disi_durur() {
    let bas = "@sys\nuse io, list\n\nfn main() -> u64 {\n    let l: *List = list_new()\n    list_push(l, 1)\n    list_push(l, 2)\n    list_push(l, 3)\n    print(\"önce\\n\")\n";
    // İndeks uzunluğa eşitse sınır dışıdır (0..2 geçerli).
    durur(
        "get",
        &format!("{bas}    list_get(l, 3)\n    print(\"sonra\\n\")\n    return 0\n}}\n"),
        "önce\n",
        "list_get: indeks 3 sınır dışı (uzunluk 3)\n",
    );
    durur(
        "set",
        &format!("{bas}    list_set(l, 10, 5)\n    print(\"sonra\\n\")\n    return 0\n}}\n"),
        "önce\n",
        "list_set: indeks 10 sınır dışı (uzunluk 3)\n",
    );
    durur(
        "pop",
        &format!("{bas}    list_pop(l)\n    list_pop(l)\n    list_pop(l)\n    list_pop(l)\n    print(\"sonra\\n\")\n    return 0\n}}\n"),
        "önce\n",
        "list_pop: liste boş\n",
    );
}

// ---------------------------------------------------------------- map

#[test]
fn map_temel() {
    let s = kos(
        "map",
        r#"@sys
use io, text, map

fn main() -> u64 {
    let m: *Map = map_new()
    print_u64(map_len(m))
    print_u64(map_get(m, "yok"))
    print_u64(map_has(m, "yok"))
    print(" ")
    print_u64(map_set(m, "elma", 5))
    print_u64(map_set(m, "armut", 7))
    print_u64(map_len(m))
    print_u64(map_get(m, "elma"))
    print_u64(map_get(m, "armut"))
    print_u64(map_has(m, "armut"))
    print(" ")
    // Üzerine yazma: yeni anahtar değil (0), uzunluk değişmez.
    print_u64(map_set(m, "elma", 9))
    print_u64(map_len(m))
    print_u64(map_get(m, "elma"))
    print(" ")
    print_u64(map_del(m, "elma"))
    print_u64(map_del(m, "elma"))
    print_u64(map_len(m))
    print_u64(map_has(m, "elma"))
    print_u64(map_get(m, "elma"))
    print(" ")
    // Anahtar kopyalanır: çağıranın tamponu sonra değişse de sözlük etkilenmez.
    let k: [u8; 8]
    mem_copy(&k, "kiraz", 6)
    map_set(m, &k, 3)
    mem_copy(&k, "zzzzz", 6)
    print_u64(map_get(m, "kiraz"))
    print_u64(map_has(m, &k))
    print(map_key_at(m, 1))
    print(" ")
    // Boş anahtar geçerli bir anahtardır; ön ek ayrı anahtardır.
    map_set(m, "", 4)
    map_set(m, "kir", 6)
    print_u64(map_get(m, ""))
    print_u64(map_get(m, "kir"))
    print_u64(map_get(m, "kiraz"))
    print_u64(map_len(m))
    print("[")
    print(map_key_at(m, 2))
    print("]")
    newline()
    return 0
}
"#,
    );
    // Boş: len 0, get 0, has 0. set yeni anahtarda 1 döner; len 2, elma 5, armut 7, has 1.
    // Üzerine yazma 0 döner; len 2, elma 9. del var olanda 1, yokta 0; len 1, has 0, get 0.
    // "kiraz" kopyalandı: get 3, "zzzzz" yok (0); ekleme sırası armut, kiraz → key_at(1) "kiraz".
    // "" 4, "kir" 6, "kiraz" 3; len 4 (armut, kiraz, "", kir); key_at(2) boş anahtar.
    assert_eq!(s, "000 112571 029 10100 30kiraz 4634[]\n", "map sonuçları");
}

#[test]
fn map_buyume_sira() {
    let s = kos(
        "sira",
        r#"@sys
use io, text, map

fn anahtar(kb: *u8, i: u64) -> *u8 {
    kb[0] = 'k'
    u64_to_dec(i, kb + 1)
    return kb
}

fn main() -> u64 {
    let m: *Map = map_new()
    let kb: [u8; 24]
    for i in 0..10000 {
        map_set(m, anahtar(&kb, i), i)
    }
    print_u64(map_len(m))
    // 3'ün katlarını sil: 0, 3, …, 9999 → 3334 anahtar.
    for i in 0..10000 {
        if i % 3 == 0 {
            map_del(m, anahtar(&kb, i))
        }
    }
    print(" ")
    print_u64(map_len(m))
    // Gezinme ekleme sırasında ve silinenleri atlar: 1, 2, 4, 5, 7, …
    let ok: u64 = 1
    let j: u64 = 0
    for i in 0..map_len(m) {
        j = j + 1
        if j % 3 == 0 {
            j = j + 1
        }
        if str_eq(map_key_at(m, i), anahtar(&kb, j)) == 0 {
            ok = 0
        }
        if map_get(m, map_key_at(m, i)) != j {
            ok = 0
        }
    }
    print(" ")
    print_u64(ok)
    // Üzerine yazma sırayı değiştirmez; silinip yeniden eklenen sona gider.
    map_set(m, "k1", 55)
    map_set(m, "k0", 66)
    print(" ")
    print(map_key_at(m, 0))
    print(" ")
    print_u64(map_get(m, "k1"))
    print(" ")
    print(map_key_at(m, map_len(m) - 1))
    print(" ")
    print_u64(map_len(m))
    // Silinmiş her anahtar yok, kalan her anahtar var.
    let ok2: u64 = 1
    for i in 1..10000 {
        if map_has(m, anahtar(&kb, i)) != (i % 3 != 0) {
            ok2 = 0
        }
    }
    print(" ")
    print_u64(ok2)
    newline()
    return 0
}
"#,
    );
    // 10 000 anahtar; 3'ün katları (0..9999 içinde 3334 tane) silinince 6666.
    // k1 üzerine yazılır (55), sıra başı hâlâ k1; k0 silinmişti, yeniden eklenince sona gider,
    // uzunluk 6667. Kalan anahtarlar tam olarak 3'e bölünmeyenler.
    assert_eq!(s, "10000 6666 1 k1 55 k0 6667 1\n", "map büyüme ve sıra sonuçları");
}

#[test]
fn map_sil_sonra_ara() {
    let s = kos(
        "mezar",
        r#"@sys
use io, text, map

fn anahtar(kb: *u8, c: u8, i: u64) -> *u8 {
    kb[0] = c
    u64_to_dec(i, kb + 1)
    return kb
}

fn main() -> u64 {
    // Sabit anahtar: çakışma düzeni her koşuda aynı olsun.
    map_seed_for_test(1, 2)
    let m: *Map = map_new()
    let kb: [u8; 24]
    // Küçük tabloda çakışan zincirler: 6 anahtar, aradakileri sil, kalanlar bulunmalı.
    for i in 0..6 {
        map_set(m, anahtar(&kb, 'a', i), i + 100)
    }
    map_del(m, "a1")
    map_del(m, "a3")
    let ok: u64 = 1
    for i in 0..6 {
        let beklenen: u64 = i + 100
        if i == 1 || i == 3 {
            beklenen = 0
        }
        if map_get(m, anahtar(&kb, 'a', i)) != beklenen {
            ok = 0
        }
    }
    print_u64(ok)
    // Mezar taşları birikir: 5000 kez ekle-sil. Tablo mezarla dolsa da arama biter ve eski
    // anahtarlar bulunur.
    for r in 0..5000 {
        map_set(m, anahtar(&kb, 'x', r), r)
        map_del(m, anahtar(&kb, 'x', r))
    }
    print(" ")
    print_u64(map_len(m))
    let ok2: u64 = 1
    for i in 0..6 {
        let var: u64 = 1
        if i == 1 || i == 3 {
            var = 0
        }
        if map_has(m, anahtar(&kb, 'a', i)) != var {
            ok2 = 0
        }
    }
    for r in 0..5000 {
        if map_has(m, anahtar(&kb, 'x', r)) {
            ok2 = 0
        }
    }
    print(" ")
    print_u64(ok2)
    // Silinen yeniden eklenir; sıra a0 a2 a4 a5 a3.
    map_set(m, "a3", 9)
    print(" ")
    for i in 0..map_len(m) {
        print(map_key_at(m, i))
    }
    print(" ")
    print_u64(map_get(m, "a3"))
    newline()
    return 0
}
"#,
    );
    // a1, a3 silindi: get 0; ötekiler i + 100. 5000 ekle-sil sonunda uzunluk 4 (a0 a2 a4 a5),
    // hiçbir x anahtarı kalmaz. a3 yeniden eklenince sona gider.
    assert_eq!(s, "1 4 1 a0a2a4a5a3 9\n", "silme sonrası arama sonuçları");
}

#[test]
fn map_u64_anahtar() {
    let s = kos(
        "u64",
        r#"@sys
use io, map

fn main() -> u64 {
    let m: *Map = map_new()
    for i in 0..1000 {
        map_set_u64(m, i * 7, i)
    }
    print_u64(map_len(m))
    let ok: u64 = 1
    for i in 0..1000 {
        if map_get_u64(m, i * 7) != i {
            ok = 0
        }
        if map_has_u64(m, i * 7 + 1) {
            ok = 0
        }
    }
    print(" ")
    print_u64(ok)
    print(" ")
    // 0 geçerli bir sayı anahtarıdır; metin "0" ondan ayrı anahtardır.
    print_u64(map_has_u64(m, 0))
    print_u64(map_has(m, "0"))
    map_set(m, "0", 42)
    print_u64(map_get_u64(m, 0))
    print(" ")
    print_u64(map_get(m, "0"))
    print(" ")
    print_u64(map_del_u64(m, 7))
    print_u64(map_del_u64(m, 7))
    print_u64(map_has_u64(m, 7))
    print(" ")
    print_u64(map_len(m))
    // Sayı anahtarlı girişte map_key_at sayının kendisini döner (`as u64` ile okunur).
    print(" ")
    print_u64(map_key_at(m, 1) as u64)
    print(" ")
    print_u64(map_set_u64(m, 0xFFFFFFFFFFFFFFFF, 3))
    print_u64(map_get_u64(m, 0xFFFFFFFFFFFFFFFF))
    newline()
    return 0
}
"#,
    );
    // 1000 sayı anahtarı (0, 7, …, 6993); i·7 + 1 hiçbiri değil. 0 var (1), metin "0" yok (0);
    // metin "0"a 42 yazmak sayı 0'ı değiştirmez (değeri 0 = i). del 7: 1 sonra 0, has 0.
    // Uzunluk 1000 − 1 + 1 ("0") = 1000. Sıra: 0, 7 silindi → 1. canlı giriş 14.
    // u64::MAX yeni anahtar (1), değeri 3.
    assert_eq!(s, "1000 1 100 42 100 1000 14 13\n", "sayı anahtarı sonuçları");
}

#[test]
fn siphash_vektorleri() {
    // KAYNAK: beklenen özetler bu testin dışında, Python ile bir kez hesaplandı (2026-12-13).
    // Uygulama SipHash makalesinin (Aumasson & Bernstein, "SipHash: a fast short-input PRF",
    // 2012, §2) SipHash-c-d tanımıdır; aynı kod c=2, d=4 ile makalenin Ek A vektörünü
    // (anahtar 00..0f, ileti 00..0e → a129ca6149be45e5) ve referans deposunun vectors.h
    // vectors_sip64[0]'ını (boş ileti → 726fdb47dd0e0e31) verdi, sonra c=1, d=3 ile:
    //
    //   M = 2**64 - 1; rotl(x, b) = ((x << b) | (x >> (64 - b))) & M
    //   tur: v0+=v1; v1=rotl(v1,13)^v0; v0=rotl(v0,32); v2+=v3; v3=rotl(v3,16)^v2;
    //        v0+=v3; v3=rotl(v3,21)^v0; v2+=v1; v1=rotl(v1,17)^v2; v2=rotl(v2,32)
    //   v = [k0^0x736f6d6570736575, k1^0x646f72616e646f6d, k0^0x6c7967656e657261, k1^0x7465646279746573]
    //   her 8 baytlık küçük sonlu m: v3^=m; c tur; v0^=m
    //   son: kalan baytlar + sıfır + (n & 0xff) en üst baytta: v3^=b; c tur; v0^=b
    //   v2 ^= 0xff; d tur; özet = v0^v1^v2^v3
    //
    // Anahtar k0 = 0x0706050403020100, k1 = 0x0f0e0d0c0b0a0908 (baytlar 00..0f küçük sonlu).
    let s = kos(
        "sip",
        r#"@sys
use io, text, map

const K0 = 0x0706050403020100
const K1 = 0x0f0e0d0c0b0a0908

fn hex(v: u64) -> u64 {
    let b: [u8; 65]
    u64_to_base(v, 16, &b)
    print(&b)
    return print(" ")
}

fn main() -> u64 {
    let ileti: [u8; 64]
    for i in 0..64 {
        ileti[i] = i as u8
    }
    hex(siphash13(K0, K1, &ileti, 0))
    hex(siphash13(K0, K1, &ileti, 1))
    hex(siphash13(K0, K1, &ileti, 7))
    hex(siphash13(K0, K1, &ileti, 8))
    hex(siphash13(K0, K1, &ileti, 15))
    hex(siphash13(K0, K1, &ileti, 16))
    hex(siphash13(K0, K1, &ileti, 63))
    hex(siphash13(K0, K1, "abc", 3))
    hex(siphash13(K0, K1, "merhaba", 7))
    newline()
    return 0
}
"#,
    );
    assert_eq!(
        s,
        "abac0158050fc4dc c9f49bf37d57ca93 d3927d989bb11140 369095118d299a8e d320d86d2a519956 \
         cc4fdd1a7d908b66 9d199062b7bbb3a8 6fce24e8af8146eb 4d92bff5e77006c6 \n",
        "SipHash-1-3 özetleri (bytes(range(n)) için n = 0, 1, 7, 8, 15, 16, 63; \"abc\"; \"merhaba\")"
    );
}
