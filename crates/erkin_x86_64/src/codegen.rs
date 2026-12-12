//! Çekirdek IR'dan x86-64 makine koduna çeviri ve `_start`.
//!
//! Çağrı biçimi: argümanlar soldan sağa push edilir, çağıran dönüşte
//! `add rsp, 8*n` ile temizler, dönüş değeri `rax`'tadır. Parametre `i`
//! (n parametre) `[rbp + 16 + 8*(n-1-i)]`, yerel `j` `[rbp - 8*(j+1)]` adresindedir.

use crate::elf::{layout_data, write_elf_data};
use crate::encode::{Asm, Cond, Reg};
use erkin_core::ir::{BinOp, Function, Inst, Module};

/// Syscall argüman yazmaçları (`a0..a5`).
const ARG_REGS: [Reg; 6] = [Reg::Rdi, Reg::Rsi, Reg::Rdx, Reg::R10, Reg::R8, Reg::R9];

/// `_start`: `call main; mov rdi, rax; mov rax, 60; syscall`.
///
/// `slot` verilirse (`uses_args`) başa `mov rax, rsp; lea rcx, [rip+slot]; mov [rcx], rax`
/// eklenir. Döndürür: (`call` yama konumu, `lea` yama konumu).
fn emit_start(a: &mut Asm, save_rsp: bool) -> (usize, Option<usize>) {
    let slot = if save_rsp {
        a.mov_rr(Reg::Rax, Reg::Rsp);
        let at = a.lea_rip(Reg::Rcx);
        a.mov_store_mem(Reg::Rcx, Reg::Rax);
        Some(at)
    } else {
        None
    };
    let at = a.call_rel32();
    a.mov_rr(Reg::Rdi, Reg::Rax);
    a.mov_imm64(Reg::Rax, 60);
    a.syscall();
    (at, slot)
}

/// Static yamaları: (disp32 konumu, segment içi ofset). Ofsetin en üst biti
/// (`DATA_BIT`) hedefin veri segmenti olduğunu, değilse BSS olduğunu belirtir.
type BssPatches = Vec<(usize, u64)>;
const DATA_BIT: u64 = 1 << 63;

/// Bir fonksiyonu yayar. Çağrı, dize ve BSS yamaları dışarıda çözülür;
/// etiket atlamaları fonksiyon sonunda burada yamalanır.
#[allow(clippy::too_many_arguments)]
fn emit_function(
    a: &mut Asm,
    f: &Function,
    calls: &mut Vec<(usize, usize)>,
    strs: &mut Vec<(usize, usize)>,
    bss: &mut BssPatches,
    static_offsets: &[u64],
    args_slot: u64,
) {
    a.push(Reg::Rbp);
    a.mov_rr(Reg::Rbp, Reg::Rsp);
    let frame = (8 * f.locals as i32 + 15) / 16 * 16;
    if frame > 0 {
        a.sub_rsp_imm32(frame);
    }
    let param = |i: u32| 16 + 8 * (f.params as i32 - 1 - i as i32);
    let local = |j: u32| -8 * (j as i32 + 1);
    let mut labels: Vec<Option<usize>> = vec![None; f.labels as usize];
    let mut jumps: Vec<(usize, u32)> = Vec::new();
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
            Inst::Bin(op) => {
                a.pop(Reg::Rcx); // b
                a.pop(Reg::Rax); // a
                emit_bin(a, *op);
                a.push(Reg::Rax);
            }
            Inst::Neg => {
                a.pop(Reg::Rax);
                a.neg(Reg::Rax);
                a.push(Reg::Rax);
            }
            Inst::Not => {
                a.pop(Reg::Rax);
                a.not(Reg::Rax);
                a.push(Reg::Rax);
            }
            Inst::Load(w) => {
                a.pop(Reg::Rax);
                a.load_rax(*w);
                a.push(Reg::Rax);
            }
            Inst::Store(w) => {
                a.pop(Reg::Rcx); // değer
                a.pop(Reg::Rax); // adres
                a.store_rax_rcx(*w);
            }
            Inst::AddrLocal(j) => {
                a.lea_rbp(Reg::Rax, local(*j));
                a.push(Reg::Rax);
            }
            Inst::AddrParam(i) => {
                a.lea_rbp(Reg::Rax, param(*i));
                a.push(Reg::Rax);
            }
            Inst::AddrStatic(s) => {
                let at = a.lea_rip(Reg::Rax);
                bss.push((at, static_offsets[*s]));
                a.push(Reg::Rax);
            }
            Inst::Label(l) => labels[*l as usize] = Some(a.code.len()),
            Inst::Jump(l) => {
                let at = a.jmp_rel32();
                jumps.push((at, *l));
            }
            Inst::JumpIfZero(l) => {
                a.pop(Reg::Rax);
                a.test_rr(Reg::Rax, Reg::Rax);
                let at = a.jz_rel32();
                jumps.push((at, *l));
            }
            Inst::Argc => {
                load_saved_rsp(a, bss, args_slot);
                a.mov_load_disp8(Reg::Rax, Reg::Rax, 0);
                a.push(Reg::Rax);
            }
            Inst::Argv => {
                a.pop(Reg::Rcx);
                a.shl_imm8(Reg::Rcx, 3);
                load_saved_rsp(a, bss, args_slot);
                a.add_rr(Reg::Rax, Reg::Rcx);
                a.mov_load_disp8(Reg::Rax, Reg::Rax, 8);
                a.push(Reg::Rax);
            }
            Inst::Raw(bytes) => a.code.extend_from_slice(bytes),
            Inst::Meta { .. } => unreachable!("Inst::Meta yalnız kontrat kodunda olur; uygulama kodunda `meta.` E0040 ile reddedilir"),
        }
    }
    // Gövde Return ile bitmediyse güvenlik ağı: 0 döndür.
    if f.body.last() != Some(&Inst::Return) {
        a.mov_imm64(Reg::Rax, 0);
        a.leave();
        a.ret();
    }
    for (at, l) in jumps {
        let target = labels[l as usize].expect("tanımsız etiket: lower bunu önceden yakalamalı");
        a.patch_rel32(at, target);
    }
}

/// `rax = [saklanan_rsp]`: yuvanın adresini `lea` ile alır, içeriğini okur.
fn load_saved_rsp(a: &mut Asm, bss: &mut BssPatches, args_slot: u64) {
    let at = a.lea_rip(Reg::Rax);
    bss.push((at, args_slot));
    a.mov_load_disp8(Reg::Rax, Reg::Rax, 0);
}

/// `rax = rax op rcx` (karşılaştırmalar 0/1 üretir).
fn emit_bin(a: &mut Asm, op: BinOp) {
    let cmp = |a: &mut Asm, c: Cond| {
        a.cmp_rr(Reg::Rax, Reg::Rcx);
        a.setcc(c);
        a.movzx_eax_al();
    };
    match op {
        BinOp::Add => a.add_rr(Reg::Rax, Reg::Rcx),
        BinOp::Sub => a.sub_rr(Reg::Rax, Reg::Rcx),
        BinOp::Mul => a.imul_rr(Reg::Rax, Reg::Rcx),
        BinOp::And => a.and_rr(Reg::Rax, Reg::Rcx),
        BinOp::Or => a.or_rr(Reg::Rax, Reg::Rcx),
        BinOp::Xor => a.xor_rr(Reg::Rax, Reg::Rcx),
        BinOp::Shl => a.shl_cl(Reg::Rax),
        BinOp::Shr => a.shr_cl(Reg::Rax),
        BinOp::Sar => a.sar_cl(Reg::Rax),
        BinOp::Eq => cmp(a, Cond::E),
        BinOp::Ne => cmp(a, Cond::Ne),
        BinOp::Ult => cmp(a, Cond::B),
        BinOp::Ule => cmp(a, Cond::Be),
        BinOp::Ugt => cmp(a, Cond::A),
        BinOp::Uge => cmp(a, Cond::Ae),
        BinOp::Slt => cmp(a, Cond::L),
        BinOp::Sle => cmp(a, Cond::Le),
        BinOp::Udiv | BinOp::Urem => {
            a.xor_edx_edx();
            a.div(Reg::Rcx);
            if op == BinOp::Urem {
                a.mov_rr(Reg::Rax, Reg::Rdx);
            }
        }
        BinOp::Sdiv | BinOp::Srem => {
            a.cqo();
            a.idiv(Reg::Rcx);
            if op == BinOp::Srem {
                a.mov_rr(Reg::Rax, Reg::Rdx);
            }
        }
    }
}

/// Modülü çalıştırılabilir ELF64 baytlarına çevirir.
pub fn compile(module: &Module) -> Vec<u8> {
    // Düzen: ilk değerli static'ler veri segmentinde, ilk değersizler BSS'te;
    // her biri tanım sırasıyla, 8'e hizalı. `uses_args` ise BSS sonunda 8 baytlık yuva.
    let mut static_offsets = Vec::new();
    let mut bss_len = 0u64;
    let mut data = Vec::new();
    for s in &module.statics {
        let rounded = s.size.div_ceil(8) * 8;
        match &s.init {
            Some(init) => {
                assert!(init.len() as u64 <= s.size, "ilk değer static boyunu aşıyor (lower bunu önceden yakalamalı)");
                static_offsets.push(DATA_BIT | data.len() as u64);
                let at = data.len();
                data.resize(at + rounded as usize, 0);
                data[at..at + init.len()].copy_from_slice(init);
            }
            None => {
                static_offsets.push(bss_len);
                bss_len += rounded;
            }
        }
    }
    let args_slot = bss_len;
    if module.uses_args {
        bss_len += 8;
    }

    let mut a = Asm::new();
    let (start_call, start_slot) = emit_start(&mut a, module.uses_args);

    let mut starts = Vec::new();
    let mut calls = Vec::new();
    let mut strs = Vec::new();
    let mut bss = BssPatches::new();
    if let Some(at) = start_slot {
        bss.push((at, args_slot));
    }
    for f in &module.functions {
        starts.push(a.code.len());
        emit_function(&mut a, f, &mut calls, &mut strs, &mut bss, &static_offsets, args_slot);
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
    let lay = layout_data(a.code.len(), rodata.len(), data.len());
    for (at, id) in strs {
        let target = lay.rodata_vaddr + offsets[id] as u64;
        let next = lay.text_vaddr + at as u64 + 4;
        let disp = (target as i64 - next as i64) as i32;
        a.code[at..at + 4].copy_from_slice(&disp.to_le_bytes());
    }
    for (at, off) in bss {
        let target = if off & DATA_BIT != 0 { lay.data_vaddr + (off & !DATA_BIT) } else { lay.bss_vaddr + off };
        let next = lay.text_vaddr + at as u64 + 4;
        let disp = (target as i64 - next as i64) as i32;
        a.code[at..at + 4].copy_from_slice(&disp.to_le_bytes());
    }
    write_elf_data(&a.code, &rodata, &data, bss_len, lay.text_vaddr)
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

    // ---- M2 Görev 6: elle kurulmuş IR ile testler (lower kullanılmaz) ----
    use erkin_core::ir::{Static, Width};

    fn modul(body: Vec<Inst>, locals: u32, labels: u32, statics: Vec<u64>, uses_args: bool) -> Module {
        Module {
            functions: vec![Function { name: "main".into(), params: 0, locals, labels, spans: vec![erkin_syntax::span::Span::new(0, 0); body.len()], body }],
            strings: vec![],
            statics: statics.into_iter().enumerate().map(|(i, size)| Static { name: format!("s{i}"), size, init: None }).collect(),
            main: 0,
            uses_args,
        }
    }

    fn tek_main(body: Vec<Inst>, locals: u32, labels: u32) -> Module {
        modul(body, locals, labels, vec![], false)
    }

    fn ikili(a: u64, op: BinOp, b: u64) -> i32 {
        let m = tek_main(vec![Inst::PushInt(a), Inst::PushInt(b), Inst::Bin(op), Inst::Return], 0, 0);
        calistir(&compile(&m)).1
    }

    #[test]
    fn toplama() {
        assert_eq!(ikili(2, BinOp::Add, 3), 5, "2 + 3 = 5 olmalı");
    }

    #[test]
    fn cikarma_sirasi() {
        assert_eq!(ikili(10, BinOp::Sub, 3), 7, "a - b sırası korunmalı");
    }

    #[test]
    fn mantik_ve_carpma() {
        assert_eq!(ikili(6, BinOp::Mul, 7), 42, "6 * 7");
        assert_eq!(ikili(0b1100, BinOp::And, 0b1010), 0b1000, "and");
        assert_eq!(ikili(0b1100, BinOp::Or, 0b1010), 0b1110, "or");
        assert_eq!(ikili(0b1100, BinOp::Xor, 0b1010), 0b0110, "xor");
    }

    #[test]
    fn esitlik_karsilastirmasi() {
        assert_eq!(ikili(4, BinOp::Eq, 4), 1, "4 == 4");
        assert_eq!(ikili(4, BinOp::Eq, 5), 0, "4 == 5");
        assert_eq!(ikili(4, BinOp::Ne, 5), 1, "4 != 5");
    }

    #[test]
    fn isaretsiz_siralama() {
        assert_eq!(ikili(3, BinOp::Ult, 5), 1, "3 < 5");
        assert_eq!(ikili(5, BinOp::Ult, 5), 0, "5 < 5");
        assert_eq!(ikili(5, BinOp::Ule, 5), 1, "5 <= 5");
        assert_eq!(ikili(6, BinOp::Ugt, 5), 1, "6 > 5");
        assert_eq!(ikili(5, BinOp::Ugt, 5), 0, "5 > 5");
        assert_eq!(ikili(5, BinOp::Uge, 5), 1, "5 >= 5");
    }

    #[test]
    fn isaretsiz_kucuk() {
        assert_eq!(ikili(u64::MAX, BinOp::Ult, 1), 0, "işaretsiz: 2^64-1 < 1 yanlış olmalı");
    }

    #[test]
    fn isaretli_kucuk() {
        assert_eq!(ikili(u64::MAX, BinOp::Slt, 1), 1, "işaretli: -1 < 1 doğru olmalı");
        assert_eq!(ikili(1, BinOp::Slt, u64::MAX), 0, "işaretli: 1 < -1 yanlış olmalı");
        assert_eq!(ikili(u64::MAX, BinOp::Sle, u64::MAX), 1, "işaretli: -1 <= -1");
    }

    #[test]
    fn bolme_ve_kalan() {
        assert_eq!(ikili(17, BinOp::Udiv, 5), 3, "17 udiv 5");
        assert_eq!(ikili(17, BinOp::Urem, 5), 2, "17 urem 5");
        assert_eq!(ikili(-17i64 as u64, BinOp::Sdiv, 5), 253, "-17 sdiv 5 = -3 (çıkış 253)");
        assert_eq!(ikili(-17i64 as u64, BinOp::Srem, 5), 254, "-17 srem 5 = -2 (çıkış 254)");
    }

    #[test]
    fn sifira_bolme_sigfpe() {
        let m = tek_main(vec![Inst::PushInt(1), Inst::PushInt(0), Inst::Bin(BinOp::Udiv), Inst::Return], 0, 0);
        let yol = std::env::temp_dir().join(format!("erkin_sifir_{}", std::process::id()));
        std::fs::write(&yol, compile(&m)).unwrap();
        std::fs::set_permissions(&yol, std::fs::Permissions::from_mode(0o755)).unwrap();
        let durum = loop {
            match Command::new(&yol).status() {
                Ok(d) => break d,
                Err(e) if e.raw_os_error() == Some(26) => std::thread::sleep(std::time::Duration::from_millis(10)),
                Err(e) => panic!("çalıştırılamadı: {e}"),
            }
        };
        let _ = std::fs::remove_file(&yol);
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(durum.signal(), Some(8), "sıfıra bölme SIGFPE olmalı");
    }

    #[test]
    fn kaydirma_maske() {
        assert_eq!(ikili(1, BinOp::Shl, 64), 1, "1 << 64 maskelenir: 1");
        assert_eq!(ikili(1, BinOp::Shl, 3), 8, "1 << 3");
        assert_eq!(ikili(16, BinOp::Shr, 2), 4, "16 >> 2");
        assert_eq!(ikili(1u64 << 63, BinOp::Shr, 63), 1, "mantıksal kaydırma");
        assert_eq!(ikili(-16i64 as u64, BinOp::Sar, 2), 252, "sar işareti korur: -4 (çıkış 252)");
    }

    #[test]
    fn tekli_islemler() {
        let m = tek_main(vec![Inst::PushInt(5), Inst::Neg, Inst::Return], 0, 0);
        assert_eq!(calistir(&compile(&m)).1, 251, "-5 çıkışta 251");
        let m = tek_main(vec![Inst::PushInt(0), Inst::Not, Inst::PushInt(255), Inst::Bin(BinOp::And), Inst::Return], 0, 0);
        assert_eq!(calistir(&compile(&m)).1, 255, "!0 & 255 = 255");
    }

    #[test]
    fn sayac_dongusu() {
        // i = 0; L0: if (i < 10) == 0 goto L1; i = i + 1; goto L0; L1: return i
        let body = vec![
            Inst::PushInt(0),
            Inst::StoreLocal(0),
            Inst::Label(0),
            Inst::LoadLocal(0),
            Inst::PushInt(10),
            Inst::Bin(BinOp::Ult),
            Inst::JumpIfZero(1),
            Inst::LoadLocal(0),
            Inst::PushInt(1),
            Inst::Bin(BinOp::Add),
            Inst::StoreLocal(0),
            Inst::Jump(0),
            Inst::Label(1),
            Inst::LoadLocal(0),
            Inst::Return,
        ];
        assert_eq!(calistir(&compile(&tek_main(body, 1, 2))).1, 10, "döngü 10'a saymalı");
    }

    #[test]
    fn ileri_atlama() {
        let body = vec![Inst::Jump(0), Inst::PushInt(1), Inst::Return, Inst::Label(0), Inst::PushInt(7), Inst::Return];
        assert_eq!(calistir(&compile(&tek_main(body, 0, 1))).1, 7, "ileri goto atlanan kodu çalıştırmamalı");
    }

    fn bss_modul(son: Vec<Inst>) -> Module {
        let mut body = vec![
            Inst::AddrStatic(0), Inst::PushInt(300), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::PushInt(0xFF), Inst::Store(Width::W8),
        ];
        body.extend(son);
        modul(body, 0, 0, vec![8], false)
    }

    #[test]
    fn bss_yaz_oku() {
        // 300 = 0x12C; ilk bayt 0xFF olunca 0x1FF = 511.
        let m = bss_modul(vec![Inst::AddrStatic(0), Inst::Load(Width::W64), Inst::PushInt(8), Inst::Bin(BinOp::Shr), Inst::Return]);
        assert_eq!(calistir(&compile(&m)).1, 1, "load64 >> 8 = 1 (store8 yalnız ilk baytı yazar)");
        let m = bss_modul(vec![Inst::AddrStatic(0), Inst::Load(Width::W64), Inst::Return]);
        assert_eq!(calistir(&compile(&m)).1, 255, "511 & 255 = 255");
        let m = bss_modul(vec![Inst::AddrStatic(0), Inst::Load(Width::W8), Inst::Return]);
        assert_eq!(calistir(&compile(&m)).1, 255, "load8 sıfırla genişletir: 255");
    }

    #[test]
    fn iki_static_birbirini_ezmez() {
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(3), Inst::Store(Width::W64),
            Inst::AddrStatic(1), Inst::PushInt(4), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::Load(Width::W64),
            Inst::AddrStatic(1), Inst::Load(Width::W64),
            Inst::Bin(BinOp::Add), Inst::Return,
        ];
        let m = modul(body, 0, 0, vec![1, 8], false);
        assert_eq!(calistir(&compile(&m)).1, 7, "static'ler 8'e hizalı ayrı yerlerde olmalı");
    }

    #[test]
    fn genislikler() {
        let mut body = vec![Inst::AddrStatic(0), Inst::PushInt(u64::MAX), Inst::Store(Width::W64)];
        body.extend([Inst::AddrStatic(0), Inst::PushInt(0), Inst::Store(Width::W16)]);
        body.extend([Inst::AddrStatic(0), Inst::Load(Width::W32), Inst::PushInt(16), Inst::Bin(BinOp::Shr), Inst::Return]);
        let m = modul(body, 0, 0, vec![8], false);
        // load32: alt 16 bit sıfırlandı, üst 16 bit 0xFFFF → >>16 = 0xFFFF → çıkış 255.
        assert_eq!(calistir(&compile(&m)).1, 255, "store16 yalnız 2 bayt yazar, load32 sıfırla genişletir");
    }

    #[test]
    fn yerel_adresi_uzerinden_yazma() {
        let body = vec![
            Inst::AddrLocal(0), Inst::PushInt(9), Inst::Store(Width::W64),
            Inst::LoadLocal(0), Inst::Return,
        ];
        assert_eq!(calistir(&compile(&tek_main(body, 1, 0))).1, 9, "&x üzerinden yazma yerele yansımalı");
    }

    #[test]
    fn argc_bir() {
        let m = modul(vec![Inst::Argc, Inst::Return], 0, 0, vec![], true);
        assert_eq!(calistir(&compile(&m)).1, 1, "argüman verilmeden argc 1 olmalı");
    }

    #[test]
    fn argv_sifir_ilk_bayt() {
        let m = modul(vec![Inst::PushInt(0), Inst::Argv, Inst::Load(Width::W8), Inst::Return], 0, 0, vec![8], true);
        assert_ne!(calistir(&compile(&m)).1, 0, "argv[0] yolunun ilk baytı sıfırdan farklı olmalı");
    }

    #[test]
    fn argc_ve_static_birlikte() {
        // saklanan_rsp yuvası static'lerden sonra gelir; ikisi çakışmamalı.
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(77), Inst::Store(Width::W64),
            Inst::Argc, Inst::AddrStatic(0), Inst::Load(Width::W64), Inst::Bin(BinOp::Add), Inst::Return,
        ];
        let m = modul(body, 0, 0, vec![8], true);
        assert_eq!(calistir(&compile(&m)).1, 78, "argc + static = 1 + 77");
    }

    #[test]
    fn raw_nop() {
        let body = vec![Inst::PushInt(5), Inst::Raw(vec![0x90]), Inst::Return];
        assert_eq!(calistir(&compile(&tek_main(body, 0, 0))).1, 5, "araya nop girmesi davranışı değiştirmemeli");
    }

    #[test]
    fn args_yoksa_start_m1_ile_ayni() {
        let elf = compile(&tek_main(vec![Inst::PushInt(0), Inst::Return], 0, 0));
        let at = 0xE8;
        assert_eq!(elf[at], 0xE8, "ilk bayt call rel32 olmalı");
        assert_eq!(
            &elf[at + 5..at + 20],
            &[0x48, 0x89, 0xC7, 0x48, 0xB8, 0x3C, 0, 0, 0, 0, 0, 0, 0, 0x0F, 0x05],
            "_start M1 ile bayt bayt aynı kalmalı"
        );
    }

    #[test]
    fn args_varsa_start_rsp_saklar() {
        let elf = compile(&modul(vec![Inst::PushInt(0), Inst::Return], 0, 0, vec![], true));
        let at = 0xE8;
        assert_eq!(&elf[at..at + 3], &[0x48, 0x89, 0xE0], "ilk komut mov rax, rsp olmalı");
        assert_eq!(&elf[at + 3..at + 5], &[0x48, 0x8D], "ikinci komut lea rcx, [rip+d] olmalı");
        assert_eq!(&elf[at + 10..at + 13], &[0x48, 0x89, 0x01], "üçüncü komut mov [rcx], rax olmalı");
    }

    #[test]
    fn bss_ve_rodata_yoksa_tek_segment() {
        let elf = compile(&tek_main(vec![Inst::PushInt(0), Inst::Return], 0, 0));
        assert_eq!(u16::from_le_bytes(elf[56..58].try_into().unwrap()), 1, "static ve dize yoksa yalnız metin segmenti olmalı (sıfır boyutlu rodata yazılmaz)");
    }


    // ---- M5 Görev 2: ilk değerli static ----

    fn ilk_degerli(size: u64, init: Vec<u8>) -> Static {
        Static { name: "t".into(), size, init: Some(init) }
    }

    fn u16_at(b: &[u8], o: usize) -> u16 {
        u16::from_le_bytes(b[o..o + 2].try_into().unwrap())
    }
    fn u64_at(b: &[u8], o: usize) -> u64 {
        u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
    }

    #[test]
    fn ilk_degersiz_static_duzeni_ayni() {
        // Metin küçük, rodata boş → BSS 0x401000; giriş 0x4000E8; iki segment; dosya 0x1000 uzunlukta.
        let m = modul(vec![Inst::AddrStatic(0), Inst::Load(Width::W8), Inst::Return], 0, 0, vec![8], false);
        let elf = compile(&m);
        assert_eq!(u64_at(&elf, 24), 0x4000E8, "ilk değersiz static'te giriş 0x4000E8 kalmalı");
        assert_eq!(u16_at(&elf, 56), 2, "metin + BSS: e_phnum 2");
        assert_eq!(u64_at(&elf, 64 + 56 + 16), 0x401000, "BSS 0x401000'de kalmalı");
        assert_eq!(u64_at(&elf, 64 + 56 + 32), 0, "BSS dosyada yer tutmamalı");
        assert_eq!(elf.len(), 0x1000, "dosya bugünkü gibi rodata ofsetine (0x1000) kadar doldurulmalı");
    }

    #[test]
    fn ilk_deger_okunur_x86() {
        let mut m = tek_main(
            vec![Inst::AddrStatic(0), Inst::PushInt(7), Inst::Bin(BinOp::Add), Inst::Load(Width::W8), Inst::Return],
            0,
            0,
        );
        m.statics = vec![ilk_degerli(8, (1..=8).collect())];
        let elf = compile(&m);
        assert_eq!(u64_at(&elf, 24), 0x400120, "veri segmenti varken giriş 0x400120 (64 + 4*56) olmalı");
        assert_eq!(calistir(&elf).1, 8, "load8(t + 7) ilk değer 8'i okumalı");
    }

    #[test]
    fn ilk_deger_yazilabilir_x86() {
        let mut m = tek_main(
            vec![
                Inst::AddrStatic(0), Inst::PushInt(9), Inst::Store(Width::W8),
                Inst::AddrStatic(0), Inst::Load(Width::W8), Inst::Return,
            ],
            0,
            0,
        );
        m.statics = vec![ilk_degerli(8, (1..=8).collect())];
        assert_eq!(calistir(&compile(&m)).1, 9, "ilk değerli static'e yazılabilmeli");
    }

    #[test]
    fn ilk_deger_eksik_baytlar_sifir_x86() {
        // size 16, init [5] → t[0] = 5, t[15] = 0; çıkış 5 + 0.
        let mut m = tek_main(
            vec![
                Inst::AddrStatic(0), Inst::Load(Width::W8),
                Inst::AddrStatic(0), Inst::PushInt(15), Inst::Bin(BinOp::Add), Inst::Load(Width::W8),
                Inst::Bin(BinOp::Add), Inst::Return,
            ],
            0,
            0,
        );
        m.statics = vec![ilk_degerli(16, vec![5])];
        assert_eq!(calistir(&compile(&m)).1, 5, "ilk değerin kalan baytları sıfır olmalı");
    }

    #[test]
    fn ilk_degerli_ve_bss_ve_argc_x86() {
        // s0 BSS (8), t ilk değerli (3 → 8'e yuvarlanır), u ilk değerli; argc yuvası BSS'te.
        // s0 = 70; çıkış = s0 + t[2] + u[0] + argc = 70 + 3 + 4 + 1 = 78.
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(70), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::Load(Width::W64),
            Inst::AddrStatic(1), Inst::PushInt(2), Inst::Bin(BinOp::Add), Inst::Load(Width::W8), Inst::Bin(BinOp::Add),
            Inst::AddrStatic(2), Inst::Load(Width::W8), Inst::Bin(BinOp::Add),
            Inst::Argc, Inst::Bin(BinOp::Add), Inst::Return,
        ];
        let mut m = modul(body, 0, 0, vec![8], true);
        m.statics.push(ilk_degerli(3, vec![1, 2, 3]));
        m.statics.push(Static { name: "u".into(), size: 8, init: Some(vec![4]) });
        let elf = compile(&m);
        assert_eq!(u16_at(&elf, 56), 3, "metin + veri + BSS (rodata boş): e_phnum 3");
        assert_eq!(calistir(&elf).1, 78, "static'ler ve argc yuvası çakışmamalı");
    }

    #[test]
    fn let_tampon_calisir() {
        // b+15'e 7 yazılır, geri okunur; dokunulmayan ilk 8 bayt sıfırdır.
        let src = "fn main() {\n let x = 3\n let b[16]\n store8(b + 15, 7)\n if load64(b) != 0 { return 1 }\n if x != 3 { return 2 }\n return load8(b + 15)\n}";
        assert_eq!(kod_of(src), 7, "tampon okuma/yazma ve komşu yerel bozulmamalı");
        // Hizalama: adres 8'in katı.
        assert_eq!(kod_of("fn main() {\n let a = 1\n let b[3]\n return b & 7\n}"), 0, "tampon adresi 8'e hizalı olmalı");
    }
}
