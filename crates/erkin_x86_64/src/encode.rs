//! x86-64 instruction encoder (Intel SDM Volume 2).
//!
//! Each method emits a single instruction. The REX prefix has the form `0100WRXB`: `W` is the
//! 64-bit operand size, `R` is the fourth bit of the ModRM.reg field, `B` the fourth bit of
//! the ModRM.rm field (or of the register inside the opcode).

/// General-purpose registers, in hardware number order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reg {
    Rax,
    Rcx,
    Rdx,
    Rbx,
    Rsp,
    Rbp,
    Rsi,
    Rdi,
    R8,
    R9,
    R10,
    R11,
}

impl Reg {
    /// Hardware number (0..=11).
    fn num(self) -> u8 {
        self as u8
    }

    /// The low 3 bits of the number (they go into the ModRM field).
    fn low(self) -> u8 {
        self.num() & 7
    }

    /// The fourth bit: r8..r11 need REX.R / REX.B.
    fn ext(self) -> bool {
        self.num() >= 8
    }
}

/// Operand width: the single definition lives in the core IR.
pub use erkin_core::ir::Width;

/// `setcc` conditions (low byte: 0F 90+cc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond {
    E,
    Ne,
    B,
    Be,
    A,
    Ae,
    L,
    Le,
    Ge,
    G,
    /// Parity clear (PF = 0): "ordered" after `ucomisd`.
    Np,
}

impl Cond {
    /// The condition code (the low nibble of `0F 90+cc` / `0F 80+cc`).
    fn cc(self) -> u8 {
        match self {
            Cond::E => 0x4,
            Cond::Ne => 0x5,
            Cond::B => 0x2,
            Cond::Be => 0x6,
            Cond::A => 0x7,
            Cond::Ae => 0x3,
            Cond::L => 0xC,
            Cond::Le => 0xE,
            Cond::Ge => 0xD,
            Cond::G => 0xF,
            Cond::Np => 0xB,
        }
    }

    /// The opposite condition (the branch taken when a comparison is false).
    pub fn invert(self) -> Cond {
        match self {
            Cond::E => Cond::Ne,
            Cond::Ne => Cond::E,
            Cond::B => Cond::Ae,
            Cond::Ae => Cond::B,
            Cond::Be => Cond::A,
            Cond::A => Cond::Be,
            Cond::L => Cond::Ge,
            Cond::Ge => Cond::L,
            Cond::Le => Cond::G,
            Cond::G => Cond::Le,
            Cond::Np => unreachable!("the parity condition is never inverted: floating comparisons are not fused"),
        }
    }
}

/// The ALU group sharing the `/n` opcode extension (`83 /n ib`, `81 /n id`) and the opcode
/// pair `n*8+1` (r/m, r) / `n*8+3` (r, r/m).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alu {
    Add = 0,
    Or = 1,
    And = 4,
    Sub = 5,
    Xor = 6,
    Cmp = 7,
}

/// Scalar double-precision SSE2 operations (`F2 0F op /r`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sse {
    Add,
    Sub,
    Mul,
    Div,
    Sqrt,
}

/// Instruction emitter: bytes accumulate in `code`.
#[derive(Default)]
pub struct Asm {
    pub code: Vec<u8>,
}

impl Asm {
    pub fn new() -> Asm {
        Asm { code: Vec::new() }
    }

    /// Emits the REX.W prefix (+ R, B if needed).
    fn rex_w(&mut self, r: bool, b: bool) {
        self.code.push(0x48 | ((r as u8) << 2) | (b as u8));
    }

    fn imm32(&mut self, v: i32) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    /// `mov r64, imm64`: REX.W B8+rd io.
    pub fn mov_imm64(&mut self, dst: Reg, v: u64) {
        self.rex_w(false, dst.ext());
        self.code.push(0xB8 + dst.low());
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    /// `mov dst, src`: REX.W 89 /r (destination rm, source reg).
    pub fn mov_rr(&mut self, dst: Reg, src: Reg) {
        self.rex_w(src.ext(), dst.ext());
        self.code.push(0x89);
        self.code.push(0xC0 | (src.low() << 3) | dst.low());
    }

    /// `xchg a, b`: REX.W 87 /r.
    pub fn xchg_rr(&mut self, a: Reg, b: Reg) {
        self.rex_w(b.ext(), a.ext());
        self.code.push(0x87);
        self.code.push(0xC0 | (b.low() << 3) | a.low());
    }

    /// `push r64`: 50+rd (REX.B first for r8..r11).
    pub fn push(&mut self, r: Reg) {
        if r.ext() {
            self.code.push(0x41);
        }
        self.code.push(0x50 + r.low());
    }

    /// `pop r64`: 58+rd (REX.B first for r8..r11).
    pub fn pop(&mut self, r: Reg) {
        if r.ext() {
            self.code.push(0x41);
        }
        self.code.push(0x58 + r.low());
    }

    /// ModRM + displacement for `[rbp+d]` with the given reg field: mod=01 (disp8) when `d`
    /// fits in a signed byte, otherwise mod=10 (disp32). rm = 101 (rbp).
    fn modrm_rbp(&mut self, reg: u8, d: i32) {
        if let Ok(d8) = i8::try_from(d) {
            self.code.push(0x40 | (reg << 3) | 0b101);
            self.code.push(d8 as u8);
        } else {
            self.code.push(0x80 | (reg << 3) | 0b101);
            self.imm32(d);
        }
    }

    /// `mov dst, [rbp+d]`: REX.W 8B /r, rm=101 (shortest displacement).
    pub fn mov_load_rbp(&mut self, dst: Reg, d: i32) {
        self.rex_w(dst.ext(), false);
        self.code.push(0x8B);
        self.modrm_rbp(dst.low(), d);
    }

    /// `mov [rbp+d], src`: REX.W 89 /r, rm=101 (shortest displacement).
    pub fn mov_store_rbp(&mut self, d: i32, src: Reg) {
        self.rex_w(src.ext(), false);
        self.code.push(0x89);
        self.modrm_rbp(src.low(), d);
    }

    /// `mov qword [rbp+d], imm32` (sign-extended): REX.W C7 /0 id.
    pub fn mov_store_rbp_imm32(&mut self, d: i32, v: i32) {
        self.rex_w(false, false);
        self.code.push(0xC7);
        self.modrm_rbp(0, d);
        self.imm32(v);
    }

    /// `mov r32, imm32` (zero-extends into the 64-bit register): [REX.B] B8+rd id.
    pub fn mov_imm32(&mut self, dst: Reg, v: u32) {
        if dst.ext() {
            self.code.push(0x41);
        }
        self.code.push(0xB8 + dst.low());
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    /// `mov r64, simm32` (sign-extended): REX.W C7 /0 id.
    pub fn mov_imm32_sx(&mut self, dst: Reg, v: i32) {
        self.rex_w(false, dst.ext());
        self.code.push(0xC7);
        self.code.push(0xC0 | dst.low());
        self.imm32(v);
    }

    /// `xor r32, r32` (zeroes the register): [REX.R+B] 31 /r.
    pub fn xor_zero(&mut self, r: Reg) {
        if r.ext() {
            self.code.push(0x45);
        }
        self.code.push(0x31);
        self.code.push(0xC0 | (r.low() << 3) | r.low());
    }

    /// `op r64, imm`: REX.W 83 /n ib when the immediate fits in a signed byte, else 81 /n id.
    pub fn alu_ri(&mut self, op: Alu, dst: Reg, v: i32) {
        self.rex_w(false, dst.ext());
        if let Ok(v8) = i8::try_from(v) {
            self.code.push(0x83);
            self.code.push(0xC0 | ((op as u8) << 3) | dst.low());
            self.code.push(v8 as u8);
        } else {
            self.code.push(0x81);
            self.code.push(0xC0 | ((op as u8) << 3) | dst.low());
            self.imm32(v);
        }
    }

    /// `op r64, [rbp+d]`: REX.W (n*8+3) /r.
    pub fn alu_rm_rbp(&mut self, op: Alu, dst: Reg, d: i32) {
        self.rex_w(dst.ext(), false);
        self.code.push((op as u8) * 8 + 3);
        self.modrm_rbp(dst.low(), d);
    }

    /// `push imm`: 6A ib (sign-extended byte) or 68 id (sign-extended dword).
    pub fn push_imm(&mut self, v: i32) {
        if let Ok(v8) = i8::try_from(v) {
            self.code.extend_from_slice(&[0x6A, v8 as u8]);
        } else {
            self.code.push(0x68);
            self.imm32(v);
        }
    }

    /// `push qword [rbp+d]`: FF /6.
    pub fn push_rbp(&mut self, d: i32) {
        self.code.push(0xFF);
        self.modrm_rbp(6, d);
    }

    /// `imul dst, dst, imm`: REX.W 6B /r ib (imm8) or 69 /r id.
    pub fn imul_ri(&mut self, dst: Reg, v: i32) {
        self.rex_w(dst.ext(), dst.ext());
        let modrm = 0xC0 | (dst.low() << 3) | dst.low();
        if let Ok(v8) = i8::try_from(v) {
            self.code.extend_from_slice(&[0x6B, modrm, v8 as u8]);
        } else {
            self.code.extend_from_slice(&[0x69, modrm]);
            self.imm32(v);
        }
    }

    /// `imul dst, [rbp+d]`: REX.W 0F AF /r.
    pub fn imul_rm_rbp(&mut self, dst: Reg, d: i32) {
        self.rex_w(dst.ext(), false);
        self.code.extend_from_slice(&[0x0F, 0xAF]);
        self.modrm_rbp(dst.low(), d);
    }

    /// `shr r, imm8`: REX.W C1 /5 ib.
    pub fn shr_imm8(&mut self, r: Reg, n: u8) {
        self.unary(0xC1, 5, r);
        self.code.push(n);
    }

    /// `sar r, imm8`: REX.W C1 /7 ib.
    pub fn sar_imm8(&mut self, r: Reg, n: u8) {
        self.unary(0xC1, 7, r);
        self.code.push(n);
    }

    /// `movzx r32, al`: [REX.R] 0F B6 /r (reg = destination, rm = al).
    pub fn movzx_r32_al(&mut self, dst: Reg) {
        if dst.ext() {
            self.code.push(0x44);
        }
        self.code.extend_from_slice(&[0x0F, 0xB6, 0xC0 | (dst.low() << 3)]);
    }

    /// `add rsp, n`: REX.W 83 /0 ib when it fits in a signed byte, else 81 /0 id.
    pub fn add_rsp(&mut self, n: i32) {
        self.alu_ri(Alu::Add, Reg::Rsp, n);
    }

    /// `sub rsp, n`: REX.W 83 /5 ib when it fits in a signed byte, else 81 /5 id.
    pub fn sub_rsp(&mut self, n: i32) {
        self.alu_ri(Alu::Sub, Reg::Rsp, n);
    }

    /// `jcc rel32`: 0F 80+cc cd. Returns the offset of the disp32 field.
    pub fn jcc_rel32(&mut self, c: Cond) -> usize {
        self.code.extend_from_slice(&[0x0F, 0x80 + c.cc()]);
        let at = self.code.len();
        self.imm32(0);
        at
    }

    /// `dst = [base]` zero-extended according to the width (mod=00; the base must not be
    /// `rsp`/`rbp`/`r12`/`r13`, which need a SIB byte or a displacement).
    /// W8/W16: [REX] 0F B6/B7 /r; W32: [REX] 8B /r (the upper half is zeroed); W64: REX.W 8B /r.
    pub fn load_mem(&mut self, w: Width, dst: Reg, base: Reg) {
        assert!(base.low() != 4 && base.low() != 5, "a base register that needs a SIB/disp is not supported");
        let modrm = (dst.low() << 3) | base.low();
        if w == Width::W64 {
            self.rex_w(dst.ext(), base.ext());
        } else if dst.ext() || base.ext() {
            self.code.push(0x40 | ((dst.ext() as u8) << 2) | (base.ext() as u8));
        }
        match w {
            Width::W8 => self.code.extend_from_slice(&[0x0F, 0xB6]),
            Width::W16 => self.code.extend_from_slice(&[0x0F, 0xB7]),
            Width::W32 | Width::W64 => self.code.push(0x8B),
        }
        self.code.push(modrm);
    }

    /// `[base] = src` (the low `w` bits; mod=00, same base restriction as `load_mem`).
    /// 88 /r · 66 89 /r · 89 /r · REX.W 89 /r. A byte store of `sil`/`dil` needs an empty REX (40).
    pub fn store_mem(&mut self, w: Width, base: Reg, src: Reg) {
        assert!(base.low() != 4 && base.low() != 5, "a base register that needs a SIB/disp is not supported");
        if w == Width::W16 {
            self.code.push(0x66);
        }
        if w == Width::W64 {
            self.rex_w(src.ext(), base.ext());
        } else if src.ext() || base.ext() || (w == Width::W8 && src.num() >= 4) {
            self.code.push(0x40 | ((src.ext() as u8) << 2) | (base.ext() as u8));
        }
        self.code.push(if w == Width::W8 { 0x88 } else { 0x89 });
        self.code.push((src.low() << 3) | base.low());
    }

    /// `lea dst, [rip+d32]`: REX.W 8D /r, mod=00 rm=101. disp32 is written as zero;
    /// returns the field's offset in `code` (patched later).
    pub fn lea_rip(&mut self, dst: Reg) -> usize {
        self.rex_w(dst.ext(), false);
        self.code.push(0x8D);
        self.code.push((dst.low() << 3) | 0b101);
        let at = self.code.len();
        self.imm32(0);
        at
    }

    /// `call rel32`: E8 cd. Returns the offset of the disp32 field.
    pub fn call_rel32(&mut self) -> usize {
        self.code.push(0xE8);
        let at = self.code.len();
        self.imm32(0);
        at
    }

    /// `call r64`: FF /2 (REX.B first for r8..r11).
    pub fn call_r64(&mut self, r: Reg) {
        if r.ext() {
            self.code.push(0x41);
        }
        self.code.push(0xFF);
        self.code.push(0xC0 | (2 << 3) | r.low());
    }

    /// `mov dst, [rsp+d32]`: REX.W 8B /r, mod=10 rm=100 with the SIB byte 24 (rsp as the base).
    pub fn mov_load_rsp(&mut self, dst: Reg, d: i32) {
        self.rex_w(dst.ext(), false);
        self.code.push(0x8B);
        self.code.push(0x80 | (dst.low() << 3) | 0b100);
        self.code.push(0x24);
        self.imm32(d);
    }

    /// `sub rsp, imm32`: REX.W 81 /5 id.
    pub fn sub_rsp_imm32(&mut self, n: i32) {
        self.rex_w(false, false);
        self.code.push(0x81);
        self.code.push(0xC0 | (5 << 3) | Reg::Rsp.low());
        self.imm32(n);
    }

    /// `add rsp, imm32`: REX.W 81 /0 id.
    pub fn add_rsp_imm32(&mut self, n: i32) {
        self.rex_w(false, false);
        self.code.push(0x81);
        self.code.push(0xC0 | Reg::Rsp.low());
        self.imm32(n);
    }

    /// `leave`: C9.
    pub fn leave(&mut self) {
        self.code.push(0xC9);
    }

    /// `ret`: C3.
    pub fn ret(&mut self) {
        self.code.push(0xC3);
    }

    /// `syscall`: 0F 05.
    pub fn syscall(&mut self) {
        self.code.extend_from_slice(&[0x0F, 0x05]);
    }


    /// ALU instruction of the form `op r/m64, r64`: REX.W op /r (destination rm, source reg).
    fn alu_rr(&mut self, op: u8, dst: Reg, src: Reg) {
        self.rex_w(src.ext(), dst.ext());
        self.code.push(op);
        self.code.push(0xC0 | (src.low() << 3) | dst.low());
    }

    /// `op dst, src` for the ALU group: REX.W (n*8+1) /r.
    pub fn alu_rr_op(&mut self, op: Alu, dst: Reg, src: Reg) {
        self.alu_rr((op as u8) * 8 + 1, dst, src);
    }

    /// `add dst, src`: REX.W 01 /r.
    pub fn add_rr(&mut self, dst: Reg, src: Reg) {
        self.alu_rr(0x01, dst, src);
    }

    /// `sub dst, src`: REX.W 29 /r.
    pub fn sub_rr(&mut self, dst: Reg, src: Reg) {
        self.alu_rr(0x29, dst, src);
    }

    /// `and dst, src`: REX.W 21 /r.
    pub fn and_rr(&mut self, dst: Reg, src: Reg) {
        self.alu_rr(0x21, dst, src);
    }

    /// `or dst, src`: REX.W 09 /r.
    pub fn or_rr(&mut self, dst: Reg, src: Reg) {
        self.alu_rr(0x09, dst, src);
    }

    /// `xor dst, src`: REX.W 31 /r.
    pub fn xor_rr(&mut self, dst: Reg, src: Reg) {
        self.alu_rr(0x31, dst, src);
    }

    /// `cmp a, b`: REX.W 39 /r (a rm, b reg); flags according to a − b.
    pub fn cmp_rr(&mut self, a: Reg, b: Reg) {
        self.alu_rr(0x39, a, b);
    }

    /// `test a, b`: REX.W 85 /r.
    pub fn test_rr(&mut self, a: Reg, b: Reg) {
        self.alu_rr(0x85, a, b);
    }

    /// `imul dst, src`: REX.W 0F AF /r (destination reg, source rm).
    pub fn imul_rr(&mut self, dst: Reg, src: Reg) {
        self.rex_w(dst.ext(), src.ext());
        self.code.extend_from_slice(&[0x0F, 0xAF]);
        self.code.push(0xC0 | (dst.low() << 3) | src.low());
    }

    /// REX.W opcode /ext (a single register operand, in the rm field).
    fn unary(&mut self, op: u8, ext: u8, r: Reg) {
        self.rex_w(false, r.ext());
        self.code.push(op);
        self.code.push(0xC0 | (ext << 3) | r.low());
    }

    /// `shl r, cl`: REX.W D3 /4.
    pub fn shl_cl(&mut self, r: Reg) {
        self.unary(0xD3, 4, r);
    }

    /// `shr r, cl`: REX.W D3 /5.
    pub fn shr_cl(&mut self, r: Reg) {
        self.unary(0xD3, 5, r);
    }

    /// `sar r, cl`: REX.W D3 /7.
    pub fn sar_cl(&mut self, r: Reg) {
        self.unary(0xD3, 7, r);
    }

    /// `shl r, imm8`: REX.W C1 /4 ib.
    pub fn shl_imm8(&mut self, r: Reg, n: u8) {
        self.unary(0xC1, 4, r);
        self.code.push(n);
    }

    /// `neg r`: REX.W F7 /3.
    pub fn neg(&mut self, r: Reg) {
        self.unary(0xF7, 3, r);
    }

    /// `not r`: REX.W F7 /2.
    pub fn not(&mut self, r: Reg) {
        self.unary(0xF7, 2, r);
    }

    /// `div r`: REX.W F7 /6 (rdx:rax / r, unsigned).
    pub fn div(&mut self, r: Reg) {
        self.unary(0xF7, 6, r);
    }

    /// `idiv r`: REX.W F7 /7 (rdx:rax / r, signed).
    pub fn idiv(&mut self, r: Reg) {
        self.unary(0xF7, 7, r);
    }

    /// `setCC al`: 0F 90+cc /0, rm = al.
    pub fn setcc(&mut self, c: Cond) {
        self.code.extend_from_slice(&[0x0F, 0x90 + c.cc(), 0xC0]);
    }

    /// `setCC cl`: 0F 90+cc /0, rm = cl (ModRM C1).
    pub fn setcc_cl(&mut self, c: Cond) {
        self.setcc(c);
        let n = self.code.len();
        self.code[n - 1] = 0xC1;
    }

    /// `and al, cl`: 20 /r (AND r/m8, r8), reg = cl, rm = al.
    pub fn and_al_cl(&mut self) {
        self.code.extend_from_slice(&[0x20, 0xC8]);
    }

    /// `movq xmm, r64`: 66 REX.W 0F 6E /r (reg = xmm0..7, rm = the general register).
    pub fn movq_xmm_r64(&mut self, x: u8, r: Reg) {
        self.code.push(0x66);
        self.rex_w(false, r.ext());
        self.code.extend_from_slice(&[0x0F, 0x6E, 0xC0 | (x << 3) | r.low()]);
    }

    /// `movq r64, xmm`: 66 REX.W 0F 7E /r (reg = xmm0..7, rm = the general register).
    pub fn movq_r64_xmm(&mut self, r: Reg, x: u8) {
        self.code.push(0x66);
        self.rex_w(false, r.ext());
        self.code.extend_from_slice(&[0x0F, 0x7E, 0xC0 | (x << 3) | r.low()]);
    }

    /// `addsd/subsd/mulsd/divsd/sqrtsd dst, src` (xmm0..7): F2 0F 58/5C/59/5E/51 /r.
    pub fn sse_sd(&mut self, op: Sse, dst: u8, src: u8) {
        let opc = match op {
            Sse::Add => 0x58,
            Sse::Sub => 0x5C,
            Sse::Mul => 0x59,
            Sse::Div => 0x5E,
            Sse::Sqrt => 0x51,
        };
        self.code.extend_from_slice(&[0xF2, 0x0F, opc, 0xC0 | (dst << 3) | src]);
    }

    /// `ucomisd a, b` (xmm0..7): 66 0F 2E /r.
    pub fn ucomisd(&mut self, a: u8, b: u8) {
        self.code.extend_from_slice(&[0x66, 0x0F, 0x2E, 0xC0 | (a << 3) | b]);
    }

    /// `cvtsi2sd xmm, r64`: F2 REX.W 0F 2A /r.
    pub fn cvtsi2sd(&mut self, x: u8, r: Reg) {
        self.code.push(0xF2);
        self.rex_w(false, r.ext());
        self.code.extend_from_slice(&[0x0F, 0x2A, 0xC0 | (x << 3) | r.low()]);
    }

    /// `cvttsd2si r64, xmm`: F2 REX.W 0F 2C /r (reg = the general register).
    pub fn cvttsd2si(&mut self, r: Reg, x: u8) {
        self.code.push(0xF2);
        self.rex_w(r.ext(), false);
        self.code.extend_from_slice(&[0x0F, 0x2C, 0xC0 | (r.low() << 3) | x]);
    }

    /// `movzx eax, al`: 0F B6 /r (a 32-bit write zeroes the upper half of rax).
    pub fn movzx_eax_al(&mut self) {
        self.code.extend_from_slice(&[0x0F, 0xB6, 0xC0]);
    }

    /// `xor edx, edx`: 31 /r.
    pub fn xor_edx_edx(&mut self) {
        self.code.extend_from_slice(&[0x31, 0xD2]);
    }

    /// `cqo`: REX.W 99 (sign-extends rax into rdx:rax).
    pub fn cqo(&mut self) {
        self.code.extend_from_slice(&[0x48, 0x99]);
    }

    /// `jmp rel32`: E9 cd. Returns the offset of the disp32 field.
    pub fn jmp_rel32(&mut self) -> usize {
        self.code.push(0xE9);
        let at = self.code.len();
        self.imm32(0);
        at
    }

    /// `jz rel32`: 0F 84 cd. Returns the offset of the disp32 field.
    pub fn jz_rel32(&mut self) -> usize {
        self.code.extend_from_slice(&[0x0F, 0x84]);
        let at = self.code.len();
        self.imm32(0);
        at
    }

    /// `rax = [rax]`, zero-extended according to the width.
    /// W8/W16: REX.W 0F B6/B7 /r; W32: 8B /r (upper half zeroed); W64: REX.W 8B /r.
    pub fn load_rax(&mut self, w: Width) {
        match w {
            Width::W8 => self.code.extend_from_slice(&[0x48, 0x0F, 0xB6, 0x00]),
            Width::W16 => self.code.extend_from_slice(&[0x48, 0x0F, 0xB7, 0x00]),
            Width::W32 => self.code.extend_from_slice(&[0x8B, 0x00]),
            Width::W64 => self.code.extend_from_slice(&[0x48, 0x8B, 0x00]),
        }
    }

    /// `[rax] = rcx` (the low `w` bits): 88 /r · 66 89 /r · 89 /r · REX.W 89 /r.
    pub fn store_rax_rcx(&mut self, w: Width) {
        match w {
            Width::W8 => self.code.extend_from_slice(&[0x88, 0x08]),
            Width::W16 => self.code.extend_from_slice(&[0x66, 0x89, 0x08]),
            Width::W32 => self.code.extend_from_slice(&[0x89, 0x08]),
            Width::W64 => self.code.extend_from_slice(&[0x48, 0x89, 0x08]),
        }
    }

    /// `lea dst, [rbp+d]`: REX.W 8D /r, rm=101 (shortest displacement).
    pub fn lea_rbp(&mut self, dst: Reg, d: i32) {
        self.rex_w(dst.ext(), false);
        self.code.push(0x8D);
        self.modrm_rbp(dst.low(), d);
    }

    /// `mov dst, [base+d8]`: REX.W 8B /r, mod=01. `rsp`/`r12` cannot be the base (they need a SIB).
    pub fn mov_load_disp8(&mut self, dst: Reg, base: Reg, d: i8) {
        assert!(base.low() != 4, "a base register that needs a SIB is not supported");
        self.rex_w(dst.ext(), base.ext());
        self.code.push(0x8B);
        self.code.push(0x40 | (dst.low() << 3) | base.low());
        self.code.push(d as u8);
    }

    /// `mov [base], src`: REX.W 89 /r, mod=00. `rsp`/`rbp`/`r12`/`r13` cannot be the base.
    pub fn mov_store_mem(&mut self, base: Reg, src: Reg) {
        assert!(base.low() != 4 && base.low() != 5, "a base register that needs a SIB/disp is not supported");
        self.rex_w(src.ext(), base.ext());
        self.code.push(0x89);
        self.code.push((src.low() << 3) | base.low());
    }

    /// Patches the disp32 field at `at` relative to the location `target`:
    /// disp = target − (at + 4).
    pub fn patch_rel32(&mut self, at: usize, target: usize) {
        let disp = (target as i64 - (at as i64 + 4)) as i32;
        self.code[at..at + 4].copy_from_slice(&disp.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The expected bytes are derived by hand from the Intel SDM; they are not copied from
    // the encoder's output. REX = 0100WRXB, ModRM = mod(2) reg(3) rm(3).

    #[test]
    fn mov_imm64_rax() {
        // REX.W (48) + B8+rd, then the 8-byte little-endian immediate.
        let mut a = Asm::new();
        a.mov_imm64(Reg::Rax, 0x1122334455667788);
        assert_eq!(a.code, [0x48, 0xB8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11], "wrong bytes for mov rax, imm64");
    }

    #[test]
    fn mov_imm64_r8_rex_b() {
        // r8 needs REX.B: 0100 1001 = 49; opcode B8 + (8 & 7) = B8.
        let mut a = Asm::new();
        a.mov_imm64(Reg::R8, 1);
        assert_eq!(a.code, [0x49, 0xB8, 1, 0, 0, 0, 0, 0, 0, 0], "wrong bytes for mov r8, imm64");
    }

    #[test]
    fn mov_imm64_rdi_opcode_offset() {
        // rdi = 7 → opcode B8+7 = BF.
        let mut a = Asm::new();
        a.mov_imm64(Reg::Rdi, 0x3C);
        assert_eq!(a.code, [0x48, 0xBF, 0x3C, 0, 0, 0, 0, 0, 0, 0], "wrong bytes for mov rdi, imm64");
    }

    #[test]
    fn mov_rr_rdi_rax() {
        // 89 /r: source in the reg field (rax=0), destination in the rm field (rdi=7) → 11 000 111 = C7.
        let mut a = Asm::new();
        a.mov_rr(Reg::Rdi, Reg::Rax);
        assert_eq!(a.code, [0x48, 0x89, 0xC7], "wrong bytes for mov rdi, rax");
    }

    #[test]
    fn mov_rr_rbp_rsp() {
        // reg = rsp (4), rm = rbp (5) → 11 100 101 = E5.
        let mut a = Asm::new();
        a.mov_rr(Reg::Rbp, Reg::Rsp);
        assert_eq!(a.code, [0x48, 0x89, 0xE5], "wrong bytes for mov rbp, rsp");
    }

    #[test]
    fn mov_rr_r10_rax_rex_b() {
        // destination r10 in the rm field → REX.B: 0100 1001 = 49; ModRM 11 000 010 = C2.
        let mut a = Asm::new();
        a.mov_rr(Reg::R10, Reg::Rax);
        assert_eq!(a.code, [0x49, 0x89, 0xC2], "wrong bytes for mov r10, rax");
    }

    #[test]
    fn mov_rr_rdi_r10_rex_r() {
        // source r10 in the reg field → REX.R: 0100 1100 = 4C; ModRM 11 010 111 = D7.
        let mut a = Asm::new();
        a.mov_rr(Reg::Rdi, Reg::R10);
        assert_eq!(a.code, [0x4C, 0x89, 0xD7], "wrong bytes for mov rdi, r10");
    }

    #[test]
    fn push_rax_rbp() {
        let mut a = Asm::new();
        a.push(Reg::Rax);
        a.push(Reg::Rbp);
        assert_eq!(a.code, [0x50, 0x55], "wrong bytes for push rax / push rbp");
    }

    #[test]
    fn push_r8_rex_b() {
        let mut a = Asm::new();
        a.push(Reg::R8);
        assert_eq!(a.code, [0x41, 0x50], "wrong bytes for push r8");
    }

    #[test]
    fn pop_rdi() {
        let mut a = Asm::new();
        a.pop(Reg::Rdi);
        assert_eq!(a.code, [0x5F], "wrong byte for pop rdi");
    }

    #[test]
    fn pop_r10_rex_b() {
        let mut a = Asm::new();
        a.pop(Reg::R10);
        assert_eq!(a.code, [0x41, 0x5A], "wrong bytes for pop r10");
    }

    #[test]
    fn mov_load_rbp_rax() {
        // 8B /r, mod=01 reg=rax(0) rm=rbp(5) → 01 000 101 = 45, then disp8 (Step 4.6: the shortest displacement).
        let mut a = Asm::new();
        a.mov_load_rbp(Reg::Rax, 16);
        assert_eq!(a.code, [0x48, 0x8B, 0x45, 16], "wrong bytes for mov rax, [rbp+16]");
    }

    #[test]
    fn mov_load_rbp_negative_disp() {
        // -8 → F8 (disp8); -200 does not fit in 8 bits → mod=10, disp32 38 FF FF FF (two's complement, little-endian).
        let mut a = Asm::new();
        a.mov_load_rbp(Reg::Rax, -8);
        assert_eq!(a.code, [0x48, 0x8B, 0x45, 0xF8], "wrong bytes for mov rax, [rbp-8]");
        let mut a = Asm::new();
        a.mov_load_rbp(Reg::Rax, -200);
        assert_eq!(a.code, [0x48, 0x8B, 0x85, 0x38, 0xFF, 0xFF, 0xFF], "wrong bytes for mov rax, [rbp-200]");
    }

    #[test]
    fn mov_store_rbp_rax() {
        let mut a = Asm::new();
        a.mov_store_rbp(-8, Reg::Rax);
        assert_eq!(a.code, [0x48, 0x89, 0x45, 0xF8], "wrong bytes for mov [rbp-8], rax");
    }

    #[test]
    fn lea_rip_rax_returns_offset() {
        // 8D /r, mod=00 reg=rax(0) rm=101 (RIP relative) → 05; disp32 zero, offset 3.
        let mut a = Asm::new();
        let off = a.lea_rip(Reg::Rax);
        assert_eq!(a.code, [0x48, 0x8D, 0x05, 0, 0, 0, 0], "wrong bytes for lea rax, [rip+0]");
        assert_eq!(off, 3, "the offset of the disp32 field must be 3");
    }

    #[test]
    fn call_rel32_returns_offset() {
        let mut a = Asm::new();
        a.push(Reg::Rax); // shift by 1 byte
        let off = a.call_rel32();
        assert_eq!(a.code, [0x50, 0xE8, 0, 0, 0, 0], "wrong bytes for call rel32");
        assert_eq!(off, 2, "the offset of the disp32 field must be 2");
    }

    #[test]
    fn encode_sse2() {
        // Intel SDM vol. 2. MOVQ xmm, r/m64 = 66 REX.W 0F 6E /r (reg = xmm, rm = gpr); MOVQ r/m64, xmm = 66 REX.W 0F 7E /r.
        // movq xmm0, rax: ModRM 11 000 000 = C0. movq xmm1, rcx: 11 001 001 = C9. r9 needs REX.B: 49.
        let enc = |f: &dyn Fn(&mut Asm)| {
            let mut a = Asm::new();
            f(&mut a);
            a.code
        };
        assert_eq!(enc(&|a| a.movq_xmm_r64(0, Reg::Rax)), [0x66, 0x48, 0x0F, 0x6E, 0xC0], "movq xmm0, rax");
        assert_eq!(enc(&|a| a.movq_xmm_r64(1, Reg::Rcx)), [0x66, 0x48, 0x0F, 0x6E, 0xC9], "movq xmm1, rcx");
        assert_eq!(enc(&|a| a.movq_xmm_r64(1, Reg::R9)), [0x66, 0x49, 0x0F, 0x6E, 0xC9], "movq xmm1, r9");
        // movq rax, xmm0: 11 000 000 = C0. movq rcx, xmm1: reg = xmm1 (001), rm = rcx (001) = C9. movq r9, xmm0: rm = r9 low bits 001 = C1, REX.B.
        assert_eq!(enc(&|a| a.movq_r64_xmm(Reg::Rax, 0)), [0x66, 0x48, 0x0F, 0x7E, 0xC0], "movq rax, xmm0");
        assert_eq!(enc(&|a| a.movq_r64_xmm(Reg::Rcx, 1)), [0x66, 0x48, 0x0F, 0x7E, 0xC9], "movq rcx, xmm1");
        assert_eq!(enc(&|a| a.movq_r64_xmm(Reg::R9, 0)), [0x66, 0x49, 0x0F, 0x7E, 0xC1], "movq r9, xmm0");
        // ADDSD F2 0F 58, SUBSD 5C, MULSD 59, DIVSD 5E, SQRTSD 51, all /r (reg = destination xmm, rm = source xmm).
        // xmm0, xmm1: 11 000 001 = C1. xmm1, xmm0: 11 001 000 = C8. sqrtsd xmm0, xmm0: C0.
        assert_eq!(enc(&|a| a.sse_sd(Sse::Add, 0, 1)), [0xF2, 0x0F, 0x58, 0xC1], "addsd xmm0, xmm1");
        assert_eq!(enc(&|a| a.sse_sd(Sse::Sub, 0, 1)), [0xF2, 0x0F, 0x5C, 0xC1], "subsd xmm0, xmm1");
        assert_eq!(enc(&|a| a.sse_sd(Sse::Mul, 0, 1)), [0xF2, 0x0F, 0x59, 0xC1], "mulsd xmm0, xmm1");
        assert_eq!(enc(&|a| a.sse_sd(Sse::Div, 0, 1)), [0xF2, 0x0F, 0x5E, 0xC1], "divsd xmm0, xmm1");
        assert_eq!(enc(&|a| a.sse_sd(Sse::Sqrt, 0, 0)), [0xF2, 0x0F, 0x51, 0xC0], "sqrtsd xmm0, xmm0");
        assert_eq!(enc(&|a| a.sse_sd(Sse::Add, 1, 0)), [0xF2, 0x0F, 0x58, 0xC8], "addsd xmm1, xmm0");
        // UCOMISD xmm1, xmm2/m64 = 66 0F 2E /r.
        assert_eq!(enc(&|a| a.ucomisd(0, 1)), [0x66, 0x0F, 0x2E, 0xC1], "ucomisd xmm0, xmm1");
        assert_eq!(enc(&|a| a.ucomisd(1, 0)), [0x66, 0x0F, 0x2E, 0xC8], "ucomisd xmm1, xmm0");
        // CVTSI2SD xmm, r/m64 = F2 REX.W 0F 2A /r (reg = xmm, rm = gpr).
        assert_eq!(enc(&|a| a.cvtsi2sd(0, Reg::Rax)), [0xF2, 0x48, 0x0F, 0x2A, 0xC0], "cvtsi2sd xmm0, rax");
        assert_eq!(enc(&|a| a.cvtsi2sd(1, Reg::R9)), [0xF2, 0x49, 0x0F, 0x2A, 0xC9], "cvtsi2sd xmm1, r9");
        // CVTTSD2SI r64, xmm/m64 = F2 REX.W 0F 2C /r (reg = gpr, rm = xmm); r9 as the reg needs REX.R: 4C.
        assert_eq!(enc(&|a| a.cvttsd2si(Reg::Rax, 0)), [0xF2, 0x48, 0x0F, 0x2C, 0xC0], "cvttsd2si rax, xmm0");
        assert_eq!(enc(&|a| a.cvttsd2si(Reg::R9, 1)), [0xF2, 0x4C, 0x0F, 0x2C, 0xC9], "cvttsd2si r9, xmm1");
        // SETNP 0F 9B, SETE 0F 94 (rm = al: C0, cl: C1); AND r/m8, r8 = 20 /r: and al, cl: 11 001 000 = C8.
        assert_eq!(enc(&|a| a.setcc(Cond::Np)), [0x0F, 0x9B, 0xC0], "setnp al");
        assert_eq!(enc(&|a| a.setcc_cl(Cond::E)), [0x0F, 0x94, 0xC1], "sete cl");
        assert_eq!(enc(&|a| a.and_al_cl()), [0x20, 0xC8], "and al, cl");
    }

    #[test]
    fn encode_call_r64() {
        // Intel SDM: CALL r/m64 = FF /2; ModRM mod=11 reg=010 rm=r. rax: 11 010 000 = D0; r11 needs REX.B (41), rm=011: 11 010 011 = D3.
        let mut a = Asm::new();
        a.call_r64(Reg::Rax);
        assert_eq!(a.code, [0xFF, 0xD0], "wrong bytes for call rax");
        let mut a = Asm::new();
        a.call_r64(Reg::R11);
        assert_eq!(a.code, [0x41, 0xFF, 0xD3], "wrong bytes for call r11");
    }

    #[test]
    fn encode_mov_load_rsp() {
        // Intel SDM: MOV r64, r/m64 = REX.W 8B /r. rm=100 needs a SIB byte; base rsp, no index = 0x24.
        // mov rax, [rsp+16]: 48 8B 84 24 10 00 00 00 (ModRM 10 000 100 = 84).
        let mut a = Asm::new();
        a.mov_load_rsp(Reg::Rax, 16);
        assert_eq!(a.code, [0x48, 0x8B, 0x84, 0x24, 0x10, 0, 0, 0], "wrong bytes for mov rax, [rsp+16]");
        // mov r11, [rsp+8]: REX.W+R = 4C, ModRM 10 011 100 = 9C.
        let mut a = Asm::new();
        a.mov_load_rsp(Reg::R11, 8);
        assert_eq!(a.code, [0x4C, 0x8B, 0x9C, 0x24, 0x08, 0, 0, 0], "wrong bytes for mov r11, [rsp+8]");
    }

    #[test]
    fn encode_xchg_rr() {
        // Intel SDM: XCHG r/m64, r64 = REX.W 87 /r. xchg rdi, rsi: ModRM 11 reg=rsi(110) rm=rdi(111) = F7.
        let mut a = Asm::new();
        a.xchg_rr(Reg::Rdi, Reg::Rsi);
        assert_eq!(a.code, [0x48, 0x87, 0xF7], "wrong bytes for xchg rdi, rsi");
        // xchg r8, r9: REX.W+R+B = 4D, ModRM 11 reg=r9(001) rm=r8(000) = C8.
        let mut a = Asm::new();
        a.xchg_rr(Reg::R8, Reg::R9);
        assert_eq!(a.code, [0x4D, 0x87, 0xC8], "wrong bytes for xchg r8, r9");
        // xchg rdx, r10: REX.W+R = 4C, ModRM 11 reg=r10(010) rm=rdx(010) = D2.
        let mut a = Asm::new();
        a.xchg_rr(Reg::Rdx, Reg::R10);
        assert_eq!(a.code, [0x4C, 0x87, 0xD2], "wrong bytes for xchg rdx, r10");
    }

    #[test]
    fn sub_rsp_imm32() {
        // 81 /5 id: ModRM 11 101 100 = EC.
        let mut a = Asm::new();
        a.sub_rsp_imm32(0x20);
        assert_eq!(a.code, [0x48, 0x81, 0xEC, 0x20, 0, 0, 0], "wrong bytes for sub rsp, imm32");
    }

    #[test]
    fn add_rsp_imm32() {
        // 81 /0 id: ModRM 11 000 100 = C4.
        let mut a = Asm::new();
        a.add_rsp_imm32(0x18);
        assert_eq!(a.code, [0x48, 0x81, 0xC4, 0x18, 0, 0, 0], "wrong bytes for add rsp, imm32");
    }

    #[test]
    fn leave_ret_syscall() {
        let mut a = Asm::new();
        a.leave();
        a.ret();
        a.syscall();
        assert_eq!(a.code, [0xC9, 0xC3, 0x0F, 0x05], "wrong bytes for leave/ret/syscall");
    }

    #[test]
    fn patch_rel32_backward_jump() {
        // at=1, target=0 → disp = 0 - (1+4) = -5 → FB FF FF FF.
        let mut a = Asm::new();
        a.code.extend_from_slice(&[0xE8, 0, 0, 0, 0]);
        a.patch_rel32(1, 0);
        assert_eq!(a.code, [0xE8, 0xFB, 0xFF, 0xFF, 0xFF], "wrong backward jump patch");
    }

    #[test]
    fn patch_rel32_forward_jump() {
        // at=1, target=0x20 → disp = 0x20 - 5 = 0x1B.
        let mut a = Asm::new();
        a.code.extend_from_slice(&[0xE8, 0, 0, 0, 0]);
        a.patch_rel32(1, 0x20);
        assert_eq!(a.code, [0xE8, 0x1B, 0, 0, 0], "wrong forward jump patch");
    }

    // ---- M2 task 3 additions ----

    #[test]
    fn mov_rr_rax_rsp() {
        // 89 /r: source rsp in the reg field (4), destination rax in the rm field (0) → 11 100 000 = E0.
        let mut a = Asm::new();
        a.mov_rr(Reg::Rax, Reg::Rsp);
        assert_eq!(a.code, [0x48, 0x89, 0xE0], "wrong bytes for mov rax, rsp");
    }

    #[test]
    fn lea_rip_rcx() {
        // 8D /r, mod=00 reg=rcx(1) rm=101 → 00 001 101 = 0D.
        let mut a = Asm::new();
        let off = a.lea_rip(Reg::Rcx);
        assert_eq!(a.code, [0x48, 0x8D, 0x0D, 0, 0, 0, 0], "wrong bytes for lea rcx, [rip+0]");
        assert_eq!(off, 3, "the disp32 offset must be 3");
    }

    #[test]
    fn arithmetic_rr() {
        // op r/m64, r64: destination rm (rax=0), source reg (rcx=1) → ModRM 11 001 000 = C8.
        let mut a = Asm::new();
        a.add_rr(Reg::Rax, Reg::Rcx);
        a.sub_rr(Reg::Rax, Reg::Rcx);
        a.and_rr(Reg::Rax, Reg::Rcx);
        a.or_rr(Reg::Rax, Reg::Rcx);
        a.xor_rr(Reg::Rax, Reg::Rcx);
        assert_eq!(
            a.code,
            [0x48, 0x01, 0xC8, 0x48, 0x29, 0xC8, 0x48, 0x21, 0xC8, 0x48, 0x09, 0xC8, 0x48, 0x31, 0xC8],
            "wrong bytes for add/sub/and/or/xor rax, rcx"
        );
    }

    #[test]
    fn add_rr_extended_register_rex() {
        // add r8, r9: REX.W+R+B = 0100 1101 = 4D; 01 /r; ModRM 11 001 000 = C8.
        let mut a = Asm::new();
        a.add_rr(Reg::R8, Reg::R9);
        assert_eq!(a.code, [0x4D, 0x01, 0xC8], "wrong bytes for add r8, r9");
    }

    #[test]
    fn imul_rr() {
        // 0F AF /r: destination reg (rax=0), source rm (rcx=1) → 11 000 001 = C1.
        let mut a = Asm::new();
        a.imul_rr(Reg::Rax, Reg::Rcx);
        assert_eq!(a.code, [0x48, 0x0F, 0xAF, 0xC1], "wrong bytes for imul rax, rcx");
    }

    #[test]
    fn shifts_cl() {
        // D3 /4 shl, /5 shr, /7 sar; rm = rax → 11 100 000 = E0, 11 101 000 = E8, 11 111 000 = F8.
        let mut a = Asm::new();
        a.shl_cl(Reg::Rax);
        a.shr_cl(Reg::Rax);
        a.sar_cl(Reg::Rax);
        assert_eq!(
            a.code,
            [0x48, 0xD3, 0xE0, 0x48, 0xD3, 0xE8, 0x48, 0xD3, 0xF8],
            "wrong bytes for shl/shr/sar rax, cl"
        );
    }

    #[test]
    fn shl_imm8_rcx() {
        // C1 /4 ib, rm = rcx → 11 100 001 = E1.
        let mut a = Asm::new();
        a.shl_imm8(Reg::Rcx, 3);
        assert_eq!(a.code, [0x48, 0xC1, 0xE1, 0x03], "wrong bytes for shl rcx, 3");
    }

    #[test]
    fn neg_not() {
        // F7 /3 neg → 11 011 000 = D8; F7 /2 not → 11 010 000 = D0.
        let mut a = Asm::new();
        a.neg(Reg::Rax);
        a.not(Reg::Rax);
        assert_eq!(a.code, [0x48, 0xF7, 0xD8, 0x48, 0xF7, 0xD0], "wrong bytes for neg/not rax");
    }

    #[test]
    fn cmp_rr() {
        // 39 /r: cmp r/m64, r64 → rm=rax, reg=rcx → C8.
        let mut a = Asm::new();
        a.cmp_rr(Reg::Rax, Reg::Rcx);
        assert_eq!(a.code, [0x48, 0x39, 0xC8], "wrong bytes for cmp rax, rcx");
    }

    #[test]
    fn setcc_conditions() {
        // 0F 90+cc /0, rm = al → ModRM 11 000 000 = C0.
        // cc: E=4, Ne=5, B=2, Be=6, A=7, Ae=3, L=C, Le=E.
        let expected: [(Cond, u8); 8] = [
            (Cond::E, 0x94),
            (Cond::Ne, 0x95),
            (Cond::B, 0x92),
            (Cond::Be, 0x96),
            (Cond::A, 0x97),
            (Cond::Ae, 0x93),
            (Cond::L, 0x9C),
            (Cond::Le, 0x9E),
        ];
        for (c, op) in expected {
            let mut a = Asm::new();
            a.setcc(c);
            assert_eq!(a.code, [0x0F, op, 0xC0], "wrong bytes for setcc {c:?}");
        }
    }

    #[test]
    fn movzx_eax_al() {
        let mut a = Asm::new();
        a.movzx_eax_al();
        assert_eq!(a.code, [0x0F, 0xB6, 0xC0], "wrong bytes for movzx eax, al");
    }

    #[test]
    fn division_setup() {
        // xor edx, edx: 31 /r, 11 010 010 = D2. cqo: REX.W 99.
        let mut a = Asm::new();
        a.xor_edx_edx();
        a.cqo();
        assert_eq!(a.code, [0x31, 0xD2, 0x48, 0x99], "wrong bytes for xor edx,edx / cqo");
    }

    #[test]
    fn div_idiv_rcx() {
        // F7 /6 div, /7 idiv; rm = rcx → 11 110 001 = F1, 11 111 001 = F9.
        let mut a = Asm::new();
        a.div(Reg::Rcx);
        a.idiv(Reg::Rcx);
        assert_eq!(a.code, [0x48, 0xF7, 0xF1, 0x48, 0xF7, 0xF9], "wrong bytes for div/idiv rcx");
    }

    #[test]
    fn test_rr() {
        // 85 /r: test r/m64, r64 → 11 000 000 = C0.
        let mut a = Asm::new();
        a.test_rr(Reg::Rax, Reg::Rax);
        assert_eq!(a.code, [0x48, 0x85, 0xC0], "wrong bytes for test rax, rax");
    }

    #[test]
    fn jmp_jz_rel32_return_offsets() {
        let mut a = Asm::new();
        let j = a.jmp_rel32();
        assert_eq!(a.code, [0xE9, 0, 0, 0, 0], "wrong bytes for jmp rel32");
        assert_eq!(j, 1, "the jmp disp32 offset must be 1");
        let z = a.jz_rel32();
        assert_eq!(&a.code[5..], [0x0F, 0x84, 0, 0, 0, 0], "wrong bytes for jz rel32");
        assert_eq!(z, 7, "the jz disp32 offset must be 7");
    }

    #[test]
    fn load_widths() {
        // movzx rax, byte [rax]: REX.W 0F B6 /r, mod=00 reg=0 rm=0 → 00.
        // movzx rax, word [rax]: REX.W 0F B7 00. mov eax,[rax]: 8B 00 (a 32-bit write zeroes the upper half).
        // mov rax,[rax]: REX.W 8B 00.
        let expected: [(Width, &[u8]); 4] = [
            (Width::W8, &[0x48, 0x0F, 0xB6, 0x00]),
            (Width::W16, &[0x48, 0x0F, 0xB7, 0x00]),
            (Width::W32, &[0x8B, 0x00]),
            (Width::W64, &[0x48, 0x8B, 0x00]),
        ];
        for (w, b) in expected {
            let mut a = Asm::new();
            a.load_rax(w);
            assert_eq!(a.code, b, "wrong bytes for load_rax({w:?})");
        }
    }

    #[test]
    fn store_widths() {
        // mov [rax], cl: 88 /r, mod=00 reg=cl(1) rm=rax(0) → 00 001 000 = 08.
        // 16 bit: 66 prefix + 89 08. 32 bit: 89 08. 64 bit: REX.W 89 08.
        let expected: [(Width, &[u8]); 4] = [
            (Width::W8, &[0x88, 0x08]),
            (Width::W16, &[0x66, 0x89, 0x08]),
            (Width::W32, &[0x89, 0x08]),
            (Width::W64, &[0x48, 0x89, 0x08]),
        ];
        for (w, b) in expected {
            let mut a = Asm::new();
            a.store_rax_rcx(w);
            assert_eq!(a.code, b, "wrong bytes for store_rax_rcx({w:?})");
        }
    }

    #[test]
    fn lea_rbp_rax() {
        // 8D /r, mod=01 reg=rax rm=rbp → 01 000 101 = 45, disp8.
        let mut a = Asm::new();
        a.lea_rbp(Reg::Rax, -16);
        assert_eq!(a.code, [0x48, 0x8D, 0x45, 0xF0], "wrong bytes for lea rax, [rbp-16]");
    }

    #[test]
    fn mov_load_disp8_rax() {
        // 8B /r, mod=01 reg=rax rm=rax → 01 000 000 = 40, disp8.
        let mut a = Asm::new();
        a.mov_load_disp8(Reg::Rax, Reg::Rax, 8);
        assert_eq!(a.code, [0x48, 0x8B, 0x40, 0x08], "wrong bytes for mov rax, [rax+8]");
    }

    #[test]
    fn mov_store_mem_rcx_rax() {
        // 89 /r, mod=00 reg=rax(0) rm=rcx(1) → 00 000 001 = 01.
        let mut a = Asm::new();
        a.mov_store_mem(Reg::Rcx, Reg::Rax);
        assert_eq!(a.code, [0x48, 0x89, 0x01], "wrong bytes for mov [rcx], rax");
    }

    // ---- Step 4.6 task 1: operand forms, short encodings, jcc. Bytes derived by hand from the SDM. ----

    #[test]
    fn mov_imm32_zero_extends() {
        // B8+rd id (a 32-bit write zeroes the upper half); r9 needs REX.B (41) and B8+1 = B9.
        let mut a = Asm::new();
        a.mov_imm32(Reg::Rax, 5);
        a.mov_imm32(Reg::R9, 2);
        assert_eq!(a.code, [0xB8, 5, 0, 0, 0, 0x41, 0xB9, 2, 0, 0, 0], "wrong bytes for mov eax, 5; mov r9d, 2");
    }

    #[test]
    fn mov_imm32_sign_extended() {
        // REX.W C7 /0 id: mov rax, -1 → 48 C7 C0 FF FF FF FF; mov r10, -2 → REX.W+B = 49, ModRM 11 000 010 = C2.
        let mut a = Asm::new();
        a.mov_imm32_sx(Reg::Rax, -1);
        a.mov_imm32_sx(Reg::R10, -2);
        assert_eq!(a.code, [0x48, 0xC7, 0xC0, 0xFF, 0xFF, 0xFF, 0xFF, 0x49, 0xC7, 0xC2, 0xFE, 0xFF, 0xFF, 0xFF], "wrong bytes for mov r64, simm32");
    }

    #[test]
    fn xor_zero_idiom() {
        // 31 /r with reg = rm: xor eax,eax = 31 C0; xor esi,esi = 31 F6 (11 110 110); xor r8d,r8d = REX.R+B (45) 31 C0.
        let mut a = Asm::new();
        a.xor_zero(Reg::Rax);
        a.xor_zero(Reg::Rsi);
        a.xor_zero(Reg::R8);
        assert_eq!(a.code, [0x31, 0xC0, 0x31, 0xF6, 0x45, 0x31, 0xC0], "wrong bytes for xor r32, r32");
    }

    #[test]
    fn alu_ri_imm8_forms() {
        // REX.W 83 /n ib: add /0, or /1, and /4, sub /5, xor /6, cmp /7; ModRM = 11 nnn rrr.
        let cases: [(Alu, Reg, i32, &[u8]); 6] = [
            (Alu::Add, Reg::Rsi, 5, &[0x48, 0x83, 0xC6, 0x05]),   // 11 000 110
            (Alu::Or, Reg::Rcx, 3, &[0x48, 0x83, 0xC9, 0x03]),    // 11 001 001
            (Alu::And, Reg::Rax, 0x7F, &[0x48, 0x83, 0xE0, 0x7F]), // 11 100 000
            (Alu::Sub, Reg::Rdi, 1, &[0x48, 0x83, 0xEF, 0x01]),   // 11 101 111
            (Alu::Xor, Reg::Rdx, 1, &[0x48, 0x83, 0xF2, 0x01]),   // 11 110 010
            (Alu::Cmp, Reg::Rax, 10, &[0x48, 0x83, 0xF8, 0x0A]),  // 11 111 000
        ];
        for (op, r, imm, b) in cases {
            let mut a = Asm::new();
            a.alu_ri(op, r, imm);
            assert_eq!(a.code, b, "wrong bytes for {op:?} {r:?}, {imm}");
        }
    }

    #[test]
    fn alu_ri_imm8_boundaries_and_imm32() {
        // -1 and -128 are imm8 (sign-extended); 128 and -129 need 81 /n id.
        let cases: [(Alu, Reg, i32, &[u8]); 6] = [
            (Alu::Sub, Reg::Rax, -1, &[0x48, 0x83, 0xE8, 0xFF]),
            (Alu::Add, Reg::Rax, -128, &[0x48, 0x83, 0xC0, 0x80]),
            (Alu::Add, Reg::Rax, 127, &[0x48, 0x83, 0xC0, 0x7F]),
            (Alu::Add, Reg::Rax, 128, &[0x48, 0x81, 0xC0, 0x80, 0, 0, 0]),
            (Alu::Add, Reg::Rax, -129, &[0x48, 0x81, 0xC0, 0x7F, 0xFF, 0xFF, 0xFF]),
            // r8 needs REX.B: 49 81 /7 (ModRM 11 111 000 = F8), 1000 = E8 03.
            (Alu::Cmp, Reg::R8, 1000, &[0x49, 0x81, 0xF8, 0xE8, 0x03, 0, 0]),
        ];
        for (op, r, imm, b) in cases {
            let mut a = Asm::new();
            a.alu_ri(op, r, imm);
            assert_eq!(a.code, b, "wrong bytes for {op:?} {r:?}, {imm}");
        }
    }

    #[test]
    fn alu_rm_rbp_forms() {
        // REX.W (n*8+3) /r, mod=01 (disp8) or 10 (disp32), rm = rbp (101). Opcodes: add 03, or 0B, and 23, sub 2B, xor 33, cmp 3B.
        let cases: [(Alu, Reg, i32, &[u8]); 7] = [
            (Alu::Add, Reg::Rax, -8, &[0x48, 0x03, 0x45, 0xF8]),    // 01 000 101
            (Alu::Sub, Reg::Rsi, 16, &[0x48, 0x2B, 0x75, 0x10]),    // 01 110 101
            (Alu::And, Reg::Rdi, -16, &[0x48, 0x23, 0x7D, 0xF0]),   // 01 111 101
            (Alu::Or, Reg::R8, -24, &[0x4C, 0x0B, 0x45, 0xE8]),     // REX.W+R = 4C
            (Alu::Xor, Reg::Rcx, -8, &[0x48, 0x33, 0x4D, 0xF8]),    // 01 001 101
            (Alu::Cmp, Reg::Rax, -8, &[0x48, 0x3B, 0x45, 0xF8]),
            (Alu::Add, Reg::Rax, -200, &[0x48, 0x03, 0x85, 0x38, 0xFF, 0xFF, 0xFF]), // mod=10, disp32
        ];
        for (op, r, d, b) in cases {
            let mut a = Asm::new();
            a.alu_rm_rbp(op, r, d);
            assert_eq!(a.code, b, "wrong bytes for {op:?} {r:?}, [rbp{d:+}]");
        }
    }

    #[test]
    fn mov_store_rbp_imm32() {
        // REX.W C7 /0 id with mod=01 rm=rbp → ModRM 45; mod=10 for a far displacement → 85.
        let mut a = Asm::new();
        a.mov_store_rbp_imm32(-8, 5);
        a.mov_store_rbp_imm32(16, -1);
        a.mov_store_rbp_imm32(-200, 7);
        assert_eq!(
            a.code,
            [0x48, 0xC7, 0x45, 0xF8, 5, 0, 0, 0, 0x48, 0xC7, 0x45, 0x10, 0xFF, 0xFF, 0xFF, 0xFF, 0x48, 0xC7, 0x85, 0x38, 0xFF, 0xFF, 0xFF, 7, 0, 0, 0],
            "wrong bytes for mov qword [rbp+d], imm32"
        );
    }

    #[test]
    fn push_forms() {
        // push imm8: 6A ib; push imm32: 68 id; push [rbp+d]: FF /6 (ModRM 01 110 101 = 75, 10 110 101 = B5).
        let mut a = Asm::new();
        a.push_imm(5);
        a.push_imm(-1);
        a.push_imm(0x1000);
        a.push_rbp(-8);
        a.push_rbp(16);
        a.push_rbp(-200);
        assert_eq!(
            a.code,
            [0x6A, 5, 0x6A, 0xFF, 0x68, 0, 0x10, 0, 0, 0xFF, 0x75, 0xF8, 0xFF, 0x75, 0x10, 0xFF, 0xB5, 0x38, 0xFF, 0xFF, 0xFF],
            "wrong bytes for push imm / push [rbp+d]"
        );
    }

    #[test]
    fn imul_immediate_and_memory() {
        // imul r, r/m, imm8: REX.W 6B /r ib; imm32: 69 /r id. dst = src = rsi → ModRM 11 110 110 = F6.
        let mut a = Asm::new();
        a.imul_ri(Reg::Rsi, 10);
        a.imul_ri(Reg::Rax, 1000);
        a.imul_ri(Reg::R9, 3); // REX.W+R+B = 4D, ModRM 11 001 001 = C9
        assert_eq!(a.code, [0x48, 0x6B, 0xF6, 0x0A, 0x48, 0x69, 0xC0, 0xE8, 0x03, 0, 0, 0x4D, 0x6B, 0xC9, 0x03], "wrong bytes for imul r, r, imm");
        // imul r64, [rbp-8]: REX.W 0F AF /r, ModRM 01 000 101 = 45.
        let mut a = Asm::new();
        a.imul_rm_rbp(Reg::Rax, -8);
        assert_eq!(a.code, [0x48, 0x0F, 0xAF, 0x45, 0xF8], "wrong bytes for imul rax, [rbp-8]");
    }

    #[test]
    fn shifts_imm8() {
        // REX.W C1 /n ib: shl /4, shr /5, sar /7. shr rax,3: ModRM 11 101 000 = E8; sar rsi,2: 11 111 110 = FE.
        let mut a = Asm::new();
        a.shr_imm8(Reg::Rax, 3);
        a.sar_imm8(Reg::Rsi, 2);
        a.shl_imm8(Reg::Rcx, 3);
        assert_eq!(a.code, [0x48, 0xC1, 0xE8, 3, 0x48, 0xC1, 0xFE, 2, 0x48, 0xC1, 0xE1, 3], "wrong bytes for shr/sar/shl r, imm8");
    }

    #[test]
    fn movzx_r32_al_forms() {
        // 0F B6 /r, reg = destination, rm = al. esi: 11 110 000 = F0; r8d needs REX.R (44).
        let mut a = Asm::new();
        a.movzx_r32_al(Reg::Rsi);
        a.movzx_r32_al(Reg::R8);
        assert_eq!(a.code, [0x0F, 0xB6, 0xF0, 0x44, 0x0F, 0xB6, 0xC0], "wrong bytes for movzx r32, al");
    }

    #[test]
    fn jcc_rel32_every_condition() {
        // 0F 80+cc cd: e 4, ne 5, b 2, ae 3, be 6, a 7, l C, ge D, le E, g F.
        let cases = [
            (Cond::E, 0x84),
            (Cond::Ne, 0x85),
            (Cond::B, 0x82),
            (Cond::Ae, 0x83),
            (Cond::Be, 0x86),
            (Cond::A, 0x87),
            (Cond::L, 0x8C),
            (Cond::Ge, 0x8D),
            (Cond::Le, 0x8E),
            (Cond::G, 0x8F),
        ];
        for (c, op) in cases {
            let mut a = Asm::new();
            let at = a.jcc_rel32(c);
            assert_eq!(a.code, [0x0F, op, 0, 0, 0, 0], "wrong bytes for j{c:?} rel32");
            assert_eq!(at, 2, "the disp32 offset must be 2");
        }
    }

    #[test]
    fn setcc_signed_greater() {
        // setg al = 0F 9F C0; setge al = 0F 9D C0.
        let mut a = Asm::new();
        a.setcc(Cond::G);
        a.setcc(Cond::Ge);
        assert_eq!(a.code, [0x0F, 0x9F, 0xC0, 0x0F, 0x9D, 0xC0], "wrong bytes for setg/setge");
    }

    #[test]
    fn inverted_conditions() {
        // The branch taken when the comparison is false.
        let pairs = [
            (Cond::E, Cond::Ne),
            (Cond::B, Cond::Ae),
            (Cond::Be, Cond::A),
            (Cond::L, Cond::Ge),
            (Cond::Le, Cond::G),
        ];
        for (c, i) in pairs {
            assert_eq!(c.invert(), i, "wrong inverse of {c:?}");
            assert_eq!(i.invert(), c, "wrong inverse of {i:?}");
        }
    }

    #[test]
    fn rsp_adjust_short_forms() {
        // REX.W 83 /0 ib: add rsp, 8 → 48 83 C4 08; REX.W 83 /5 ib: sub rsp, 16 → 48 83 EC 10; 200 needs imm32 (81).
        let mut a = Asm::new();
        a.add_rsp(8);
        a.sub_rsp(16);
        a.add_rsp(200);
        assert_eq!(a.code, [0x48, 0x83, 0xC4, 0x08, 0x48, 0x83, 0xEC, 0x10, 0x48, 0x81, 0xC4, 200, 0, 0, 0], "wrong bytes for add/sub rsp");
    }

    #[test]
    fn load_mem_widths_any_base() {
        // movzx r32, byte [base]: 0F B6 /r; word: 0F B7 /r; mov r32,[base]: 8B /r; mov r64,[base]: REX.W 8B /r. mod=00.
        let mut a = Asm::new();
        a.load_mem(Width::W8, Reg::Rsi, Reg::Rdi); // 0F B6, 00 110 111 = 37
        a.load_mem(Width::W16, Reg::R8, Reg::R9); // REX.R+B = 45, 0F B7, 00 000 001 = 01
        a.load_mem(Width::W32, Reg::R9, Reg::R10); // 45 8B, 00 001 010 = 0A
        a.load_mem(Width::W64, Reg::Rax, Reg::Rsi); // 48 8B, 00 000 110 = 06
        a.load_mem(Width::W64, Reg::Rdi, Reg::R8); // REX.W+B = 49 8B, 00 111 000 = 38
        assert_eq!(
            a.code,
            [0x0F, 0xB6, 0x37, 0x45, 0x0F, 0xB7, 0x01, 0x45, 0x8B, 0x0A, 0x48, 0x8B, 0x06, 0x49, 0x8B, 0x38],
            "wrong bytes for load_mem"
        );
    }

    #[test]
    fn store_mem_widths_any_regs() {
        // mov [base], src: 88 /r (byte), 66 89 /r, 89 /r, REX.W 89 /r; mod=00. Byte stores of sil/dil need an empty REX (40).
        let mut a = Asm::new();
        a.store_mem(Width::W64, Reg::Rsi, Reg::Rcx); // 48 89, 00 001 110 = 0E
        a.store_mem(Width::W8, Reg::Rax, Reg::Rcx); // 88, 00 001 000 = 08
        a.store_mem(Width::W8, Reg::Rsi, Reg::Rdi); // 40 88, 00 111 110 = 3E
        a.store_mem(Width::W8, Reg::Rax, Reg::R8); // REX.R = 44, 88, 00 000 000 = 00
        a.store_mem(Width::W16, Reg::R9, Reg::Rcx); // 66, REX.B = 41, 89, 00 001 001 = 09
        a.store_mem(Width::W32, Reg::Rdi, Reg::Rax); // 89, 00 000 111 = 07
        assert_eq!(
            a.code,
            [0x48, 0x89, 0x0E, 0x88, 0x08, 0x40, 0x88, 0x3E, 0x44, 0x88, 0x00, 0x66, 0x41, 0x89, 0x09, 0x89, 0x07],
            "wrong bytes for store_mem"
        );
    }
}
