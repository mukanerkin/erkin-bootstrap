//! M4-2 Görev 1'in temel sınamaları: kurulumla gelen `types` kontratı tamsayı türlerini
//! anlamlandırır (başa saran aritmetik, işaretli karşılaştırma ve bölme, örtük genişletme,
//! daraltma ve katman teşhisleri) ve türsüz koda dokunmaz.
//! Ortam değişkenleri yalnız alt sürece verilir.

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
    let d = std::env::temp_dir().join(format!("uncle-m42t-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
    std::fs::canonicalize(root().join("contracts")).expect("depo kökünde contracts/ olmalı")
}

/// Kurulum dizini depodaki `contracts/`; kullanıcı dizini boş bir geçici dizin.
fn uncle() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_uncle"));
    c.env("UNCLE_CONTRACTS_DIR", contracts_dir()).env("ERKIN_HOME", temp_dir("home"));
    c
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// `tests/m42/temel/<ad>` projesini (cache/target hariç) geçici bir dizine kopyalar.
fn kopyala(ad: &str) -> PathBuf {
    fn rec(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let name = e.file_name();
            if name == "cache" || name == "target" {
                continue;
            }
            let (f, t) = (e.path(), to.join(&name));
            if f.is_dir() { rec(&f, &t) } else { std::fs::copy(&f, &t).map(|_| ()).unwrap() }
        }
    }
    let to = temp_dir(ad).join(ad);
    rec(&root().join("tests/m42/temel").join(ad), &to);
    to
}

/// `tur` projesini kopyalar, girişine `kaynak` yazar; `liste` verilirse config'teki listeyi değiştirir.
fn tur(kaynak: &str, liste: Option<&str>) -> PathBuf {
    let dir = kopyala("tur");
    std::fs::write(dir.join("src/tur.erkin"), kaynak).unwrap();
    if let Some(l) = liste {
        let yol = dir.join("src/config.erkin");
        let cfg = std::fs::read_to_string(&yol).unwrap();
        std::fs::write(&yol, cfg.replace("contracts = [types]", &format!("contracts = {l}"))).unwrap();
    }
    dir
}

fn komut(alt: &str, dir: &Path) -> Output {
    uncle().arg(alt).arg(dir).output().unwrap()
}

/// `kaynak`ı `contracts = [types]` ile çalıştırır ve çıkış kodunu döndürür.
fn kos(kaynak: &str) -> i32 {
    let o = komut("run", &tur(kaynak, None));
    assert!(o.stderr.is_empty(), "teşhis olmamalı: {}", out(&o));
    o.status.code().unwrap_or_else(|| panic!("çıkış kodu yok: {}", out(&o)))
}

/// Teşhis beklenir: çıkış 2, stdout boş, çıktı dosyası yazılmamış; stderr döner.
fn teshis(kaynak: &str) -> String {
    let dir = tur(kaynak, None);
    let o = komut("compile", &dir);
    assert_eq!(o.status.code(), Some(2), "teşhis çıkış kodu 2 olmalı: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout boş olmalı: {}", out(&o));
    assert!(!dir.join("target").exists(), "teşhiste çıktı yazılmamalı");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn u8_basa_sarar() {
    let k = kos("@metal\nfn main() {\n    let x: u8 = 255\n    x = x + 1\n    return x\n}\n");
    assert_eq!(k, 0, "u8 255 + 1 başa sarıp 0 olmalı");
}

#[test]
fn u8_sifirdan_eksi_bir() {
    let k = kos("@metal\nfn main() {\n    let x: u8 = 0\n    x = x - 1\n    return x\n}\n");
    assert_eq!(k, 255, "u8 0 - 1 başa sarıp 255 olmalı");
}

#[test]
fn i8_basa_sarar() {
    let k = kos("@metal\nfn main() {\n    let y: i8 = 127\n    y = y + 1\n    return y as u8\n}\n");
    assert_eq!(k, 128, "i8 127 + 1 = -128, u8 olarak 128 olmalı");
}

#[test]
fn u32_dondurme() {
    let k = kos(
        "@metal\nfn rotr(x: u32, n: u32) -> u32 {\n    return (x >> n) | (x << (32 - n))\n}\nfn main() {\n    let r = rotr(0x80000001 as u32, 1)\n    return r >> 24\n}\n",
    );
    assert_eq!(k, 0xC0, "rotr(0x80000001, 1) = 0xC0000000, üst bayt 192 olmalı");
}

#[test]
fn isaretli_karsilastirma() {
    let k = kos("@metal\nfn main() {\n    let a: i32 = -1\n    return a < 1\n}\n");
    assert_eq!(k, 1, "i32 -1 < 1 doğru olmalı (işaretsizde 0 olurdu)");
    let k = kos("@metal\nfn main() {\n    let a: i32 = -1\n    return a > 1\n}\n");
    assert_eq!(k, 0, "i32 -1 > 1 yanlış olmalı");
}

#[test]
fn isaretli_bolme() {
    let k = kos("@metal\nfn main() {\n    let a: i32 = -7\n    return (a / 2) as u8\n}\n");
    assert_eq!(k, 253, "-7 / 2 = -3, u8 olarak 253 olmalı");
    let k = kos("@metal\nfn main() {\n    let a: i32 = -7\n    return (a % 2) as u8\n}\n");
    assert_eq!(k, 255, "-7 % 2 = -1, u8 olarak 255 olmalı");
}

#[test]
fn genisletme_ortuk() {
    let k = kos("@metal\nfn main() {\n    let a: u8 = 200\n    let b: u32 = a\n    return b\n}\n");
    assert_eq!(k, 200, "u8 → u32 örtük genişletme değeri korumalı");
}

#[test]
fn daraltma_teshis() {
    let e = teshis("@metal\nfn main() {\n    let a: u64 = 1\n    let b: u32 = a\n    return b\n}\n");
    assert!(e.contains("E0045") && e.contains("types"), "types kontratının E0045'i beklenir: {e}");
    assert!(e.contains("u64") && e.contains("u32") && e.contains("as"), "mesaj iki türü ve `as`'ı anmalı: {e}");
    assert!(e.contains("tur.erkin:4:18"), "konum değer ifadesi olmalı: {e}");
}

#[test]
fn sys_tursuz_parametre() {
    let e = teshis("@sys\nfn f(a) -> u64 {\n    return 1\n}\nfn main() -> u64 {\n    return f(1)\n}\n");
    assert!(e.contains("E0045") && e.contains("types"), "types kontratının E0045'i beklenir: {e}");
    assert!(e.contains("`a`") && e.contains("tür"), "mesaj parametre adını ve `tür`ü anmalı: {e}");
    assert!(e.contains("tur.erkin:2:6"), "konum parametre olmalı: {e}");
}

#[test]
fn sigmayan_literal_teshis() {
    let e = teshis("@metal\nfn main() {\n    let x: u8 = 256\n    return x\n}\n");
    assert!(e.contains("256") && e.contains("u8"), "mesaj literali ve türü anmalı: {e}");
    assert!(e.contains("tur.erkin:3:17"), "konum literal olmalı: {e}");
    assert_eq!(kos("@metal\nfn main() {\n    let y: i8 = -128\n    return y as u8\n}\n"), 128, "i8 -128 sığmalı");
}

#[test]
fn karisim_projesi() {
    let o = komut("run", &kopyala("karisim"));
    assert!(o.stderr.is_empty(), "teşhis olmamalı: {}", out(&o));
    // Beklenen değer Python ile ayrıca hesaplandı: a = 0xfa47197a, (−132 & 255) ^ 0xfa = 134.
    assert_eq!(o.status.code(), Some(134), "karışım sonucu 134 olmalı: {}", out(&o));
}

#[test]
fn bayt_ozdes_types() {
    let kaynak = "@metal\nstatic sayac[8]\nfn carp(a, b) {\n    return a * b + 3\n}\nfn main() {\n    let i = 0\n    let t[16]\n    label top\n    if i < 10 && i != 7 {\n        store64(t, load64(t) + carp(i, 2))\n        i = i + 1\n        goto top\n    }\n    store64(sayac, load64(t) >> 1)\n    return load64(sayac) - (0 - 1)\n}\n";
    let mut ikililer = Vec::new();
    for liste in ["[]", "[types]"] {
        let dir = tur(kaynak, Some(liste));
        let o = komut("compile", &dir);
        assert!(o.status.success(), "`{liste}` ile derlenmeli: {}", out(&o));
        ikililer.push(std::fs::read(dir.join("target/tur")).unwrap());
    }
    assert_eq!(ikililer[0], ikililer[1], "türsüz program types ile aynı ikiliyi vermeli");
}

#[test]
fn turlu_static_m43_teshisi() {
    let e = teshis("@metal\nstatic sayac: u64\nfn main() {\n    return 0\n}\n");
    assert!(e.contains("E0045") && e.contains("types"), "types kontratının E0045'i beklenir: {e}");
    assert!(e.contains("`sayac`") && e.contains("static") && e.contains("M4-3"), "mesaj adı, `static`'i ve M4-3'ü anmalı: {e}");
    assert!(!e.contains("E0052") && !e.contains("eklemeyi unuttun"), "yanıltıcı E0052 ipucu çıkmamalı: {e}");
    assert!(e.contains("tur.erkin:2:1\n"), "konum static tanımı olmalı: {e}");
}

#[test]
fn degersiz_let_m43_teshisi() {
    let e = teshis("@metal\nfn main() {\n    let x: u32\n    x = 7\n    return x\n}\n");
    assert!(e.contains("E0045") && e.contains("types"), "types kontratının E0045'i beklenir: {e}");
    assert!(e.contains("`x`") && e.contains("let") && e.contains("M4-3"), "mesaj adı, `let`'i ve M4-3'ü anmalı: {e}");
    assert!(!e.contains("E0005"), "çekirdeğin E0005'i çıkmamalı: {e}");
    assert!(e.contains("tur.erkin:3:5\n"), "konum let tanımı olmalı: {e}");
}
