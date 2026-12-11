//! Çekirdek IR: yığın tabanlı ve hedeften bağımsız.
//!
//! Her komut değer yığınını yorumunda yazdığı gibi değiştirir.

pub type FuncId = usize;
pub type StrId = usize;

/// Bir derleme birimi: fonksiyonlar, dize havuzu ve giriş fonksiyonu.
#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub functions: Vec<Function>,
    pub strings: Vec<Vec<u8>>,
    pub main: FuncId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    pub params: u32,
    pub locals: u32,
    pub body: Vec<Inst>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inst {
    /// → v
    PushInt(u64),
    /// → adres
    PushStr(StrId),
    /// → v
    LoadLocal(u32),
    /// v →
    StoreLocal(u32),
    /// → v
    LoadParam(u32),
    /// v →
    StoreParam(u32),
    /// a0..an-1 → dönüş
    Call { func: FuncId, args: u32 },
    /// nr a0..ak-1 → dönüş (args = k, 0..=6)
    Syscall { args: u8 },
    /// v →
    Drop,
    /// v → (fonksiyondan çıkar)
    Return,
}
