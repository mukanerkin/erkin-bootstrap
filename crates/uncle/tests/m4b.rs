//! M4-1b uçtan uca sınamaları: çekirdekte kısa devreli `&&` ve `||` (x86 ikilisi).
//! Her sınama küçük bir proje kurar, `uncle run` ile koşturur, çıkış koduna bakar.

use std::path::PathBuf;
use std::process::{Command, Output};

fn uncle() -> Command {
    Command::new(env!("CARGO_BIN_EXE_uncle"))
}

fn temp_dir(tag: &str) -> PathBuf {
    // Sayaç, aynı etiketi seçen iki testin dizinlerini ayırır.
    static SAYAC: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = SAYAC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-m4b-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// `uncle new` ile proje kurar, kaynağı yazar, `uncle run` ile koşturur.
fn kos(tag: &str, kaynak: &str) -> Output {
    let tmp = temp_dir(tag);
    let proje = tmp.join("mantik");
    let o = uncle().current_dir(&tmp).args(["new", "mantik"]).output().unwrap();
    assert!(o.status.success(), "new çalışmalı: {}", String::from_utf8_lossy(&o.stderr));
    std::fs::write(proje.join("src/mantik.erkin"), kaynak).unwrap();
    uncle().arg("run").arg(&proje).output().unwrap()
}

fn kod(o: &Output) -> Option<i32> {
    assert!(o.stderr.is_empty() || o.status.code() != Some(2), "derleme teşhisi: {}", String::from_utf8_lossy(&o.stderr));
    o.status.code()
}

/// Sayacı artıran yan etkili fonksiyon; kısa devre onu çağırmamalı.
const YAN: &str = "@metal\n\nstatic sayac[8]\n\nfn yan() {\n    store64(sayac, load64(sayac) + 1)\n    return 1\n}\n\n";

#[test]
fn kisa_devre_ve() {
    let src = format!(
        "{YAN}fn main() {{\n    let a = 0 && yan()\n    let b = 1 && yan()\n    if 1 && 0 {{\n        return 200\n    }}\n    return a * 100 + b * 10 + load64(sayac)\n}}\n"
    );
    let o = kos("ve", &src);
    assert_eq!(kod(&o), Some(11), "a=0, b=1, yan yalnız bir kez çağrılmalı: {}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn kisa_devre_veya() {
    let src = format!(
        "{YAN}fn main() {{\n    let a = 1 || yan()\n    let b = 0 || yan()\n    return a * 100 + b * 10 + load64(sayac)\n}}\n"
    );
    let o = kos("veya", &src);
    assert_eq!(kod(&o), Some(111), "a=1, b=1, yan yalnız bir kez çağrılmalı: {}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn arguman_icinde_mantiksal() {
    // g(1, 1, 3) = 71; (0 || 1) && 1 = 1 → 100; g(2, 1 > 2 || 0, 0) = 2; 2 && 0 || 7 = 1.
    let src = format!(
        "{YAN}fn g(x, y, z) {{\n    return x + y * 10 + z * 20\n}}\n\nfn main() {{\n    let r = g(1, 2 > 1 && 3 > 2, 3) + ((0 || 1) && 1) * 100 + g(2, 1 > 2 || 0, 0)\n    return r + (2 && 0 || 7) + load64(sayac) * 50\n}}\n"
    );
    let o = kos("arguman", &src);
    assert_eq!(kod(&o), Some(174), "argüman içi mantıksal değerler ve tutarlı yığın: {}", String::from_utf8_lossy(&o.stderr));
}
