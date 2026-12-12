//! Basamak 1.5 Görev 2: `match` ve `enum` kontratları (tasarım b15-yazim-kolayliklari §4).
//!
//! Her geçen program iki hedefte (`x86_64-linux-elf` ve `vm`) koşar ve aynı çıkış kodunu
//! vermelidir. Programlar başarıyı 0 ile bildirir; başka bir değer düşen denetimin numarasıdır.
//! Teşhis testleri `uncle check` ile konumu (`dosya:satır:sütun`, sütunlar elle sayılmıştır)
//! ve mesaj parçalarını doğrular.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Depo kökü (`crates/uncle` iki seviye yukarıda).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // Sayaç, aynı etiketi seçen iki testin dizinlerini ayırır.
    static SAYAC: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = SAYAC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b15k-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Kurulum dizinleri depodaki `contracts/` ve `lib/`; kullanıcı dizini boş bir geçici dizin.
fn uncle(args: &[&str]) -> Output {
    let home = temp_dir("home");
    let contracts = std::fs::canonicalize(root().join("contracts")).expect("depo kökünde contracts/ olmalı");
    let lib = std::fs::canonicalize(root().join("lib")).expect("depo kökünde lib/ olmalı");
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("UNCLE_LIB_DIR", lib)
        .env("ERKIN_HOME", home)
        .args(args)
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Geçici `p` projesi. `dosyalar`: `src/`'ye göreli ad ve içerik; ilki giriş dosyası `p.erkin` olmalı.
fn proje(katman: &str, kontratlar: &str, dosyalar: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir("p").join("p");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let config = format!("layer = {katman}\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [{kontratlar}]\n");
    std::fs::write(dir.join("src/config.erkin"), config).unwrap();
    for (ad, icerik) in dosyalar {
        std::fs::write(dir.join("src").join(ad), icerik).unwrap();
    }
    dir
}

/// Program iki hedefte de teşhissiz 0 ile çıkmalı.
fn gecer_dizin(dir: &Path, gerekce: &str) {
    let d = dir.to_str().unwrap();
    for hedef in ["target:x86_64-linux-elf", "target:vm"] {
        let o = uncle(&["run", d, "with", hedef]);
        assert!(o.stderr.is_empty(), "teşhis olmamalı ({gerekce}, {hedef}): {}", out(&o));
        assert_eq!(o.status.code(), Some(0), "{gerekce} ({hedef}): çıkış kodu düşen denetimin numarası: {}", out(&o));
    }
}

/// Tek dosyalı, `@metal`, `[while, for, match, enum]` program iki hedefte 0 ile çıkmalı.
fn gecer(kaynak: &str, gerekce: &str) {
    gecer_dizin(&proje("metal", "while, for, match, enum", &[("p.erkin", kaynak)]), gerekce);
}

/// Kontrat teşhisi: çıkış 2, stdout boş, çıktı yok; kod, konum ve mesaj parçaları.
fn red_dizin(dir: &Path, kod: &str, konum: &str, parcalar: &[&str]) -> String {
    let o = uncle(&["check", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "teşhis çıkış kodu 2 olmalı: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout boş olmalı: {}", out(&o));
    assert!(!dir.join("target").exists(), "teşhiste çıktı yazılmamalı");
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(e.starts_with(&format!("hata[{kod}]")), "{kod} bekleniyordu: {e}");
    assert!(e.contains(&format!("{konum}\n")), "konum {konum} olmalı: {e}");
    for p in parcalar {
        assert!(e.contains(p), "mesaj `{p}` içermeli: {e}");
    }
    e
}

fn red(kaynak: &str, konum: &str, parcalar: &[&str]) -> String {
    let dir = proje("metal", "while, for, match, enum", &[("p.erkin", kaynak)]);
    red_dizin(&dir, "E0045", &format!("p.erkin:{konum}"), parcalar)
}

// ---- match ----

#[test]
fn match_temel() {
    // İfade yan etkili bir çağrıdır: her `match` onu bir kez çağırmalı.
    gecer(
        "@metal
static sayac[8]

fn f(x) {
    store64(sayac, load64(sayac) + 1)
    return x
}

fn sinif(x) {
    let r = 0
    match f(x) {
        1, 2 => { r = 10 }
        3 => {
            r = 20
        }
        _ => { r = 30 }
    }
    return r
}

fn main() {
    if sinif(1) != 10 { return 1 }
    if sinif(2) != 10 { return 2 }
    if sinif(3) != 20 { return 3 }
    if sinif(7) != 30 { return 4 }
    if sinif(0) != 30 { return 5 }
    if load64(sayac) != 5 { return 6 }
    return 0
}
",
        "ilk eşleşen kol koşmalı, ifade bir kez hesaplanmalı",
    );
}

#[test]
fn match_varsayilansiz() {
    gecer(
        "@metal
fn sinif(x) {
    let r = 5
    match x {
        1 => { r = 10 }
        2 => { r = 20 }
    }
    return r
}

fn main() {
    if sinif(1) != 10 { return 1 }
    if sinif(2) != 20 { return 2 }
    if sinif(3) != 5 { return 3 }
    // İki match aynı fonksiyonda: üretilen adlar çakışmamalı.
    let k = 0
    match 2 { 2 => { k = k + 1 } }
    match 3 { 3 => { k = k + 1 } }
    if k != 2 { return 4 }
    return 0
}
",
        "eşleşmeyen durumda hiçbir kol koşmamalı",
    );
}

#[test]
fn match_negatif_desen() {
    gecer(
        "@metal
fn isaret(x) {
    match x {
        -1 => { return 1 }
        0 => { return 2 }
        1 => { return 3 }
        _ => { return 4 }
    }
    return 9
}

fn main() {
    if isaret(0 - 1) != 1 { return 1 }
    if isaret(0) != 2 { return 2 }
    if isaret(1) != 3 { return 3 }
    if isaret(0 - 2) != 4 { return 4 }
    return 0
}
",
        "-1 deseni eksi biri eşlemeli",
    );
}

#[test]
fn match_icinde_match_ve_dongu() {
    // Kollar içinde başka match ve while: etiketler çakışmamalı, düşme olmamalı.
    gecer(
        "@metal
fn g(a, b) {
    let r = 0
    match a {
        1 => {
            match b {
                1 => { r = 11 }
                _ => { r = 19 }
            }
        }
        2 => {
            let i = 0
            while i < b {
                r = r + 2
                i = i + 1
            }
        }
    }
    return r
}

fn main() {
    if g(1, 1) != 11 { return 1 }
    if g(1, 5) != 19 { return 2 }
    if g(2, 3) != 6 { return 3 }
    if g(3, 3) != 0 { return 4 }
    return 0
}
",
        "iç içe match ve döngü",
    );
}

#[test]
fn match_hatalari() {
    // Konumlar: hatalı desenin ya da `_`'nin kendisi.
    red(
        "@metal
fn main() {
    match 1 {
        1 => { return 0 }
        2, 1 => { return 1 }
    }
    return 0
}
",
        "5:12",
        &["`match`", "aynı desen"],
    );
    red(
        "@metal
fn main() {
    match 1 {
        -3, -3 => { return 1 }
    }
    return 0
}
",
        "4:13",
        &["aynı desen"],
    );
    red(
        "@metal
fn main() {
    match 1 {
        _ => { return 0 }
        2 => { return 1 }
    }
    return 0
}
",
        "5:9",
        &["`_`", "sonda"],
    );
    red(
        "@metal
fn main() {
    match 1 {
        1, _ => { return 1 }
    }
    return 0
}
",
        "4:12",
        &["`_`", "tek başına"],
    );
    red(
        "@metal
fn main() {
    match 1 {
    }
    return 0
}
",
        "3:5",
        &["boş"],
    );
    red(
        "@metal
fn main() {
    let y = 2
    match 1 {
        y => { return 1 }
    }
    return 0
}
",
        "5:9",
        &["desen"],
    );
    red(
        "@metal
fn main() {
    match 1 {
        1 + 1 => { return 1 }
    }
    return 0
}
",
        "4:9",
        &["desen"],
    );
}

// ---- enum ----

#[test]
fn enum_degerleri() {
    gecer(
        "@metal
enum R { A, B, C = 5, D }

enum Renk {
    Kirmizi
    Yesil = 10,
    Mavi,
}

fn main() {
    if R.A != 0 { return 1 }
    if R.B != 1 { return 2 }
    if R.C != 5 { return 3 }
    if R.D != 6 { return 4 }
    if Renk.Kirmizi != 0 { return 5 }
    if Renk.Yesil != 10 { return 6 }
    if Renk.Mavi != 11 { return 7 }
    return 0
}
",
        "enum değerleri 0'dan başlamalı, `= N` sonrakini N+1'den sürdürmeli",
    );
}

#[test]
fn enum_match_ile() {
    gecer(
        "@metal
enum R { A, B, C = 5, D }

fn ad(r) {
    match r {
        R.A => { return 1 }
        R.B, R.D => { return 2 }
        R.C => { return 3 }
    }
    return 0
}

fn main() {
    if ad(R.A) != 1 { return 1 }
    if ad(R.B) != 2 { return 2 }
    if ad(R.C) != 3 { return 3 }
    if ad(6) != 2 { return 4 }
    if ad(4) != 0 { return 5 }
    return 0
}
",
        "enum değerleri desen olmalı",
    );
}

#[test]
fn enum_match_ile_ters_sira() {
    // `match` `enum`'dan önce listelense de `R.A` desenleri çalışmalı.
    let dir = proje(
        "metal",
        "while, match, enum",
        &[(
            "p.erkin",
            "@metal
enum R { A, B }

fn main() {
    match R.B {
        R.A => { return 1 }
        R.B => { return 0 }
    }
    return 2
}
",
        )],
    );
    gecer_dizin(&dir, "[match, enum] sırası");
}

#[test]
fn enum_cok_dosya() {
    let a = "@metal
pub enum Ton { Do, Re = 7, Mi }
enum Gizli { X = 40 }

pub fn gizli_x() {
    return Gizli.X
}
";
    let dir = proje(
        "metal",
        "while, for, match, enum",
        &[
            (
                "p.erkin",
                "@metal
use a

enum Gizli { X = 3 }

fn main() {
    if Ton.Do != 0 { return 1 }
    if Ton.Re != 7 { return 2 }
    if Ton.Mi != 8 { return 3 }
    // Dosyaya özel enum'lar çakışmaz.
    if Gizli.X != 3 { return 4 }
    if gizli_x() != 40 { return 5 }
    return 0
}
",
            ),
            ("a.erkin", a),
        ],
    );
    gecer_dizin(&dir, "pub enum use ile görünmeli, özel enum'lar çakışmamalı");

    // Özel enum başka dosyadan.
    let dir = proje(
        "metal",
        "while, for, match, enum",
        &[
            (
                "p.erkin",
                "@metal
use a

fn main() {
    return Gizli.X
}
",
            ),
            ("a.erkin", a),
        ],
    );
    red_dizin(&dir, "E0045", "p.erkin:5:12", &["`Gizli`", "src/a.erkin", "özel", "pub enum"]);

    // `use` edilmemiş dosyanın pub enum'u.
    let dir = proje(
        "metal",
        "while, for, match, enum",
        &[
            (
                "p.erkin",
                "@metal
use b

fn main() {
    return Ton.Re
}
",
            ),
            ("a.erkin", a),
            ("b.erkin", "@metal\npub fn bos() {\n    return 0\n}\n"),
        ],
    );
    red_dizin(&dir, "E0045", "p.erkin:5:12", &["`Ton`", "src/a.erkin", "use a"]);

    // İki dosyada aynı pub enum adı.
    let dir = proje(
        "metal",
        "while, for, match, enum",
        &[
            ("p.erkin", "@metal\nuse a\n\npub enum Ton { Si }\n\nfn main() {\n    return 0\n}\n"),
            ("a.erkin", a),
        ],
    );
    red_dizin(&dir, "E0045", "src/a.erkin:2:5", &["`Ton`", "src/p.erkin", "pub enum", "tek"]);
}

#[test]
fn enum_hatalari() {
    red(
        "@metal
enum R { A, B }

fn main() {
    return R.C
}
",
        "5:12",
        &["`R`", "`C`", "üye"],
    );
    red(
        "@metal
enum R { A, B, A }

fn main() {
    return 0
}
",
        "2:16",
        &["`A`", "iki kez"],
    );
    red(
        "@metal
enum R { A = 2, B = 1, C }

fn main() {
    return 0
}
",
        "2:24",
        &["`C`", "`A`", "2"],
    );
    red(
        "@metal
enum R { A = 1 + 1 }

fn main() {
    return 0
}
",
        "2:14",
        &["tamsayı"],
    );
    red(
        "@metal
enum R { }

fn main() {
    return 0
}
",
        "2:1",
        &["boş"],
    );
    red(
        "@metal
enum R { A }
enum R { B }

fn main() {
    return 0
}
",
        "3:1",
        &["`R`", "iki kez"],
    );
}

#[test]
fn enum_types_sirasi() {
    let kaynak = "@sys
enum R { A, B = 5 }

struct Nokta {
    x: u32,
    y: u32,
}

fn main() -> u64 {
    let n: Nokta
    n.x = R.B
    n.y = 2
    let r: u32 = R.A
    match n.x {
        R.A => { return 1 }
        R.B => { return r as u64 }
    }
    return 3
}
";
    // [enum, types] çalışır.
    gecer_dizin(&proje("sys", "while, for, enum, match, types", &[("p.erkin", kaynak)]), "[enum, types] sırası");
    // [types, enum]: sessiz yanlış değer değil, anlaşılır teşhis.
    let dir = proje("sys", "while, for, match, types, enum", &[("p.erkin", kaynak)]);
    red_dizin(&dir, "E0045", "p.erkin:2:1", &["`types` kontratı", "`enum` kontratı `types`'tan önce listelenmeli: contracts = [enum, types]"]);
}

// ---- karakter sabiti ve `const` desenleri (Görev 1 ile) ----

#[test]
fn match_karakter_ve_const_deseni() {
    gecer(
        "@metal
const ARTI = '+'
const EKSI_BIR = -1

fn islem(c) {
    match c {
        ARTI => { return 1 }
        '-', '\\n' => { return 2 }
        EKSI_BIR => { return 3 }
        _ => { return 4 }
    }
    return 9
}

fn main() {
    if islem(43) != 1 { return 1 }
    if islem(45) != 2 { return 2 }
    if islem(10) != 2 { return 3 }
    if islem(0 - 1) != 3 { return 4 }
    if islem('a') != 4 { return 5 }
    return 0
}
",
        "karakter sabiti ve const desen olmalı",
    );
    // `const` literal olduğu için aynı değerli karakter sabitiyle çakışır.
    red(
        "@metal
const ARTI = '+'

fn main() {
    match 1 {
        ARTI => { return 1 }
        43 => { return 2 }
    }
    return 0
}
",
        "7:9",
        &["aynı desen"],
    );
}

// ---- break / continue ----

#[test]
fn while_break() {
    gecer(
        "@metal
fn main() {
    let i = 0
    while 1 {
        if i == 7 { break }
        i = i + 1
    }
    if i != 7 { return 1 }
    // Koşulu hiç tutmayan döngüde break koşmaz.
    while 0 { break }
    return 0
}
",
        "break döngüden çıkmalı",
    );
}

#[test]
fn while_continue() {
    gecer(
        "@metal
fn main() {
    let i = 0
    let t = 0
    while i < 10 {
        i = i + 1
        if (i & 1) == 0 { continue }
        t = t + i
    }
    // 1 + 3 + 5 + 7 + 9
    if t != 25 { return 1 }
    return 0
}
",
        "continue koşula dönmeli",
    );
}

#[test]
fn for_continue_sayaci_artirir() {
    gecer(
        "@metal
fn main() {
    let t = 0
    for i in 0..5 {
        if i == 2 { continue }
        t = t + i
    }
    if t != 8 { return 1 }
    let n = 0
    for j in 0..100 {
        if j == 4 { break }
        n = n + 1
    }
    if n != 4 { return 2 }
    return 0
}
",
        "for'da continue sayacı artırmalı, break çıkmalı",
    );
}

#[test]
fn ic_ice_break() {
    gecer(
        "@metal
fn main() {
    let dis = 0
    let ic = 0
    for i in 0..3 {
        let j = 0
        while 1 {
            if j == 2 { break }
            j = j + 1
            ic = ic + 1
        }
        if i == 1 { continue }
        dis = dis + 1
    }
    if ic != 6 { return 1 }
    if dis != 2 { return 2 }
    return 0
}
",
        "iç döngünün break'i yalnız içten çıkmalı",
    );
}

#[test]
fn match_icinde_break() {
    gecer(
        "@metal
fn main() {
    let i = 0
    let t = 0
    while 1 {
        i = i + 1
        match i {
            2 => { continue }
            5 => { break }
            _ => { t = t + i }
        }
    }
    // 1 + 3 + 4
    if t != 8 { return 1 }
    if i != 5 { return 2 }
    return 0
}
",
        "match kolundaki break/continue dış döngüye bağlanmalı",
    );
}

/// B1.5 öncesi `while`/`for` kontratları (bind_jumps'sız); bayt özdeşliği bunlara karşı ölçülür.
const ESKI_WHILE: &str = r#"@metal

// `while <koşul> { <gövde> }` — varsayılan biçim (parse yazılmaz): form = [koşul, gövde].
contract while {
    keywords [while]

    // top: koşulu değerlendir; sıfırsa bitişe atla; gövde; başa dön.
    lower(form) {
        let cond = meta.list_get(form, 0)
        let body = meta.list_get(form, 1)
        let top = meta.new_label()
        let end = meta.new_label()
        let b = meta.block()
        meta.block_push(b, meta.label(top))
        meta.block_push(b, meta.if_not_goto(cond, end))
        meta.block_push(b, body)
        meta.block_push(b, meta.goto(top))
        meta.block_push(b, meta.label(end))
        return b
    }
}
"#;
const ESKI_FOR: &str = r#"@metal

// `for i in a..b { <gövde> }` — a dahil, b hariç. `b` döngü başında bir kez
// değerlendirilir ve üretilmiş bir değişkende tutulur.
contract for {
    keywords [for]

    parse(cur) {
        let i = meta.parse_ident(cur)
        meta.expect_word(cur, "in")
        let from = meta.parse_expr(cur)
        meta.expect_symbol(cur, "..")
        let to = meta.parse_expr(cur)
        let body = meta.parse_block(cur)
        let f = meta.list()
        meta.list_push(f, i)
        meta.list_push(f, from)
        meta.list_push(f, to)
        meta.list_push(f, body)
        return f
    }

    lower(form) {
        let i = meta.list_get(form, 0)
        let from = meta.list_get(form, 1)
        let to = meta.list_get(form, 2)
        let body = meta.list_get(form, 3)
        let end = meta.new_name()
        let top = meta.new_label()
        let done = meta.new_label()
        let b = meta.block()
        // Aynı fonksiyonda ikinci `for i`: ad zaten bildirilmiş, atama üret.
        if meta.declared(i) {
            meta.block_push(b, meta.assign(i, from))
        } else {
            meta.block_push(b, meta.let(i, from))
        }
        meta.block_push(b, meta.let(end, to))
        meta.block_push(b, meta.label(top))
        meta.block_push(b, meta.if_not_goto(meta.binary("<", meta.name(i), meta.name(end)), done))
        meta.block_push(b, body)
        meta.block_push(b, meta.assign(i, meta.binary("+", meta.name(i), meta.int(1))))
        meta.block_push(b, meta.goto(top))
        meta.block_push(b, meta.label(done))
        return b
    }
}
"#;

fn kopyala(kaynak: &Path, hedef: &Path) {
    std::fs::create_dir_all(hedef).unwrap();
    for g in std::fs::read_dir(kaynak).unwrap() {
        let g = g.unwrap();
        let yol = g.path();
        if yol.is_dir() {
            kopyala(&yol, &hedef.join(g.file_name()));
        } else {
            std::fs::copy(&yol, hedef.join(g.file_name())).unwrap();
        }
    }
}

/// Projeyi verilen kurulum kontrat dizinine karşı derler, ikiliyi döndürür.
fn derle(proje: &Path, kontratlar: &Path) -> Vec<u8> {
    let ad = proje.file_name().unwrap().to_str().unwrap().to_string();
    let dir = temp_dir("bayt").join(&ad);
    kopyala(proje, &dir);
    let o = Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", kontratlar)
        .env("UNCLE_LIB_DIR", root().join("lib"))
        .env("ERKIN_HOME", temp_dir("home"))
        .arg("compile")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(o.status.success(), "{ad} derlenmeli: {}", out(&o));
    std::fs::read(dir.join("target").join(&ad)).unwrap()
}

#[test]
fn break_kullanmayan_dongu_bayt_ozdes() {
    let yeni = std::fs::canonicalize(root().join("contracts")).unwrap();
    let eski = temp_dir("eski-kontrat");
    kopyala(&yeni, &eski);
    std::fs::write(eski.join("while.erkin"), ESKI_WHILE).unwrap();
    std::fs::write(eski.join("for.erkin"), ESKI_FOR).unwrap();
    for p in ["tests/m3/dongu", "tests/m3/iki_for", "tests/m3/genislet", "tests/m3/uses_ile", "tests/m43/sha256"] {
        let proje = root().join(p);
        assert_eq!(derle(&proje, &eski), derle(&proje, &yeni), "{p}: break kullanmayan döngünün ikilisi değişmemeli");
    }
}
