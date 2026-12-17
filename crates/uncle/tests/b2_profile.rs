//! Basamak 2, Görev 1: profiller (`profile`, `forbid`, `provides`), kontrat başlığında `libs` ve
//! `meta.before_returns`.
//!
//! Her sınama geçici bir dizinde gerçek bir proje kurar; profiller, kontratlar ve kütüphane
//! modülleri de geçici dizinlerdedir (`erkin-contracts`'a dokunulmaz). Kurulum kademeleri
//! (`UNCLE_PROFILES_DIR`, `UNCLE_LIB_DIR`, `ERKIN_HOME`) her sınamada ayrı boş dizinlerdir ki
//! makinedeki gerçek profiller ve kütüphaneler karışmasın.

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
    let d = std::env::temp_dir().join(format!("uncle-b2p-{}-{}-{}", std::process::id(), n, tag));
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

/// `p` adlı proje: verilen config ve `src/` altındaki dosyalar.
fn proje(tag: &str, config: &str, dosyalar: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    yaz(&dir, &[("src/config.erkin", config)]);
    yaz(&dir, dosyalar);
    dir
}

/// Kurulum ve kullanıcı kademeleri: hepsi boş geçici dizinler.
struct Ortam {
    erkin_home: PathBuf,
    lib_dir: PathBuf,
    profiles_dir: PathBuf,
}

impl Ortam {
    fn bos() -> Ortam {
        Ortam { erkin_home: temp_dir("home"), lib_dir: temp_dir("lib"), profiles_dir: temp_dir("prof") }
    }
}

fn uncle(ortam: &Ortam, args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", &ortam.erkin_home)
        .env("UNCLE_LIB_DIR", &ortam.lib_dir)
        .env("UNCLE_PROFILES_DIR", &ortam.profiles_dir)
        .args(args)
        .output()
        .unwrap()
}

/// Projeyi iki hedefte koşturur; teşhis olmamalı, iki hedef aynı sonucu vermeli.
fn iki_hedef(ortam: &Ortam, dir: &Path, ek: &[&str]) -> (i32, String) {
    let d = dir.to_str().unwrap();
    let mut a = vec!["run", d];
    a.extend_from_slice(ek);
    let mk = uncle(ortam, &a);
    let mut b = vec!["run", d];
    b.extend_from_slice(ek);
    if b.contains(&"with") {
        b.extend_from_slice(&["and", "target:vm"]);
    } else {
        b.extend_from_slice(&["with", "target:vm"]);
    }
    let vm = uncle(ortam, &b);
    assert!(mk.stderr.is_empty() && vm.stderr.is_empty(), "teşhis beklenmiyordu:\n{}\n{}", out(&mk), out(&vm));
    assert_eq!((mk.status.code(), &mk.stdout), (vm.status.code(), &vm.stdout), "iki hedef aynı sonucu vermeli");
    (mk.status.code().unwrap(), String::from_utf8_lossy(&mk.stdout).into_owned())
}

/// Derleme teşhis vermeli: çıkış 2, stdout boş, çıktı yazılmamış. stderr döner.
fn teshis(ortam: &Ortam, dir: &Path, ek: &[&str], kod: &str) -> String {
    let mut a = vec!["compile", dir.to_str().unwrap()];
    a.extend_from_slice(ek);
    let o = uncle(ortam, &a);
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

/// Derler ve ikiliyi okur.
fn ikili(ortam: &Ortam, dir: &Path, ek: &[&str]) -> Vec<u8> {
    let hedef = temp_dir("ikili");
    let to = format!("to:{}", hedef.display());
    let mut a = vec!["compile", dir.to_str().unwrap(), to.as_str()];
    a.extend_from_slice(ek);
    let o = uncle(ortam, &a);
    assert_eq!(o.status.code(), Some(0), "derleme geçmeli: {}", out(&o));
    std::fs::read(hedef.join("p")).unwrap()
}

fn config(profil: &str, kontratlar: &str) -> String {
    format!("layer = sys\ntarget = x86_64-linux-elf\nprofile = {profil}\ncontracts = [{kontratlar}]\n")
}

/// `while` ile 0..5 toplamı: 10.
const WHILE_MAIN: &str = "@sys\nfn main() {\n    let i = 0\n    let t = 0\n    while i < 5 {\n        t = t + i\n        i = i + 1\n    }\n    return t\n}\n";

/// `for` ve `while` birlikte: 0..4 için 1 + 0..3 toplamı 3 → 4 + 3 = 7.
const FOR_WHILE_MAIN: &str = "@sys\nfn main() {\n    let t = 0\n    for i in 0..4 {\n        t = t + 1\n    }\n    let j = 0\n    while j < 3 {\n        t = t + 1\n        j = j + 1\n    }\n    return t\n}\n";

/// `heap` sağlayan kontrat: `keywords [kelime]`, deyimi boş bloğa iner.
fn yigin_kontrati(ad: &str, kelime: &str) -> String {
    format!("@metal\ncontract {ad} {{\n    keywords [{kelime}]\n    provides [heap]\n    lower(form) {{\n        return meta.block()\n    }}\n}}\n")
}

#[test]
fn profil_none_degismez() {
    // `profile = none`, profil satırı hiç yok, `with profile:none` ve boş bir profil: hepsi
    // aynı ikiliyi üretir (profil mekanizması hiçbir şey eklemez).
    let o = Ortam::bos();
    for (tag, main, kontrat) in [("w", WHILE_MAIN, "while"), ("fw", FOR_WHILE_MAIN, "while, for")] {
        let a = proje(&format!("none-{tag}"), &config("none", kontrat), &[("src/p.erkin", main)]);
        let b = proje(&format!("yok-{tag}"), &format!("layer = sys\ncontracts = [{kontrat}]\n"), &[("src/p.erkin", main)]);
        let c = proje(
            &format!("bos-{tag}"),
            &config("bos", kontrat),
            &[("src/p.erkin", main), ("src/profiles/bos.erkin", "profile bos {\n}\n")],
        );
        let ia = ikili(&o, &a, &[]);
        assert_eq!(ia, ikili(&o, &b, &[]), "profil satırı olmadan ikili aynı olmalı ({tag})");
        assert_eq!(ia, ikili(&o, &a, &["with", "profile:none"]), "`with profile:none` ikiliyi değiştirmemeli ({tag})");
        assert_eq!(ia, ikili(&o, &c, &[]), "boş profil ikiliyi değiştirmemeli ({tag})");
    }
}

#[test]
fn profil_kontrat_getirir() {
    let o = Ortam::bos();
    let dir = proje(
        "getirir",
        &config("p", ""),
        &[("src/p.erkin", WHILE_MAIN), ("src/profiles/p.erkin", "// yorum serbest\nprofile p {\n    contracts [\n        while,\n    ]\n}\n")],
    );
    assert_eq!(iki_hedef(&o, &dir, &[]), (10, String::new()));
    let c = check(&o, &dir);
    assert!(c.contains("contract while"), "profilden gelen kontrat listelenmeli: {c}");
}

#[test]
fn profil_config_birlesir() {
    let o = Ortam::bos();
    // Profil `while`, config `for`: ikisi birden.
    let dir = proje("birlesir", &config("p", "for"), &[("src/p.erkin", FOR_WHILE_MAIN), ("src/profiles/p.erkin", "profile p {\n    contracts [while]\n}\n")]);
    assert_eq!(iki_hedef(&o, &dir, &[]), (7, String::new()));
    let c = check(&o, &dir);
    let kontrat_satirlari: Vec<&str> = c.lines().filter(|l| l.starts_with("contract ")).collect();
    assert_eq!(kontrat_satirlari.len(), 2, "iki kontrat listelenmeli: {c}");
    assert!(kontrat_satirlari[0].starts_with("contract while"), "profil önce gelmeli: {c}");
    // Aynı kontrat profilde ve config'te: bir kez.
    let dir = proje("iki-kez", &config("p", "while, for"), &[("src/p.erkin", FOR_WHILE_MAIN), ("src/profiles/p.erkin", "profile p {\n    contracts [while, for]\n}\n")]);
    assert_eq!(iki_hedef(&o, &dir, &[]), (7, String::new()));
    let c = check(&o, &dir);
    assert_eq!(c.lines().filter(|l| l.starts_with("contract ")).count(), 2, "her kontrat bir kez listelenmeli: {c}");
}

#[test]
fn with_profil_ezer() {
    let o = Ortam::bos();
    let dir = proje(
        "with",
        &config("none", ""),
        &[("src/p.erkin", WHILE_MAIN), ("src/profiles/q.erkin", "profile q {\n    contracts [while]\n}\n"), ("src/profiles/bos.erkin", "profile bos {\n}\n")],
    );
    // Profilsiz `while` bilinmez; `with profile:q` onu getirir.
    let o2 = uncle(&o, &["compile", dir.to_str().unwrap()]);
    assert_eq!(o2.status.code(), Some(2), "profilsiz `while` derlenmemeli: {}", out(&o2));
    assert_eq!(iki_hedef(&o, &dir, &["with", "profile:q"]), (10, String::new()));
    // Config'teki profili de ezer.
    let dir = proje("with2", &config("bos", ""), &[("src/p.erkin", WHILE_MAIN), ("src/profiles/q.erkin", "profile q {\n    contracts [while]\n}\n"), ("src/profiles/bos.erkin", "profile bos {\n}\n")]);
    assert_eq!(iki_hedef(&o, &dir, &["with", "profile:q"]), (10, String::new()));
}

#[test]
fn profil_arama_sirasi() {
    let o = Ortam::bos();
    let prof = "profile p {\n    contracts [while]\n}\n";
    let dir = proje("arama", &config("p", ""), &[("src/p.erkin", WHILE_MAIN), ("src/profiles/p.erkin", prof)]);
    yaz(&o.erkin_home, &[("profiles/p.erkin", prof)]);
    yaz(&o.profiles_dir, &[("p.erkin", prof)]);
    // Proje önce; yol köke göreli.
    let c = check(&o, &dir);
    assert!(c.contains("profile p → src/profiles/p.erkin"), "proje profili seçilmeli: {c}");
    let profil_satiri = c.lines().position(|l| l.starts_with("profile ")).unwrap();
    let kontrat_satiri = c.lines().position(|l| l.starts_with("contract ")).unwrap();
    assert!(profil_satiri < kontrat_satiri, "profil satırı kontrat satırlarından önce gelmeli: {c}");
    // Sonra ERKIN_HOME.
    std::fs::remove_file(dir.join("src/profiles/p.erkin")).unwrap();
    let c = check(&o, &dir);
    let ev = o.erkin_home.join("profiles/p.erkin");
    assert!(c.contains(&format!("profile p → {}", ev.display())), "ERKIN_HOME profili seçilmeli: {c}");
    // Sonra kurulum (UNCLE_PROFILES_DIR).
    std::fs::remove_file(&ev).unwrap();
    let c = check(&o, &dir);
    let kur = o.profiles_dir.join("p.erkin");
    assert!(c.contains(&format!("profile p → {}", kur.display())), "kurulum profili seçilmeli: {c}");
    assert_eq!(iki_hedef(&o, &dir, &[]), (10, String::new()));
    // `profile = none` iken profil satırı basılmaz.
    let dir = proje("arama-none", &config("none", "while"), &[("src/p.erkin", WHILE_MAIN)]);
    let c = check(&o, &dir);
    assert!(!c.contains("profile "), "`none` profil satırı basmamalı: {c}");
}

#[test]
fn profil_bulunamadi_e0075() {
    let o = Ortam::bos();
    let dir = proje("bulunamadi", &config("yok", ""), &[("src/p.erkin", WHILE_MAIN)]);
    let e = teshis(&o, &dir, &[], "E0075");
    assert!(e.contains("`yok`"), "profil adı mesajda olmalı: {e}");
    assert!(e.contains("src/profiles/yok.erkin"), "proje yolu mesajda olmalı: {e}");
    assert!(e.contains(&o.erkin_home.join("profiles/yok.erkin").display().to_string()), "ERKIN_HOME yolu mesajda olmalı: {e}");
    assert!(e.contains(&o.profiles_dir.join("yok.erkin").display().to_string()), "kurulum yolu mesajda olmalı: {e}");
    assert!(e.contains("config.erkin:3:"), "konum config'teki profil değeri olmalı: {e}");
    // `with` ile verilen profil de aynı teşhisi alır.
    let dir = proje("bulunamadi-with", &config("none", ""), &[("src/p.erkin", WHILE_MAIN)]);
    let e = teshis(&o, &dir, &["with", "profile:yok"], "E0075");
    assert!(e.contains("`yok`"), "profil adı mesajda olmalı: {e}");
}

#[test]
fn profil_sozdizimi_e0075() {
    let o = Ortam::bos();
    let kotu = [
        ("bilinmeyen-anahtar", "profile p {\n    contracts [while]\n    exclude [for]\n}\n", "exclude"),
        ("ad-farkli", "profile q {\n    contracts [while]\n}\n", "`q`"),
        ("iki-blok", "profile p {\n}\nprofile p {\n}\n", "profile"),
        ("liste-degil", "profile p {\n    contracts while\n}\n", "["),
        ("kapanmamis", "profile p {\n    contracts [while]\n", "}"),
        ("tekrar", "profile p {\n    contracts [while, while]\n}\n", "while"),
    ];
    for (tag, src, parca) in kotu {
        let dir = proje(tag, &config("p", ""), &[("src/p.erkin", WHILE_MAIN), ("src/profiles/p.erkin", src)]);
        let e = teshis(&o, &dir, &[], "E0075");
        assert!(e.contains(parca), "{tag}: mesaj `{parca}` içermeli: {e}");
        assert!(e.contains("profiles/p.erkin"), "{tag}: teşhis profil dosyasını göstermeli: {e}");
    }
    // Profildeki kontrat bulunamazsa teşhis profil dosyasını gösterir.
    let dir = proje("kontrat-yok", &config("p", ""), &[("src/p.erkin", WHILE_MAIN), ("src/profiles/p.erkin", "profile p {\n    contracts [yokk]\n}\n")]);
    let e = teshis(&o, &dir, &[], "E0046");
    assert!(e.contains("profiles/p.erkin:2:"), "konum profil dosyasında olmalı: {e}");
}

#[test]
fn forbid_dogrudan_e0074() {
    let o = Ortam::bos();
    let prof = "profile ucak {\n    contracts [k]\n    forbid [heap]\n}\n";
    let dir = proje(
        "forbid",
        &config("ucak", ""),
        &[("src/p.erkin", "@sys\nfn main() {\n    return 0\n}\n"), ("src/profiles/ucak.erkin", prof), ("src/contracts/k.erkin", &yigin_kontrati("k", "yk"))],
    );
    let e = teshis(&o, &dir, &[], "E0074");
    for parca in ["`ucak`", "`k`", "`heap`"] {
        assert!(e.contains(parca), "mesaj {parca} içermeli: {e}");
    }
    // Config'ten gelen kontrat da yakalanır; konum config'teki profil değeri.
    let dir = proje(
        "forbid-config",
        &config("ucak", "k"),
        &[("src/p.erkin", "@sys\nfn main() {\n    return 0\n}\n"), ("src/profiles/ucak.erkin", "profile ucak {\n    forbid [heap]\n}\n"), ("src/contracts/k.erkin", &yigin_kontrati("k", "yk"))],
    );
    let e = teshis(&o, &dir, &[], "E0074");
    assert!(e.contains("`k`") && e.contains("`heap`") && e.contains("`ucak`"), "üç ad mesajda: {e}");
    assert!(e.contains("config.erkin:3:"), "konum profil değeri olmalı: {e}");
    // `with` ile gelen kontrat da yakalanır.
    let dir = proje(
        "forbid-with",
        &config("ucak", ""),
        &[("src/p.erkin", "@sys\nfn main() {\n    return 0\n}\n"), ("src/profiles/ucak.erkin", "profile ucak {\n    forbid [heap]\n}\n"), ("src/contracts/k.erkin", &yigin_kontrati("k", "yk"))],
    );
    teshis(&o, &dir, &["with", "contracts:k"], "E0074");
    // Yasak olmayan yetenek geçer.
    let dir = proje(
        "forbid-baska",
        &config("ucak", "k"),
        &[("src/p.erkin", "@sys\nfn main() {\n    return 0\n}\n"), ("src/profiles/ucak.erkin", "profile ucak {\n    forbid [net]\n}\n"), ("src/contracts/k.erkin", &yigin_kontrati("k", "yk"))],
    );
    assert_eq!(iki_hedef(&o, &dir, &[]), (0, String::new()));
}

#[test]
fn forbid_uses_zinciri_e0074() {
    let o = Ortam::bos();
    let k2 = "@metal\ncontract k2 {\n    keywords [yk2]\n    uses [k]\n    lower(form) {\n        return meta.block()\n    }\n}\n";
    let dir = proje(
        "uses-zinciri",
        &config("ucak", "k2"),
        &[
            ("src/p.erkin", "@sys\nfn main() {\n    return 0\n}\n"),
            ("src/profiles/ucak.erkin", "profile ucak {\n    forbid [heap]\n}\n"),
            ("src/contracts/k.erkin", &yigin_kontrati("k", "yk")),
            ("src/contracts/k2.erkin", k2),
        ],
    );
    let e = teshis(&o, &dir, &[], "E0074");
    assert!(e.contains("`k`") && e.contains("`heap`") && e.contains("`ucak`"), "zincirdeki kontrat yakalanmalı: {e}");
}

#[test]
fn provides_kalitilir() {
    let o = Ortam::bos();
    // `k3 extends k`: kendi `provides` yazmasa da `heap` sağlar.
    let k3 = "@metal\ncontract k3 extends k {\n    lower(form) {\n        return base.lower(form)\n    }\n}\n";
    let dir = proje(
        "kalitim",
        &config("ucak", "k3"),
        &[
            ("src/p.erkin", "@sys\nfn main() {\n    return 0\n}\n"),
            ("src/profiles/ucak.erkin", "profile ucak {\n    forbid [heap]\n}\n"),
            ("src/contracts/k.erkin", &yigin_kontrati("k", "yk")),
            ("src/contracts/k3.erkin", k3),
        ],
    );
    let e = teshis(&o, &dir, &[], "E0074");
    assert!(e.contains("`k3`") && e.contains("`heap`"), "kalıtılan yetenek yakalanmalı: {e}");
    // Ekleme: `k4 extends k` kendi `provides [net]` yazar; ikisi birden.
    let k4 = "@metal\ncontract k4 extends k {\n    provides [net]\n    lower(form) {\n        return base.lower(form)\n    }\n}\n";
    for yasak in ["heap", "net"] {
        let dir = proje(
            &format!("kalitim-{yasak}"),
            &config("ucak", "k4"),
            &[
                ("src/p.erkin", "@sys\nfn main() {\n    return 0\n}\n"),
                ("src/profiles/ucak.erkin", &format!("profile ucak {{\n    forbid [{yasak}]\n}}\n")),
                ("src/contracts/k.erkin", &yigin_kontrati("k", "yk")),
                ("src/contracts/k4.erkin", k4),
            ],
        );
        let e = teshis(&o, &dir, &[], "E0074");
        assert!(e.contains(&format!("`{yasak}`")), "{yasak} yakalanmalı: {e}");
    }
}

/// `libs [m]` yazan kontrat: `yap <ifade> { }` deyimi `return mem_x()` olur.
const LIBS_KONTRATI: &str = "@metal\ncontract yap {\n    keywords [yap]\n    libs [m]\n    lower(form) {\n        let b = meta.block()\n        meta.block_push(b, meta.return(meta.call(\"mem_x\", meta.list())))\n        return b\n    }\n}\n";

/// Kütüphane modülü: `pub fn mem_x` özel bir yardımcıya dayanır.
const M_MODULU: &str = "@sys\npub fn mem_x() {\n    return ic() + 1\n}\n\nfn ic() {\n    return 6\n}\n";

#[test]
fn libs_acilan_kodda_gorunur() {
    let o = Ortam::bos();
    yaz(&o.lib_dir, &[("m.erkin", M_MODULU)]);
    let dir = proje(
        "libs",
        &config("none", "yap"),
        &[("src/p.erkin", "@sys\nfn main() {\n    yap 0 {\n    }\n}\n"), ("src/contracts/yap.erkin", LIBS_KONTRATI)],
    );
    assert_eq!(iki_hedef(&o, &dir, &[]), (7, String::new()));
    let c = check(&o, &dir);
    assert!(c.contains(&format!("module m → {}", o.lib_dir.join("m.erkin").display())), "libs modülü listelenmeli: {c}");
    // Proje `src/`'sindeki modül kütüphanedekinden önce gelir (dizinli `use` araması).
    let dir = proje(
        "libs-proje",
        &config("none", "yap"),
        &[
            ("src/p.erkin", "@sys\nfn main() {\n    yap 0 {\n    }\n}\n"),
            ("src/contracts/yap.erkin", LIBS_KONTRATI),
            ("src/m.erkin", "@sys\npub fn mem_x() {\n    return 9\n}\n"),
        ],
    );
    assert_eq!(iki_hedef(&o, &dir, &[]), (9, String::new()));
    // Bulunamayan `libs` modülü kontrat dosyasının konumuyla E0056.
    let bos = Ortam::bos();
    let dir = proje("libs-yok", &config("none", "yap"), &[("src/p.erkin", "@sys\nfn main() {\n    yap 0 {\n    }\n}\n"), ("src/contracts/yap.erkin", LIBS_KONTRATI)]);
    let e = teshis(&bos, &dir, &[], "E0056");
    assert!(e.contains("contracts/yap.erkin:4:"), "teşhis kontratın `libs` satırını göstermeli: {e}");
}

#[test]
fn libs_kullaniciya_gorunmez() {
    let o = Ortam::bos();
    yaz(&o.lib_dir, &[("m.erkin", M_MODULU)]);
    let dir = proje(
        "libs-gizli",
        &config("none", "yap"),
        &[("src/p.erkin", "@sys\nfn main() {\n    return mem_x()\n}\n"), ("src/contracts/yap.erkin", LIBS_KONTRATI)],
    );
    let e = teshis(&o, &dir, &[], "E0058");
    assert!(e.contains("`mem_x`") && e.contains("use m"), "ipucu `use m` olmalı: {e}");
    // `use m` yazınca görünür.
    let dir = proje(
        "libs-use",
        &config("none", "yap"),
        &[("src/p.erkin", "@sys\nuse m\n\nfn main() {\n    return mem_x()\n}\n"), ("src/contracts/yap.erkin", LIBS_KONTRATI)],
    );
    assert_eq!(iki_hedef(&o, &dir, &[]), (7, String::new()));
}

/// `koru <ifade> { blok }`: bloktaki her `return`'den önce `iz()` çağrılır.
const KORU_KONTRATI: &str = "@metal\ncontract koru {\n    keywords [koru]\n    lower(form) {\n        let body = meta.list_get(form, 1)\n        meta.before_returns(body, meta.expr_stmt(meta.call(\"iz\", meta.list())))\n        return body\n    }\n}\n";

#[test]
fn before_returns_birim() {
    let o = Ortam::bos();
    let main = "@sys\nfn iz() {\n    syscall(1, 1, \"R\\n\", 2)\n    return 0\n}\n\nfn g(v) {\n    syscall(1, 1, \"G\\n\", 2)\n    return v\n}\n\nfn f(c) {\n    koru 0 {\n        if c == 1 {\n            return g(1)\n        } else {\n            if c == 2 {\n                return 3\n            }\n        }\n        return 2\n    }\n}\n\nfn main() {\n    return f(1) * 100 + f(2) * 10 + f(0)\n}\n";
    let dir = proje("before", &config("none", "koru"), &[("src/p.erkin", main), ("src/contracts/koru.erkin", KORU_KONTRATI)]);
    // Değer `iz`'den önce hesaplanır: `G` sonra `R`.
    assert_eq!(iki_hedef(&o, &dir, &[]), (132, "G\nR\nR\nR\n".to_string()));
}

#[test]
fn before_returns_ic_fn_e_girmez() {
    let o = Ortam::bos();
    // Program kancası: kök düğümde çağrılınca iç `fn`'lere girmez; `main`'in kendi düğümünde
    // çağrılınca onun gövdesine girer.
    let kok = "@metal\ncontract kok {\n    program(p) {\n        meta.before_returns(p, meta.expr_stmt(meta.call(\"iz\", meta.list())))\n        return 0\n    }\n}\n";
    let ana = "@metal\ncontract ana {\n    uses [while]\n    program(p) {\n        let n = meta.child_count(p)\n        let i = 0\n        while i < n {\n            let c = meta.child(p, i)\n            if meta.is(c, \"fn\") {\n                if meta.name_eq(c, \"main\") {\n                    meta.before_returns(c, meta.expr_stmt(meta.call(\"iz\", meta.list())))\n                }\n            }\n            i = i + 1\n        }\n        return 0\n    }\n}\n";
    let main = "@sys\nfn iz() {\n    syscall(1, 1, \"R\\n\", 2)\n    return 0\n}\n\nfn main() {\n    return 5\n}\n";
    let dir = proje("ic-fn", &config("none", "kok"), &[("src/p.erkin", main), ("src/contracts/kok.erkin", kok)]);
    assert_eq!(iki_hedef(&o, &dir, &[]), (5, String::new()), "kök düğümde iç fn'lere girilmemeli");
    let dir = proje("fn-dugumu", &config("none", "ana"), &[("src/p.erkin", main), ("src/contracts/ana.erkin", ana)]);
    assert_eq!(iki_hedef(&o, &dir, &[]), (5, "R\n".to_string()), "fn düğümünde gövdeye girilmeli");
}
