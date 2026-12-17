//! M4-1 uçtan uca sınamaları: `program` kancası uncle'a bağlı, `let ad[N]` tamponu,
//! kontratsız tür işaretlerinin teşhisleri, kötü program kancaları ve bayt özdeşliği.
//! Ortam değişkenleri yalnız alt sürece verilir.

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
    let d = std::env::temp_dir().join(format!("uncle-m4-{}-{}-{}", std::process::id(), n, tag));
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
    root().join("tests/m4").join(ad)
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

fn komut(alt: &str, dir: &Path) -> Output {
    let home = temp_dir("home");
    uncle(&home).arg(alt).arg(dir).output().unwrap()
}

fn run(ad: &str) -> Output {
    // Kopya üzerinde koşulur: `cache/` paralel testlerde paylaşılmaz.
    komut("run", &kopyala(ad))
}

/// `ad` projesini kopyalar; config'teki `contracts = []` yerine `liste` konur ve giriş `kaynak` olur.
fn degistir(ad: &str, liste: &str, kaynak: &str) -> PathBuf {
    let dir = kopyala(ad);
    let cfg_yolu = dir.join("src/config.erkin");
    let cfg = std::fs::read_to_string(&cfg_yolu).unwrap();
    std::fs::write(&cfg_yolu, cfg.replace("contracts = []", &format!("contracts = {liste}"))).unwrap();
    std::fs::write(dir.join(format!("src/{ad}.erkin")), kaynak).unwrap();
    dir
}

/// Teşhis beklenir: çıkış 2, stdout boş, çıktı dosyası yazılmamış; stderr döner.
fn teshis(o: &Output, dir: &Path) -> String {
    assert_eq!(o.status.code(), Some(2), "teşhis çıkış kodu 2 olmalı: {}", out(o));
    assert!(o.stdout.is_empty(), "stdout boş olmalı: {}", out(o));
    assert!(!dir.join("target").exists(), "teşhiste çıktı yazılmamalı");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn bolme_kontrati_udiv_urem_yapar() {
    let o = run("division");
    assert_eq!(o.status.code(), Some(16), "100 / 7 + 100 % 7 = 14 + 2 = 16 olmalı: {}", out(&o));
}

#[test]
fn bolme_kontratsiz_e0006_ipucuyla() {
    let dir = kopyala("division");
    let cfg = std::fs::read_to_string(dir.join("src/config.erkin")).unwrap();
    std::fs::write(dir.join("src/config.erkin"), cfg.replace("[div]", "[]")).unwrap();
    let e = teshis(&komut("compile", &dir), &dir);
    assert!(e.contains("E0006") && e.contains("`/`") && e.contains("types"), "`/` için E0006 ve `types` ipucu: {e}");
    assert!(e.contains("division.erkin:5:12"), "konum bölme ifadesi (sol işlenen) olmalı: {e}");
}

#[test]
fn sabit_bildirimi_kirk_iki() {
    let o = run("constant");
    assert_eq!(o.status.code(), Some(42), "`sabit X = 42` ile main X döndürmeli: {}", out(&o));
}

#[test]
fn katman_dosyanin_katmani() {
    let o = run("layer");
    assert_eq!(o.status.code(), Some(1), "dosya @sys: layer() 1 olmalı (config app olsa da): {}", out(&o));
}

#[test]
fn katman_yazilmamissa_configteki() {
    let dir = kopyala("layer");
    std::fs::write(dir.join("src/layer.erkin"), "fn main() {\n    return katman()\n}\n").unwrap();
    let o = komut("run", &dir);
    assert_eq!(o.status.code(), Some(2), "katman satırı yoksa config'teki (app = 2) olmalı: {}", out(&o));
    assert!(o.stderr.is_empty(), "teşhis olmamalı: {}", out(&o));
}

#[test]
fn tampon_her_giriste_sifir() {
    let o = run("buffer");
    assert_eq!(o.status.code(), Some(42), "iki çağrının her biri 21 vermeli (tampon sıfırlı, 8'e hizalı): {}", out(&o));
}

/// `isaretsiz` projesi `contracts = []` ile; giriş `kaynak` olur, `check` koşar.
fn isaretsiz(liste: &str, kaynak: &str) -> String {
    let dir = degistir("unsigned", liste, kaynak);
    teshis(&komut("check", &dir), &dir)
}

#[test]
fn isaretsiz_tur_isareti_e0052() {
    let e = isaretsiz("[]", "@metal\nfn main() {\n    let x: u32 = 1\n    return x\n}\n");
    assert!(e.contains("E0052") && e.contains("types"), "E0052 ve `types` ipucu: {e}");
    assert!(e.contains("unsigned.erkin:3:"), "konum `let` satırı olmalı: {e}");
}

#[test]
fn isaretsiz_bolme_e0006() {
    let e = isaretsiz("[]", "@metal\nfn main() {\n    let a = 6\n    let b = 3\n    return a / b\n}\n");
    assert!(e.contains("E0006") && e.contains("`/`") && e.contains("types"), "E0006, işleç ve ipucu: {e}");
    assert!(e.contains("unsigned.erkin:5:12"), "konum bölme ifadesi olmalı: {e}");
}

#[test]
fn isaretsiz_alan_erisimi_e0053() {
    let e = isaretsiz("[]", "@metal\nfn main() {\n    let h = 0\n    return h.f\n}\n");
    assert!(e.contains("E0053") && e.contains("alan erişimi") && e.contains("types"), "E0053, biçim adı ve ipucu: {e}");
    assert!(e.contains("unsigned.erkin:4:"), "konum `h.f` satırı olmalı: {e}");
}

#[test]
fn isaretsiz_islenmeyen_bildirim_e0054() {
    let e = isaretsiz("[no_constant]", "@metal\nsabit X = 1\nfn main() {\n    return 0\n}\n");
    assert!(e.contains("E0054") && e.contains("`sabit`") && e.contains("`no_constant`"), "E0054, kelime ve kontrat: {e}");
    assert!(e.contains("unsigned.erkin:2:1"), "konum bildirim kelimesi olmalı: {e}");
}

fn kotu(kontrat: &str, kaynak: &str) -> String {
    let dir = degistir("bad_program", &format!("[{kontrat}]"), kaynak);
    teshis(&komut("check", &dir), &dir)
}

#[test]
fn kotu_program_sonsuz_dongu_e0042() {
    let e = kotu("infinite_program", "@metal\nfn main() {\n    return 0\n}\n");
    assert!(e.contains("E0042") && e.contains("infinite_program") && e.contains("200000000"), "E0042, kontrat ve program sınırı: {e}");
}

#[test]
fn kotu_program_ifade_yerine_deyim_e0050() {
    let e = kotu("expr_stmt", "@metal\nfn main() {\n    return 7\n}\n");
    assert!(e.contains("E0050") && e.contains("expr_stmt") && e.contains("replace"), "E0050, kontrat ve işlev: {e}");
    assert!(e.contains("bad_program.erkin:3:12"), "konum değiştirilmek istenen ifade olmalı: {e}");
}

#[test]
fn kotu_program_genisletmede_is_e0045() {
    let e = kotu("expand_is", "@metal\nfn main() {\n    bak 1 {\n        let z = 0\n    }\n    return 0\n}\n");
    assert!(e.contains("E0045") && e.contains("expand_is") && e.contains("meta.is") && e.contains("program"), "E0045, kontrat ve işlev: {e}");
}

#[test]
fn program_kancasinin_kurdugu_kodda_hata_konumu() {
    // `katman` kontratı yalnız `katman()` çağrısını değiştirir; tanımsız `yok` kullanıcının satırında kalır.
    let dir = kopyala("layer");
    std::fs::write(dir.join("src/layer.erkin"), "@sys\nfn main() {\n    let a = katman()\n    return yok\n}\n").unwrap();
    let e = teshis(&komut("check", &dir), &dir);
    assert!(e.contains("E0007") && e.contains("layer.erkin:4:12"), "tanımsız ad kendi konumunda: {e}");
}

/// İkiliyi çalıştırılabilir bir geçici dosyaya yazar; yolu döndürür.
fn ikili_yaz(b: &[u8]) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let yol = temp_dir("ikili").join("p");
    std::fs::write(&yol, b).unwrap();
    std::fs::set_permissions(&yol, std::fs::Permissions::from_mode(0o755)).unwrap();
    yol
}

#[test]
fn bayt_ozdes_m4() {
    let kaynak = "@metal\nstatic sayac[8]\nfn fib(n) {\n    let a = 0\n    let b = 1\n    let t[16]\n    label top\n    if n == 0 {\n        return a\n    }\n    store64(t, a + b)\n    a = b\n    b = load64(t)\n    n = n - 1\n    goto top\n}\nfn main() {\n    store64(sayac, fib(10))\n    return load64(sayac)\n}\n";
    // Her düğümü kendisiyle değiştiren ama hiçbir şeyi değiştirmeyen kanca.
    let kontrat = "@metal\ncontract ayni {\n    program(p) {\n        gez(p)\n        return 0\n    }\n    fn gez(h) {\n        let n = meta.child_count(h)\n        let i = 0\n        label top\n        if i < n {\n            let c = meta.child(h, i)\n            gez(c)\n            meta.replace(c, c)\n            i = i + 1\n            goto top\n        }\n        return 0\n    }\n}\n";
    let mut ikililer = Vec::new();
    for liste in ["[]", "[ayni]"] {
        let dir = temp_dir("bayt").join("p");
        std::fs::create_dir_all(dir.join("src/contracts")).unwrap();
        std::fs::write(dir.join("src/config.erkin"), format!("layer = metal\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = {liste}\n")).unwrap();
        std::fs::write(dir.join("src/contracts/ayni.erkin"), kontrat).unwrap();
        std::fs::write(dir.join("src/p.erkin"), kaynak).unwrap();
        let o = komut("compile", &dir);
        assert!(o.status.success(), "`{liste}` ile derlenmeli: {}", out(&o));
        ikililer.push(std::fs::read(dir.join("target/p")).unwrap());
    }
    assert_eq!(ikililer[0], ikililer[1], "değiştirmeyen program kancası ikiliyi değiştirmemeli");
    let o = Command::new(ikili_yaz(&ikililer[1])).output().unwrap();
    assert_eq!(o.status.code(), Some(55), "kancalı ikili fib(10) = 55 vermeli");
}
