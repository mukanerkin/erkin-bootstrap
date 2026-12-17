//! Basamak 1.5, Görev 1: çekirdeğin yazım kolaylıkları uçtan uca
//! (`docs/superpowers/specs/b15-yazim-kolayliklari.md` §3, §4).
//!
//! - Karakter sabiti tamsayı literalidir: `'A'` ile `65` aynı ikiliyi üretir.
//! - Çok satırlı liste: `static` ilk değerleri satırlara bölünür, sondaki virgül serbest.
//! - `const`: kancalardan önce değeriyle değiştirilir; `const` ile yazılan program literal ile
//!   yazılanla **bayt bayt aynı** ikiliyi üretir. Görünürlük M5 kurallarıyla.
//! - `break`/`continue` kontratsız kalırsa E0073.
//!
//! Her sınama geçici bir dizinde gerçek bir proje kurar. Beklenen değerler kaynaktan elle
//! hesaplandı (ASCII tablosu ve yorumlardaki aritmetik).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Depo kökü (`crates/uncle` iki seviye yukarıda).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // Sayaç, aynı etiketi seçen iki testin dizinlerini ayırır.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b15c-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// `p` adlı proje: config (katman `sys`, verilen kontratlar) ve `src/` altındaki dosyalar.
fn proje(tag: &str, kontratlar: &str, dosyalar: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    let cfg = format!("layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [{kontratlar}]\n");
    let mut hepsi = vec![("src/config.erkin".to_string(), cfg)];
    hepsi.extend(dosyalar.iter().map(|(a, b)| (a.to_string(), b.to_string())));
    for (ad, icerik) in hepsi {
        let yol = dir.join(ad);
        std::fs::create_dir_all(yol.parent().unwrap()).unwrap();
        std::fs::write(yol, icerik).unwrap();
    }
    dir
}

fn uncle(args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", temp_dir("home"))
        .env("UNCLE_LIB_DIR", temp_dir("lib"))
        .args(args)
        .output()
        .unwrap()
}

/// İki hedefte koşturur; teşhis olmamalı, iki hedef aynı sonucu vermeli. Çıkış kodu döner.
fn iki_hedef(dir: &Path) -> i32 {
    let d = dir.to_str().unwrap();
    let mk = uncle(&["run", d]);
    let vm = uncle(&["run", d, "with", "target:vm"]);
    assert!(mk.stderr.is_empty() && vm.stderr.is_empty(), "teşhis beklenmiyordu:\n{}\n{}", out(&mk), out(&vm));
    assert_eq!((mk.status.code(), &mk.stdout), (vm.status.code(), &vm.stdout), "iki hedef aynı sonucu vermeli");
    mk.status.code().unwrap()
}

/// `uncle compile` ile üretilen ikili.
fn ikili(dir: &Path) -> Vec<u8> {
    let o = uncle(&["compile", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "derleme geçmeli: {}", out(&o));
    std::fs::read(dir.join("target/p")).expect("ikili yazılmış olmalı")
}

/// İki proje aynı ikiliyi üretmeli.
fn ayni_ikili(a: &Path, b: &Path, gerekce: &str) {
    let (x, y) = (ikili(a), ikili(b));
    assert!(x == y, "{gerekce}: ikililer bayt bayt aynı olmalı ({} / {} bayt)", x.len(), y.len());
}

/// Derleme teşhis vermeli: çıkış 2, stdout boş, çıktı yazılmamış. stderr döner.
fn teshis(dir: &Path, kod: &str) -> String {
    let o = uncle(&["compile", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "teşhis bekleniyordu: {}", out(&o));
    assert!(o.stdout.is_empty(), "teşhiste stdout boş olmalı: {}", out(&o));
    assert!(!dir.join("target/p").exists(), "teşhiste çıktı yazılmamalı");
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(err.starts_with(&format!("error[{kod}]")), "{kod} bekleniyordu: {err}");
    err
}

/// Teşhisin `--> <proje>/src/<yer>` satırı.
fn konumda(dir: &Path, err: &str, yer: &str) {
    let want = format!("  --> {}/src/{yer}\n", dir.display());
    assert!(err.contains(&want), "konum `{want}` bekleniyordu: {err}");
}

// ───────────────────────── karakter sabiti ─────────────────────────

#[test]
fn karakter_sabiti_literal_ile_ayni() {
    // 'A' = 65, '\n' = 10: 65 + 10 = 75.
    let a = proje("kar-a", "", &[("src/p.erkin", "@sys\nfn main() {\n    return 'A' + '\\n'\n}\n")]);
    let b = proje("kar-b", "", &[("src/p.erkin", "@sys\nfn main() {\n    return 65 + 10\n}\n")]);
    assert_eq!(iki_hedef(&a), 75);
    ayni_ikili(&a, &b, "karakter sabiti literal ile aynı");
}

#[test]
fn karakter_sabiti_types_literal() {
    // `types` literal kuralı: 'a' bir u8 literalidir (97).
    let a = proje("kar-t", "types", &[("src/p.erkin", "@sys\nfn main() -> u64 {\n    let c: u8 = 'a'\n    return c as u64\n}\n")]);
    let b = proje("kar-t2", "types", &[("src/p.erkin", "@sys\nfn main() -> u64 {\n    let c: u8 = 97\n    return c as u64\n}\n")]);
    assert_eq!(iki_hedef(&a), 97);
    ayni_ikili(&a, &b, "u8 karakter sabiti literal ile aynı");
}

#[test]
fn karakter_sabiti_hatasi_yerinde() {
    let dir = proje("kar-h", "", &[("src/p.erkin", "@sys\nfn main() {\n    return 'ü'\n}\n")]);
    let err = teshis(&dir, "E0071");
    konumda(&dir, &err, "p.erkin:3:12");
}

// ───────────────────────── çok satırlı liste ─────────────────────────

#[test]
fn cok_satirli_static_liste() {
    // t = [1, 2, 3, 4]: t[0] + t[3] * 10 = 41; u = "ab": u[1] = 98. Toplam 139.
    let src = "@sys\nstatic t[4] = [\n    1,\n    2, // ikinci\n    3,\n    4,\n]\nstatic u[2] = [\n    'a', 'b',\n]\n\nfn main() {\n    return load8(t) + load8(t + 3) * 10 + load8(u + 1)\n}\n";
    let a = proje("liste-a", "", &[("src/p.erkin", src)]);
    let b = proje("liste-b", "", &[("src/p.erkin", "@sys\nstatic t[4] = [1, 2, 3, 4]\nstatic u[2] = [97, 98]\n\nfn main() {\n    return load8(t) + load8(t + 3) * 10 + load8(u + 1)\n}\n")]);
    assert_eq!(iki_hedef(&a), 139);
    ayni_ikili(&a, &b, "çok satırlı liste tek satırlı ile aynı");
}

// ───────────────────────── const ─────────────────────────

#[test]
fn const_ifadede_literal_ile_ayni() {
    // W = 64, N = -1, C = 'A' = 65: 64 + (-1) + 65 - 64 = 64.
    let a = proje("const-a", "", &[("src/p.erkin", "@sys\nconst W = 64\nconst N = -1\npub const C = 'A'\nconst KULLANILMAYAN = 9\n\nfn main() {\n    return W + N + C - W\n}\n")]);
    let b = proje("const-b", "", &[("src/p.erkin", "@sys\nfn main() {\n    return 64 + -1 + 65 - 64\n}\n")]);
    assert_eq!(iki_hedef(&a), 64);
    ayni_ikili(&a, &b, "const literal ile aynı");
}

#[test]
fn const_boyut() {
    // N = 16: `static b[N]`, `let t[N]`, `static a: [u8; N]`, `let z: [u8; N]` hepsi 16 bayt.
    // b[15] = 3, a[15] = 4, t[15] = 5, z[15] = 6: 18.
    let a = proje("boyut-a", "types", &[("src/p.erkin", "@sys\nconst N = 16\nconst SON = 15\nstatic b[N]\nstatic a: [u8; N]\n\nfn main() -> u64 {\n    let t[N]\n    let z: [u8; N]\n    store8(b + SON, 3)\n    a[SON] = 4\n    store8(t + SON, 5)\n    z[SON] = 6\n    return load8(b + SON) + a[SON] as u64 + load8(t + SON) + z[SON] as u64\n}\n")]);
    let b = proje("boyut-b", "types", &[("src/p.erkin", "@sys\nstatic b[16]\nstatic a: [u8; 16]\n\nfn main() -> u64 {\n    let t[16]\n    let z: [u8; 16]\n    store8(b + 15, 3)\n    a[15] = 4\n    store8(t + 15, 5)\n    z[15] = 6\n    return load8(b + 15) + a[15] as u64 + load8(t + 15) + z[15] as u64\n}\n")]);
    assert_eq!(iki_hedef(&a), 18);
    ayni_ikili(&a, &b, "const boyutlar literal boyutlarla aynı");
}

#[test]
fn const_zinciri_ve_dongu() {
    let a = proje("zincir", "", &[("src/p.erkin", "@sys\nconst B = A\nconst A = 5\n\nfn main() {\n    return B\n}\n")]);
    assert_eq!(iki_hedef(&a), 5, "zincir sırasız çözülür");
    let d = proje("dongu", "", &[("src/p.erkin", "@sys\nconst A = B\nconst B = A\n\nfn main() {\n    return A\n}\n")]);
    let err = teshis(&d, "E0072");
    konumda(&d, &err, "p.erkin:2:7");
    let d = proje("kendi", "", &[("src/p.erkin", "@sys\nconst A = A\n\nfn main() {\n    return A\n}\n")]);
    teshis(&d, "E0072");
    let d = proje("bilinmeyen", "", &[("src/p.erkin", "@sys\nconst A = main\n\nfn main() {\n    return A\n}\n")]);
    let err = teshis(&d, "E0072");
    konumda(&d, &err, "p.erkin:2:11");
}

#[test]
fn const_deger_kurali() {
    let d = proje("kural", "", &[("src/p.erkin", "@sys\nconst X = 1 + 2\n\nfn main() {\n    return X\n}\n")]);
    let err = teshis(&d, "E0072");
    konumda(&d, &err, "p.erkin:2:7");
    let d = proje("ic", "", &[("src/p.erkin", "@sys\nfn main() {\n    const X = 1\n    return X\n}\n")]);
    let err = teshis(&d, "E0072");
    konumda(&d, &err, "p.erkin:3:5");
    let d = proje("negboyut", "", &[("src/p.erkin", "@sys\nconst N = -4\nstatic b[N]\n\nfn main() {\n    return 0\n}\n")]);
    let err = teshis(&d, "E0039");
    konumda(&d, &err, "p.erkin:3:10");
    let d = proje("adboyut", "", &[("src/p.erkin", "@sys\nstatic b[x]\n\nfn main() {\n    return 0\n}\n")]);
    let err = teshis(&d, "E0039");
    assert!(err.contains("`x`"), "boyut adı anılmalı: {err}");
}

#[test]
fn const_atama_ve_adres() {
    let d = proje("atama", "", &[("src/p.erkin", "@sys\nconst W = 64\n\nfn main() {\n    W = 3\n    return W\n}\n")]);
    let err = teshis(&d, "E0036");
    assert!(err.contains("const") && err.contains("`W`"), "mesaj const'u anmalı: {err}");
    konumda(&d, &err, "p.erkin:5:5");
    let d = proje("adres", "", &[("src/p.erkin", "@sys\nconst W = 64\n\nfn main() {\n    return &W\n}\n")]);
    let err = teshis(&d, "E0036");
    konumda(&d, &err, "p.erkin:5:12");
    let d = proje("golge", "", &[("src/p.erkin", "@sys\nconst W = 64\n\nfn main() {\n    let W = 1\n    return W\n}\n")]);
    let err = teshis(&d, "E0008");
    konumda(&d, &err, "p.erkin:5:5");
    let d = proje("cakisma", "", &[("src/p.erkin", "@sys\nconst main = 1\n\nfn main() {\n    return 0\n}\n")]);
    teshis(&d, "E0008");
}

#[test]
fn const_cok_dosya() {
    // a.erkin: pub K = 7 ve özel L = 1; giriş: özel L = 2, `static b[K]`.
    // a_deger() = K + L = 8; giriş: K + L + a_deger() = 7 + 2 + 8 = 17.
    let a = "@sys\npub const K = 7\nconst L = 1\n\npub fn a_deger() {\n    return K + L\n}\n";
    let dir = proje("cok", "", &[
        ("src/p.erkin", "@sys\nuse a\nconst L = 2\nstatic b[K]\n\nfn main() {\n    store8(b + K - 1, 0)\n    return K + L + a_deger()\n}\n"),
        ("src/a.erkin", a),
    ]);
    assert_eq!(iki_hedef(&dir), 17);
    // Özel const başka dosyadan: E0059.
    let d = proje("ozel", "", &[
        ("src/p.erkin", "@sys\nuse a\n\nfn main() {\n    return M\n}\n"),
        ("src/a.erkin", "@sys\nconst M = 1\npub const K = 7\n"),
    ]);
    let err = teshis(&d, "E0059");
    konumda(&d, &err, "p.erkin:5:12");
    // `use` edilmeyen dosyanın pub const'u: E0058.
    let d = proje("usesiz", "", &[
        ("src/p.erkin", "@sys\nfn main() {\n    return K\n}\n"),
        ("src/a.erkin", "@sys\npub const K = 7\n"),
    ]);
    teshis(&d, "E0058");
    // İki dosyada aynı pub const: E0060.
    let d = proje("ikipub", "", &[
        ("src/p.erkin", "@sys\nuse a\npub const K = 1\n\nfn main() {\n    return K\n}\n"),
        ("src/a.erkin", "@sys\npub const K = 7\n"),
    ]);
    teshis(&d, "E0060");
    // pub const başka dosyanın const'una zincirlenir.
    let d = proje("zincir2", "", &[
        ("src/p.erkin", "@sys\nuse a\nconst Y = K\n\nfn main() {\n    return Y\n}\n"),
        ("src/a.erkin", "@sys\npub const K = 7\n"),
    ]);
    assert_eq!(iki_hedef(&d), 7);
}

// ───────────────────────── break / continue ─────────────────────────

#[test]
fn break_dongu_disinda_e0073() {
    let d = proje("brk", "", &[("src/p.erkin", "@sys\nfn main() {\n    if 1 {\n        break\n    }\n    return 0\n}\n")]);
    let err = teshis(&d, "E0073");
    assert!(err.contains("while"), "ipucu `while`'ı anmalı: {err}");
    konumda(&d, &err, "p.erkin:4:9");
}
