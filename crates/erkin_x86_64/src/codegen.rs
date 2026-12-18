//! Translation from the core IR to x86-64 machine code, and `_start`.
//!
//! Calling convention: arguments are pushed left to right, the caller cleans up on return
//! with `add rsp, 8*n`, the return value is in `rax`. Parameter `i` (of n parameters) is at
//! `[rbp + 16 + 8*(n-1-i)]`, local `j` at `[rbp - 8*(j+1)]`.

use crate::elf::{layout_data, write_elf_data};
use crate::encode::{Asm, Cond, Reg, Sse};
use erkin_core::ir::{BinOp, Function, Inst, Module};

/// Syscall argument registers (`a0..a5`).
const ARG_REGS: [Reg; 6] = [Reg::Rdi, Reg::Rsi, Reg::Rdx, Reg::R10, Reg::R8, Reg::R9];

/// `_start`: `call main; mov rdi, rax; mov rax, 60; syscall`.
///
/// If `slot` is given (`uses_args`), `mov rax, rsp; lea rcx, [rip+slot]; mov [rcx], rax` is
/// prepended. Returns: (the `call` patch location, the `lea` patch location).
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

/// Static patches: (disp32 location, offset within the segment). The top bit of the offset
/// (`DATA_BIT`) says the target is the data segment; otherwise it is BSS.
type BssPatches = Vec<(usize, u64)>;
const DATA_BIT: u64 = 1 << 63;

/// Emits one function. Call, string and BSS patches are resolved outside;
/// label jumps are patched here at the end of the function.
#[allow(clippy::too_many_arguments)]
fn emit_function(
    a: &mut Asm,
    f: &Function,
    calls: &mut Vec<(usize, usize)>,
    fn_addrs: &mut Vec<(usize, usize)>,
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
            Inst::AddrFunc(func) => {
                let at = a.lea_rip(Reg::Rax);
                fn_addrs.push((at, *func));
                a.push(Reg::Rax);
            }
            Inst::CallIndirect { args } => {
                // p is below the n arguments: [rsp + 8n]; the callee cleans nothing, the caller pops args and p.
                a.mov_load_rsp(Reg::Rax, 8 * *args as i32);
                a.call_r64(Reg::Rax);
                a.add_rsp_imm32(8 * (*args as i32 + 1));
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
            Inst::Fsqrt => {
                a.pop(Reg::Rax);
                a.movq_xmm_r64(0, Reg::Rax);
                a.sse_sd(Sse::Sqrt, 0, 0);
                a.movq_r64_xmm(Reg::Rax, 0);
                a.push(Reg::Rax);
            }
            Inst::Itof => {
                a.pop(Reg::Rax);
                a.cvtsi2sd(0, Reg::Rax);
                a.movq_r64_xmm(Reg::Rax, 0);
                a.push(Reg::Rax);
            }
            Inst::Ftoi => {
                a.pop(Reg::Rax);
                a.movq_xmm_r64(0, Reg::Rax);
                a.cvttsd2si(Reg::Rax, 0);
                a.push(Reg::Rax);
            }
            Inst::Load(w) => {
                a.pop(Reg::Rax);
                a.load_rax(*w);
                a.push(Reg::Rax);
            }
            Inst::Store(w) => {
                a.pop(Reg::Rcx); // value
                a.pop(Reg::Rax); // address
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
            Inst::Meta { .. } => unreachable!("Inst::Meta occurs only in contract code; in application code `meta.` is rejected with E0040"),
        }
    }
    // Safety net if the body did not end with Return: return 0.
    if f.body.last() != Some(&Inst::Return) {
        a.mov_imm64(Reg::Rax, 0);
        a.leave();
        a.ret();
    }
    for (at, l) in jumps {
        let target = labels[l as usize].expect("undefined label: lower must have caught this earlier");
        a.patch_rel32(at, target);
    }
}

/// `rax = [saved_rsp]`: takes the slot's address with `lea` and reads its contents.
fn load_saved_rsp(a: &mut Asm, bss: &mut BssPatches, args_slot: u64) {
    let at = a.lea_rip(Reg::Rax);
    bss.push((at, args_slot));
    a.mov_load_disp8(Reg::Rax, Reg::Rax, 0);
}

/// `rax = rax op rcx` (comparisons produce 0/1).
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
        // B4: a in xmm0 (the first operand, so SSE2 NaN propagation matches the vm), b in xmm1.
        BinOp::Fadd | BinOp::Fsub | BinOp::Fmul | BinOp::Fdiv => {
            a.movq_xmm_r64(0, Reg::Rax);
            a.movq_xmm_r64(1, Reg::Rcx);
            a.sse_sd(
                match op {
                    BinOp::Fadd => Sse::Add,
                    BinOp::Fsub => Sse::Sub,
                    BinOp::Fmul => Sse::Mul,
                    _ => Sse::Div,
                },
                0,
                1,
            );
            a.movq_r64_xmm(Reg::Rax, 0);
        }
        // `ucomisd b, a` then `seta`/`setae`: CF = 1 when unordered, so a NaN operand gives 0.
        BinOp::Flt | BinOp::Fle => {
            a.movq_xmm_r64(0, Reg::Rax);
            a.movq_xmm_r64(1, Reg::Rcx);
            a.ucomisd(1, 0);
            a.setcc(if op == BinOp::Flt { Cond::A } else { Cond::Ae });
            a.movzx_eax_al();
        }
        // ZF = 1 and PF = 0 (PF = 1 means unordered).
        BinOp::Feq => {
            a.movq_xmm_r64(0, Reg::Rax);
            a.movq_xmm_r64(1, Reg::Rcx);
            a.ucomisd(0, 1);
            a.setcc_cl(Cond::E);
            a.setcc(Cond::Np);
            a.and_al_cl();
            a.movzx_eax_al();
        }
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

/// Turns the module into executable ELF64 bytes.
pub fn compile(module: &Module) -> Vec<u8> {
    // Only what the entry reaches is emitted (Step 4.5).
    let module = &erkin_core::dce::prune(module);
    // Layout: initialised statics in the data segment, uninitialised ones in BSS; each in
    // definition order, 8-aligned. With `uses_args`, an 8-byte slot at the end of BSS.
    let mut static_offsets = Vec::new();
    let mut bss_len = 0u64;
    let mut data = Vec::new();
    for s in &module.statics {
        let rounded = s.size.div_ceil(8) * 8;
        match &s.init {
            Some(init) => {
                assert!(init.len() as u64 <= s.size, "the initial value exceeds the static's size (lower must have caught this earlier)");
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
    let mut fn_addrs = Vec::new();
    let mut strs = Vec::new();
    let mut bss = BssPatches::new();
    if let Some(at) = start_slot {
        bss.push((at, args_slot));
    }
    for f in &module.functions {
        starts.push(a.code.len());
        emit_function(&mut a, f, &mut calls, &mut fn_addrs, &mut strs, &mut bss, &static_offsets, args_slot);
    }
    a.patch_rel32(start_call, starts[module.main]);
    for (at, func) in calls.into_iter().chain(fn_addrs) {
        a.patch_rel32(at, starts[func]);
    }

    // Rodata: every string ends with NUL.
    let mut rodata = Vec::new();
    let mut offsets = Vec::new();
    for s in &module.strings {
        offsets.push(rodata.len());
        rodata.extend_from_slice(s);
        rodata.push(0);
    }
    let lay = layout_data(a.code.len(), rodata.len(), data.len(), bss_len);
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

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn compile_src(src: &str) -> Vec<u8> {
        let prog = parse(src).expect("parse failed");
        let m = lower(&prog, &Config::default()).expect("lowering failed");
        compile(&m)
    }

    /// Writes the ELF to a temporary file and runs it: (stdout, exit code).
    fn run(elf: &[u8]) -> (Vec<u8>, i32) {
        let path = std::env::temp_dir().join(format!(
            "erkin_codegen_{}_{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::write(&path, elf).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        // In parallel tests, if another fork inherits the write handle we get ETXTBSY; retry.
        let mut child = loop {
            match Command::new(&path).stdout(Stdio::piped()).spawn() {
                Ok(c) => break c,
                Err(e) if e.raw_os_error() == Some(26) => {
                    std::thread::sleep(std::time::Duration::from_millis(10))
                }
                Err(e) => panic!("could not run: {e}"),
            }
        };
        let mut out = Vec::new();
        child.stdout.take().unwrap().read_to_end(&mut out).unwrap();
        let code = child.wait().unwrap().code().expect("killed by a signal");
        let _ = std::fs::remove_file(&path);
        (out, code)
    }

    fn code_of(src: &str) -> i32 {
        run(&compile_src(src)).1
    }

    #[test]
    fn return_42_exit_code() {
        assert_eq!(code_of("@metal\nfn main() {\n    return 42\n}\n"), 42, "the exit code must be 42");
    }

    #[test]
    fn hello_world_stdout() {
        let src = "@metal\n\nfn main() {\n    let msg = \"héllo, wórld!\\n\"\n    syscall(1, 1, msg, len(\"héllo, wórld!\\n\"))\n    return 0\n}\n";
        let (out, code) = run(&compile_src(src));
        assert_eq!(out, "héllo, wórld!\n".as_bytes(), "stdout must be the expected text");
        assert_eq!(code, 0, "the exit code must be 0");
    }

    #[test]
    fn parameter_order() {
        let src = "@metal\nfn f(a, b) {\n    return b\n}\nfn main() {\n    return f(3, 7)\n}\n";
        assert_eq!(code_of(src), 7, "the second parameter must be returned");
    }

    #[test]
    fn local_assignment() {
        let src = "@metal\nfn main() {\n    let x = 5\n    x = 9\n    return x\n}\n";
        assert_eq!(code_of(src), 9, "9 must be read after the assignment");
    }

    #[test]
    fn nested_calls_keep_the_stack_intact() {
        let src = "@metal\nfn g(a) {\n    return a\n}\nfn f(a, b) {\n    return g(b)\n}\nfn main() {\n    f(1, 2)\n    return f(4, 5)\n}\n";
        assert_eq!(code_of(src), 5, "the stack must be intact after nested calls");
    }

    #[test]
    fn start_bytes() {
        let elf = compile_src("@metal\nfn main() {\n    return 0\n}\n");
        let entry = u64::from_le_bytes(elf[24..32].try_into().unwrap());
        // Compact ELF: one program header (text only) → 64 + 56 = 0x78.
        assert_eq!(entry, 0x400000 + 0x78, "the entry address must be right after the headers");
        let at = (entry - 0x400000) as usize;
        assert_eq!(elf[at], 0xE8, "the first byte must be call rel32");
        assert_eq!(
            &elf[at + 5..at + 20],
            &[0x48, 0x89, 0xC7, 0x48, 0xB8, 0x3C, 0, 0, 0, 0, 0, 0, 0, 0x0F, 0x05],
            "the rest of _start must be mov rdi,rax; mov rax,60; syscall"
        );
    }

    // ---- M2 task 6: tests with hand-built IR (lower is not used) ----
    use erkin_core::ir::{Static, Width};

    fn module_of(body: Vec<Inst>, locals: u32, labels: u32, statics: Vec<u64>, uses_args: bool) -> Module {
        Module {
            functions: vec![Function { name: "main".into(), params: 0, locals, labels, spans: vec![erkin_syntax::span::Span::new(0, 0); body.len()], body }],
            strings: vec![],
            statics: statics.into_iter().enumerate().map(|(i, size)| Static { name: format!("s{i}"), size, init: None }).collect(),
            main: 0,
            uses_args,
        }
    }

    fn single_main(body: Vec<Inst>, locals: u32, labels: u32) -> Module {
        module_of(body, locals, labels, vec![], false)
    }

    fn binary(a: u64, op: BinOp, b: u64) -> i32 {
        let m = single_main(vec![Inst::PushInt(a), Inst::PushInt(b), Inst::Bin(op), Inst::Return], 0, 0);
        run(&compile(&m)).1
    }

    #[test]
    fn addition() {
        assert_eq!(binary(2, BinOp::Add, 3), 5, "2 + 3 must be 5");
    }

    #[test]
    fn subtraction_order() {
        assert_eq!(binary(10, BinOp::Sub, 3), 7, "the a - b order must be kept");
    }

    #[test]
    fn logic_and_multiplication() {
        assert_eq!(binary(6, BinOp::Mul, 7), 42, "6 * 7");
        assert_eq!(binary(0b1100, BinOp::And, 0b1010), 0b1000, "and");
        assert_eq!(binary(0b1100, BinOp::Or, 0b1010), 0b1110, "or");
        assert_eq!(binary(0b1100, BinOp::Xor, 0b1010), 0b0110, "xor");
    }

    #[test]
    fn equality_comparison() {
        assert_eq!(binary(4, BinOp::Eq, 4), 1, "4 == 4");
        assert_eq!(binary(4, BinOp::Eq, 5), 0, "4 == 5");
        assert_eq!(binary(4, BinOp::Ne, 5), 1, "4 != 5");
    }

    #[test]
    fn unsigned_ordering() {
        assert_eq!(binary(3, BinOp::Ult, 5), 1, "3 < 5");
        assert_eq!(binary(5, BinOp::Ult, 5), 0, "5 < 5");
        assert_eq!(binary(5, BinOp::Ule, 5), 1, "5 <= 5");
        assert_eq!(binary(6, BinOp::Ugt, 5), 1, "6 > 5");
        assert_eq!(binary(5, BinOp::Ugt, 5), 0, "5 > 5");
        assert_eq!(binary(5, BinOp::Uge, 5), 1, "5 >= 5");
    }

    #[test]
    fn unsigned_less_than() {
        assert_eq!(binary(u64::MAX, BinOp::Ult, 1), 0, "unsigned: 2^64-1 < 1 must be false");
    }

    #[test]
    fn signed_less_than() {
        assert_eq!(binary(u64::MAX, BinOp::Slt, 1), 1, "signed: -1 < 1 must be true");
        assert_eq!(binary(1, BinOp::Slt, u64::MAX), 0, "signed: 1 < -1 must be false");
        assert_eq!(binary(u64::MAX, BinOp::Sle, u64::MAX), 1, "signed: -1 <= -1");
    }

    #[test]
    fn division_and_remainder() {
        assert_eq!(binary(17, BinOp::Udiv, 5), 3, "17 udiv 5");
        assert_eq!(binary(17, BinOp::Urem, 5), 2, "17 urem 5");
        assert_eq!(binary(-17i64 as u64, BinOp::Sdiv, 5), 253, "-17 sdiv 5 = -3 (exit 253)");
        assert_eq!(binary(-17i64 as u64, BinOp::Srem, 5), 254, "-17 srem 5 = -2 (exit 254)");
    }

    #[test]
    fn division_by_zero_sigfpe() {
        let m = single_main(vec![Inst::PushInt(1), Inst::PushInt(0), Inst::Bin(BinOp::Udiv), Inst::Return], 0, 0);
        let path = std::env::temp_dir().join(format!("erkin_zero_{}", std::process::id()));
        std::fs::write(&path, compile(&m)).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let status = loop {
            match Command::new(&path).status() {
                Ok(d) => break d,
                Err(e) if e.raw_os_error() == Some(26) => std::thread::sleep(std::time::Duration::from_millis(10)),
                Err(e) => panic!("could not run: {e}"),
            }
        };
        let _ = std::fs::remove_file(&path);
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(status.signal(), Some(8), "division by zero must be SIGFPE");
    }

    #[test]
    fn shift_mask() {
        assert_eq!(binary(1, BinOp::Shl, 64), 1, "1 << 64 is masked: 1");
        assert_eq!(binary(1, BinOp::Shl, 3), 8, "1 << 3");
        assert_eq!(binary(16, BinOp::Shr, 2), 4, "16 >> 2");
        assert_eq!(binary(1u64 << 63, BinOp::Shr, 63), 1, "logical shift");
        assert_eq!(binary(-16i64 as u64, BinOp::Sar, 2), 252, "sar keeps the sign: -4 (exit 252)");
    }

    #[test]
    fn unary_operations() {
        let m = single_main(vec![Inst::PushInt(5), Inst::Neg, Inst::Return], 0, 0);
        assert_eq!(run(&compile(&m)).1, 251, "-5 exits as 251");
        let m = single_main(vec![Inst::PushInt(0), Inst::Not, Inst::PushInt(255), Inst::Bin(BinOp::And), Inst::Return], 0, 0);
        assert_eq!(run(&compile(&m)).1, 255, "!0 & 255 = 255");
    }

    #[test]
    fn counter_loop() {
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
        assert_eq!(run(&compile(&single_main(body, 1, 2))).1, 10, "the loop must count to 10");
    }

    #[test]
    fn forward_jump() {
        let body = vec![Inst::Jump(0), Inst::PushInt(1), Inst::Return, Inst::Label(0), Inst::PushInt(7), Inst::Return];
        assert_eq!(run(&compile(&single_main(body, 0, 1))).1, 7, "a forward goto must not run the skipped code");
    }

    fn bss_modul(son: Vec<Inst>) -> Module {
        let mut body = vec![
            Inst::AddrStatic(0), Inst::PushInt(300), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::PushInt(0xFF), Inst::Store(Width::W8),
        ];
        body.extend(son);
        module_of(body, 0, 0, vec![8], false)
    }

    #[test]
    fn bss_write_read() {
        // 300 = 0x12C; with the first byte set to 0xFF it becomes 0x1FF = 511.
        let m = bss_modul(vec![Inst::AddrStatic(0), Inst::Load(Width::W64), Inst::PushInt(8), Inst::Bin(BinOp::Shr), Inst::Return]);
        assert_eq!(run(&compile(&m)).1, 1, "load64 >> 8 = 1 (store8 writes only the first byte)");
        let m = bss_modul(vec![Inst::AddrStatic(0), Inst::Load(Width::W64), Inst::Return]);
        assert_eq!(run(&compile(&m)).1, 255, "511 & 255 = 255");
        let m = bss_modul(vec![Inst::AddrStatic(0), Inst::Load(Width::W8), Inst::Return]);
        assert_eq!(run(&compile(&m)).1, 255, "load8 zero-extends: 255");
    }

    #[test]
    fn two_statics_do_not_overlap() {
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(3), Inst::Store(Width::W64),
            Inst::AddrStatic(1), Inst::PushInt(4), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::Load(Width::W64),
            Inst::AddrStatic(1), Inst::Load(Width::W64),
            Inst::Bin(BinOp::Add), Inst::Return,
        ];
        let m = module_of(body, 0, 0, vec![1, 8], false);
        assert_eq!(run(&compile(&m)).1, 7, "statics must be in separate 8-aligned places");
    }

    #[test]
    fn widths() {
        let mut body = vec![Inst::AddrStatic(0), Inst::PushInt(u64::MAX), Inst::Store(Width::W64)];
        body.extend([Inst::AddrStatic(0), Inst::PushInt(0), Inst::Store(Width::W16)]);
        body.extend([Inst::AddrStatic(0), Inst::Load(Width::W32), Inst::PushInt(16), Inst::Bin(BinOp::Shr), Inst::Return]);
        let m = module_of(body, 0, 0, vec![8], false);
        // load32: the low 16 bits were zeroed, the high 16 bits are 0xFFFF → >>16 = 0xFFFF → exit 255.
        assert_eq!(run(&compile(&m)).1, 255, "store16 writes only 2 bytes, load32 zero-extends");
    }

    #[test]
    fn write_through_local_address() {
        let body = vec![
            Inst::AddrLocal(0), Inst::PushInt(9), Inst::Store(Width::W64),
            Inst::LoadLocal(0), Inst::Return,
        ];
        assert_eq!(run(&compile(&single_main(body, 1, 0))).1, 9, "a write through &x must show in the local");
    }

    #[test]
    fn argc_is_one() {
        let m = module_of(vec![Inst::Argc, Inst::Return], 0, 0, vec![], true);
        assert_eq!(run(&compile(&m)).1, 1, "without arguments argc must be 1");
    }

    #[test]
    fn argv_zero_first_byte() {
        let m = module_of(vec![Inst::PushInt(0), Inst::Argv, Inst::Load(Width::W8), Inst::Return], 0, 0, vec![8], true);
        assert_ne!(run(&compile(&m)).1, 0, "the first byte of the argv[0] path must be non-zero");
    }

    #[test]
    fn argc_and_static_together() {
        // The saved_rsp slot comes after the statics; the two must not overlap.
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(77), Inst::Store(Width::W64),
            Inst::Argc, Inst::AddrStatic(0), Inst::Load(Width::W64), Inst::Bin(BinOp::Add), Inst::Return,
        ];
        let m = module_of(body, 0, 0, vec![8], true);
        assert_eq!(run(&compile(&m)).1, 78, "argc + static = 1 + 77");
    }

    #[test]
    fn raw_nop() {
        let body = vec![Inst::PushInt(5), Inst::Raw(vec![0x90]), Inst::Return];
        assert_eq!(run(&compile(&single_main(body, 0, 0))).1, 5, "an inserted nop must not change behaviour");
    }

    #[test]
    fn without_args_start_same_as_m1() {
        let elf = compile(&single_main(vec![Inst::PushInt(0), Inst::Return], 0, 0));
        let at = 0x78; // text only: one program header
        assert_eq!(elf[at], 0xE8, "the first byte must be call rel32");
        assert_eq!(
            &elf[at + 5..at + 20],
            &[0x48, 0x89, 0xC7, 0x48, 0xB8, 0x3C, 0, 0, 0, 0, 0, 0, 0, 0x0F, 0x05],
            "_start must stay byte-for-byte the same as in M1"
        );
    }

    #[test]
    fn with_args_start_saves_rsp() {
        // Step 4.5: `uses_args` counts only if reachable code reads `argc`/`argv`, so the body now does (it used to
        // be set by hand with nothing reading the arguments).
        let elf = compile(&module_of(vec![Inst::Argc, Inst::Drop, Inst::PushInt(0), Inst::Return], 0, 0, vec![], true));
        let at = 0xB0; // text + BSS (the rsp slot): two program headers
        assert_eq!(&elf[at..at + 3], &[0x48, 0x89, 0xE0], "the first instruction must be mov rax, rsp");
        assert_eq!(&elf[at + 3..at + 5], &[0x48, 0x8D], "the second instruction must be lea rcx, [rip+d]");
        assert_eq!(&elf[at + 10..at + 13], &[0x48, 0x89, 0x01], "the third instruction must be mov [rcx], rax");
    }

    #[test]
    fn without_bss_and_rodata_single_segment() {
        let elf = compile(&single_main(vec![Inst::PushInt(0), Inst::Return], 0, 0));
        assert_eq!(u16::from_le_bytes(elf[56..58].try_into().unwrap()), 1, "without statics and strings there must be only the text segment (an empty rodata is not written)");
    }


    // ---- M5 task 2: initialised statics ----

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
    fn compact_hello_world_is_smaller_than_a_page() {
        let src = "@metal\n\nfn main() {\n    let msg = \"hello\\n\"\n    syscall(1, 1, msg, len(\"hello\\n\"))\n    return 0\n}\n";
        let elf = compile_src(src);
        assert!(elf.len() < 4096, "the file must not be padded to a page: {} bytes", elf.len());
        assert_eq!(run(&elf), (b"hello\n".to_vec(), 0), "hello world must still print and exit 0");
    }

    #[test]
    fn compact_rodata_data_bss_program_runs() {
        // rodata (a string), data (initialised static, t[0] = 1..8), BSS (uninitialised static s0):
        // s0 = 40; exit = s0 + load8(t) (1) + load8(string "A" = 65) - 65 + 1 = 42.
        let mut m = module_of(
            vec![
                Inst::AddrStatic(0), Inst::PushInt(40), Inst::Store(Width::W64),
                Inst::AddrStatic(0), Inst::Load(Width::W64),
                Inst::AddrStatic(1), Inst::Load(Width::W8), Inst::Bin(BinOp::Add),
                Inst::PushStr(0), Inst::Load(Width::W8), Inst::Bin(BinOp::Add),
                Inst::PushInt(65), Inst::Bin(BinOp::Sub), Inst::PushInt(1), Inst::Bin(BinOp::Add),
                Inst::Return,
            ],
            0,
            0,
            vec![8],
            false,
        );
        m.strings = vec![b"A".to_vec()];
        m.statics.push(ilk_degerli(8, (1..=8).collect()));
        let elf = compile(&m);
        assert!(elf.len() < 4096, "the file must not be padded to a page: {} bytes", elf.len());
        assert_eq!(u16_at(&elf, 56), 4, "text + rodata + data + BSS");
        assert_eq!(run(&elf).1, 42, "rodata, data and BSS must all be mapped and readable/writable as needed");
    }

    #[test]
    fn uninitialised_static_layout_unchanged() {
        // Small text, empty rodata → two segments (text, BSS): headers 64 + 2*56 = 0xB0, entry 0x4000B0.
        // The BSS goes on the page after the text, at its file offset within the page; the file is
        // headers + text only (it used to be padded to 0x1000).
        let m = module_of(vec![Inst::AddrStatic(0), Inst::Load(Width::W8), Inst::Return], 0, 0, vec![8], false);
        let elf = compile(&m);
        assert_eq!(u64_at(&elf, 24), 0x4000B0, "text + BSS: the entry must follow two program headers");
        assert_eq!(u16_at(&elf, 56), 2, "text + BSS: e_phnum 2");
        let bss_off = u64_at(&elf, 64 + 56 + 8);
        assert_eq!(u64_at(&elf, 64 + 56 + 16), 0x401000 + bss_off, "BSS must be on the page after the text, congruent to its offset");
        assert_eq!(u64_at(&elf, 64 + 56 + 32), 0, "BSS must take no space in the file");
        assert!(elf.len() < 0x1000 && elf.len() as u64 <= bss_off, "the file must not be padded to a page");
    }

    #[test]
    fn initial_value_is_read_x86() {
        let mut m = single_main(
            vec![Inst::AddrStatic(0), Inst::PushInt(7), Inst::Bin(BinOp::Add), Inst::Load(Width::W8), Inst::Return],
            0,
            0,
        );
        m.statics = vec![ilk_degerli(8, (1..=8).collect())];
        let elf = compile(&m);
        assert_eq!(u64_at(&elf, 24), 0x4000B0, "text + data: two program headers (64 + 2*56 = 0xB0)");
        assert_eq!(run(&elf).1, 8, "load8(t + 7) must read the initial value 8");
    }

    #[test]
    fn initial_value_is_writable_x86() {
        let mut m = single_main(
            vec![
                Inst::AddrStatic(0), Inst::PushInt(9), Inst::Store(Width::W8),
                Inst::AddrStatic(0), Inst::Load(Width::W8), Inst::Return,
            ],
            0,
            0,
        );
        m.statics = vec![ilk_degerli(8, (1..=8).collect())];
        assert_eq!(run(&compile(&m)).1, 9, "an initialised static must be writable");
    }

    #[test]
    fn initial_value_missing_bytes_are_zero_x86() {
        // size 16, init [5] → t[0] = 5, t[15] = 0; exit 5 + 0.
        let mut m = single_main(
            vec![
                Inst::AddrStatic(0), Inst::Load(Width::W8),
                Inst::AddrStatic(0), Inst::PushInt(15), Inst::Bin(BinOp::Add), Inst::Load(Width::W8),
                Inst::Bin(BinOp::Add), Inst::Return,
            ],
            0,
            0,
        );
        m.statics = vec![ilk_degerli(16, vec![5])];
        assert_eq!(run(&compile(&m)).1, 5, "the remaining bytes of the initial value must be zero");
    }

    #[test]
    fn initialised_and_bss_and_argc_x86() {
        // s0 is BSS (8), t initialised (3 → rounded to 8), u initialised; the argc slot is in BSS.
        // s0 = 70; exit = s0 + t[2] + u[0] + argc = 70 + 3 + 4 + 1 = 78.
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(70), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::Load(Width::W64),
            Inst::AddrStatic(1), Inst::PushInt(2), Inst::Bin(BinOp::Add), Inst::Load(Width::W8), Inst::Bin(BinOp::Add),
            Inst::AddrStatic(2), Inst::Load(Width::W8), Inst::Bin(BinOp::Add),
            Inst::Argc, Inst::Bin(BinOp::Add), Inst::Return,
        ];
        let mut m = module_of(body, 0, 0, vec![8], true);
        m.statics.push(ilk_degerli(3, vec![1, 2, 3]));
        m.statics.push(Static { name: "u".into(), size: 8, init: Some(vec![4]) });
        let elf = compile(&m);
        assert_eq!(u16_at(&elf, 56), 3, "text + data + BSS (empty rodata): e_phnum 3");
        assert_eq!(run(&elf).1, 78, "the statics and the argc slot must not overlap");
    }

    #[test]
    fn let_buffer_works() {
        // 7 is written to b+15 and read back; the untouched first 8 bytes are zero.
        let src = "fn main() {\n let x = 3\n let b[16]\n store8(b + 15, 7)\n if load64(b) != 0 { return 1 }\n if x != 3 { return 2 }\n return load8(b + 15)\n}";
        assert_eq!(code_of(src), 7, "buffer read/write must leave the neighbouring local intact");
        // Alignment: the address is a multiple of 8.
        assert_eq!(code_of("fn main() {\n let a = 1\n let b[3]\n return b & 7\n}"), 0, "the buffer address must be 8-aligned");
    }
}
