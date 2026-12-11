//! Çekirdek IR: yığın tabanlı ve hedeften bağımsız.
//!
//! Her komut değer yığınını yorumunda yazdığı gibi değiştirir.

pub type FuncId = usize;
pub type StrId = usize;
pub type LabelId = u32;
pub type StaticId = usize;

/// Bir derleme birimi: fonksiyonlar, dize havuzu ve giriş fonksiyonu.
#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub functions: Vec<Function>,
    pub strings: Vec<Vec<u8>>,
    pub statics: Vec<Static>,
    pub main: FuncId,
    /// `argc`/`argv` kullanılıyorsa `_start` başlangıç `rsp`'sini saklar.
    pub uses_args: bool,
}

/// BSS'te yer alan, sıfırlı `static` alanı.
#[derive(Debug, Clone, PartialEq)]
pub struct Static {
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    pub params: u32,
    pub locals: u32,
    pub labels: u32,
    pub body: Vec<Inst>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    W8,
    W16,
    W32,
    W64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Sar,
    Eq,
    Ne,
    Ult,
    Ule,
    Ugt,
    Uge,
    Slt,
    Sle,
    Udiv,
    Urem,
    Sdiv,
    Srem,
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
    /// a b → (a op b); b üstte
    Bin(BinOp),
    /// a → -a
    Neg,
    /// a → bit tersi
    Not,
    /// adr → değer (sıfırla genişletir)
    Load(Width),
    /// adr v → (değer bırakmaz)
    Store(Width),
    /// → yerelin adresi
    AddrLocal(u32),
    /// → parametrenin adresi
    AddrParam(u32),
    /// → static'in adresi
    AddrStatic(StaticId),
    /// (yığın değişmez)
    Label(LabelId),
    Jump(LabelId),
    /// c → ; c == 0 ise atlar
    JumpIfZero(LabelId),
    /// → argc
    Argc,
    /// i → argv[i] (NUL ile biten dizenin adresi)
    Argv,
    /// (yığın değişmez) baytlar olduğu gibi yayılır
    Raw(Vec<u8>),
}
