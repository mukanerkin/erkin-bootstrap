//! Translation from the core IR to x86-64 machine code, and `_start`.
//!
//! Calling convention (Erkin to Erkin): the first six arguments are passed in `rdi rsi rdx rcx r8 r9`, the
//! return value is in `rax`. With seven or more arguments all n are pushed left to right (the register copies
//! stay as dead slots) and the caller pops them with `add rsp, 8*n`; parameter `i >= 6` is at
//! `[rbp + 16 + 8*(n-1-i)]`. At entry the callee pushes its register parameters, so parameter `i < 6` lives at
//! `[rbp - 8*(i+1)]` and local `j` at `[rbp - 8*(min(n, 6) + j + 1)]`. Syscalls use the kernel's convention.

use crate::elf::{layout_data, write_elf_data};
use crate::encode::{Alu, Asm, Cond, Reg, Sse};
use erkin_core::ir::{BinOp, Function, Inst, Module};

/// Argument registers of Erkin calls.
const CALL_REGS: [Reg; 6] = [Reg::Rdi, Reg::Rsi, Reg::Rdx, Reg::Rcx, Reg::R8, Reg::R9];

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

/// A value of the IR stack that has not been written to the machine stack yet.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Opd {
    /// A constant.
    Imm(u64),
    /// A local or parameter slot, `[rbp + disp]`, read when the value is used.
    Mem(i32),
    /// A scratch register of `POOL`.
    Reg(Reg),
}

/// Scratch registers that hold pending values. `rax`, `rcx` and `rdx` are never in the pool: they are the fixed
/// temporaries of one instruction (division, shifts, loads of constants that do not fit an immediate).
const POOL: [Reg; 6] = [Reg::Rsi, Reg::Rdi, Reg::R8, Reg::R9, Reg::R10, Reg::R11];

/// The operand cache (Step 4.6): the top values of the IR stack stay pending as immediates, slot reads or
/// scratch registers and reach the machine stack only when `flush` runs: at every label, jump, call, `raw`,
/// when a compare feeds a branch and when the pool runs out. Everything below the pending values is on the machine
/// stack exactly as the plain push/pop translation would have left it, so every join point sees one layout.
///
/// `alloc` may flush, and a flush may use `rax`: never call `alloc` while `rax` holds a live value.
struct Gen<'a> {
    a: &'a mut Asm,
    pending: Vec<Opd>,
    used: [bool; 6],
}

fn fits_i32(v: u64) -> Option<i32> {
    i32::try_from(v as i64).ok()
}

impl<'a> Gen<'a> {
    fn free(&mut self, r: Reg) {
        if let Some(i) = POOL.iter().position(|p| *p == r) {
            self.used[i] = false;
        }
    }

    fn release(&mut self, o: Opd) {
        if let Opd::Reg(r) = o {
            self.free(r);
        }
    }

    fn alloc(&mut self) -> Reg {
        if self.used.iter().all(|u| *u) {
            self.flush();
        }
        let i = self.used.iter().position(|u| !*u).expect("the register pool is exhausted by the operands of one instruction");
        self.used[i] = true;
        POOL[i]
    }

    /// Writes every pending value to the machine stack, bottom first.
    fn flush(&mut self) {
        for o in std::mem::take(&mut self.pending) {
            match o {
                Opd::Imm(v) => match fits_i32(v) {
                    Some(i) => self.a.push_imm(i),
                    None => {
                        self.a.mov_imm64(Reg::Rax, v);
                        self.a.push(Reg::Rax);
                    }
                },
                Opd::Mem(d) => self.a.push_rbp(d),
                Opd::Reg(r) => {
                    self.a.push(r);
                    self.free(r);
                }
            }
        }
    }

    /// The top value: the newest pending one, else popped from the machine stack into a scratch register.
    fn pop_opd(&mut self) -> Opd {
        if let Some(o) = self.pending.pop() {
            return o;
        }
        let r = self.alloc();
        self.a.pop(r);
        Opd::Reg(r)
    }

    fn load_imm(&mut self, r: Reg, v: u64) {
        if v == 0 {
            self.a.xor_zero(r);
        } else if v <= u32::MAX as u64 {
            self.a.mov_imm32(r, v as u32);
        } else if let Some(i) = fits_i32(v) {
            self.a.mov_imm32_sx(r, i);
        } else {
            self.a.mov_imm64(r, v);
        }
    }

    /// `r = o` (the value stays valid; the caller releases `o`).
    fn load_into(&mut self, r: Reg, o: Opd) {
        match o {
            Opd::Imm(v) => self.load_imm(r, v),
            Opd::Mem(d) => self.a.mov_load_rbp(r, d),
            Opd::Reg(s) => {
                if s != r {
                    self.a.mov_rr(r, s);
                }
            }
        }
    }

    /// The value in a scratch register that the caller owns (and may overwrite).
    fn into_reg(&mut self, o: Opd) -> Reg {
        match o {
            Opd::Reg(r) => r,
            _ => {
                let r = self.alloc();
                self.load_into(r, o);
                r
            }
        }
    }

    /// `dst = dst op src` for the ALU group; releases `src`.
    fn alu_into(&mut self, op: Alu, dst: Reg, src: Opd) {
        match src {
            Opd::Reg(s) => self.a.alu_rr_op(op, dst, s),
            Opd::Imm(v) => match fits_i32(v) {
                Some(i) => self.a.alu_ri(op, dst, i),
                None => {
                    self.a.mov_imm64(Reg::Rcx, v);
                    self.a.alu_rr_op(op, dst, Reg::Rcx);
                }
            },
            Opd::Mem(d) => self.a.alu_rm_rbp(op, dst, d),
        }
        self.release(src);
    }

    /// A store through `slot` (or through a pointer when `None`) must not change what a pending slot read
    /// would later return: write everything out first when a pending read could be affected.
    fn protect(&mut self, slot: Option<i32>) {
        if self.pending.iter().any(|o| matches!(o, Opd::Mem(d) if slot.is_none_or(|s| s == *d))) {
            self.flush();
        }
    }

    fn bin(&mut self, op: BinOp) {
        let b = self.pop_opd();
        let a = self.pop_opd();
        match op {
            BinOp::Add | BinOp::Sub | BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Mul => {
                let commutative = op != BinOp::Sub;
                let (d, other) = match (a, b) {
                    (Opd::Reg(r), _) => (r, b),
                    (_, Opd::Reg(r)) if commutative => (r, a),
                    _ => (self.into_reg(a), b),
                };
                match op {
                    BinOp::Mul => match other {
                        Opd::Reg(s) => {
                            self.a.imul_rr(d, s);
                            self.free(s);
                        }
                        Opd::Imm(v) => match fits_i32(v) {
                            Some(i) => self.a.imul_ri(d, i),
                            None => {
                                self.a.mov_imm64(Reg::Rcx, v);
                                self.a.imul_rr(d, Reg::Rcx);
                            }
                        },
                        Opd::Mem(m) => self.a.imul_rm_rbp(d, m),
                    },
                    _ => {
                        let alu = match op {
                            BinOp::Add => Alu::Add,
                            BinOp::Sub => Alu::Sub,
                            BinOp::And => Alu::And,
                            BinOp::Or => Alu::Or,
                            _ => Alu::Xor,
                        };
                        self.alu_into(alu, d, other);
                    }
                }
                self.pending.push(Opd::Reg(d));
            }
            BinOp::Shl | BinOp::Shr | BinOp::Sar => {
                // x86 masks the count to 6 bits, exactly like the IR's shifts.
                let d = match (a, b) {
                    (_, Opd::Imm(v)) => {
                        let d = self.into_reg(a);
                        let n = (v & 63) as u8;
                        if n != 0 {
                            match op {
                                BinOp::Shl => self.a.shl_imm8(d, n),
                                BinOp::Shr => self.a.shr_imm8(d, n),
                                _ => self.a.sar_imm8(d, n),
                            }
                        }
                        d
                    }
                    _ => {
                        let d = self.into_reg(a);
                        self.load_into(Reg::Rcx, b);
                        self.release(b);
                        match op {
                            BinOp::Shl => self.a.shl_cl(d),
                            BinOp::Shr => self.a.shr_cl(d),
                            _ => self.a.sar_cl(d),
                        }
                        d
                    }
                };
                self.pending.push(Opd::Reg(d));
            }
            BinOp::Eq | BinOp::Ne | BinOp::Ult | BinOp::Ule | BinOp::Ugt | BinOp::Uge | BinOp::Slt | BinOp::Sle => {
                let d = self.into_reg(a);
                self.alu_into(Alu::Cmp, d, b);
                self.a.setcc(cond_of(op));
                self.a.movzx_r32_al(d);
                self.pending.push(Opd::Reg(d));
            }
            BinOp::Udiv | BinOp::Urem | BinOp::Sdiv | BinOp::Srem => {
                let d = match a {
                    Opd::Reg(r) => r,
                    _ => self.alloc(),
                };
                let divisor = match b {
                    Opd::Reg(r) => r,
                    _ => {
                        self.load_into(Reg::Rcx, b);
                        Reg::Rcx
                    }
                };
                self.load_into(Reg::Rax, a);
                if matches!(op, BinOp::Udiv | BinOp::Urem) {
                    self.a.xor_edx_edx();
                    self.a.div(divisor);
                } else {
                    self.a.cqo();
                    self.a.idiv(divisor);
                }
                self.a.mov_rr(d, if matches!(op, BinOp::Urem | BinOp::Srem) { Reg::Rdx } else { Reg::Rax });
                self.release(b);
                self.pending.push(Opd::Reg(d));
            }
            BinOp::Fadd | BinOp::Fsub | BinOp::Fmul | BinOp::Fdiv | BinOp::Flt | BinOp::Fle | BinOp::Feq => {
                let d = self.alloc();
                self.load_into(Reg::Rcx, b);
                self.load_into(Reg::Rax, a);
                self.release(a);
                self.release(b);
                emit_float_bin(self.a, op);
                self.a.mov_rr(d, Reg::Rax);
                self.pending.push(Opd::Reg(d));
            }
        }
    }

    /// A comparison that feeds `JumpIfZero`: `cmp` + the jump taken when the comparison is false.
    /// Returns the jump's disp32 location.
    fn bin_branch(&mut self, op: BinOp) -> usize {
        let b = self.pop_opd();
        let a = self.pop_opd();
        self.flush();
        let lhs = match a {
            Opd::Reg(r) => r,
            _ => {
                self.load_into(Reg::Rax, a);
                Reg::Rax
            }
        };
        self.alu_into(Alu::Cmp, lhs, b);
        self.release(a);
        self.a.jcc_rel32(cond_of(op).invert())
    }

    /// `x = f(x)` on `rax` for the instructions that have no scratch-register form.
    fn via_rax(&mut self, f: impl FnOnce(&mut Asm)) {
        let o = self.pop_opd();
        let d = self.alloc();
        self.load_into(Reg::Rax, o);
        self.release(o);
        f(self.a);
        self.a.mov_rr(d, Reg::Rax);
        self.pending.push(Opd::Reg(d));
    }

    /// Calls with the first `min(args, 6)` arguments in `CALL_REGS`; `target` is the pointer of an indirect call.
    /// Returns after the call; the result is in `rax`.
    fn call_with_args(&mut self, args: usize, indirect: bool, emit_call: impl FnOnce(&mut Asm)) {
        let total = args + indirect as usize;
        let nregs = args.min(6);
        if args <= 6 && self.pending.len() >= total {
            // Everything the call consumes is still pending: move it straight into the argument registers.
            let at = self.pending.len() - total;
            let mut ops: Vec<Opd> = self.pending.split_off(at);
            let target = if indirect { Some(ops.remove(0)) } else { None };
            self.flush();
            let mut moves: Vec<(Reg, Opd)> = ops.iter().enumerate().map(|(i, o)| (CALL_REGS[i], *o)).collect();
            if let Some(t) = target {
                moves.push((Reg::Rax, t));
            }
            self.parallel_moves(moves);
            emit_call(self.a);
            for o in ops.iter().chain(target.iter()) {
                self.release(*o);
            }
        } else if args <= 6 {
            // Part of it is already on the machine stack: write all of it out and pop it into the registers.
            self.flush();
            for r in CALL_REGS[..nregs].iter().rev() {
                self.a.pop(*r);
            }
            if indirect {
                self.a.pop(Reg::Rax);
            }
            emit_call(self.a);
        } else {
            // Seven or more arguments: all of them are pushed, the first six are also copied into registers.
            self.flush();
            for (i, r) in CALL_REGS.iter().enumerate() {
                self.a.mov_load_rsp(*r, 8 * (args - 1 - i) as i32);
            }
            if indirect {
                self.a.mov_load_rsp(Reg::Rax, 8 * args as i32);
            }
            emit_call(self.a);
            self.a.add_rsp(8 * total as i32);
        }
        self.push_rax();
    }

    /// `dst = src` for every pair at once. Register sources may be other pairs' destinations: a move is emitted
    /// only when its destination is no longer read, and a cycle is broken with `xchg`. Loads of immediates and slots
    /// come last (they read no register that a move writes).
    fn parallel_moves(&mut self, moves: Vec<(Reg, Opd)>) {
        let mut regs: Vec<(Reg, Reg)> = Vec::new();
        let mut loads: Vec<(Reg, Opd)> = Vec::new();
        for (d, o) in moves {
            match o {
                Opd::Reg(s) if s == d => {}
                Opd::Reg(s) => regs.push((d, s)),
                _ => loads.push((d, o)),
            }
        }
        while !regs.is_empty() {
            if let Some(k) = (0..regs.len()).find(|&k| !regs.iter().any(|(_, s)| *s == regs[k].0)) {
                let (d, s) = regs.remove(k);
                self.a.mov_rr(d, s);
            } else {
                // Every destination is still read: a cycle. `xchg d, s` puts s's value in d; whoever read d now reads s.
                let (d, s) = regs.remove(0);
                self.a.xchg_rr(d, s);
                for m in regs.iter_mut() {
                    if m.1 == d {
                        m.1 = s;
                    }
                }
                regs.retain(|(d2, s2)| d2 != s2);
            }
        }
        for (d, o) in loads {
            self.load_into(d, o);
        }
    }

    /// A new pending register holding `rax` (the result of a call or a syscall).
    fn push_rax(&mut self) {
        let d = self.alloc();
        self.a.mov_rr(d, Reg::Rax);
        self.pending.push(Opd::Reg(d));
    }
}

fn is_branchable(op: BinOp) -> bool {
    matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Ult | BinOp::Ule | BinOp::Ugt | BinOp::Uge | BinOp::Slt | BinOp::Sle)
}

fn cond_of(op: BinOp) -> Cond {
    match op {
        BinOp::Eq => Cond::E,
        BinOp::Ne => Cond::Ne,
        BinOp::Ult => Cond::B,
        BinOp::Ule => Cond::Be,
        BinOp::Ugt => Cond::A,
        BinOp::Uge => Cond::Ae,
        BinOp::Slt => Cond::L,
        BinOp::Sle => Cond::Le,
        _ => unreachable!("not an integer comparison"),
    }
}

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
    // Register parameters are saved right below `rbp` by `push`, locals follow them.
    let nregs = (f.params as usize).min(6);
    for r in &CALL_REGS[..nregs] {
        a.push(*r);
    }
    let frame = (8 * (nregs as i32 + f.locals as i32) + 15) / 16 * 16 - 8 * nregs as i32;
    if frame > 0 {
        a.sub_rsp(frame);
    }
    let param = |i: u32| if (i as usize) < 6 { -8 * (i as i32 + 1) } else { 16 + 8 * (f.params as i32 - 1 - i as i32) };
    let local = |j: u32| -8 * (nregs as i32 + j as i32 + 1);
    let mut labels: Vec<Option<usize>> = vec![None; f.labels as usize];
    let mut jumps: Vec<(usize, u32)> = Vec::new();
    let mut g = Gen { a, pending: Vec::new(), used: [false; 6] };
    let mut i = 0;
    while i < f.body.len() {
        let inst = &f.body[i];
        i += 1;
        match inst {
            Inst::PushInt(v) => g.pending.push(Opd::Imm(*v)),
            Inst::PushStr(id) => {
                let d = g.alloc();
                let at = g.a.lea_rip(d);
                strs.push((at, *id));
                g.pending.push(Opd::Reg(d));
            }
            Inst::LoadLocal(j) => g.pending.push(Opd::Mem(local(*j))),
            Inst::LoadParam(p) => g.pending.push(Opd::Mem(param(*p))),
            Inst::StoreLocal(_) | Inst::StoreParam(_) => {
                let slot = match inst {
                    Inst::StoreLocal(j) => local(*j),
                    Inst::StoreParam(p) => param(*p),
                    _ => unreachable!(),
                };
                let v = g.pop_opd();
                g.protect(Some(slot));
                match v {
                    Opd::Reg(r) => g.a.mov_store_rbp(slot, r),
                    Opd::Imm(x) => match fits_i32(x) {
                        Some(i) => g.a.mov_store_rbp_imm32(slot, i),
                        None => {
                            g.a.mov_imm64(Reg::Rax, x);
                            g.a.mov_store_rbp(slot, Reg::Rax);
                        }
                    },
                    Opd::Mem(m) => {
                        g.a.mov_load_rbp(Reg::Rax, m);
                        g.a.mov_store_rbp(slot, Reg::Rax);
                    }
                }
                g.release(v);
            }
            Inst::Call { func, args } => {
                g.call_with_args(*args as usize, false, |a| {
                    let at = a.call_rel32();
                    calls.push((at, *func));
                });
            }
            Inst::AddrFunc(func) => {
                let d = g.alloc();
                let at = g.a.lea_rip(d);
                fn_addrs.push((at, *func));
                g.pending.push(Opd::Reg(d));
            }
            Inst::CallIndirect { args } => {
                // p is below the n arguments in the IR; it travels in rax.
                g.call_with_args(*args as usize, true, |a| a.call_r64(Reg::Rax));
            }
            Inst::Syscall { args } => {
                g.flush();
                for r in ARG_REGS[..*args as usize].iter().rev() {
                    g.a.pop(*r);
                }
                g.a.pop(Reg::Rax);
                g.a.syscall();
                g.push_rax();
            }
            Inst::Drop => match g.pending.pop() {
                Some(o) => g.release(o),
                None => g.a.add_rsp(8),
            },
            Inst::Return => {
                if let Some(o) = g.pending.pop() {
                    g.load_into(Reg::Rax, o);
                    g.release(o);
                } else {
                    g.a.pop(Reg::Rax);
                }
                g.a.leave();
                g.a.ret();
            }
            Inst::Bin(op) => {
                if is_branchable(*op) {
                    if let Some(Inst::JumpIfZero(l)) = f.body.get(i) {
                        let at = g.bin_branch(*op);
                        jumps.push((at, *l));
                        i += 1;
                        continue;
                    }
                }
                g.bin(*op);
            }
            Inst::Neg | Inst::Not => {
                let o = g.pop_opd();
                let neg = matches!(inst, Inst::Neg);
                if let Opd::Imm(v) = o {
                    g.pending.push(Opd::Imm(if neg { v.wrapping_neg() } else { !v }));
                } else {
                    let d = g.into_reg(o);
                    if neg {
                        g.a.neg(d);
                    } else {
                        g.a.not(d);
                    }
                    g.pending.push(Opd::Reg(d));
                }
            }
            Inst::Fsqrt => g.via_rax(|a| {
                a.movq_xmm_r64(0, Reg::Rax);
                a.sse_sd(Sse::Sqrt, 0, 0);
                a.movq_r64_xmm(Reg::Rax, 0);
            }),
            Inst::Itof => g.via_rax(|a| {
                a.cvtsi2sd(0, Reg::Rax);
                a.movq_r64_xmm(Reg::Rax, 0);
            }),
            Inst::Ftoi => g.via_rax(|a| {
                a.movq_xmm_r64(0, Reg::Rax);
                a.cvttsd2si(Reg::Rax, 0);
            }),
            Inst::Load(w) => {
                let o = g.pop_opd();
                let d = g.into_reg(o);
                g.a.load_mem(*w, d, d);
                g.pending.push(Opd::Reg(d));
            }
            Inst::Store(w) => {
                let v = g.pop_opd();
                let addr = g.pop_opd();
                g.protect(None);
                let base = match addr {
                    Opd::Reg(r) => r,
                    _ => {
                        g.load_into(Reg::Rax, addr);
                        Reg::Rax
                    }
                };
                let src = match v {
                    Opd::Reg(r) => r,
                    _ => {
                        g.load_into(Reg::Rcx, v);
                        Reg::Rcx
                    }
                };
                g.a.store_mem(*w, base, src);
                g.release(addr);
                g.release(v);
            }
            Inst::AddrLocal(j) => {
                let d = g.alloc();
                g.a.lea_rbp(d, local(*j));
                g.pending.push(Opd::Reg(d));
            }
            Inst::AddrParam(p) => {
                let d = g.alloc();
                g.a.lea_rbp(d, param(*p));
                g.pending.push(Opd::Reg(d));
            }
            Inst::AddrStatic(s) => {
                let d = g.alloc();
                let at = g.a.lea_rip(d);
                bss.push((at, static_offsets[*s]));
                g.pending.push(Opd::Reg(d));
            }
            Inst::Label(l) => {
                g.flush();
                labels[*l as usize] = Some(g.a.code.len());
            }
            Inst::Jump(l) => {
                g.flush();
                let at = g.a.jmp_rel32();
                jumps.push((at, *l));
            }
            Inst::JumpIfZero(l) => {
                let c = g.pop_opd();
                g.flush();
                match c {
                    Opd::Imm(0) => {
                        let at = g.a.jmp_rel32();
                        jumps.push((at, *l));
                    }
                    Opd::Imm(_) => {}
                    Opd::Reg(r) => {
                        g.a.test_rr(r, r);
                        let at = g.a.jcc_rel32(Cond::E);
                        jumps.push((at, *l));
                    }
                    Opd::Mem(m) => {
                        g.a.mov_load_rbp(Reg::Rax, m);
                        g.a.test_rr(Reg::Rax, Reg::Rax);
                        let at = g.a.jcc_rel32(Cond::E);
                        jumps.push((at, *l));
                    }
                }
                g.release(c);
            }
            Inst::Argc => {
                let d = g.alloc();
                load_saved_rsp(g.a, bss, args_slot);
                g.a.mov_load_disp8(Reg::Rax, Reg::Rax, 0);
                g.a.mov_rr(d, Reg::Rax);
                g.pending.push(Opd::Reg(d));
            }
            Inst::Argv => {
                let o = g.pop_opd();
                let d = g.alloc();
                g.load_into(Reg::Rcx, o);
                g.release(o);
                g.a.shl_imm8(Reg::Rcx, 3);
                load_saved_rsp(g.a, bss, args_slot);
                g.a.add_rr(Reg::Rax, Reg::Rcx);
                g.a.mov_load_disp8(Reg::Rax, Reg::Rax, 8);
                g.a.mov_rr(d, Reg::Rax);
                g.pending.push(Opd::Reg(d));
            }
            Inst::Raw(bytes) => {
                g.flush();
                g.a.code.extend_from_slice(bytes);
            }
            Inst::Meta { .. } => unreachable!("Inst::Meta occurs only in contract code; in application code `meta.` is rejected with E0040"),
        }
    }
    let a = g.a;
    // Safety net if the body did not end with Return: return 0.
    if f.body.last() != Some(&Inst::Return) {
        a.xor_zero(Reg::Rax);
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

/// `rax = rax op rcx` for the floating-point operations (the integer ones are emitted by `Gen::bin`).
fn emit_float_bin(a: &mut Asm, op: BinOp) {
    match op {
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
        _ => unreachable!("not a floating-point operation"),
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
