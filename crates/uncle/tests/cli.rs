//! uncle ikilisinin uçtan uca davranış testleri.

use std::process::Command;

fn uncle(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_uncle")).args(args).output().unwrap()
}

#[test]
fn help_cikis_sifir_ve_komutlari_listeler() {
    let o = uncle(&["help"]);
    assert!(o.status.success(), "help başarıyla çıkmalı");
    let out = String::from_utf8(o.stdout).unwrap();
    for k in ["new", "compile", "run", "test", "help"] {
        assert!(out.contains(k), "yardım metni `{k}` içermeli");
    }
}

#[test]
fn bilinmeyen_komut_cikis_iki() {
    let o = uncle(&["derle"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty(), "hatada stdout boş kalmalı");
    assert!(String::from_utf8(o.stderr).unwrap().contains("derle"));
}

/// Süreç kimliği ve etiketle benzersiz geçici dizin kurar.
fn temp_dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("uncle-test-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn uncle_in(dir: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_uncle")).args(args).current_dir(dir).output().unwrap()
}

#[test]
fn new_proje_iskeleti_olusturur() {
    let tmp = temp_dir("new-iskelet");
    let o = uncle_in(&tmp, &["new", "p"]);
    assert!(o.status.success(), "new başarıyla çıkmalı: {}", String::from_utf8_lossy(&o.stderr));
    for yol in ["src/p.erkin", "src/config.erkin", "tests/merhaba.erkin"] {
        assert!(tmp.join("p").join(yol).is_file(), "`{yol}` dosyası oluşmalı");
    }
    assert!(tmp.join("p/src/contracts").is_dir(), "src/contracts/ dizini oluşmalı");
    let cfg = std::fs::read_to_string(tmp.join("p/src/config.erkin")).unwrap();
    for satir in ["layer = metal", "target = x86_64-linux-elf", "profile = none", "contracts = []"] {
        assert!(cfg.contains(satir), "config `{satir}` içermeli");
    }
    assert!(erkin_core::config::parse_config(&cfg).is_ok(), "üretilen config parse_config ile geçerli olmalı");
    let prog = std::fs::read_to_string(tmp.join("p/src/p.erkin")).unwrap();
    assert!(prog.contains("@metal") && prog.contains("len(\"merhaba, dünya\\n\")"), "merhaba dünya programı olmalı");
    let test = std::fs::read_to_string(tmp.join("p/tests/merhaba.erkin")).unwrap();
    assert!(test.starts_with("// beklenen-cikis: 0\n// beklenen-stdout: merhaba, dünya\\n\n"), "test başlıkları olmalı");
}

#[test]
fn new_var_olan_dizini_ezmez() {
    let tmp = temp_dir("new-ezmez");
    assert!(uncle_in(&tmp, &["new", "p"]).status.success());
    let yol = tmp.join("p/src/p.erkin");
    std::fs::write(&yol, "benim dosyam").unwrap();
    let o = uncle_in(&tmp, &["new", "p"]);
    assert_eq!(o.status.code(), Some(2), "var olan dizinde çıkış 2 olmalı");
    assert!(o.stdout.is_empty(), "hatada stdout boş kalmalı");
    assert_eq!(std::fs::read_to_string(&yol).unwrap(), "benim dosyam", "var olan dosya ezilmemeli");
}

#[test]
fn new_gecersiz_ad_reddedilir() {
    let tmp = temp_dir("new-gecersiz");
    for ad in ["Merhaba Dünya", "", "a/b", "A"] {
        let o = uncle_in(&tmp, &["new", ad]);
        assert_eq!(o.status.code(), Some(2), "`{ad}` adı reddedilmeli");
    }
    assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0, "reddedilen adla hiçbir şey oluşmamalı");
}
