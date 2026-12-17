//! Basamak 1, Görev 1: dizinli modüller ve kütüphane araması ("CI4'teki gibi").
//!
//! `use a/b/c` yolu projenin `src/` köküne göre çözülür; projede yoksa sırasıyla
//! `$ERKIN_HOME/lib` ve `$UNCLE_LIB_DIR` aranır. Her sınama geçici bir dizinde gerçek bir proje
//! ve gerektiğinde geçici `lib` dizinleri kurar; depodaki `lib/`'e dokunulmaz.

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
    let d = std::env::temp_dir().join(format!("uncle-b1m-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Dosyaları `kok` altına yazar (`kok`'e göreli ad, içerik).
fn yaz(kok: &Path, dosyalar: &[(&str, &str)]) {
    for (ad, icerik) in dosyalar {
        let yol = kok.join(ad);
        std::fs::create_dir_all(yol.parent().unwrap()).unwrap();
        std::fs::write(yol, icerik).unwrap();
    }
}

/// `p` adlı proje: config (katman `sys`, kontrat yok) ve `src/` altındaki dosyalar.
fn proje(tag: &str, dosyalar: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    yaz(&dir, &[("src/config.erkin", "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = []\n")]);
    yaz(&dir, dosyalar);
    dir
}

/// Kütüphane kademeleri: `erkin_home` (`ERKIN_HOME`, altında `lib/`) ve `lib_dir` (`UNCLE_LIB_DIR`).
/// Verilmeyenler boş geçici dizinlerdir, böylece makinedeki gerçek kütüphaneler karışmaz.
struct Ortam {
    erkin_home: PathBuf,
    lib_dir: PathBuf,
}

impl Ortam {
    fn bos() -> Ortam {
        Ortam { erkin_home: temp_dir("home"), lib_dir: temp_dir("lib") }
    }
}

fn uncle(ortam: &Ortam, args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", &ortam.erkin_home)
        .env("UNCLE_LIB_DIR", &ortam.lib_dir)
        .args(args)
        .output()
        .unwrap()
}

/// Projeyi iki hedefte koşturur; derleme teşhisi olmamalı, iki hedefin çıkış kodu ve stdout'u
/// aynı olmalı. Makine kodunun çıkış kodu ve stdout'u döner.
fn iki_hedef(ortam: &Ortam, dir: &Path) -> (i32, String) {
    let d = dir.to_str().unwrap();
    let mk = uncle(ortam, &["run", d]);
    let vm = uncle(ortam, &["run", d, "with", "target:vm"]);
    assert!(mk.stderr.is_empty() && vm.stderr.is_empty(), "teşhis beklenmiyordu:\n{}\n{}", out(&mk), out(&vm));
    assert_eq!((mk.status.code(), &mk.stdout), (vm.status.code(), &vm.stdout), "iki hedef aynı sonucu vermeli");
    (mk.status.code().unwrap(), String::from_utf8_lossy(&mk.stdout).into_owned())
}

/// Derleme teşhis vermeli: çıkış 2, stdout boş, çıktı dosyası yazılmamış. stderr döner.
fn teshis(ortam: &Ortam, dir: &Path, kod: &str) -> String {
    let o = uncle(ortam, &["compile", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "teşhis bekleniyordu: {}", out(&o));
    assert!(o.stdout.is_empty(), "teşhiste stdout boş olmalı: {}", out(&o));
    assert!(!dir.join("target/p").exists(), "teşhiste çıktı yazılmamalı");
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(err.starts_with(&format!("error[{kod}]")), "{kod} bekleniyordu: {err}");
    err
}

/// `uncle check` çıktısı (başarılı olmalı).
fn check(ortam: &Ortam, dir: &Path) -> String {
    let o = uncle(ortam, &["check", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "check geçmeli: {}", out(&o));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

const GIRIS_YARDIM: &str = "@sys\nuse yardim\n\nfn main() {\n    return yardim()\n}\n";

fn yardim(n: u64) -> String {
    format!("@sys\npub fn yardim() {{\n    return {n}\n}}\n")
}

#[test]
fn alt_dizinli_proje() {
    let dir = proje(
        "altdizin",
        &[
            ("src/p.erkin", "@sys\nuse third_party/foo/bar, araclar\n\nfn main() {\n    return bar_say() + arac()\n}\n"),
            ("src/third_party/foo/bar.erkin", "@sys\npub fn bar_say() {\n    syscall(1, 1, \"bar\\n\", 4)\n    return gizli()\n}\n\nfn gizli() {\n    return 40\n}\n"),
            // Alt dizindeki dosyanın `use`'u da `src/` köküne göredir.
            ("src/araclar.erkin", "@sys\nuse third_party/foo/baz\n\npub fn arac() {\n    return baz_say()\n}\n"),
            ("src/third_party/foo/baz.erkin", "@sys\n// Aynı adlı özel fonksiyon başka dosyada çakışmaz.\nfn gizli() {\n    return 2\n}\n\npub fn baz_say() {\n    return gizli()\n}\n"),
        ],
    );
    assert_eq!(iki_hedef(&Ortam::bos(), &dir), (42, "bar\n".to_string()));
}

#[test]
fn alt_dizin_dosyasi_hata_yolu() {
    let dir = proje(
        "althata",
        &[("src/p.erkin", "@sys\nuse a/b\n\nfn main() {\n    return f()\n}\n"), ("src/a/b.erkin", "@sys\npub fn f() {\n    return (1\n}\n")],
    );
    let err = teshis(&Ortam::bos(), &dir, "E0005");
    assert!(err.contains(&format!("  --> {}/src/a/b.erkin:3:", dir.display())), "alt dizindeki dosyanın yolu bekleniyordu: {err}");
}

#[test]
fn alt_dizin_ozel_adi_gizlenir() {
    // `use` edilmemiş alt dizin dosyasının adı: teşhis modül yolunu ve kullanıcının adını gösterir.
    let dir = proje(
        "altgizli",
        &[("src/p.erkin", "@sys\nfn main() {\n    return f()\n}\n"), ("src/a/b.erkin", "@sys\npub fn f() {\n    return 1\n}\n")],
    );
    let err = teshis(&Ortam::bos(), &dir, "E0058");
    assert!(err.contains("use a/b"), "ipucu yolu göstermeli: {err}");
    assert!(!err.contains('$'), "iç önek görünmemeli: {err}");
}

#[test]
fn lib_kademesi() {
    let ortam = Ortam::bos();
    yaz(&ortam.lib_dir, &[("yardim.erkin", &yardim(7))]);
    let dir = proje("libkad", &[("src/p.erkin", GIRIS_YARDIM)]);
    assert_eq!(iki_hedef(&ortam, &dir).0, 7);
    let c = check(&ortam, &dir);
    assert!(c.contains(&format!("module yardim → {}/yardim.erkin\n", ortam.lib_dir.display())), "check dış modülü göstermeli: {c}");
}

#[test]
fn lib_alt_dizini() {
    let ortam = Ortam::bos();
    yaz(&ortam.lib_dir, &[("ag/http.erkin", "@sys\npub fn http() {\n    return 9\n}\n")]);
    let dir = proje("libalt", &[("src/p.erkin", "@sys\nuse ag/http\n\nfn main() {\n    return http()\n}\n")]);
    assert_eq!(iki_hedef(&ortam, &dir).0, 9);
}

#[test]
fn proje_lib_i_ezer() {
    let ortam = Ortam::bos();
    yaz(&ortam.lib_dir, &[("yardim.erkin", &yardim(7))]);
    yaz(&ortam.erkin_home, &[("lib/yardim.erkin", &yardim(8))]);
    let dir = proje("ezer", &[("src/p.erkin", GIRIS_YARDIM), ("src/yardim.erkin", &yardim(3))]);
    assert_eq!(iki_hedef(&ortam, &dir).0, 3, "projedeki dosya kazanmalı");
    let c = check(&ortam, &dir);
    assert!(c.contains("module yardim → src/yardim.erkin\n"), "check seçilen proje dosyasını göstermeli: {c}");
}

#[test]
fn erkin_home_lib_once() {
    let ortam = Ortam::bos();
    yaz(&ortam.lib_dir, &[("yardim.erkin", &yardim(7))]);
    yaz(&ortam.erkin_home, &[("lib/yardim.erkin", &yardim(8))]);
    let dir = proje("home", &[("src/p.erkin", GIRIS_YARDIM)]);
    assert_eq!(iki_hedef(&ortam, &dir).0, 8, "ERKIN_HOME/lib, UNCLE_LIB_DIR'den önce gelmeli");
    let c = check(&ortam, &dir);
    assert!(c.contains(&format!("module yardim → {}/lib/yardim.erkin\n", ortam.erkin_home.display())), "{c}");
}

#[test]
fn home_yoksa_kullanici_dizini() {
    // `ERKIN_HOME` yoksa `~/.erkin/lib`.
    let home = temp_dir("evdizini");
    yaz(&home, &[(".erkin/lib/yardim.erkin", &yardim(5))]);
    let lib = temp_dir("lib");
    let dir = proje("evdizini", &[("src/p.erkin", GIRIS_YARDIM)]);
    let o = Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", std::fs::canonicalize(root().join("contracts")).unwrap())
        .env_remove("ERKIN_HOME")
        .env("HOME", &home)
        .env("UNCLE_LIB_DIR", &lib)
        .args(["run", dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(5), "~/.erkin/lib kullanılmalı: {}", out(&o));
}

#[test]
fn bulunamayan_modul_e0056() {
    let ortam = Ortam::bos();
    let dir = proje("e56", &[("src/p.erkin", "@sys\nuse yok/burada\n\nfn main() {\n    return 0\n}\n")]);
    let err = teshis(&ortam, &dir, "E0056");
    assert!(err.contains(&format!("  --> {}/src/p.erkin:2:5", dir.display())), "konum `use` öğesi olmalı: {err}");
    for aranan in [
        "src/yok/burada.erkin".to_string(),
        format!("{}/lib/yok/burada.erkin", ortam.erkin_home.display()),
        format!("{}/yok/burada.erkin", ortam.lib_dir.display()),
    ] {
        assert!(err.contains(&aranan), "aranan yol `{aranan}` mesajda olmalı: {err}");
    }
}

#[test]
fn kullanilmayan_lib_derlenmez() {
    let ortam = Ortam::bos();
    yaz(&ortam.lib_dir, &[("yardim.erkin", &yardim(7)), ("bozuk.erkin", "fn ( {\n"), ("notlar.txt", "not\n")]);
    let dir = proje("kullanilmayan", &[("src/p.erkin", GIRIS_YARDIM)]);
    assert_eq!(iki_hedef(&ortam, &dir).0, 7);
    let c = check(&ortam, &dir);
    assert!(!c.contains("bozuk"), "kullanılmayan dosya anılmamalı: {c}");
}

#[test]
fn lib_dosyasinin_use_u() {
    let ortam = Ortam::bos();
    yaz(&ortam.lib_dir, &[("a.erkin", "@sys\nuse b\n\npub fn a() {\n    return b() + 1\n}\n"), ("b.erkin", "@sys\npub fn b() {\n    return 10\n}\n")]);
    let dir = proje("libuse", &[("src/p.erkin", "@sys\nuse a\n\nfn main() {\n    return a()\n}\n")]);
    assert_eq!(iki_hedef(&ortam, &dir).0, 11);
    let c = check(&ortam, &dir);
    assert!(c.contains("module a → ") && c.contains("module b → "), "geçişli dış modül de gösterilmeli: {c}");
}

#[test]
fn lib_dosyasinin_use_u_projeyi_bulur() {
    // Kütüphane dosyasının `use`'u da aynı sırayla çözülür: önce proje.
    let ortam = Ortam::bos();
    yaz(&ortam.lib_dir, &[("a.erkin", "@sys\nuse b\n\npub fn a() {\n    return b() + 1\n}\n"), ("b.erkin", "@sys\npub fn b() {\n    return 10\n}\n")]);
    let dir = proje(
        "libuseproje",
        &[("src/p.erkin", "@sys\nuse a\n\nfn main() {\n    return a()\n}\n"), ("src/b.erkin", "@sys\npub fn b() {\n    return 20\n}\n")],
    );
    assert_eq!(iki_hedef(&ortam, &dir).0, 21);
}

#[test]
fn lib_hata_mutlak_yol() {
    let ortam = Ortam::bos();
    yaz(&ortam.lib_dir, &[("yardim.erkin", "@sys\npub fn yardim() {\n    return yok\n}\n")]);
    let dir = proje("libhata", &[("src/p.erkin", GIRIS_YARDIM)]);
    let err = teshis(&ortam, &dir, "E0007");
    assert!(err.contains(&format!("  --> {}/yardim.erkin:3:12", ortam.lib_dir.display())), "kütüphane dosyasının mutlak yolu bekleniyordu: {err}");
}

#[test]
fn lib_main_e0062() {
    let ortam = Ortam::bos();
    yaz(&ortam.lib_dir, &[("yardim.erkin", "@sys\npub fn yardim() {\n    return 1\n}\n\nfn main() {\n    return 2\n}\n")]);
    let dir = proje("libmain", &[("src/p.erkin", GIRIS_YARDIM)]);
    let err = teshis(&ortam, &dir, "E0062");
    assert!(err.contains(&format!("{}/yardim.erkin:6:1", ortam.lib_dir.display())), "{err}");
}

#[test]
fn taninmayan_dosya_hala_e0063() {
    let giris = ("src/p.erkin", "@sys\nfn main() {\n    return 0\n}\n");
    let dir = proje("e63t", &[giris, ("src/a/notlar.txt", "not\n")]);
    let err = teshis(&Ortam::bos(), &dir, "E0063");
    assert!(err.contains("`src/a/notlar.txt`"), "{err}");

    let dir = proje("e63d", &[giris, ("src/alt-dizin/x.erkin", "\n")]);
    let err = teshis(&Ortam::bos(), &dir, "E0063");
    assert!(err.contains("`src/alt-dizin`"), "{err}");

    let dir = proje("e63a", &[giris, ("src/a/kötü-ad.erkin", "\n")]);
    let err = teshis(&Ortam::bos(), &dir, "E0063");
    assert!(err.contains("`src/a/kötü-ad.erkin`"), "{err}");

    // `contracts/` yalnız `src/` kökünde ayrılmıştır; alt dizindeki `config.erkin` sıradan modüldür.
    let dir = proje("e63ok", &[giris, ("src/a/config.erkin", "@sys\npub fn c() {\n    return 1\n}\n")]);
    assert_eq!(iki_hedef(&Ortam::bos(), &dir).0, 0);
}

#[test]
fn alt_dizin_dosyalari_denetlenir() {
    // Proje içindeki her dosya, `use` edilmese de, alt dizinler dahil denetlenir (M5 kuralı).
    let dir = proje("altdenetim", &[("src/p.erkin", "@sys\nfn main() {\n    return 0\n}\n"), ("src/a/b/c.erkin", "fn ( {\n")]);
    let err = teshis(&Ortam::bos(), &dir, "E0005");
    assert!(err.contains("/src/a/b/c.erkin:1:"), "{err}");
}

#[test]
fn test_dosyasi_lib_kullanir() {
    let ortam = Ortam::bos();
    yaz(&ortam.lib_dir, &[("yardim.erkin", &yardim(4))]);
    let dir = proje(
        "testlib",
        &[
            ("src/p.erkin", "@sys\nfn main() {\n    return 0\n}\n"),
            ("tests/t.erkin", "// expected-exit: 4\n@sys\nuse yardim\n\nfn main() {\n    return yardim()\n}\n"),
        ],
    );
    let o = uncle(&ortam, &["test", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "uncle test lib'i bulmalı: {}", out(&o));
    assert!(out(&o).contains("(x86_64-linux-elf, vm)"), "{}", out(&o));
}
