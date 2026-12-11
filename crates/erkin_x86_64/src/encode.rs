//! x86-64 komut kodlayıcı (Intel SDM Cilt 2).
//!
//! Her metot tek bir komut yayar. REX öneki `0100WRXB` biçimindedir: `W` 64 bit
//! işlenen boyutu, `R` ModRM.reg alanının, `B` ModRM.rm (ya da opcode içi yazmaç)
//! alanının dördüncü bitidir.

/// Genel amaçlı yazmaçlar, donanım numarası sırasıyla.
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
    /// Donanım numarası (0..=11).
    fn num(self) -> u8 {
        self as u8
    }

    /// Numaranın düşük 3 biti (ModRM alanına girer).
    fn low(self) -> u8 {
        self.num() & 7
    }

    /// Dördüncü bit: r8..r11 için REX.R / REX.B gerekir.
    fn ext(self) -> bool {
        self.num() >= 8
    }
}

/// İşlenen genişliği. Not: `erkin_core::ir::Width` (Görev 2) birleşince bu
/// geçici tanım kaldırılıp tek tanıma inilecek.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    W8,
    W16,
    W32,
    W64,
}

/// `setcc` koşulları (düşük bayt: 0F 90+cc).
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
}

/// Komut yayıcı: baytlar `code` içinde birikir.
#[derive(Default)]
pub struct Asm {
    pub code: Vec<u8>,
}

impl Asm {
    pub fn new() -> Asm {
        Asm { code: Vec::new() }
    }

    /// REX.W (+ gerekirse R, B) önekini yayar.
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

    /// `mov dst, src`: REX.W 89 /r (hedef rm, kaynak reg).
    pub fn mov_rr(&mut self, dst: Reg, src: Reg) {
        self.rex_w(src.ext(), dst.ext());
        self.code.push(0x89);
        self.code.push(0xC0 | (src.low() << 3) | dst.low());
    }

    /// `push r64`: 50+rd (r8..r11 için önce REX.B).
    pub fn push(&mut self, r: Reg) {
        if r.ext() {
            self.code.push(0x41);
        }
        self.code.push(0x50 + r.low());
    }

    /// `pop r64`: 58+rd (r8..r11 için önce REX.B).
    pub fn pop(&mut self, r: Reg) {
        if r.ext() {
            self.code.push(0x41);
        }
        self.code.push(0x58 + r.low());
    }

    /// `mov dst, [rbp+d32]`: REX.W 8B /r, mod=10 rm=101.
    pub fn mov_load_rbp(&mut self, dst: Reg, d: i32) {
        self.rex_w(dst.ext(), false);
        self.code.push(0x8B);
        self.code.push(0x80 | (dst.low() << 3) | 0b101);
        self.imm32(d);
    }

    /// `mov [rbp+d32], src`: REX.W 89 /r, mod=10 rm=101.
    pub fn mov_store_rbp(&mut self, d: i32, src: Reg) {
        self.rex_w(src.ext(), false);
        self.code.push(0x89);
        self.code.push(0x80 | (src.low() << 3) | 0b101);
        self.imm32(d);
    }

    /// `lea dst, [rip+d32]`: REX.W 8D /r, mod=00 rm=101. disp32 sıfırla
    /// yazılır; alanın `code` içindeki ofsetini döndürür (sonra yamalanır).
    pub fn lea_rip(&mut self, dst: Reg) -> usize {
        self.rex_w(dst.ext(), false);
        self.code.push(0x8D);
        self.code.push((dst.low() << 3) | 0b101);
        let at = self.code.len();
        self.imm32(0);
        at
    }

    /// `call rel32`: E8 cd. disp32 alanının ofsetini döndürür.
    pub fn call_rel32(&mut self) -> usize {
        self.code.push(0xE8);
        let at = self.code.len();
        self.imm32(0);
        at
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


    /// `op r/m64, r64` biçimli ALU komutu: REX.W op /r (hedef rm, kaynak reg).
    fn alu_rr(&mut self, op: u8, dst: Reg, src: Reg) {
        self.rex_w(src.ext(), dst.ext());
        self.code.push(op);
        self.code.push(0xC0 | (src.low() << 3) | dst.low());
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

    /// `cmp a, b`: REX.W 39 /r (a rm, b reg); bayraklar a − b'ye göre.
    pub fn cmp_rr(&mut self, a: Reg, b: Reg) {
        self.alu_rr(0x39, a, b);
    }

    /// `test a, b`: REX.W 85 /r.
    pub fn test_rr(&mut self, a: Reg, b: Reg) {
        self.alu_rr(0x85, a, b);
    }

    /// `imul dst, src`: REX.W 0F AF /r (hedef reg, kaynak rm).
    pub fn imul_rr(&mut self, dst: Reg, src: Reg) {
        self.rex_w(dst.ext(), src.ext());
        self.code.extend_from_slice(&[0x0F, 0xAF]);
        self.code.push(0xC0 | (dst.low() << 3) | src.low());
    }

    /// REX.W opcode /ext (tek yazmaç işleneni, rm alanında).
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

    /// `div r`: REX.W F7 /6 (rdx:rax / r, işaretsiz).
    pub fn div(&mut self, r: Reg) {
        self.unary(0xF7, 6, r);
    }

    /// `idiv r`: REX.W F7 /7 (rdx:rax / r, işaretli).
    pub fn idiv(&mut self, r: Reg) {
        self.unary(0xF7, 7, r);
    }

    /// `setCC al`: 0F 90+cc /0, rm = al.
    pub fn setcc(&mut self, c: Cond) {
        let cc = match c {
            Cond::E => 0x4,
            Cond::Ne => 0x5,
            Cond::B => 0x2,
            Cond::Be => 0x6,
            Cond::A => 0x7,
            Cond::Ae => 0x3,
            Cond::L => 0xC,
            Cond::Le => 0xE,
        };
        self.code.extend_from_slice(&[0x0F, 0x90 + cc, 0xC0]);
    }

    /// `movzx eax, al`: 0F B6 /r (32 bit yazma rax'ın üst yarısını sıfırlar).
    pub fn movzx_eax_al(&mut self) {
        self.code.extend_from_slice(&[0x0F, 0xB6, 0xC0]);
    }

    /// `xor edx, edx`: 31 /r.
    pub fn xor_edx_edx(&mut self) {
        self.code.extend_from_slice(&[0x31, 0xD2]);
    }

    /// `cqo`: REX.W 99 (rax'ı rdx:rax'e işaretle genişletir).
    pub fn cqo(&mut self) {
        self.code.extend_from_slice(&[0x48, 0x99]);
    }

    /// `jmp rel32`: E9 cd. disp32 alanının ofsetini döndürür.
    pub fn jmp_rel32(&mut self) -> usize {
        self.code.push(0xE9);
        let at = self.code.len();
        self.imm32(0);
        at
    }

    /// `jz rel32`: 0F 84 cd. disp32 alanının ofsetini döndürür.
    pub fn jz_rel32(&mut self) -> usize {
        self.code.extend_from_slice(&[0x0F, 0x84]);
        let at = self.code.len();
        self.imm32(0);
        at
    }

    /// `rax = [rax]`, genişliğe göre sıfırla genişleterek.
    /// W8/W16: REX.W 0F B6/B7 /r; W32: 8B /r (üst yarı sıfırlanır); W64: REX.W 8B /r.
    pub fn load_rax(&mut self, w: Width) {
        match w {
            Width::W8 => self.code.extend_from_slice(&[0x48, 0x0F, 0xB6, 0x00]),
            Width::W16 => self.code.extend_from_slice(&[0x48, 0x0F, 0xB7, 0x00]),
            Width::W32 => self.code.extend_from_slice(&[0x8B, 0x00]),
            Width::W64 => self.code.extend_from_slice(&[0x48, 0x8B, 0x00]),
        }
    }

    /// `[rax] = rcx` (düşük `w` bit): 88 /r · 66 89 /r · 89 /r · REX.W 89 /r.
    pub fn store_rax_rcx(&mut self, w: Width) {
        match w {
            Width::W8 => self.code.extend_from_slice(&[0x88, 0x08]),
            Width::W16 => self.code.extend_from_slice(&[0x66, 0x89, 0x08]),
            Width::W32 => self.code.extend_from_slice(&[0x89, 0x08]),
            Width::W64 => self.code.extend_from_slice(&[0x48, 0x89, 0x08]),
        }
    }

    /// `lea dst, [rbp+d32]`: REX.W 8D /r, mod=10 rm=101.
    pub fn lea_rbp(&mut self, dst: Reg, d: i32) {
        self.rex_w(dst.ext(), false);
        self.code.push(0x8D);
        self.code.push(0x80 | (dst.low() << 3) | 0b101);
        self.imm32(d);
    }

    /// `mov dst, [base+d8]`: REX.W 8B /r, mod=01. `rsp`/`r12` taban olamaz (SIB gerekir).
    pub fn mov_load_disp8(&mut self, dst: Reg, base: Reg, d: i8) {
        assert!(base.low() != 4, "SIB gerektiren taban yazmaç desteklenmiyor");
        self.rex_w(dst.ext(), base.ext());
        self.code.push(0x8B);
        self.code.push(0x40 | (dst.low() << 3) | base.low());
        self.code.push(d as u8);
    }

    /// `mov [base], src`: REX.W 89 /r, mod=00. `rsp`/`rbp`/`r12`/`r13` taban olamaz.
    pub fn mov_store_mem(&mut self, base: Reg, src: Reg) {
        assert!(base.low() != 4 && base.low() != 5, "SIB/disp gerektiren taban yazmaç desteklenmiyor");
        self.rex_w(src.ext(), base.ext());
        self.code.push(0x89);
        self.code.push((src.low() << 3) | base.low());
    }

    /// `at`'taki disp32 alanını `target` konumuna göre yamalar:
    /// disp = target − (at + 4).
    pub fn patch_rel32(&mut self, at: usize, target: usize) {
        let disp = (target as i64 - (at as i64 + 4)) as i32;
        self.code[at..at + 4].copy_from_slice(&disp.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Beklenen baytlar Intel SDM'den elle türetilmiştir; kodlayıcı çıktısından
    // kopyalanmamıştır. REX = 0100WRXB, ModRM = mod(2) reg(3) rm(3).

    #[test]
    fn mov_imm64_rax() {
        // REX.W (48) + B8+rd, ardından 8 bayt küçük-uçlu sabit.
        let mut a = Asm::new();
        a.mov_imm64(Reg::Rax, 0x1122334455667788);
        assert_eq!(a.code, [0x48, 0xB8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11], "mov rax, imm64 baytları yanlış");
    }

    #[test]
    fn mov_imm64_r8_rex_b() {
        // r8 için REX.B gerekir: 0100 1001 = 49; opcode B8 + (8 & 7) = B8.
        let mut a = Asm::new();
        a.mov_imm64(Reg::R8, 1);
        assert_eq!(a.code, [0x49, 0xB8, 1, 0, 0, 0, 0, 0, 0, 0], "mov r8, imm64 baytları yanlış");
    }

    #[test]
    fn mov_imm64_rdi_opcode_artisi() {
        // rdi = 7 → opcode B8+7 = BF.
        let mut a = Asm::new();
        a.mov_imm64(Reg::Rdi, 0x3C);
        assert_eq!(a.code, [0x48, 0xBF, 0x3C, 0, 0, 0, 0, 0, 0, 0], "mov rdi, imm64 baytları yanlış");
    }

    #[test]
    fn mov_rr_rdi_rax() {
        // 89 /r: kaynak reg alanında (rax=0), hedef rm alanında (rdi=7) → 11 000 111 = C7.
        let mut a = Asm::new();
        a.mov_rr(Reg::Rdi, Reg::Rax);
        assert_eq!(a.code, [0x48, 0x89, 0xC7], "mov rdi, rax baytları yanlış");
    }

    #[test]
    fn mov_rr_rbp_rsp() {
        // reg = rsp (4), rm = rbp (5) → 11 100 101 = E5.
        let mut a = Asm::new();
        a.mov_rr(Reg::Rbp, Reg::Rsp);
        assert_eq!(a.code, [0x48, 0x89, 0xE5], "mov rbp, rsp baytları yanlış");
    }

    #[test]
    fn mov_rr_r10_rax_rex_b() {
        // hedef r10 rm alanında → REX.B: 0100 1001 = 49; ModRM 11 000 010 = C2.
        let mut a = Asm::new();
        a.mov_rr(Reg::R10, Reg::Rax);
        assert_eq!(a.code, [0x49, 0x89, 0xC2], "mov r10, rax baytları yanlış");
    }

    #[test]
    fn mov_rr_rdi_r10_rex_r() {
        // kaynak r10 reg alanında → REX.R: 0100 1100 = 4C; ModRM 11 010 111 = D7.
        let mut a = Asm::new();
        a.mov_rr(Reg::Rdi, Reg::R10);
        assert_eq!(a.code, [0x4C, 0x89, 0xD7], "mov rdi, r10 baytları yanlış");
    }

    #[test]
    fn push_rax_rbp() {
        let mut a = Asm::new();
        a.push(Reg::Rax);
        a.push(Reg::Rbp);
        assert_eq!(a.code, [0x50, 0x55], "push rax / push rbp baytları yanlış");
    }

    #[test]
    fn push_r8_rex_b() {
        let mut a = Asm::new();
        a.push(Reg::R8);
        assert_eq!(a.code, [0x41, 0x50], "push r8 baytları yanlış");
    }

    #[test]
    fn pop_rdi() {
        let mut a = Asm::new();
        a.pop(Reg::Rdi);
        assert_eq!(a.code, [0x5F], "pop rdi baytı yanlış");
    }

    #[test]
    fn pop_r10_rex_b() {
        let mut a = Asm::new();
        a.pop(Reg::R10);
        assert_eq!(a.code, [0x41, 0x5A], "pop r10 baytları yanlış");
    }

    #[test]
    fn mov_load_rbp_rax() {
        // 8B /r, mod=10 reg=rax(0) rm=rbp(5) → 10 000 101 = 85, ardından disp32.
        let mut a = Asm::new();
        a.mov_load_rbp(Reg::Rax, 16);
        assert_eq!(a.code, [0x48, 0x8B, 0x85, 16, 0, 0, 0], "mov rax, [rbp+16] baytları yanlış");
    }

    #[test]
    fn mov_load_rbp_negatif_disp() {
        // -8 → F8 FF FF FF (ikinin tümleyeni, küçük-uçlu).
        let mut a = Asm::new();
        a.mov_load_rbp(Reg::Rax, -8);
        assert_eq!(a.code, [0x48, 0x8B, 0x85, 0xF8, 0xFF, 0xFF, 0xFF], "mov rax, [rbp-8] baytları yanlış");
    }

    #[test]
    fn mov_store_rbp_rax() {
        let mut a = Asm::new();
        a.mov_store_rbp(-8, Reg::Rax);
        assert_eq!(a.code, [0x48, 0x89, 0x85, 0xF8, 0xFF, 0xFF, 0xFF], "mov [rbp-8], rax baytları yanlış");
    }

    #[test]
    fn lea_rip_rax_ofset_dondurur() {
        // 8D /r, mod=00 reg=rax(0) rm=101 (RIP göreli) → 05; disp32 sıfır, ofset 3.
        let mut a = Asm::new();
        let off = a.lea_rip(Reg::Rax);
        assert_eq!(a.code, [0x48, 0x8D, 0x05, 0, 0, 0, 0], "lea rax, [rip+0] baytları yanlış");
        assert_eq!(off, 3, "disp32 alanının ofseti 3 olmalı");
    }

    #[test]
    fn call_rel32_ofset_dondurur() {
        let mut a = Asm::new();
        a.push(Reg::Rax); // 1 bayt öne it
        let off = a.call_rel32();
        assert_eq!(a.code, [0x50, 0xE8, 0, 0, 0, 0], "call rel32 baytları yanlış");
        assert_eq!(off, 2, "disp32 alanının ofseti 2 olmalı");
    }

    #[test]
    fn sub_rsp_imm32() {
        // 81 /5 id: ModRM 11 101 100 = EC.
        let mut a = Asm::new();
        a.sub_rsp_imm32(0x20);
        assert_eq!(a.code, [0x48, 0x81, 0xEC, 0x20, 0, 0, 0], "sub rsp, imm32 baytları yanlış");
    }

    #[test]
    fn add_rsp_imm32() {
        // 81 /0 id: ModRM 11 000 100 = C4.
        let mut a = Asm::new();
        a.add_rsp_imm32(0x18);
        assert_eq!(a.code, [0x48, 0x81, 0xC4, 0x18, 0, 0, 0], "add rsp, imm32 baytları yanlış");
    }

    #[test]
    fn leave_ret_syscall() {
        let mut a = Asm::new();
        a.leave();
        a.ret();
        a.syscall();
        assert_eq!(a.code, [0xC9, 0xC3, 0x0F, 0x05], "leave/ret/syscall baytları yanlış");
    }

    #[test]
    fn patch_rel32_geri_atlama() {
        // at=1, hedef=0 → disp = 0 - (1+4) = -5 → FB FF FF FF.
        let mut a = Asm::new();
        a.code.extend_from_slice(&[0xE8, 0, 0, 0, 0]);
        a.patch_rel32(1, 0);
        assert_eq!(a.code, [0xE8, 0xFB, 0xFF, 0xFF, 0xFF], "geri atlama yaması yanlış");
    }

    #[test]
    fn patch_rel32_ileri_atlama() {
        // at=1, hedef=0x20 → disp = 0x20 - 5 = 0x1B.
        let mut a = Asm::new();
        a.code.extend_from_slice(&[0xE8, 0, 0, 0, 0]);
        a.patch_rel32(1, 0x20);
        assert_eq!(a.code, [0xE8, 0x1B, 0, 0, 0], "ileri atlama yaması yanlış");
    }

    // ---- M2 Görev 3 ekleri ----

    #[test]
    fn mov_rr_rax_rsp() {
        // 89 /r: kaynak rsp reg alanında (4), hedef rax rm alanında (0) → 11 100 000 = E0.
        let mut a = Asm::new();
        a.mov_rr(Reg::Rax, Reg::Rsp);
        assert_eq!(a.code, [0x48, 0x89, 0xE0], "mov rax, rsp baytları yanlış");
    }

    #[test]
    fn lea_rip_rcx() {
        // 8D /r, mod=00 reg=rcx(1) rm=101 → 00 001 101 = 0D.
        let mut a = Asm::new();
        let off = a.lea_rip(Reg::Rcx);
        assert_eq!(a.code, [0x48, 0x8D, 0x0D, 0, 0, 0, 0], "lea rcx, [rip+0] baytları yanlış");
        assert_eq!(off, 3, "disp32 ofseti 3 olmalı");
    }

    #[test]
    fn aritmetik_rr() {
        // op r/m64, r64: hedef rm (rax=0), kaynak reg (rcx=1) → ModRM 11 001 000 = C8.
        let mut a = Asm::new();
        a.add_rr(Reg::Rax, Reg::Rcx);
        a.sub_rr(Reg::Rax, Reg::Rcx);
        a.and_rr(Reg::Rax, Reg::Rcx);
        a.or_rr(Reg::Rax, Reg::Rcx);
        a.xor_rr(Reg::Rax, Reg::Rcx);
        assert_eq!(
            a.code,
            [0x48, 0x01, 0xC8, 0x48, 0x29, 0xC8, 0x48, 0x21, 0xC8, 0x48, 0x09, 0xC8, 0x48, 0x31, 0xC8],
            "add/sub/and/or/xor rax, rcx baytları yanlış"
        );
    }

    #[test]
    fn add_rr_genis_yazmac_rex() {
        // add r8, r9: REX.W+R+B = 0100 1101 = 4D; 01 /r; ModRM 11 001 000 = C8.
        let mut a = Asm::new();
        a.add_rr(Reg::R8, Reg::R9);
        assert_eq!(a.code, [0x4D, 0x01, 0xC8], "add r8, r9 baytları yanlış");
    }

    #[test]
    fn imul_rr() {
        // 0F AF /r: hedef reg (rax=0), kaynak rm (rcx=1) → 11 000 001 = C1.
        let mut a = Asm::new();
        a.imul_rr(Reg::Rax, Reg::Rcx);
        assert_eq!(a.code, [0x48, 0x0F, 0xAF, 0xC1], "imul rax, rcx baytları yanlış");
    }

    #[test]
    fn kaydirmalar_cl() {
        // D3 /4 shl, /5 shr, /7 sar; rm = rax → 11 100 000 = E0, 11 101 000 = E8, 11 111 000 = F8.
        let mut a = Asm::new();
        a.shl_cl(Reg::Rax);
        a.shr_cl(Reg::Rax);
        a.sar_cl(Reg::Rax);
        assert_eq!(
            a.code,
            [0x48, 0xD3, 0xE0, 0x48, 0xD3, 0xE8, 0x48, 0xD3, 0xF8],
            "shl/shr/sar rax, cl baytları yanlış"
        );
    }

    #[test]
    fn shl_imm8_rcx() {
        // C1 /4 ib, rm = rcx → 11 100 001 = E1.
        let mut a = Asm::new();
        a.shl_imm8(Reg::Rcx, 3);
        assert_eq!(a.code, [0x48, 0xC1, 0xE1, 0x03], "shl rcx, 3 baytları yanlış");
    }

    #[test]
    fn neg_not() {
        // F7 /3 neg → 11 011 000 = D8; F7 /2 not → 11 010 000 = D0.
        let mut a = Asm::new();
        a.neg(Reg::Rax);
        a.not(Reg::Rax);
        assert_eq!(a.code, [0x48, 0xF7, 0xD8, 0x48, 0xF7, 0xD0], "neg/not rax baytları yanlış");
    }

    #[test]
    fn cmp_rr() {
        // 39 /r: cmp r/m64, r64 → rm=rax, reg=rcx → C8.
        let mut a = Asm::new();
        a.cmp_rr(Reg::Rax, Reg::Rcx);
        assert_eq!(a.code, [0x48, 0x39, 0xC8], "cmp rax, rcx baytları yanlış");
    }

    #[test]
    fn setcc_kosullari() {
        // 0F 90+cc /0, rm = al → ModRM 11 000 000 = C0.
        // cc: E=4, Ne=5, B=2, Be=6, A=7, Ae=3, L=C, Le=E.
        let beklenen: [(Cond, u8); 8] = [
            (Cond::E, 0x94),
            (Cond::Ne, 0x95),
            (Cond::B, 0x92),
            (Cond::Be, 0x96),
            (Cond::A, 0x97),
            (Cond::Ae, 0x93),
            (Cond::L, 0x9C),
            (Cond::Le, 0x9E),
        ];
        for (c, op) in beklenen {
            let mut a = Asm::new();
            a.setcc(c);
            assert_eq!(a.code, [0x0F, op, 0xC0], "setcc {c:?} baytları yanlış");
        }
    }

    #[test]
    fn movzx_eax_al() {
        let mut a = Asm::new();
        a.movzx_eax_al();
        assert_eq!(a.code, [0x0F, 0xB6, 0xC0], "movzx eax, al baytları yanlış");
    }

    #[test]
    fn bolme_hazirligi() {
        // xor edx, edx: 31 /r, 11 010 010 = D2. cqo: REX.W 99.
        let mut a = Asm::new();
        a.xor_edx_edx();
        a.cqo();
        assert_eq!(a.code, [0x31, 0xD2, 0x48, 0x99], "xor edx,edx / cqo baytları yanlış");
    }

    #[test]
    fn div_idiv_rcx() {
        // F7 /6 div, /7 idiv; rm = rcx → 11 110 001 = F1, 11 111 001 = F9.
        let mut a = Asm::new();
        a.div(Reg::Rcx);
        a.idiv(Reg::Rcx);
        assert_eq!(a.code, [0x48, 0xF7, 0xF1, 0x48, 0xF7, 0xF9], "div/idiv rcx baytları yanlış");
    }

    #[test]
    fn test_rr() {
        // 85 /r: test r/m64, r64 → 11 000 000 = C0.
        let mut a = Asm::new();
        a.test_rr(Reg::Rax, Reg::Rax);
        assert_eq!(a.code, [0x48, 0x85, 0xC0], "test rax, rax baytları yanlış");
    }

    #[test]
    fn jmp_jz_rel32_ofset_dondurur() {
        let mut a = Asm::new();
        let j = a.jmp_rel32();
        assert_eq!(a.code, [0xE9, 0, 0, 0, 0], "jmp rel32 baytları yanlış");
        assert_eq!(j, 1, "jmp disp32 ofseti 1 olmalı");
        let z = a.jz_rel32();
        assert_eq!(&a.code[5..], [0x0F, 0x84, 0, 0, 0, 0], "jz rel32 baytları yanlış");
        assert_eq!(z, 7, "jz disp32 ofseti 7 olmalı");
    }

    #[test]
    fn yukleme_genislikleri() {
        // movzx rax, byte [rax]: REX.W 0F B6 /r, mod=00 reg=0 rm=0 → 00.
        // movzx rax, word [rax]: REX.W 0F B7 00. mov eax,[rax]: 8B 00 (32 bit yazma üst yarıyı sıfırlar).
        // mov rax,[rax]: REX.W 8B 00.
        let beklenen: [(Width, &[u8]); 4] = [
            (Width::W8, &[0x48, 0x0F, 0xB6, 0x00]),
            (Width::W16, &[0x48, 0x0F, 0xB7, 0x00]),
            (Width::W32, &[0x8B, 0x00]),
            (Width::W64, &[0x48, 0x8B, 0x00]),
        ];
        for (w, b) in beklenen {
            let mut a = Asm::new();
            a.load_rax(w);
            assert_eq!(a.code, b, "load_rax({w:?}) baytları yanlış");
        }
    }

    #[test]
    fn saklama_genislikleri() {
        // mov [rax], cl: 88 /r, mod=00 reg=cl(1) rm=rax(0) → 00 001 000 = 08.
        // 16 bit: 66 öneki + 89 08. 32 bit: 89 08. 64 bit: REX.W 89 08.
        let beklenen: [(Width, &[u8]); 4] = [
            (Width::W8, &[0x88, 0x08]),
            (Width::W16, &[0x66, 0x89, 0x08]),
            (Width::W32, &[0x89, 0x08]),
            (Width::W64, &[0x48, 0x89, 0x08]),
        ];
        for (w, b) in beklenen {
            let mut a = Asm::new();
            a.store_rax_rcx(w);
            assert_eq!(a.code, b, "store_rax_rcx({w:?}) baytları yanlış");
        }
    }

    #[test]
    fn lea_rbp_rax() {
        // 8D /r, mod=10 reg=rax rm=rbp → 10 000 101 = 85, disp32.
        let mut a = Asm::new();
        a.lea_rbp(Reg::Rax, -16);
        assert_eq!(a.code, [0x48, 0x8D, 0x85, 0xF0, 0xFF, 0xFF, 0xFF], "lea rax, [rbp-16] baytları yanlış");
    }

    #[test]
    fn mov_load_disp8_rax() {
        // 8B /r, mod=01 reg=rax rm=rax → 01 000 000 = 40, disp8.
        let mut a = Asm::new();
        a.mov_load_disp8(Reg::Rax, Reg::Rax, 8);
        assert_eq!(a.code, [0x48, 0x8B, 0x40, 0x08], "mov rax, [rax+8] baytları yanlış");
    }

    #[test]
    fn mov_store_mem_rcx_rax() {
        // 89 /r, mod=00 reg=rax(0) rm=rcx(1) → 00 000 001 = 01.
        let mut a = Asm::new();
        a.mov_store_mem(Reg::Rcx, Reg::Rax);
        assert_eq!(a.code, [0x48, 0x89, 0x01], "mov [rcx], rax baytları yanlış");
    }
}
