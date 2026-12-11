//! Çekirdek IR'dan x86-64 makine koduna çeviri ve `_start`.
//!
//! Çağrı biçimi: argümanlar soldan sağa push edilir, çağıran dönüşte
//! `add rsp, 8*n` ile temizler, dönüş değeri `rax`'tadır. Parametre `i`
//! (n parametre) `[rbp + 16 + 8*(n-1-i)]`, yerel `j` `[rbp - 8*(j+1)]` adresindedir.

use crate::elf::{layout, write_elf};
use crate::encode::{Asm, Reg};
use erkin_core::ir::{Function, Inst, Module};

/// Syscall argüman yazmaçları (`a0..a5`).
const ARG_REGS: [Reg; 6] = [Reg::Rdi, Reg::Rsi, Reg::Rdx, Reg::R10, Reg::R8, Reg::R9];

/// `_start`: `call main; mov rdi, rax; mov rax, 60; syscall`. Boyu 20 bayttır.
fn emit_start(a: &mut Asm) -> usize {
    let at = a.call_rel32();
    a.mov_rr(Reg::Rdi, Reg::Rax);
    a.mov_imm64(Reg::Rax, 60);
    a.syscall();
    at
}

/// Bir fonksiyonu yayar. Çağrı ve dize yamaları (`calls`, `strs`) dışarıda çözülür.
fn emit_function(
    a: &mut Asm,
    f: &Function,
    calls: &mut Vec<(usize, usize)>,
    strs: &mut Vec<(usize, usize)>,
) {
    a.push(Reg::Rbp);
    a.mov_rr(Reg::Rbp, Reg::Rsp);
    let frame = (8 * f.locals as i32 + 15) / 16 * 16;
    if frame > 0 {
        a.sub_rsp_imm32(frame);
    }
    let param = |i: u32| 16 + 8 * (f.params as i32 - 1 - i as i32);
    let local = |j: u32| -8 * (j as i32 + 1);
    for inst in &f.body {
        match inst {
            Inst::PushInt(v) => {
                a.mov_imm64(Reg::Rax, *v);
                a.push(Reg::Rax);
            }
            Inst::PushStr(id) => {
                let at = a.lea_rip(Reg::Rax);
                strs.push((at, *id));
                a.push(Reg::Rax);
            }
            Inst::LoadLocal(j) => {
                a.mov_load_rbp(Reg::Rax, local(*j));
                a.push(Reg::Rax);
            }
            Inst::StoreLocal(j) => {
                a.pop(Reg::Rax);
                a.mov_store_rbp(local(*j), Reg::Rax);
            }
            Inst::LoadParam(i) => {
                a.mov_load_rbp(Reg::Rax, param(*i));
                a.push(Reg::Rax);
            }
            Inst::StoreParam(i) => {
                a.pop(Reg::Rax);
                a.mov_store_rbp(param(*i), Reg::Rax);
            }
            Inst::Call { func, args } => {
                let at = a.call_rel32();
                calls.push((at, *func));
                if *args > 0 {
                    a.add_rsp_imm32(8 * *args as i32);
                }
                a.push(Reg::Rax);
            }
            Inst::Syscall { args } => {
                for r in ARG_REGS[..*args as usize].iter().rev() {
                    a.pop(*r);
                }
                a.pop(Reg::Rax);
                a.syscall();
                a.push(Reg::Rax);
            }
            Inst::Drop => a.add_rsp_imm32(8),
            Inst::Return => {
                a.pop(Reg::Rax);
                a.leave();
                a.ret();
            }
            // Dalga 2'de (Görev 6) gerçek koda dönüşür; `lower` bunları henüz üretmez.
            other => unreachable!("M2: {other:?} için kod üretimi Görev 6'da"),
        }
    }
    // Gövde Return ile bitmediyse güvenlik ağı: 0 döndür.
    if f.body.last() != Some(&Inst::Return) {
        a.mov_imm64(Reg::Rax, 0);
        a.leave();
        a.ret();
    }
}

/// Modülü çalıştırılabilir ELF64 baytlarına çevirir.
pub fn compile(module: &Module) -> Vec<u8> {
    let mut a = Asm::new();
    let start_call = emit_start(&mut a);

    let mut starts = Vec::new();
    let mut calls = Vec::new();
    let mut strs = Vec::new();
    for f in &module.functions {
        starts.push(a.code.len());
        emit_function(&mut a, f, &mut calls, &mut strs);
    }
    a.patch_rel32(start_call, starts[module.main]);
    for (at, func) in calls {
        a.patch_rel32(at, starts[func]);
    }

    // Rodata: her dize NUL ile biter.
    let mut rodata = Vec::new();
    let mut offsets = Vec::new();
    for s in &module.strings {
        offsets.push(rodata.len());
        rodata.extend_from_slice(s);
        rodata.push(0);
    }
    let lay = layout(a.code.len(), rodata.len());
    for (at, id) in strs {
        let target = lay.rodata_vaddr + offsets[id] as u64;
        let next = lay.text_vaddr + at as u64 + 4;
        let disp = (target as i64 - next as i64) as i32;
        a.code[at..at + 4].copy_from_slice(&disp.to_le_bytes());
    }
    write_elf(&a.code, &rodata, 0, lay.text_vaddr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use erkin_core::config::Config;
    use erkin_core::lower::lower;
    use erkin_syntax::parser::parse;
    use std::io::Read;
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static SAYAC: AtomicUsize = AtomicUsize::new(0);

    fn derle(src: &str) -> Vec<u8> {
        let prog = parse(src).expect("ayrıştırma başarısız");
        let m = lower(&prog, &Config::default()).expect("indirme başarısız");
        compile(&m)
    }

    /// ELF'i geçici dosyaya yazıp çalıştırır: (stdout, çıkış kodu).
    fn calistir(elf: &[u8]) -> (Vec<u8>, i32) {
        let yol = std::env::temp_dir().join(format!(
            "erkin_codegen_{}_{}",
            std::process::id(),
            SAYAC.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::write(&yol, elf).unwrap();
        std::fs::set_permissions(&yol, std::fs::Permissions::from_mode(0o755)).unwrap();
        // Paralel testlerde başka bir fork yazma tutamacını miras alırsa ETXTBSY döner; yeniden dene.
        let mut cocuk = loop {
            match Command::new(&yol).stdout(Stdio::piped()).spawn() {
                Ok(c) => break c,
                Err(e) if e.raw_os_error() == Some(26) => {
                    std::thread::sleep(std::time::Duration::from_millis(10))
                }
                Err(e) => panic!("çalıştırılamadı: {e}"),
            }
        };
        let mut out = Vec::new();
        cocuk.stdout.take().unwrap().read_to_end(&mut out).unwrap();
        let kod = cocuk.wait().unwrap().code().expect("sinyalle öldü");
        let _ = std::fs::remove_file(&yol);
        (out, kod)
    }

    fn kod_of(src: &str) -> i32 {
        calistir(&derle(src)).1
    }

    #[test]
    fn return_42_cikis_kodu() {
        assert_eq!(kod_of("@metal\nfn main() {\n    return 42\n}\n"), 42, "çıkış kodu 42 olmalı");
    }

    #[test]
    fn merhaba_dunya_stdout() {
        let src = "@metal\n\nfn main() {\n    let msg = \"merhaba, dünya\\n\"\n    syscall(1, 1, msg, len(\"merhaba, dünya\\n\"))\n    return 0\n}\n";
        let (out, kod) = calistir(&derle(src));
        assert_eq!(out, "merhaba, dünya\n".as_bytes(), "stdout beklenen metin olmalı");
        assert_eq!(kod, 0, "çıkış kodu 0 olmalı");
    }

    #[test]
    fn parametre_sirasi() {
        let src = "@metal\nfn f(a, b) {\n    return b\n}\nfn main() {\n    return f(3, 7)\n}\n";
        assert_eq!(kod_of(src), 7, "ikinci parametre dönmeli");
    }

    #[test]
    fn yerel_atama() {
        let src = "@metal\nfn main() {\n    let x = 5\n    x = 9\n    return x\n}\n";
        assert_eq!(kod_of(src), 9, "atamadan sonra 9 okunmalı");
    }

    #[test]
    fn ic_ice_cagri_yigini_bozmaz() {
        let src = "@metal\nfn g(a) {\n    return a\n}\nfn f(a, b) {\n    return g(b)\n}\nfn main() {\n    f(1, 2)\n    return f(4, 5)\n}\n";
        assert_eq!(kod_of(src), 5, "iç içe çağrı sonrası yığın bozulmamalı");
    }

    #[test]
    fn start_baytlari() {
        let elf = derle("@metal\nfn main() {\n    return 0\n}\n");
        let giris = u64::from_le_bytes(elf[24..32].try_into().unwrap());
        assert_eq!(giris, 0x400000 + 0xE8, "giriş adresi başlıklardan hemen sonra olmalı");
        let at = (giris - 0x400000) as usize;
        assert_eq!(elf[at], 0xE8, "ilk bayt call rel32 olmalı");
        assert_eq!(
            &elf[at + 5..at + 20],
            &[0x48, 0x89, 0xC7, 0x48, 0xB8, 0x3C, 0, 0, 0, 0, 0, 0, 0, 0x0F, 0x05],
            "_start'ın geri kalanı mov rdi,rax; mov rax,60; syscall olmalı"
        );
    }
}
