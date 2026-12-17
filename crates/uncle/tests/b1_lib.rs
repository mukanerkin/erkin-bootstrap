//! Basamak 1, Görev 2: Erkin ile yazılmış küçük kütüphane (`lib/{text,io,args,rand,time}.erkin`).
//!
//! Her test geçici bir proje kurar, `lib/*.erkin` dosyalarını projenin `src/` dizinine
//! **kopyalar** (M5'in çok dosyalı mekanizması; dizinli `use` ve `lib` arama kademesi Görev 1'de
//! paralel geliştiriliyor) ve test programını iki hedefte (`x86_64-linux-elf` ve `vm`) koşturur.
//! İki hedefin çıkış kodu, stdout ve stderr'i aynı olmalı ve beklentiyi tutmalıdır.
//!
//! Beklenen değerler elle hesaplandı ve yanlarındaki yorumda gerekçesi yazılı; kodun
//! çıktısından kopyalanmadı.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

mod common;

/// Depo kökü (`crates/uncle` iki seviye yukarıda).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // Sayaç, aynı etiketi seçen iki testin dizinlerini ayırır.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b1lib-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Kütüphane uncle ile gelmez: `erkin-contracts`'tadır ve uncle onu kullanıcı kademesinden
/// (`$ERKIN_HOME/lib`, `ERKIN_HOME` = `packages/erkin-contracts`) bulur.
/// Sınanan beş modülün yerinde olduğunu doğrular ve `ERKIN_HOME` olacak dizini döner.
fn kutuphane_dizini() -> PathBuf {
    let home = common::packages();
    let lib = home.join("lib");
    // Kütüphane büyüdükçe (B2: buf, list, map, mem) sayı değil, bu testin sınadığı beş modülün
    // varlığı denetlenir.
    for m in ["text", "io", "args", "rand", "time"] {
        assert!(lib.join(format!("{m}.erkin")).is_file(), "lib/{m}.erkin bulunamadı");
    }
    home
}

/// `<geçici>/p` projesi: `src/p.erkin` = `main`, kütüphane `use` ile `lib` kademesinden,
/// `contracts = [types, while, for]`, katman `sys`.
fn proje(tag: &str, main: &str) -> PathBuf {
    let p = temp_dir(tag).join("p");
    std::fs::create_dir_all(p.join("src")).unwrap();
    std::fs::write(p.join("src/p.erkin"), main).unwrap();
    let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [types, while, for]\n";
    std::fs::write(p.join("src/config.erkin"), cfg).unwrap();
    p
}

/// `uncle run p with target:<hedef> [and args:"…"]`, projenin üst dizininde; stdin `girdi`.
fn calistir(p: &Path, hedef: &str, args: Option<&str>, girdi: &[u8]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    let mut a: Vec<String> = vec!["run".into(), "p".into(), "with".into(), format!("target:{hedef}")];
    if let Some(x) = args {
        a.push("and".into());
        a.push(format!("args:{x}"));
    }
    let mut c = Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(p.parent().unwrap())
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", kutuphane_dizini())
        .env_remove("UNCLE_LIB_DIR")
        .args(&a)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Uzun girdiyi ayrı iş parçacığında yaz: program okumadan bitse de kilitlenmesin.
    let mut stdin = c.stdin.take().unwrap();
    let veri = girdi.to_vec();
    let yazici = std::thread::spawn(move || {
        let _ = stdin.write_all(&veri);
    });
    let o = c.wait_with_output().unwrap();
    yazici.join().unwrap();
    o
}

/// Programı iki hedefte koşturur; ikisi aynı sonucu vermeli, çıkış 0 ve stderr boş olmalı.
/// stdout döner.
fn iki_hedef(p: &Path, args: Option<&str>, girdi: &[u8]) -> String {
    let m = calistir(p, "x86_64-linux-elf", args, girdi);
    let v = calistir(p, "vm", args, girdi);
    assert_eq!(m.status.code(), Some(0), "makine kodu 0 ile çıkmalı: {}", out(&m));
    assert!(m.stderr.is_empty(), "makine kodunda stderr boş olmalı: {}", out(&m));
    assert_eq!(v.status.code(), Some(0), "vm 0 ile çıkmalı: {}", out(&v));
    assert!(v.stderr.is_empty(), "vm'de stderr boş olmalı: {}", out(&v));
    assert_eq!(m.stdout, v.stdout, "makine kodu ile vm farklı stdout verdi:\n{}\n---\n{}", out(&m), out(&v));
    String::from_utf8_lossy(&m.stdout).into_owned()
}

fn kos(tag: &str, main: &str) -> String {
    iki_hedef(&proje(tag, main), None, b"")
}

// ---------------------------------------------------------------- text

#[test]
fn text_str_len_eq_cmp() {
    // Her denetim bir harf basar: doğruysa `1`, yanlışsa `0`. Sonu ` ` + sayı.
    let s = kos(
        "str",
        r#"@sys
use io, text

fn b(c: u64) -> u64 {
    if c {
        return print("1")
    }
    return print("0")
}

fn main() -> u64 {
    print_u64(str_len(""))
    print(" ")
    print_u64(str_len("abc"))
    print(" ")
    print_u64(str_len("ü"))
    print(" ")
    b(str_eq("abc", "abc"))
    b(str_eq("abc", "abd") == 0)
    b(str_eq("ab", "abc") == 0)
    b(str_eq("", ""))
    b(str_cmp("ab", "abc") < 0)
    b(str_cmp("abc", "ab") > 0)
    b(str_cmp("abc", "abc") == 0)
    b(str_cmp("a", "b") < 0)
    // 0xFF baytı işaretsiz karşılaştırılır: "\xff" > "a" (255 > 97).
    let yuksek: [u8; 2]
    yuksek[0] = 255
    b(str_cmp(&yuksek, "a") > 0)
    newline()
    return 0
}
"#,
    );
    // "" → 0; "abc" → 3; "ü" UTF-8'de iki bayt (C3 BC) → 2.
    assert_eq!(s, "0 3 2 111111111\n", "str_len/str_eq/str_cmp sonuçları");
}

#[test]
fn text_mem_copy_set_eq() {
    let s = kos(
        "mem",
        r#"@sys
use io, text

fn main() -> u64 {
    let a: [u8; 8]
    let b: [u8; 8]
    // mem_set: 5 bayt 'x' (120); dönüş n.
    print_u64(mem_set(&a, 120, 5))
    print(" ")
    print(&a)
    print(" ")
    // mem_copy: "abc" → b; dönüş n.
    print_u64(mem_copy(&b, "abcdef", 3))
    print(" ")
    print(&b)
    print(" ")
    print_u64(mem_eq(&b, "abz", 2))
    print_u64(mem_eq(&b, "abz", 3))
    print_u64(mem_eq(&b, "zzz", 0))
    // mem_set 0 bayt: hiçbir şeye dokunmaz.
    mem_set(&a, 65, 0)
    print(" ")
    print(&a)
    newline()
    return 0
}
"#,
    );
    // mem_eq: ilk 2 bayt "ab" = "ab" → 1; 3 bayt "abc" ≠ "abz" → 0; 0 bayt her zaman eşit → 1.
    assert_eq!(s, "5 xxxxx 3 abc 101 xxxxx\n", "mem_set/mem_copy/mem_eq sonuçları");
}

#[test]
fn text_u64_to_dec_sinirlar() {
    let s = kos(
        "u64dec",
        r#"@sys
use io, text

fn yaz(v: u64) -> u64 {
    let buf: [u8; 21]
    let n: u64 = u64_to_dec(v, &buf)
    print(&buf)
    print(" ")
    print_u64(n)
    newline()
    return 0
}

fn main() -> u64 {
    yaz(0)
    yaz(7)
    yaz(10)
    yaz(1234567890)
    yaz(0xFFFFFFFFFFFFFFFF)
    return 0
}
"#,
    );
    // u64::MAX = 2^64 - 1 = 18446744073709551615 (20 hane).
    assert_eq!(
        s,
        "0 1\n7 1\n10 2\n1234567890 10\n18446744073709551615 20\n",
        "u64_to_dec sınır değerleri ve uzunlukları"
    );
}

#[test]
fn text_i64_to_dec_sinirlar() {
    let s = kos(
        "i64dec",
        r#"@sys
use io, text

fn yaz(v: i64) -> u64 {
    let buf: [u8; 21]
    let n: u64 = i64_to_dec(v, &buf)
    print(&buf)
    print(" ")
    print_u64(n)
    newline()
    return 0
}

fn main() -> u64 {
    yaz(0)
    yaz(-1)
    yaz(42)
    yaz(9223372036854775807)
    yaz(-9223372036854775808)
    return 0
}
"#,
    );
    // i64::MAX = 2^63 - 1 = 9223372036854775807; i64::MIN = -2^63 (eksiyle 20 bayt).
    assert_eq!(
        s,
        "0 1\n-1 2\n42 2\n9223372036854775807 19\n-9223372036854775808 20\n",
        "i64_to_dec sınır değerleri ve uzunlukları"
    );
}

#[test]
fn text_u64_to_base() {
    let s = kos(
        "base",
        r#"@sys
use io, text

fn yaz(v: u64, base: u64) -> u64 {
    let buf: [u8; 65]
    let n: u64 = u64_to_base(v, base, &buf)
    print(&buf)
    print(" ")
    print_u64(n)
    newline()
    return 0
}

fn main() -> u64 {
    yaz(255, 16)
    yaz(5, 2)
    yaz(0, 2)
    yaz(0xDEADBEEF, 16)
    yaz(8, 8)
    yaz(35, 3)
    yaz(0xFFFFFFFFFFFFFFFF, 2)
    return 0
}
"#,
    );
    // 255 = 0xff; 5 = 101b; 0 → "0"; 8 = 10 (taban 8); 35 = 1·27 + 0·9 + 2·3 + 2 = "1022" (taban 3);
    // u64::MAX ikili tabanda 64 tane `1`.
    let birler = "1".repeat(64);
    assert_eq!(
        s,
        format!("ff 2\n101 3\n0 1\ndeadbeef 8\n10 2\n1022 4\n{birler} 64\n"),
        "u64_to_base sonuçları"
    );
}

#[test]
fn text_dec_to_u64() {
    let s = kos(
        "decu64",
        r#"@sys
use io, text

fn dene(s: *u8) -> u64 {
    let v: u64 = 77
    let ok: u64 = dec_to_u64(s, str_len(s), &v)
    print_u64(ok)
    print(":")
    if ok {
        print_u64(v)
    }
    newline()
    return 0
}

fn main() -> u64 {
    dene("123")
    dene("0")
    dene("007")
    dene("18446744073709551615")
    dene("18446744073709551616")
    dene("99999999999999999999")
    dene("12a")
    dene("")
    dene("-1")
    // n uzunluğu dizeyi keser: "123" dizesinin ilk iki baytı → 12.
    let v: u64 = 0
    print_u64(dec_to_u64("123", 2, &v))
    print(":")
    print_u64(v)
    newline()
    return 0
}
"#,
    );
    // u64::MAX geçerli; bir fazlası (…616) ve 20 tane 9 taşar; harf, boş dize ve eksi geçersiz.
    assert_eq!(
        s,
        "1:123\n1:0\n1:7\n1:18446744073709551615\n0:\n0:\n0:\n0:\n0:\n1:12\n",
        "dec_to_u64 sonuçları"
    );
}

#[test]
fn text_dec_to_i64() {
    let s = kos(
        "deci64",
        r#"@sys
use io, text

fn dene(s: *u8) -> u64 {
    let v: i64 = 77
    let ok: u64 = dec_to_i64(s, str_len(s), &v)
    print_u64(ok)
    print(":")
    if ok {
        print_i64(v)
    }
    newline()
    return 0
}

fn main() -> u64 {
    dene("-42")
    dene("42")
    dene("-0")
    dene("9223372036854775807")
    dene("9223372036854775808")
    dene("-9223372036854775808")
    dene("-9223372036854775809")
    dene("-")
    dene("")
    dene("--1")
    dene("+1")
    return 0
}
"#,
    );
    // i64 aralığı [-2^63, 2^63 - 1]: 9223372036854775808 yalnız eksiyle geçerli.
    // Yalnız '-' (rakamsız), çift eksi ve '+' geçersiz.
    assert_eq!(
        s,
        "1:-42\n1:42\n1:0\n1:9223372036854775807\n0:\n1:-9223372036854775808\n0:\n0:\n0:\n0:\n0:\n",
        "dec_to_i64 sonuçları"
    );
}

#[test]
fn text_fixed_to_dec() {
    let s = kos(
        "fixed",
        r#"@sys
use io, text

fn yaz(v: i64, d: u64) -> u64 {
    let buf: [u8; 48]
    let n: u64 = fixed_to_dec(v, d, &buf)
    print(&buf)
    print(" ")
    print_u64(n)
    newline()
    return 0
}

fn main() -> u64 {
    yaz(45000, 2)
    yaz(-5, 2)
    yaz(7, 0)
    yaz(0, 2)
    yaz(123, 1)
    yaz(-123456, 3)
    yaz(5, 4)
    yaz(-9223372036854775808, 2)
    return 0
}
"#,
    );
    // 45000/100 = 450,00; -5/100 = -0,05; 0 basamakta nokta yok; 0 → 0.00; 123/10 = 12.3;
    // -123456/1000 = -123.456; 5/10000 = 0.0005; i64::MIN/100 = -92233720368547758.08.
    assert_eq!(
        s,
        "450.00 6\n-0.05 5\n7 1\n0.00 4\n12.3 4\n-123.456 8\n0.0005 6\n-92233720368547758.08 21\n",
        "fixed_to_dec sonuçları"
    );
}

// ---------------------------------------------------------------- io

#[test]
fn io_print_ve_sayi() {
    let s = kos(
        "print",
        r#"@sys
use io

fn main() -> u64 {
    // print yazdığı bayt sayısını döner.
    let n: u64 = print("merhaba")
    newline()
    print_u64(n)
    newline()
    print_n("abcdef", 3)
    newline()
    print_u64(0)
    print(" ")
    print_u64(18446744073709551615)
    newline()
    print_i64(-7)
    print(" ")
    print_i64(0)
    print(" ")
    print_i64(-9223372036854775808)
    newline()
    print("")
    // eprint stderr'e gider; stdout'ta görünmemeli. (Testte stderr boş beklendiğinden
    // burada boş dizeyle çağrılır: dönüş 0.)
    print_u64(eprint(""))
    newline()
    return 0
}
"#,
    );
    assert_eq!(
        s,
        "merhaba\n7\nabc\n0 18446744073709551615\n-7 0 -9223372036854775808\n0\n",
        "print/print_n/print_u64/print_i64/newline çıktısı"
    );
}

#[test]
fn io_eprint_stderr_e_gider() {
    let p = proje(
        "eprint",
        r#"@sys
use io

fn main() -> u64 {
    eprint("uyari")
    print("tamam")
    return 0
}
"#,
    );
    let m = calistir(&p, "x86_64-linux-elf", None, b"");
    let v = calistir(&p, "vm", None, b"");
    for (o, hedef) in [(&m, "makine kodu"), (&v, "vm")] {
        assert_eq!(o.status.code(), Some(0), "{hedef}: 0 ile çıkmalı: {}", out(o));
        assert_eq!(o.stdout, b"tamam", "{hedef}: stdout yalnız `tamam` olmalı");
        assert_eq!(o.stderr, b"uyari", "{hedef}: stderr `uyari` olmalı");
    }
}

#[test]
fn io_print_padded() {
    let s = kos(
        "padded",
        r#"@sys
use io

fn main() -> u64 {
    print("[")
    print_padded("ab", 5, 1)
    print("][")
    print_padded("ab", 5, 0)
    print("][")
    print_padded("abcdefg", 3, 1)
    print("][")
    print_padded("abc", 3, 0)
    print("][")
    print_padded("", 2, 1)
    print("]")
    newline()
    return 0
}
"#,
    );
    // Genişlikten uzun dize kesilmez; tam genişlikte dolgu yok; boş dize iki boşluk.
    assert_eq!(s, "[   ab][ab   ][abcdefg][abc][  ]\n", "print_padded hizalaması");
}

/// stdin'i satır satır okur; her satırı `<uzunluk>[<satır>]` olarak basar, sonunda dönüşü.
const SATIR_PROG: &str = r#"@sys
use io

fn main() -> u64 {
    let r: LineReader
    line_init(&r, 0)
    let satir: [u8; 100]
    let n: i64 = line_next(&r, &satir, 100)
    while n >= 0 {
        print_i64(n)
        print("[")
        print(&satir)
        print("]")
        newline()
        n = line_next(&r, &satir, 100)
    }
    print_i64(n)
    newline()
    // EOF'tan sonra yine -1.
    print_i64(line_next(&r, &satir, 100))
    newline()
    return 0
}
"#;

#[test]
fn io_line_reader() {
    let p = proje("satir", SATIR_PROG);
    // Satır sonu olmayan son satır da döner; boş satır 0 uzunluktadır.
    let s = iki_hedef(&p, None, b"a\n\nbcd");
    assert_eq!(s, "1[a]\n0[]\n3[bcd]\n-1\n-1\n", "satırlar: a, boş, bcd, sonra EOF");
    let s = iki_hedef(&p, None, b"");
    assert_eq!(s, "-1\n-1\n", "boş girdide ilk çağrı EOF");
    let s = iki_hedef(&p, None, b"x\n");
    assert_eq!(s, "1[x]\n-1\n-1\n", "satır sonuyla biten girdi fazladan boş satır vermez");
    // Arabellek (4096) sınırını aşan girdi: 3000 satır "ab" (her biri 3 bayt, toplam 9000).
    let girdi = "ab\n".repeat(3000);
    let s = iki_hedef(&p, None, girdi.as_bytes());
    let beklenen = format!("{}-1\n-1\n", "2[ab]\n".repeat(3000));
    assert_eq!(s, beklenen, "arabellek sınırına düşen satırlar bölünmemeli");
}

#[test]
fn io_line_reader_uzun_satir() {
    let p = proje("uzun", SATIR_PROG);
    // 5000 baytlık satır max 100'e sığmaz → -2; döngü biter. Ardından gelen satıra geçilmez
    // çünkü program -2'de durur; ikinci çağrının davranışı aşağıdaki programda.
    let girdi = format!("{}\nson\n", "x".repeat(5000));
    let s = iki_hedef(&p, None, girdi.as_bytes());
    // -2'den sonra son çağrı uzun satırın geri kalanını atlamış olmalı ve "son"u okur (3).
    assert_eq!(s, "-2\n3\n", "uzun satır -2, sonraki çağrı bir sonraki satır");
    // Tam sınır: 99 bayt (max-1) sığar, 100 bayt sığmaz.
    let girdi = format!("{}\n{}\n", "y".repeat(99), "z".repeat(100));
    let s = iki_hedef(&p, None, girdi.as_bytes());
    assert_eq!(s, format!("99[{}]\n-2\n-1\n", "y".repeat(99)), "99 bayt sığar, 100 bayt -2");
}

#[test]
fn io_file_open_read() {
    let p = proje(
        "dosya",
        r#"@sys
use io

fn main() -> u64 {
    let fd: i64 = file_open_read("veri.txt")
    if fd < 0 {
        print("acilamadi")
        return 1
    }
    let r: LineReader
    line_init(&r, fd as u64)
    let satir: [u8; 64]
    while line_next(&r, &satir, 64) >= 0 {
        print(&satir)
        print("|")
    }
    print_u64(file_close(fd as u64))
    newline()
    // Olmayan dosya: -ENOENT (-2).
    print_i64(file_open_read("yok/boyle/bir/dosya"))
    newline()
    return 0
}
"#,
    );
    // Program uncle'ın çalıştığı dizinde (projenin üst dizini) çalışır.
    std::fs::write(p.parent().unwrap().join("veri.txt"), "bir\niki\nüç").unwrap();
    let s = iki_hedef(&p, None, b"");
    assert_eq!(s, "bir|iki|üç|0\n-2\n", "dosya satırları okunmalı; olmayan dosya -ENOENT");
}

// ---------------------------------------------------------------- args

/// Argümanları sorgulayan program. Yoksa `-` basar.
const ARGS_PROG: &str = r#"@sys
use io, args

fn yaz(s: *u8) -> u64 {
    if s == 0 {
        return print("-")
    }
    print("<")
    print(s)
    return print(">")
}

fn main() -> u64 {
    yaz(arg("input"))
    yaz(arg("repeat"))
    yaz(arg("yok"))
    yaz(arg("inp"))
    print(" ")
    print_u64(arg_has("input"))
    print_u64(arg_has("yok"))
    print(" ")
    print_u64(arg_pos_count())
    print(" ")
    yaz(arg_pos(0))
    yaz(arg_pos(1))
    yaz(arg_pos(2))
    newline()
    return 0
}
"#;

#[test]
fn args_isimli_ve_isimsiz() {
    let p = proje("args", ARGS_PROG);
    let s = iki_hedef(&p, Some("input:a.txt, repeat:5, b"), b"");
    assert_eq!(s, "<a.txt><5>-- 10 1 <b>--\n", "isimli ve isimsiz argümanlar");
    let s = iki_hedef(&p, None, b"");
    assert_eq!(s, "---- 00 0 ---\n", "argümansız çağrıda hepsi yok");
    // Birden çok isimsiz argüman, isimlilerin arasında; boş değerli isimli argüman.
    let s = iki_hedef(&p, Some("x, input:, y, repeat:1:2"), b"");
    assert_eq!(s, "<><1:2>-- 10 2 <x><y>-\n", "boş değer ve değerde ':' korunur");
}

#[test]
fn args_ayni_on_ek() {
    let p = proje("onek", ARGS_PROG);
    // `inputx:1` varken arg("input") yok; `in:2` varken arg("inp") yok (tam ad eşleşmesi).
    let s = iki_hedef(&p, Some("inputx:1, in:2"), b"");
    assert_eq!(s, "---- 00 0 ---\n", "ön eki aynı ama adı farklı argüman eşleşmemeli");
}

// ---------------------------------------------------------------- rand

#[test]
fn rand_xorshift_bilinen() {
    let s = kos(
        "rand",
        r#"@sys
use io, rand

fn main() -> u64 {
    let r: Rng
    rng_init(&r, 42)
    print_u64(rng_next(&r))
    newline()
    print_u64(rng_next(&r))
    newline()
    print_u64(rng_next(&r))
    newline()
    // Tohum 0 xorshift'i sıfırda kilitlerdi; sabit sıfır olmayan tohum kullanılır.
    rng_init(&r, 0)
    if r.s == 0 {
        print("sifir")
        newline()
    }
    if rng_next(&r) == 0 {
        print("sifir")
        newline()
    }
    return 0
}
"#,
    );
    // xorshift64* (Vigna): x ^= x >> 12; x ^= x << 25; x ^= x >> 27; çıktı x * 0x2545F4914F6CDD1D.
    // Tohum 42 ile ilk adım elle:
    //   x >> 12 = 0 → x = 42
    //   x << 25 = 42 · 2^25 = 1409286144; 42 ile örtüşen bit yok → x = 1409286186
    //   x >> 27 = ⌊1409286186 / 134217728⌋ = 10; düşük 6 bit 101010 ^ 001010 = 100000
    //   → x = 1409286144 + 32 = 1409286176
    // Çarpım ve sonraki iki adım bağımsız bir büyük tamsayı hesabıyla (Python, mod 2^64) bulundu:
    //   durumlar 1409286176, 47299340976525346, 142435135655313518
    //   çıktılar aşağıda.
    assert_eq!(
        s,
        "6255019084209693600\n14430073426741505498\n14575455857230217846\n",
        "rng_init(42) sonrası ilk üç xorshift64* değeri"
    );
}

#[test]
fn rand_below_aralikta() {
    let s = kos(
        "below",
        r#"@sys
use io, rand

fn main() -> u64 {
    let r: Rng
    rng_init(&r, rng_seed_os())
    let kotu: u64 = 0
    let gorulen: [u8; 10]
    for i in 0..1000 {
        let v: u64 = rng_below(&r, 10)
        if v >= 10 {
            kotu = kotu + 1
        } else {
            gorulen[v] = 1
        }
    }
    // n = 1: her zaman 0.
    for i in 0..100 {
        if rng_below(&r, 1) != 0 {
            kotu = kotu + 1
        }
    }
    let farkli: u64 = 0
    for i in 0..10 {
        farkli = farkli + gorulen[i]
    }
    print_u64(kotu)
    print(" ")
    // 1000 çekilişte 10 değerin hepsi görülmeli (birinin hiç çıkmama olasılığı ≈ 10 · 0.9^1000).
    print_u64(farkli)
    newline()
    return 0
}
"#,
    );
    assert_eq!(s, "0 10\n", "rng_below hep [0, n) aralığında ve bütün değerleri kapsar");
}

// ---------------------------------------------------------------- time

#[test]
fn time_monoton() {
    let s = kos(
        "time",
        r#"@sys
use io, time

fn main() -> u64 {
    let a: u64 = now_ns()
    let toplam: u64 = 0
    for i in 0..10000 {
        toplam = toplam + i
    }
    let b: u64 = now_ns()
    if b >= a {
        print("artan")
    }
    print(" ")
    if a > 0 {
        print("pozitif")
    }
    print(" ")
    // 2020-01-01 = 1577836800 sn; 2100-01-01 = 4102444800 sn.
    let w: u64 = wall_secs()
    if w > 1577836800 && w < 4102444800 {
        print("makul")
    }
    newline()
    return 0
}
"#,
    );
    assert_eq!(s, "artan pozitif makul\n", "monoton saat artar, duvar saati makul aralıkta");
}

/// Submodule klonlanmamışsa (git dizini boş bırakır) testler sessizce geçmez: yardımcı
/// `git submodule update --init` öneren adlandırılmış bir hatayla düşer.
#[test]
#[should_panic(expected = "klonlanmamış; depo kökünde `git submodule update --init` çalıştırın")]
fn paketler_klonlanmamissa_adiyla_duser() {
    let kok = temp_dir("bos-kok");
    std::fs::create_dir_all(kok.join("packages/erkin-contracts")).unwrap();
    common::packages_in(&kok);
}
