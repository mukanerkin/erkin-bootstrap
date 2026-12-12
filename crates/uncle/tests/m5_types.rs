//! M5 Görev 4: `types` kontratının türlü ilk değerli `static`'i (tasarım m5-thomas-hazirlik §3).
//! Yalnız tek dosyalı projeler; çok dosya (dosya başına katman, `pub struct`) Görev 5'in işi.
//!
//! Beklenen baytlar küçük sonlu (little-endian) düzenden elle hesaplanmıştır. Konumlar
//! `p.erkin:satır:sütun`, tam eşleşmeyle; sütunlar kaynak satırında elle sayılmıştır.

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
    let d = std::env::temp_dir().join(format!("uncle-m5t-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Kurulum dizini depodaki `contracts/`; kullanıcı dizini boş bir geçici dizin.
fn komut(alt: &str, dir: &Path) -> Output {
    let home = temp_dir("home");
    let contracts = std::fs::canonicalize(root().join("contracts")).expect("depo kökünde contracts/ olmalı");
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", home)
        .arg(alt)
        .arg(dir)
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Geçici `p` projesi: config katmanı `sys`, kontrat `types`, giriş `kaynak`.
fn yeni(kaynak: &str) -> PathBuf {
    let dir = temp_dir("p").join("p");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/config.erkin"), "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [types]\n").unwrap();
    std::fs::write(dir.join("src/p.erkin"), kaynak).unwrap();
    dir
}

/// `uncle run` 0 ile çıkmalı ve teşhis olmamalı; başka bir değer düşen denetimin numarasıdır.
fn gecer(kaynak: &str, gerekce: &str) {
    let o = komut("run", &yeni(kaynak));
    assert!(o.stderr.is_empty(), "teşhis olmamalı ({gerekce}): {}", out(&o));
    assert_eq!(o.status.code(), Some(0), "{gerekce}: çıkış kodu düşen denetimin numarası: {}", out(&o));
}

/// `types` kontratının E0045 teşhisi: çıkış 2, stdout boş, çıktı yok; konum ve mesaj parçaları.
fn red(kaynak: &str, konum: &str, parcalar: &[&str]) -> String {
    let dir = yeni(kaynak);
    let o = komut("check", &dir);
    assert_eq!(o.status.code(), Some(2), "teşhis çıkış kodu 2 olmalı: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout boş olmalı: {}", out(&o));
    assert!(!dir.join("target").exists(), "teşhiste çıktı yazılmamalı");
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(e.contains("E0045") && e.contains("types"), "`types` kontratının E0045 teşhisi: {e}");
    assert!(e.contains(&format!("p.erkin:{konum}\n")), "konum {konum} olmalı: {e}");
    for p in parcalar {
        assert!(e.contains(p), "mesaj `{p}` içermeli: {e}");
    }
    e
}

#[test]
fn turlu_ilk_deger_u32_dizi() {
    // 0x01020304 küçük sonlu: 04 03 02 01; 5: 05 00 00 00.
    gecer(
        "@sys
static K: [u32; 2] = [0x01020304, 5]
fn main() -> u64 {
    if K[0] != 0x01020304 { return 1 }
    if K[1] != 5 { return 2 }
    let a: word = &K as word
    if load8(a) != 4 { return 3 }
    if load8(a + 3) != 1 { return 4 }
    if load32(a) != 0x01020304 { return 5 }
    if load32(a + 4) != 5 { return 6 }
    K[1] = 7
    if K[1] != 7 { return 7 }
    return 0
}
",
        "türlü dizi ilk değeri küçük sonlu baytlara inmeli ve yazılabilir olmalı",
    );
}

#[test]
fn turlu_ilk_deger_skaler() {
    // Skaler static 8 baytlık yuvada kanonik 64 bit değer: -3 → 0xFFFF_FFFF_FFFF_FFFD.
    gecer(
        "@sys
static s: u16 = 300
static n: i16 = -3
static w: word = 7
static z: u64 = 0xFFFFFFFFFFFFFFFF
static m: i64 = -9223372036854775808
static e: u32
fn main() -> u64 {
    if s != 300 { return 1 }
    if n != -3 { return 2 }
    if (n as word) >> 63 != 1 { return 3 }
    if w != 7 { return 4 }
    if z != 0xFFFFFFFFFFFFFFFF { return 5 }
    if (m as word) != 0x8000000000000000 { return 6 }
    if e != 0 { return 7 }
    s = s + 1
    if s != 301 { return 8 }
    let a: word = &s as word
    if load64(a) != 301 { return 9 }
    return 0
}
",
        "skaler ilk değerler okunmalı ve atanabilmeli",
    );
}

#[test]
fn turlu_ilk_deger_isaretli_dizi_ve_eksik_oge() {
    // [i16; 3] = [-1, 2]: ff ff 02 00 00 00 (eksik öğe sıfır).
    gecer(
        "@sys
static t: [i16; 3] = [-1, 2]
static b: [u8; 4] = []
fn main() -> u64 {
    if t[0] != -1 { return 1 }
    if t[1] != 2 { return 2 }
    if t[2] != 0 { return 3 }
    let a: word = &t as word
    if load16(a) != 0xFFFF { return 4 }
    if load32(&b as word) != 0 { return 5 }
    return 0
}
",
        "işaretli öğeler kendi genişliğinde ikiye tümleyen, eksik öğeler sıfır",
    );
}

#[test]
fn turlu_ilk_deger_sigmaz() {
    // "static b: u8 = 256": `256` 16. sütunda.
    red("@sys\nstatic b: u8 = 256\nfn main() -> u64 { return b }\n", "2:16", &["`256` literali", "`u8`", "sığmıyor"]);
    // "static n: u8 = -1": `-` 16. sütunda.
    red("@sys\nstatic n: u8 = -1\nfn main() -> u64 { return n }\n", "2:16", &["`-1` literali", "`u8`", "sığmıyor"]);
    // Dizi öğesi: "static t: [i8; 2] = [1, 128]": `128` 25. sütunda.
    red("@sys\nstatic t: [i8; 2] = [1, 128]\nfn main() -> u64 { return 0 }\n", "2:25", &["`128` literali", "`i8`", "sığmıyor"]);
}

#[test]
fn turlu_ilk_deger_fazla_oge() {
    // "static t: [u8; 2] = [1, 2, 3]": fazla olan ilk öğe `3`, 28. sütunda.
    red("@sys\nstatic t: [u8; 2] = [1, 2, 3]\nfn main() -> u64 { return 0 }\n", "2:28", &["`t`", "3 öğe", "`[u8; 2]`"]);
}

#[test]
fn yapi_ilk_degeri_yok() {
    // "static g: S = 5": ilk değer `5` 15. sütunda.
    red("@sys\nstruct S { a: u8 }\nstatic g: S = 5\nfn main() -> u64 { return 0 }\n", "3:15", &["`g`", "M5'te yok"]);
    // Yapı dizisi de: "static h: [S; 2] = [1]": liste 20. sütunda.
    red("@sys\nstruct S { a: u8 }\nstatic h: [S; 2] = [1]\nfn main() -> u64 { return 0 }\n", "3:20", &["`h`", "M5'te yok"]);
    // Dize ilk değeri: "static d: [u8; 4] = \"abc\"": dize 21. sütunda.
    red("@sys\nstatic d: [u8; 4] = \"abc\"\nfn main() -> u64 { return 0 }\n", "2:21", &["`d`", "dize", "M5'te yok"]);
}

#[test]
fn ilk_deger_bicimi_yanlis() {
    // Skaler türe liste: "static s: u32 = [1]", liste 17. sütunda.
    red("@sys\nstatic s: u32 = [1]\nfn main() -> u64 { return 0 }\n", "2:17", &["`s`", "liste"]);
    // Diziye skaler: "static t: [u8; 2] = 5", `5` 21. sütunda.
    red("@sys\nstatic t: [u8; 2] = 5\nfn main() -> u64 { return 0 }\n", "2:21", &["`t`", "liste"]);
    // Literal olmayan ilk değer: "static s: u32 = 1 + 2", ikili düğüm sol işlenenin başı (17).
    red("@sys\nstatic s: u32 = 1 + 2\nfn main() -> u64 { return 0 }\n", "2:17", &["`s`", "literal"]);
    // Ad da literal değil: "static t: [u64; 2] = [1, x]", `x` 26. sütunda.
    red("@sys\nstatic t: [u64; 2] = [1, x]\nfn main() -> u64 { return 0 }\n", "2:26", &["`t`", "literal"]);
}
