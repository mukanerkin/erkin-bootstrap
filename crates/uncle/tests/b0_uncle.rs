//! Basamak 0, Görev 2: isimli komut biçimi (`to:`, `as:`, `with k:v and k:v`, `args:"…"`),
//! program argümanları ve `uncle test`'in `argumanlar`/`girdi`/`hedef` başlıkları.
//! Her test geçici dizinde gerçek bir proje kurar ve uncle ikilisini çalıştırır.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // Sayaç, aynı etiketi seçen iki testin dizinlerini ayırır.
    static SAYAC: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = SAYAC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b0-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// `<geçici>/p` projesi: `src/p.erkin` = `main`, config katmanı `layer`, kontratlar `contracts`.
fn proje(tag: &str, layer: &str, contracts: &str, main: &str) -> PathBuf {
    let p = temp_dir(tag).join("p");
    std::fs::create_dir_all(p.join("src")).unwrap();
    std::fs::create_dir_all(p.join("tests")).unwrap();
    std::fs::write(p.join("src/p.erkin"), main).unwrap();
    let cfg = format!("layer = {layer}\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [{contracts}]\n");
    std::fs::write(p.join("src/config.erkin"), cfg).unwrap();
    p
}

/// uncle'ı projenin üst dizininde çalıştırır; kaynak `p`. Kontratlar depodaki `contracts/`.
fn uncle(p: &Path, args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(p.parent().unwrap())
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", temp_dir("home"))
        .args(args)
        .output()
        .unwrap()
}

/// Teşhis: çıkış 2, stdout boş. stderr döner.
fn teshis(o: &Output, neden: &str) -> String {
    assert_eq!(o.status.code(), Some(2), "{neden}: çıkış 2 bekleniyordu: {}", out(o));
    assert!(o.stdout.is_empty(), "{neden}: teşhiste stdout boş olmalı: {}", out(o));
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// argc 3 ve `argv(1) = "a"`, `argv(2) = "bc"` ise argc'yi döndürür; değilse 100+ bir kod.
const ARGV_PROG: &str = "\
@sys
fn main() {
    if argc() != 3 {
        return 100
    }
    let a = argv(1)
    if load8(a) != 97 {
        return 101
    }
    if load8(a + 1) != 0 {
        return 102
    }
    let b = argv(2)
    if load8(b) != 98 {
        return 103
    }
    if load8(b + 1) != 99 {
        return 104
    }
    if load8(b + 2) != 0 {
        return 105
    }
    return argc()
}
";

const ARGC_PROG: &str = "@sys\nfn main() {\n    return argc()\n}\n";

#[test]
fn run_argumanlari_gecer() {
    let p = proje("run-args", "sys", "", ARGV_PROG);
    let o = uncle(&p, &["run", "p", "with", "args:a, bc"]);
    assert_eq!(o.status.code(), Some(3), "argc 3 ve argv doğru olmalı: {}", out(&o));
    // Öteki öğelerle birlikte, `and` ve sondaki virgül ayırıcısıyla.
    let o = uncle(&p, &["run", "p", "as:q", "with", "layer:sys,", "args:a,bc", "and", "target:x86_64-linux-elf"]);
    assert_eq!(o.status.code(), Some(3), "ayırıcılarla da geçmeli: {}", out(&o));
    assert!(p.join("cache/q").is_file(), "`as:q` cache/q yazmalı");
}

/// argc 2 ve `argv(1) = "x y"` ise 2 döndürür: öğe içindeki boşluk korunur, kenarlar kırpılır.
const BOSLUKLU_PROG: &str = "\
@sys
fn main() {
    if argc() != 2 {
        return 100
    }
    let a = argv(1)
    if load8(a) != 120 {
        return 101
    }
    if load8(a + 1) != 32 {
        return 102
    }
    if load8(a + 2) != 121 {
        return 103
    }
    if load8(a + 3) != 0 {
        return 104
    }
    return argc()
}
";

/// Her argümanı (`argv(1)`'den başlayarak) arkasına `|` koyup basar; argc'yi döndürür.
const ECHO_PROG: &str = "\
@sys
fn main() {
    let ayrac = \"|\"
    let i = 1
    let p = 0
    label dis
    if i == argc() {
        goto son
    }
    p = argv(i)
    label ic
    if load8(p) == 0 {
        goto bitti
    }
    syscall(1, 1, p, 1)
    p = p + 1
    goto ic
    label bitti
    syscall(1, 1, ayrac, 1)
    i = i + 1
    goto dis
    label son
    return argc()
}
";

#[test]
fn run_grup_degismez_kalir() {
    let p = proje("run-grup", "sys", "", ECHO_PROG);
    let o = uncle(&p, &["run", "p", "with", "args:title:{{Merhaba, dünya}}, repeat:5, {{ iki }}"]);
    assert_eq!(o.status.code(), Some(4), "üç öğe geçmeli: {}", out(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "title:Merhaba, dünya|repeat:5| iki |", "grup içi virgül ve boşluk korunmalı");
    for (bad, neden) in [("args:a, {{b", "kapanmamış"), ("args:a}}", "eşi olmayan")] {
        let err = teshis(&uncle(&p, &["run", "p", "with", bad]), bad);
        assert!(err.contains(neden), "{bad}: `{neden}` bekleniyordu: {err}");
    }
    let err = teshis(&uncle(&p, &["run", "p", "with", "contracts:{{while"]), "kapanmamış kontrat grubu");
    assert!(err.starts_with("error[E0021]"), "kontrat listesinde E0021 olmalı: {err}");
}

#[test]
fn test_argumanlar_grubu() {
    let p = proje("t-grup", "sys", "", ARGC_PROG);
    test_dosyasi(&p, "grup", &format!("// args: title:{{{{Merhaba, dünya}}}}, repeat:5\n// expected-exit: 3\n// expected-stdout: title:Merhaba, dünya|repeat:5|\n{ECHO_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(0), "grup başlıkta da çalışmalı: {}", out(&o));
    test_dosyasi(&p, "grup", &format!("// args: {{{{a\n// expected-exit: 2\n{ECHO_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    let s = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(1), "kapanmamış grup testi düşürmeli: {}", out(&o));
    assert!(s.contains("FAIL grup") && s.contains("`args`") && s.contains("kapanmamış"), "{s}");
}

#[test]
fn run_oge_icinde_bosluk_korunur() {
    let p = proje("run-bosluk", "sys", "", BOSLUKLU_PROG);
    let o = uncle(&p, &["run", "p", "with", "args:  x y  "]);
    assert_eq!(o.status.code(), Some(2), "tek öğe, içindeki boşlukla geçmeli: {}", out(&o));
}

#[test]
fn run_bos_oge_reddedilir() {
    let p = proje("run-bosoge", "sys", "", ARGC_PROG);
    for bad in ["args:a,,b", "args:a, "] {
        let err = teshis(&uncle(&p, &["run", "p", "with", bad]), bad);
        assert!(err.contains("boş öğe"), "{bad}: {err}");
    }
    assert!(!p.join("cache").exists(), "derlenmemeli");
}

#[test]
fn run_bos_arguman_listesi() {
    let p = proje("run-bos", "sys", "", ARGC_PROG);
    assert_eq!(uncle(&p, &["run", "p", "with", "args:"]).status.code(), Some(1), "boş args argc 1 vermeli");
    assert_eq!(uncle(&p, &["run", "p"]).status.code(), Some(1), "argümansız argc 1 vermeli");
}

#[test]
fn compile_args_reddedilir() {
    let p = proje("compile-args", "sys", "", ARGC_PROG);
    for cmd in ["compile", "check"] {
        let err = teshis(&uncle(&p, &[cmd, "p", "with", "args:a"]), cmd);
        assert!(err.contains("`args`"), "{cmd}: hata `args`'ı anmalı: {err}");
    }
    assert!(!p.join("target").exists(), "çıktı yazılmamalı");
}

#[test]
fn eski_bicim_ipucu_verir() {
    let p = proje("eski", "sys", "", ARGC_PROG);
    let err = teshis(&uncle(&p, &["compile", "p", "to", "out"]), "eski `to`");
    assert!(err.contains("`to:out`"), "ipucu yeni biçimi göstermeli: {err}");
    let err = teshis(&uncle(&p, &["compile", "p", "with", "-layer:sys"]), "eski `with`");
    assert!(err.contains("`layer:sys`"), "ipucu yeni biçimi göstermeli: {err}");
    assert!(!p.join("target").exists() && !p.parent().unwrap().join("out").exists(), "çıktı yazılmamalı");
}

#[test]
fn to_ve_as_yeni_bicimde_calisir() {
    let p = proje("to-as", "sys", "", ARGC_PROG);
    let o = uncle(&p, &["compile", "p", "to:cikti", "as:z"]);
    assert!(o.status.success(), "derleme başarılı olmalı: {}", out(&o));
    assert!(p.parent().unwrap().join("cikti/z").is_file(), "cikti/z yazılmalı");
}

#[test]
fn with_degerleri_denetlenir() {
    let p = proje("with-deger", "sys", "", ARGC_PROG);
    // `target:vm` geçerli bir değerdir (B0 Görev 3; `compile`'da E0070, bkz. `b0.rs`).
    // B2: `profile` her tanımlayıcıyı kabul eder; tanımlayıcı olmayan değer E0021 kalır.
    for (item, neden) in [("target:arm", "arm"), ("profile:1x", "profil"), ("layer:xyz", "katman")] {
        let err = teshis(&uncle(&p, &["compile", "p", "with", item]), neden);
        assert!(err.starts_with("error[E0021]"), "{neden}: E0021 bekleniyordu: {err}");
        let (k, v) = item.split_once(':').unwrap();
        assert!(err.contains(&format!("`{k}`")) && err.contains(&format!("`{v}`")), "{neden}: anahtar ve değer mesajda: {err}");
        assert!(!err.contains("-->"), "{neden}: komut satırı hatası konumsuz olmalı: {err}");
    }
    // B2: bulunamayan profil E0075, komut satırından geldiği için konumsuz.
    let err = teshis(&uncle(&p, &["compile", "p", "with", "profile:rocket"]), "profil yok");
    assert!(err.starts_with("error[E0075]") && err.contains("`rocket`"), "bulunamayan profil E0075 olmalı: {err}");
    assert!(!err.contains("-->"), "komut satırından gelen profil konumsuz olmalı: {err}");
    // Config yorumu ya da satır sonuyla kaçamaz.
    for item in ["target:x86_64-linux-elf//x", "profile:none\nlayer = app"] {
        let err = teshis(&uncle(&p, &["compile", "p", "with", item]), item);
        assert!(err.starts_with("error[E0021]"), "{item:?}: E0021 bekleniyordu: {err}");
    }
    assert!(!p.join("target").exists(), "çıktı yazılmamalı");
    let o = uncle(&p, &["check", "p", "with", "target:x86_64-linux-elf", "and", "profile:none"]);
    assert_eq!(o.status.code(), Some(0), "geçerli değerler kabul edilmeli: {}", out(&o));
}

#[test]
fn with_layer_configi_ezer() {
    let p = proje("with-layer", "metal", "", "@sys\nfn main() {\n    return 4\n}\n");
    let err = teshis(&uncle(&p, &["run", "p"]), "metal config");
    assert!(err.contains("E0011"), "metal config'te @sys reddedilmeli: {err}");
    assert_eq!(uncle(&p, &["run", "p", "with", "layer:sys"]).status.code(), Some(4), "layer:sys ile koşmalı");
}

const WHILE_PROG: &str = "@metal\nfn main() {\n    let i = 0\n    while i < 5 {\n        i = i + 1\n    }\n    return i\n}\n";

#[test]
fn contracts_ezilir() {
    let p = proje("contracts", "metal", "while", WHILE_PROG);
    assert_eq!(uncle(&p, &["run", "p"]).status.code(), Some(5), "config'teki while ile koşmalı");
    let err = teshis(&uncle(&p, &["run", "p", "with", "contracts:"]), "boş kontrat listesi");
    assert!(err.contains("E0006"), "kontratsız `while` E0006 olmalı: {err}");
    // Çok parçalı liste config'in yerine geçer.
    let o = uncle(&p, &["run", "p", "with", "contracts:for, while"]);
    assert_eq!(o.status.code(), Some(5), "`contracts:\"for, while\"` ile koşmalı: {}", out(&o));
    // Komuttan gelen bulunamayan kontrat config dosyasını göstermez.
    let err = teshis(&uncle(&p, &["run", "p", "with", "contracts:yok"]), "bulunamayan kontrat");
    assert!(err.contains("E0046") && err.contains("`yok`"), "E0046 ve ad bekleniyordu: {err}");
    assert!(!err.contains("-->"), "komuttan gelen kontratın konumu config'i göstermemeli: {err}");
    for bad in ["contracts:while,,for", "contracts:while, ", "contracts:while for"] {
        let err = teshis(&uncle(&p, &["run", "p", "with", bad]), bad);
        assert!(err.starts_with("error[E0021]"), "{bad}: E0021 olmalı: {err}");
    }
}

// ---- uncle test başlıkları ----

/// `p/tests/<ad>.erkin` yazar.
fn test_dosyasi(p: &Path, ad: &str, icerik: &str) {
    std::fs::write(p.join("tests").join(format!("{ad}.erkin")), icerik).unwrap();
}

const CAT_PROG: &str = "\
@sys
static buf[64]

fn main() {
    label oku
    let n = syscall(0, 0, buf, 64)
    if slt(n, 1) {
        goto bitti
    }
    syscall(1, 1, buf, n)
    goto oku
    label bitti
    return 0
}
";

#[test]
fn test_argumanlar_basligi() {
    let p = proje("t-args", "sys", "", ARGC_PROG);
    test_dosyasi(&p, "args", &format!("// args: a, bc\n// expected-exit: 3\n{ARGV_PROG}"));
    test_dosyasi(&p, "bosluk", &format!("// args:  x y \n// expected-exit: 2\n{BOSLUKLU_PROG}"));
    test_dosyasi(&p, "bos", &format!("// expected-exit: 1\n{ARGC_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(0), "iki test geçmeli: {}", out(&o));
    assert!(String::from_utf8_lossy(&o.stdout).contains("3/3 passed"), "{}", out(&o));
    test_dosyasi(&p, "bosoge", &format!("// args: a,,b\n// expected-exit: 4\n{ARGC_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(1), "boş öğe testi düşürmeli: {}", out(&o));
    let s = String::from_utf8_lossy(&o.stdout);
    assert!(s.contains("FAIL bosoge") && s.contains("`args`") && s.contains("boş öğe"), "{s}");
}

#[test]
fn test_girdi_basligi() {
    let p = proje("t-girdi", "sys", "", ARGC_PROG);
    test_dosyasi(&p, "cat", &format!("// stdin: abc\\n\\tx\n// expected-exit: 0\n// expected-stdout: abc\\n\\tx\n{CAT_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(0), "girdi stdout'a kopyalanmalı: {}", out(&o));
    // Yanlış beklenti kalmalı: girdi gerçekten stdin'e gidiyor.
    test_dosyasi(&p, "cat", &format!("// stdin: abd\n// expected-exit: 0\n// expected-stdout: abc\n{CAT_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(1), "farklı stdout kalmalı: {}", out(&o));
}

#[test]
fn test_girdi_yoksa_stdin_bos() {
    let p = proje("t-stdin", "sys", "", ARGC_PROG);
    // read(0, …) hemen 0 dönmeli (dosya sonu); stdin uncle'ınkinden miras alınmaz.
    let prog = "@sys\nstatic buf[8]\n\nfn main() {\n    return syscall(0, 0, buf, 8)\n}\n";
    test_dosyasi(&p, "stdin", &format!("// expected-exit: 0\n// expected-stdout: \n{prog}"));
    let o = Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(p.parent().unwrap())
        .args(["test", "p"])
        .stdin(std::process::Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0), "stdin boş olmalı: {}", out(&o));
}

#[test]
fn test_hedef_basligi() {
    let p = proje("t-hedef", "sys", "", ARGC_PROG);
    test_dosyasi(&p, "elf", &format!("// target: x86_64-linux-elf\n// expected-exit: 1\n{ARGC_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(0), "x86_64-linux-elf hedefi koşmalı: {}", out(&o));
    test_dosyasi(&p, "arm", &format!("// target: arm\n// expected-exit: 1\n{ARGC_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(1), "bilinmeyen hedef kalmalı: {}", out(&o));
    let s = String::from_utf8_lossy(&o.stdout);
    assert!(s.contains("FAIL arm") && s.contains("`target`") && s.contains("`arm`"), "mesaj başlığı anmalı: {s}");
}

#[test]
fn test_hedef_vm_kosar() {
    let p = proje("t-vm", "sys", "", ARGC_PROG);
    test_dosyasi(&p, "elf", &format!("// expected-exit: 1\n{ARGC_PROG}"));
    test_dosyasi(&p, "vmde", &format!("// target: vm\n// expected-exit: 1\n{ARGC_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    let s = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "`target: vm` testi koşmalı: {}", out(&o));
    assert!(s.contains("ok   vmde (vm)") && s.contains("2/2 passed"), "vm testi koşup geçmeli: {s}");
    assert!(!p.join("cache/tests/vmde").exists(), "vm testi ikili yazmamalı");
}

#[test]
fn test_cift_baslik() {
    let p = proje("t-cift", "sys", "", ARGC_PROG);
    for (ad, baslik) in [("girdi", "stdin"), ("args", "args"), ("hedef", "target"), ("cikis", "expected-exit"), ("stdout", "expected-stdout")] {
        let ek = if baslik == "expected-exit" { String::new() } else { "// expected-exit: 1\n".to_string() };
        let deger = if baslik == "target" { "x86_64-linux-elf" } else { "1" };
        test_dosyasi(&p, ad, &format!("// {baslik}: {deger}\n// {baslik}: {deger}\n{ek}{ARGC_PROG}"));
    }
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(1), "çift başlık kalmalı: {}", out(&o));
    let s = String::from_utf8_lossy(&o.stdout);
    for (ad, baslik) in [("girdi", "stdin"), ("args", "args"), ("hedef", "target"), ("cikis", "expected-exit"), ("stdout", "expected-stdout")] {
        assert!(s.contains(&format!("FAIL {ad}: `// {baslik}:` header given twice")), "{ad}: mesaj başlığı anmalı: {s}");
    }
    assert!(s.contains("0/5 passed"), "{s}");
}

#[test]
fn test_eski_baslik_adiyla_reddedilir() {
    // Eski (Türkçe) başlık yazımları sessizce yok sayılmaz: test kalır, rapor eski ve yeni adı anar.
    let p = proje("t-eski", "sys", "", ARGC_PROG);
    let eski = [
        ("cikis", "beklenen-cikis", "expected-exit"),
        ("stdout", "beklenen-stdout", "expected-stdout"),
        ("args", "argumanlar", "args"),
        ("girdi", "girdi", "stdin"),
        ("hedef", "hedef", "target"),
    ];
    for (ad, baslik, _) in eski {
        let ek = if baslik == "beklenen-cikis" { String::new() } else { "// expected-exit: 1\n".to_string() };
        test_dosyasi(&p, ad, &format!("// {baslik}: 1\n{ek}{ARGC_PROG}"));
    }
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(1), "eski başlık testi düşürmeli: {}", out(&o));
    let s = String::from_utf8_lossy(&o.stdout);
    for (ad, baslik, yeni) in eski {
        assert!(
            s.contains(&format!("FAIL {ad}: `// {baslik}:` is the old header name; write `// {yeni}:`")),
            "{ad}: eski ve yeni ad anılmalı: {s}"
        );
    }
    assert!(s.contains("0/5 passed"), "{s}");
}
