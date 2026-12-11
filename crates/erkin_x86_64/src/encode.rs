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
}
