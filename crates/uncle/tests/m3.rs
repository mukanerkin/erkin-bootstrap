//! M3 uçtan uca sınamaları: `while`/`for` kontratları, genişletme, `uses`,
//! kötü kontratlar ve bayt özdeşliği. Ortam değişkenleri yalnız alt sürece verilir.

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
    let d = std::env::temp_dir().join(format!("uncle-m3-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
    std::fs::canonicalize(root().join("contracts")).expect("depo kökünde contracts/ olmalı")
}

/// Kurulum dizini depodaki `contracts/`; kullanıcı dizini boş bir geçici dizin.
fn uncle(home: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_uncle"));
    c.env("UNCLE_CONTRACTS_DIR", contracts_dir()).env("ERKIN_HOME", home);
    c
}

fn proje(ad: &str) -> PathBuf {
    root().join("tests/m3").join(ad)
}

fn run(ad: &str) -> Output {
    let home = temp_dir("home");
    // Kopya üzerinde koşulur: `cache/` paralel testlerde paylaşılmaz.
    uncle(&home).arg("run").arg(kopyala(ad)).output().unwrap()
}

fn check(dir: &Path) -> Output {
    let home = temp_dir("home");
    uncle(&home).arg("check").arg(dir).output().unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Proje dizinini (cache/target hariç) geçici bir dizine kopyalar.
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
    rec(&proje(ad), &to);
    to
}

#[test]
fn dongu_testleri_gecer() {
    let home = temp_dir("home");
    let o = uncle(&home).arg("test").arg(kopyala("dongu")).output().unwrap();
    assert!(o.status.success(), "dongu testleri geçmeli: {}", out(&o));
    assert!(out(&o).contains("3/3 geçti"), "3/3 geçmeli: {}", out(&o));
}

#[test]
fn dongu_run_fib_elli_bes() {
    let o = run("dongu");
    assert_eq!(o.status.code(), Some(55), "while ile fib(10) = 55 olmalı: {}", out(&o));
}

#[test]
fn iki_for_doksan() {
    let o = run("iki_for");
    assert_eq!(o.status.code(), Some(90), "iki ayrı `for i` döngüsü 90 vermeli: {}", out(&o));
}

#[test]
fn liste_yok_e0006_ipucuyla_reddedilir() {
    let o = run("liste_yok");
    assert_eq!(o.status.code(), Some(2), "teşhis çıkış kodu 2 olmalı: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout boş olmalı");
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("E0006") && e.contains("contracts"), "E0006 ve `contracts` ipucu beklenir: {e}");
}

#[test]
fn genislet_sayac_bes_ve_zincir_iki_halka() {
    let o = run("genislet");
    assert_eq!(o.status.code(), Some(5), "5 tur sonunda sayac == 5 olmalı: {}", out(&o));
    let c = check(&proje("genislet"));
    assert!(c.status.success(), "check geçmeli: {}", out(&c));
    let beklenen = format!(
        "kontrat while → src/contracts/while.erkin ⟶ {}\n",
        contracts_dir().join("while.erkin").display()
    );
    let s = String::from_utf8_lossy(&c.stdout);
    assert!(s.starts_with("sorun yok: genislet\n"), "ilk satır `sorun yok`: {s}");
    assert!(s.contains(&beklenen), "zincir iki halka olmalı: {s}");
}

#[test]
fn ustune_yaz_tek_halka_ve_sonuc_farki() {
    let o = run("ustune_yaz");
    assert_eq!(o.status.code(), Some(7), "gölgeleyen while gövdeyi bir kez koşmalı: {}", out(&o));
    let c = check(&proje("ustune_yaz"));
    let s = String::from_utf8_lossy(&c.stdout);
    assert!(s.contains("kontrat while → src/contracts/while.erkin\n"), "zincir tek halka olmalı: {s}");
    assert!(!s.contains('⟶'), "alttaki gölgelendiği için ok olmamalı: {s}");
}

#[test]
fn uses_ile_proje_kontrati_while_kullanir() {
    let o = run("uses_ile");
    assert_eq!(o.status.code(), Some(15), "repeat gövdeyi 3 kez açmalı: {}", out(&o));
}

#[test]
fn kullanici_while_uses_ile_gelse_de_kullanilamaz() {
    // `while` yalnız `uses` ile geldi, config'te yok: kullanıcı kodunda E0006.
    let dir = kopyala("uses_ile");
    std::fs::write(
        dir.join("src/uses_ile.erkin"),
        "@metal\nfn main() {\n    let n = 1\n    while n != 0 {\n        n = 0\n    }\n    return n\n}\n",
    )
    .unwrap();
    let o = check(&dir);
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0006"), "{}", out(&o));
}

/// `kotu_kontrat` projesini, config'e `kontrat` konup girişi `kaynak` yaparak sınar.
fn kotu(kontrat: &str, kaynak: &str) -> (Output, PathBuf) {
    let dir = kopyala("kotu_kontrat");
    let cfg = std::fs::read_to_string(dir.join("src/config.erkin")).unwrap();
    std::fs::write(dir.join("src/config.erkin"), cfg.replace("contracts = []", &format!("contracts = [{kontrat}]"))).unwrap();
    std::fs::write(dir.join("src/kotu_kontrat.erkin"), kaynak).unwrap();
    (check(&dir), dir)
}

#[test]
fn kotu_kontrat_syscall_e0041_dosya_yoluyla() {
    let (o, _) = kotu("kotu_sys", "@metal\nfn main() {\n    return 0\n}\n");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    assert!(o.stdout.is_empty(), "stdout boş olmalı");
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("E0041") && e.contains("kotu_sys"), "E0041 ve kontrat adı: {e}");
    assert!(e.contains("src/contracts/kotu_sys.erkin"), "kontrat dosyasının yolu görünmeli: {e}");
}

#[test]
fn kotu_kontrat_sonsuz_dongu_e0042() {
    let (o, _) = kotu("kotu_sonsuz", "@metal\nfn main() {\n    sonsuz 1 {\n        let z = 0\n    }\n    return 0\n}\n");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("E0042") && e.contains("kotu_sonsuz"), "E0042 ve kontrat adı: {e}");
}

#[test]
fn kotu_kontrat_yanlis_tutamac_e0050() {
    let (o, _) = kotu("kotu_tur", "@metal\nfn main() {\n    tur 1 {\n        let z = 0\n    }\n    return 0\n}\n");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("E0050") && e.contains("kotu_tur"), "E0050 ve kontrat adı: {e}");
}

#[test]
fn bayt_ozdes_kullanilmayan_kontrat_ikiliye_girmez() {
    let kaynak = "@metal\nfn fib(n) {\n    let a = 0\n    let b = 1\n    label top\n    if n == 0 {\n        return a\n    }\n    let t = a + b\n    a = b\n    b = t\n    n = n - 1\n    goto top\n}\nfn main() {\n    return fib(10)\n}\n";
    let mut ikililer = Vec::new();
    for liste in ["[]", "[while, for]"] {
        let dir = temp_dir("bayt").join("p");
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/config.erkin"), format!("layer = metal\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = {liste}\n")).unwrap();
        std::fs::write(dir.join("src/p.erkin"), kaynak).unwrap();
        let home = temp_dir("home");
        let o = uncle(&home).arg("compile").arg(&dir).output().unwrap();
        assert!(o.status.success(), "`{liste}` ile derlenmeli: {}", out(&o));
        ikililer.push(std::fs::read(dir.join("target/p")).unwrap());
    }
    assert_eq!(ikililer[0], ikililer[1], "kullanılmayan kontratlar ikiliyi değiştirmemeli");
}

#[test]
fn check_kurulum_kontratlarini_mutlak_yolla_listeler() {
    let c = check(&proje("dongu"));
    assert!(c.status.success(), "{}", out(&c));
    let s = String::from_utf8_lossy(&c.stdout);
    let w = format!("kontrat while → {}\n", contracts_dir().join("while.erkin").display());
    let f = format!("kontrat for   → {}\n", contracts_dir().join("for.erkin").display());
    assert!(s.contains(&w) && s.contains(&f), "iki kontrat da hizalı listelenmeli: {s}");
}

/// Tek kontratlı geçici bir proje kurar ve `check` koşar.
fn gecici_proje(kontrat: &str, kaynak: &str, katman: &str) -> Output {
    let dir = temp_dir("gecici").join("p");
    std::fs::create_dir_all(dir.join("src/contracts")).unwrap();
    std::fs::write(dir.join("src/config.erkin"), format!("layer = {katman}\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [k]\n")).unwrap();
    std::fs::write(dir.join("src/contracts/k.erkin"), kontrat).unwrap();
    std::fs::write(dir.join("src/p.erkin"), kaynak).unwrap();
    check(&dir)
}

#[test]
fn acilan_kodda_hata_kontrat_notu_tasir() {
    // Kontrat tanımsız bir ada başvuran kod üretir: hata kullanıcının `k` satırında çıkar.
    let kontrat = "@metal\ncontract k {\n    keywords [k]\n    lower(form) {\n        let b = meta.block()\n        meta.block_push(b, meta.expr_stmt(meta.name(\"yok_ad\")))\n        return b\n    }\n}\n";
    let o = gecici_proje(kontrat, "@metal\nfn main() {\n    k 1 {\n        let z = 0\n    }\n    return 0\n}\n", "metal");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("E0007") && e.contains("(`k` kontratının açtığı kodda)"), "açılan kod notu beklenir: {e}");
    assert!(e.contains("p.erkin:3:"), "konum kullanıcının kelimesi olmalı: {e}");
}

#[test]
fn kontrat_katmani_config_katmanindan_yuksekse_reddedilir() {
    let kontrat = "@sys\ncontract k {\n    keywords [k]\n    lower(form) {\n        return meta.block()\n    }\n}\n";
    let o = gecici_proje(kontrat, "@metal\nfn main() {\n    return 0\n}\n", "metal");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("E0011") && e.contains("src/contracts/k.erkin"), "E0011 kontrat dosyasının yoluyla: {e}");
}
