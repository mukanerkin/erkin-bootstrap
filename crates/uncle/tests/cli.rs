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
