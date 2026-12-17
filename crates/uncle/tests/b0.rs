//! Basamak 0, Görev 3: `target = vm` bütünleşmesi ve çapraz tarama.
//!
//! - `uncle run … with target:vm` (ya da config'te `target = vm`) programı meta-VM'de koşturur;
//!   `compile` ile E0070. `uncle test` her testi iki hedefte koşturur.
//! - Hatalı örnekler (`tests/b0/`): VM'de kod, dosya yolu, satır ve fonksiyon adıyla teşhis;
//!   makine kodunda çöküş (128+sinyal).
//! - Çapraz tarama: `tests/**` altındaki her proje (ve `cases/` programları) iki hedefte koşar;
//!   çıkış kodu, stdout ve stderr aynı olmalı. `tests/*.erkin` programları `uncle test` ile (iki hedef
//!   kendi içinde karşılaştırılır). `raw` kullananlar ve bilerek hatalı olanlar açık listelerde; liste
//!   dışında hiçbir proje atlanamaz. `tests/books/` açık bir kuralla (`DEVREDILEN`) kitap
//!   koşucusuna (`books.rs`) bırakılır.
//!
//! Her proje geçici bir dizine kopyalanıp orada koşar (depodaki `cache/`'e yazılmaz; paralel
//! testler aynı ikiliyi yazmaz).

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // Sayaç, aynı etiketi seçen iki testin dizinlerini ayırır.
    static SAYAC: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = SAYAC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b0g3-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Dizini (`cache/` ve `target/` hariç) geçici bir yere `<geçici>/<ad>` olarak kopyalar.
fn kopyala(from: &Path) -> PathBuf {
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
    let ad = from.file_name().unwrap().to_str().unwrap().to_string();
    let to = temp_dir(&ad).join(&ad);
    rec(from, &to);
    to
}

/// uncle'ı projenin üst dizininde çalıştırır (kaynak = proje adı). Kontratlar depodaki `contracts/`.
/// `ERKIN_HOME` projenin yanındaki boş bir dizindir: aynı kopyanın iki hedefteki koşusu aynı
/// yolu görür (B1'den beri E0056 mesajı aranan `lib` yollarını sayar).
fn uncle(p: &Path, args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(p.parent().unwrap())
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", p.parent().unwrap().join("erkin-home"))
        .stdin(Stdio::null())
        .args(args)
        .output()
        .unwrap()
}

fn ad(p: &Path) -> &str {
    p.file_name().unwrap().to_str().unwrap()
}

/// `<geçici>/p` projesi: `src/p.erkin` = `main`, config katmanı `sys`, hedef `target`.
fn proje(tag: &str, target: &str, contracts: &str, main: &str) -> PathBuf {
    let p = temp_dir(tag).join("p");
    std::fs::create_dir_all(p.join("src")).unwrap();
    std::fs::create_dir_all(p.join("tests")).unwrap();
    std::fs::write(p.join("src/p.erkin"), main).unwrap();
    let cfg = format!("layer = sys\ntarget = {target}\nprofile = none\ncontracts = [{contracts}]\n");
    std::fs::write(p.join("src/config.erkin"), cfg).unwrap();
    p
}

/// Teşhis: çıkış 2, stdout boş. stderr döner.
fn teshis(o: &Output, neden: &str) -> String {
    assert_eq!(o.status.code(), Some(2), "{neden}: çıkış 2 bekleniyordu: {}", out(o));
    assert!(o.stdout.is_empty(), "{neden}: teşhiste stdout boş olmalı: {}", out(o));
    String::from_utf8_lossy(&o.stderr).into_owned()
}

// ---- uncle run / compile / check ile `vm` hedefi ----

const MERHABA: &str = "@sys\nfn main() {\n    syscall(1, 1, \"merhaba\\n\", 8)\n    return 7\n}\n";

#[test]
fn run_vm_cikis_kodu_ve_stdout() {
    let p = proje("run-vm", "x86_64-linux-elf", "", MERHABA);
    let o = uncle(&p, &["run", "p", "with", "target:vm"]);
    assert_eq!(o.status.code(), Some(7), "vm'de main'in dönüşü çıkış kodu olmalı: {}", out(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "merhaba\n", "vm'de stdout gerçek stdout'a gitmeli");
    assert!(o.stderr.is_empty(), "teşhis olmamalı: {}", out(&o));
    assert!(!p.join("cache").exists(), "vm hedefi cache/'e ikili yazmamalı");
}

#[test]
fn run_vm_config_hedefi() {
    let p = proje("run-vm-cfg", "vm", "", MERHABA);
    let o = uncle(&p, &["run", "p"]);
    assert_eq!(o.status.code(), Some(7), "config'teki `target = vm` VM'de koşturmalı: {}", out(&o));
    assert!(!p.join("cache").exists(), "vm hedefi cache/'e ikili yazmamalı");
    // `with` config'i ezer: makine kodu cache/'e yazılır.
    let o = uncle(&p, &["run", "p", "with", "target:x86_64-linux-elf"]);
    assert_eq!(o.status.code(), Some(7), "makine kodu da aynı kodu vermeli: {}", out(&o));
    assert!(p.join("cache/p").is_file(), "makine kodu hedefi cache/p'yi yazmalı");
}

/// argc 3, `argv(1) = "a"`, `argv(2) = "b c"` ise 3; değilse 100+ bir kod.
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
    if load8(b + 1) != 32 {
        return 103
    }
    if load8(b + 3) != 0 {
        return 104
    }
    return argc()
}
";

#[test]
fn run_vm_argumanlari_gecer() {
    let p = proje("run-vm-args", "x86_64-linux-elf", "", ARGV_PROG);
    for hedef in ["target:vm", "target:x86_64-linux-elf"] {
        let o = uncle(&p, &["run", "p", "with", hedef, "and", "args:a, b c"]);
        assert_eq!(o.status.code(), Some(3), "{hedef}: argümanlar argv olarak geçmeli: {}", out(&o));
    }
}

#[test]
fn compile_vm_e0070() {
    let p = proje("compile-vm", "x86_64-linux-elf", "", MERHABA);
    let err = teshis(&uncle(&p, &["compile", "p", "with", "target:vm"]), "with target:vm");
    assert!(err.starts_with("error[E0070]"), "E0070 bekleniyordu: {err}");
    assert!(!p.join("target").exists(), "E0070'te çıktı yazılmamalı");
    let p = proje("compile-vm-cfg", "vm", "", MERHABA);
    let err = teshis(&uncle(&p, &["compile", "p"]), "config target = vm");
    assert!(err.starts_with("error[E0070]"), "config'teki vm hedefinde de E0070 bekleniyordu: {err}");
    assert!(!p.join("target").exists(), "E0070'te çıktı yazılmamalı");
}

#[test]
fn check_vm_hedefini_kabul_eder() {
    let p = proje("check-vm", "vm", "", MERHABA);
    let o = uncle(&p, &["check", "p"]);
    assert_eq!(o.status.code(), Some(0), "check vm hedefini kabul etmeli: {}", out(&o));
}

#[test]
fn run_vm_raw_e0065() {
    let p = kopyala(&root().join("tests/b0/raw"));
    let err = teshis(&uncle(&p, &["run", "raw", "with", "target:vm"]), "raw");
    assert!(err.starts_with("error[E0065]"), "raw vm'de E0065 vermeli: {err}");
    assert!(err.contains(&format!("--> raw/src/raw.erkin:7:")), "teşhis raw deyimini göstermeli: {err}");
    let o = uncle(&p, &["run", "raw"]);
    assert_eq!(o.status.code(), Some(5), "raw makine kodunda koşmalı: {}", out(&o));
}

#[test]
fn run_vm_derleme_teshisi_ayni() {
    let p = proje("run-vm-teshis", "x86_64-linux-elf", "", "@sys\nfn main() {\n    return yok\n}\n");
    let vm = teshis(&uncle(&p, &["run", "p", "with", "target:vm"]), "vm");
    let mk = teshis(&uncle(&p, &["run", "p"]), "makine");
    assert_eq!(vm, mk, "derleme teşhisi iki hedefte aynı olmalı");
}

// ---- uncle test: iki hedef ----

fn test_dosyasi(p: &Path, ad: &str, icerik: &str) {
    std::fs::write(p.join("tests").join(format!("{ad}.erkin")), icerik).unwrap();
}

#[test]
fn test_iki_hedefte_kosar() {
    let p = proje("t-iki", "x86_64-linux-elf", "", MERHABA);
    test_dosyasi(&p, "m", &format!("// expected-exit: 7\n// expected-stdout: merhaba\\n\n{MERHABA}"));
    let o = uncle(&p, &["test", "p"]);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(0), "test iki hedefte geçmeli: {s}");
    assert!(s.contains("ok   m (x86_64-linux-elf, vm)"), "rapor iki hedefi adlandırmalı: {s}");
}

#[test]
fn test_hedef_vm_yalniz_vmde() {
    let p = proje("t-vm", "x86_64-linux-elf", "", MERHABA);
    test_dosyasi(&p, "v", &format!("// target: vm\n// expected-exit: 7\n{MERHABA}"));
    let o = uncle(&p, &["test", "p"]);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(0), "`target: vm` testi koşmalı ve geçmeli: {s}");
    assert!(s.contains("ok   v (vm)"), "rapor yalnız vm'i adlandırmalı: {s}");
    assert!(!s.contains("atlandı"), "hiçbir test atlanmamalı: {s}");
    assert!(!p.join("cache/tests/v").exists(), "vm testi ikili yazmamalı");
}

#[test]
fn test_hedef_makine_yalniz_makinede() {
    let p = proje("t-elf", "x86_64-linux-elf", "", MERHABA);
    let ham = "// target: x86_64-linux-elf\n// expected-exit: 5\n@sys\nfn main() {\n    raw [0x90] clobbers [rax]\n    return 5\n}\n";
    test_dosyasi(&p, "h", ham);
    let o = uncle(&p, &["test", "p"]);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(0), "raw testi yalnız makine kodunda koşmalı: {s}");
    assert!(s.contains("ok   h (x86_64-linux-elf)"), "rapor yalnız makine kodunu adlandırmalı: {s}");
}

#[test]
fn test_vm_basarisizligi_hedefi_adlandirir() {
    let p = proje("t-vm-hata", "x86_64-linux-elf", "", MERHABA);
    // Makine kodunda SIGFPE (136); vm'de E0068 teşhisi.
    let prog = "// expected-exit: 136\n@sys\nfn main() {\n    return udiv(1, argc() - 1)\n}\n";
    test_dosyasi(&p, "b", prog);
    let o = uncle(&p, &["test", "p"]);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(1), "vm'de teşhis veren test kalmalı: {s}");
    assert!(s.contains("FAIL b: failed (vm):") && s.contains("E0068"), "rapor vm'i ve teşhisi anmalı: {s}");
    assert!(s.contains("machine code and vm differ:"), "iki hedefin farkı ayrıca yazılmalı: {s}");
    assert!(!s.contains("failed (x86_64-linux-elf)"), "makine kodu beklentiyi tuttu: {s}");
    assert!(s.contains("0/1 passed"), "özet: {s}");
}

#[test]
fn test_iki_hedef_farkli_sonuc() {
    let p = proje("t-fark", "x86_64-linux-elf", "", MERHABA);
    // static'in adresi iki hedefte farklıdır (makine 0x401000, vm 1<<32): adres yazdıran
    // program iki hedefte farklı sonuç verir.
    let prog = "// expected-exit: 1\n@sys\nstatic t[8]\nfn main() {\n    return (t >> 12) & 255\n}\n";
    test_dosyasi(&p, "f", prog);
    let o = uncle(&p, &["test", "p"]);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(1), "farklı sonuç testi düşürmeli: {s}");
    assert!(s.contains("failed (vm): exit code 0, expected 1"), "vm başarısızlığı adlandırılmalı: {s}");
    assert!(!s.contains("failed (x86_64-linux-elf)"), "makine kodu beklentiyi tuttu: {s}");
    assert!(s.contains("machine code and vm differ: exit code 1 / 0"), "fark yazılmalı: {s}");
}

#[test]
fn test_girdi_iki_hedefe_ayni_verilir() {
    let p = proje("t-girdi", "x86_64-linux-elf", "", MERHABA);
    let cat = "// stdin: abc\\nde\n// expected-exit: 0\n// expected-stdout: abc\\nde\n@sys\nstatic buf[4]\n\nfn main() {\n    label oku\n    let n = syscall(0, 0, buf, 4)\n    if slt(n, 1) {\n        return 0\n    }\n    syscall(1, 1, buf, n)\n    goto oku\n}\n";
    test_dosyasi(&p, "c", cat);
    let o = uncle(&p, &["test", "p"]);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(0), "girdi iki hedefte de okunmalı: {s}");
    assert!(s.contains("ok   c (x86_64-linux-elf, vm)"), "{s}");
}

// ---- Hatalı örnekler (tests/b0) ----

/// (proje, VM kodu, hatanın dosyası, satırı, fonksiyonu, makine kodundaki çıkış).
const HATALI: &[(&str, &str, &str, u32, &str, i32)] = &[
    ("out_of_bounds_read", "E0067", "out_of_bounds_read.erkin", 8, "oku", 139),
    ("out_of_bounds_write", "E0067", "out_of_bounds_write.erkin", 8, "yaz", 139),
    ("dangling_frame", "E0067", "dangling_frame.erkin", 23, "main", 139),
    ("divide_by_zero", "E0068", "divide_by_zero.erkin", 7, "bol", 136),
    ("infinite_recursion", "E0069", "infinite_recursion.erkin", 7, "derin", 139),
    ("multi_file", "E0067", "array.erkin", 7, "eleman", 139),
    ("while_expansion", "E0067", "while_expansion.erkin", 9, "tara", 139),
];

/// `raw` kullanan projeler: VM'de E0065 (yüklemede).
const RAW: &[&str] = &["tests/b0/raw"];

fn hatali_ornek(proje: &str) {
    let &(_, kod, dosya, satir, fonk, makine) = HATALI.iter().find(|h| h.0 == proje).unwrap();
    let p = kopyala(&root().join("tests/b0").join(proje));
    let err = teshis(&uncle(&p, &["run", proje, "with", "target:vm"]), proje);
    assert!(err.starts_with(&format!("error[{kod}]: vm: ")), "{proje}: {kod} bekleniyordu: {err}");
    assert!(err.contains(&format!("(`{fonk}` fonksiyonunda)")), "{proje}: fonksiyon adı `{fonk}` olmalı: {err}");
    let yer = format!("  --> {proje}/src/{dosya}:{satir}:");
    assert!(err.contains(&yer), "{proje}: konum `{yer}` olmalı: {err}");
    assert!(!err.contains('$'), "{proje}: iç önek görünmemeli: {err}");
    assert!(!p.join("cache").exists(), "{proje}: vm hedefi cache/'e yazmamalı");
    let o = uncle(&p, &["run", proje]);
    assert_eq!(o.status.code(), Some(makine), "{proje}: makine kodunda çökmeli: {}", out(&o));
    assert!(makine >= 128, "çöküş 128+sinyal olmalı");
}

#[test]
fn hatali_sinir_disi_okuma() {
    hatali_ornek("out_of_bounds_read");
}

#[test]
fn hatali_sinir_disi_yazma() {
    hatali_ornek("out_of_bounds_write");
}

#[test]
fn hatali_donen_cerceve() {
    hatali_ornek("dangling_frame");
}

#[test]
fn hatali_sifira_bolme() {
    hatali_ornek("divide_by_zero");
}

#[test]
fn hatali_sonsuz_ozyineleme() {
    hatali_ornek("infinite_recursion");
}

#[test]
fn hatali_cok_dosya() {
    hatali_ornek("multi_file");
}

#[test]
fn hatali_while_acilimi() {
    hatali_ornek("while_expansion");
}

// ---- Çapraz tarama ----

/// Taramanın bölüm kökleri; her biri ayrı bir test olarak (paralel) koşar.
const BOLUMLER: &[&str] = &["tests/e2e", "tests/m3", "tests/m4", "tests/m42", "tests/m43", "tests/m5", "tests/b0"];

/// Bu taramanın değil, kendi koşucusunun kapsadığı dizinler: (dizin, koşucu). `tests/books/`
/// projeleri beklenen çıktılı örneklerle (`examples/`) iki hedefte `books.rs`'te koşar; iki hedef
/// karşılaştırması orada beklenen stdout ve çıkış koduyla, daha sıkı yapılır (B1).
const DEVREDILEN: &[(&str, &str)] = &[("tests/books", "crates/uncle/tests/books.rs")];

/// `dir` altındaki projeler (`src/config.erkin` taşıyan dizinler), depo köküne göreli, sıralı.
fn projeler(dir: &Path, out: &mut Vec<PathBuf>) {
    if dir.join("src/config.erkin").is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    let mut alt: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect();
    alt.sort();
    for a in alt {
        projeler(&a, out);
    }
}

fn goreli(p: &Path) -> String {
    let kok = std::fs::canonicalize(root()).unwrap();
    let p = std::fs::canonicalize(p).unwrap();
    p.strip_prefix(&kok).unwrap().display().to_string()
}

/// Projeyi (ya da `vaka` ile girişin yerine bir vaka programını) iki hedefte koşturur; çıkış
/// kodu, stdout ve stderr aynı olmalı. Fark varsa açıklaması döner.
fn iki_hedef(kaynak: &Path, vaka: Option<&Path>) -> Option<String> {
    let p = kopyala(kaynak);
    let ad = ad(&p).to_string();
    if let Some(v) = vaka {
        // Vaka adıyla bir `src/` dosyası varsa onun yerine geçer (`type_layer/cases/system`),
        // yoksa giriş dosyasının yerine.
        let stem = v.file_name().unwrap();
        let hedef = if p.join("src").join(stem).is_file() { p.join("src").join(stem) } else { p.join(format!("src/{ad}.erkin")) };
        std::fs::copy(v, hedef).unwrap();
    }
    // Önce vm: ikili yazmadığı ölçülür (gerçekten VM'de koştuğunun işareti), sonra makine kodu.
    let vm = uncle(&p, &["run", &ad, "with", "target:vm"]);
    assert!(!p.join("cache").exists(), "{}: vm hedefi cache/'e yazmamalı", p.display());
    let mk = uncle(&p, &["run", &ad]);
    let kim = match vaka {
        Some(v) => format!("{} + {}", goreli(kaynak), v.file_name().unwrap().to_str().unwrap()),
        None => goreli(kaynak),
    };
    if mk.status.code() != vm.status.code() || mk.stdout != vm.stdout || mk.stderr != vm.stderr {
        return Some(format!(
            "{kim}: makine kodu ile vm farklı\n  makine: çıkış {:?}\n{}\n  vm: çıkış {:?}\n{}",
            mk.status.code(),
            out(&mk),
            vm.status.code(),
            out(&vm)
        ));
    }
    None
}

/// Bir bölümün bütün projelerini tarar. Listedeki (`RAW`, `HATALI`) projeler kendi
/// doğrulamalarıyla, kalan her proje iki hedef karşılaştırmasıyla; `tests/` dizini olanlarda
/// `uncle test` de koşar (her test iki hedefte) ve hiçbir test atlanmamalıdır.
fn tara(bolum: &str) {
    let mut liste = Vec::new();
    projeler(&root().join(bolum), &mut liste);
    assert!(!liste.is_empty(), "{bolum}: hiç proje bulunamadı");
    let mut farklar = Vec::new();
    let mut sayi = 0;
    for kaynak in &liste {
        let g = goreli(kaynak);
        if RAW.contains(&g.as_str()) {
            let p = kopyala(kaynak);
            let err = teshis(&uncle(&p, &["run", ad(&p), "with", "target:vm"]), &g);
            assert!(err.starts_with("error[E0065]"), "{g}: raw kullanan proje vm'de E0065 vermeli: {err}");
            sayi += 1;
            continue;
        }
        if let Some(h) = HATALI.iter().find(|h| format!("tests/b0/{}", h.0) == g) {
            hatali_ornek(h.0);
            sayi += 1;
            continue;
        }
        if let Some(f) = iki_hedef(kaynak, None) {
            farklar.push(f);
        }
        sayi += 1;
        let vakalar = kaynak.join("cases");
        if vakalar.is_dir() {
            let mut vs: Vec<PathBuf> = std::fs::read_dir(&vakalar).unwrap().map(|e| e.unwrap().path()).collect();
            vs.sort();
            for v in vs {
                assert_eq!(v.extension().and_then(|x| x.to_str()), Some("erkin"), "{g}: cases/ altında tanınmayan dosya: {}", v.display());
                if let Some(f) = iki_hedef(kaynak, Some(&v)) {
                    farklar.push(f);
                }
                sayi += 1;
            }
        }
        if kaynak.join("tests").is_dir() {
            let p = kopyala(kaynak);
            let o = uncle(&p, &["test", ad(&p)]);
            let s = out(&o);
            if o.status.code() != Some(0) || s.contains("atlandı") || !s.contains("(x86_64-linux-elf, vm)") {
                farklar.push(format!("{g}: uncle test iki hedefte geçmedi:\n{s}"));
            }
        }
    }
    eprintln!("{bolum}: {sayi} program iki hedefte tarandı");
    assert!(farklar.is_empty(), "{bolum}: {} fark ({sayi} program tarandı):\n{}", farklar.len(), farklar.join("\n"));
}

#[test]
fn tarama_e2e() {
    tara("tests/e2e");
}

#[test]
fn tarama_m3() {
    tara("tests/m3");
}

#[test]
fn tarama_m4() {
    tara("tests/m4");
}

#[test]
fn tarama_m42() {
    tara("tests/m42");
}

#[test]
fn tarama_m43() {
    tara("tests/m43");
}

#[test]
fn tarama_m5() {
    tara("tests/m5");
}

#[test]
fn tarama_b0() {
    tara("tests/b0");
}

/// Taramanın kapsamı: `tests/` altındaki her dizin bir bölümdür; listeler gerçek projeleri gösterir.
#[test]
fn tarama_her_seyi_kapsar() {
    let mut dizinler: Vec<String> = std::fs::read_dir(root().join("tests"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .map(|p| format!("tests/{}", ad(&p)))
        .collect();
    dizinler.sort();
    let mut bolumler: Vec<String> = BOLUMLER.iter().chain(DEVREDILEN.iter().map(|(d, _)| d)).map(|s| s.to_string()).collect();
    bolumler.sort();
    assert_eq!(dizinler, bolumler, "tests/ altındaki her dizin taranmalı (yeni dizin BOLUMLER'e ve bir tarama testine, ya da DEVREDILEN'e koşucusuyla eklenir)");
    for (d, kosucu) in DEVREDILEN {
        assert!(root().join(kosucu).is_file(), "`{d}` dizininin koşucusu `{kosucu}` yok");
        assert!(!BOLUMLER.contains(d), "`{d}` hem taranıyor hem devredilmiş");
    }
    for r in RAW {
        assert!(root().join(r).join("src/config.erkin").is_file(), "RAW listesindeki `{r}` bir proje değil");
    }
    for h in HATALI {
        assert!(root().join("tests/b0").join(h.0).join("src/config.erkin").is_file(), "HATALI listesindeki `{}` bir proje değil", h.0);
    }
}
