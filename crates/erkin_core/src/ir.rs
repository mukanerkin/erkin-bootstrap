//! Çekirdek IR: yığın tabanlı ve hedeften bağımsız.
//!
//! Her komut değer yığınını yorumunda yazdığı gibi değiştirir.

use erkin_syntax::span::Span;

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

/// `static` alanı. `init` yoksa BSS'te sıfırlı durur; varsa ilk değerli veri
/// segmentindedir (`init.len() <= size`, kalan baytlar sıfır).
#[derive(Debug, Clone, PartialEq)]
pub struct Static {
    pub name: String,
    pub size: u64,
    pub init: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    pub params: u32,
    pub locals: u32,
    pub labels: u32,
    pub body: Vec<Inst>,
    /// `body[i]`'yi doğuran ifadenin/deyimin kaynak konumu; `spans.len() == body.len()`.
    /// Meta-VM'in program kipi teşhislerde kullanır; kod üretici okumaz (ikililer değişmez).
    pub spans: Vec<Span>,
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
    /// a0..an-1 → dönüş. Yalnız kontrat kodunda (meta-VM) bulunur; kod üretici
    /// bu komutu asla görmez, çünkü uygulama kodunda `meta.` E0040 ile reddedilir.
    Meta { func: MetaFn, args: u32 },
}

/// Kontratın derleme anında çağırabildiği meta API işlevleri (tasarım §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MetaFn {
    ParseExpr,
    ParseBlock,
    ParseIdent,
    ExpectWord,
    ExpectSymbol,
    PeekWord,
    Declared,
    Int,
    Name,
    Binary,
    Call,
    Let,
    Assign,
    ExprStmt,
    Label,
    Goto,
    IfNotGoto,
    Return,
    Block,
    BlockPush,
    NewLabel,
    NewName,
    List,
    ListPush,
    ListGet,
    ListLen,
    Error,
    // M4: program kancasının gezinme/okuma/yazma işlevleri (yalnız `program` kancasında).
    Is,
    ChildCount,
    Child,
    IntValue,
    NameEq,
    OpEq,
    TypeOf,
    SetType,
    Replace,
    Layer,
    // M4: tablo, bellek kurucuları ve tür/tampon kurucuları.
    Map,
    MapGet,
    MapSet,
    MapHas,
    Load,
    Store,
    ParseType,
    LetBuf,
    StaticBuf,
    // M4-1b: sayı kodları, tablo gezme ve üst düğüm.
    Kind,
    KindCode,
    Op,
    OpCode,
    MapKeys,
    Parent,
    // M4-3: struct gövdesi için ayrıştırma araçları (yalnız `parse` kancasında).
    PeekSymbol,
    SkipNewlines,
    NameText,
    // M5: dosya başına katman, ilk değerli static, dosya ve `pub` bilgisi (yalnız `program` kancasında).
    LayerOf,
    StaticData,
    FileOf,
    IsPub,
    FileText,
    /// `uses_file(i, j)`: i. dosya j. dosyayı görür mü (kendisi ya da `use`).
    UsesFile,
    /// B1.5: `bind_jumps(blok, kir, devam)`: bloktaki bağlanmamış `break`'leri `goto kir`,
    /// `continue`'ları `goto devam` yapar (iç içe bloklar dahil); her kancada.
    BindJumps,
    /// B2: `before_returns(blok, deyim)`: bloktaki (iç içe bloklar dahil, iç `fn` hariç) her
    /// `return e` → `{ let t = e; deyim; return t }`; her kancada.
    BeforeReturns,
}

impl MetaFn {
    /// Bütün işlevler; `from_name` ve testler bu tablodan yürür.
    pub const ALL: [MetaFn; 63] = [
        MetaFn::ParseExpr,
        MetaFn::ParseBlock,
        MetaFn::ParseIdent,
        MetaFn::ExpectWord,
        MetaFn::ExpectSymbol,
        MetaFn::PeekWord,
        MetaFn::Declared,
        MetaFn::Int,
        MetaFn::Name,
        MetaFn::Binary,
        MetaFn::Call,
        MetaFn::Let,
        MetaFn::Assign,
        MetaFn::ExprStmt,
        MetaFn::Label,
        MetaFn::Goto,
        MetaFn::IfNotGoto,
        MetaFn::Return,
        MetaFn::Block,
        MetaFn::BlockPush,
        MetaFn::NewLabel,
        MetaFn::NewName,
        MetaFn::List,
        MetaFn::ListPush,
        MetaFn::ListGet,
        MetaFn::ListLen,
        MetaFn::Error,
        MetaFn::Is,
        MetaFn::ChildCount,
        MetaFn::Child,
        MetaFn::IntValue,
        MetaFn::NameEq,
        MetaFn::OpEq,
        MetaFn::TypeOf,
        MetaFn::SetType,
        MetaFn::Replace,
        MetaFn::Layer,
        MetaFn::Map,
        MetaFn::MapGet,
        MetaFn::MapSet,
        MetaFn::MapHas,
        MetaFn::Load,
        MetaFn::Store,
        MetaFn::ParseType,
        MetaFn::LetBuf,
        MetaFn::StaticBuf,
        MetaFn::Kind,
        MetaFn::KindCode,
        MetaFn::Op,
        MetaFn::OpCode,
        MetaFn::MapKeys,
        MetaFn::Parent,
        MetaFn::PeekSymbol,
        MetaFn::SkipNewlines,
        MetaFn::NameText,
        MetaFn::LayerOf,
        MetaFn::StaticData,
        MetaFn::FileOf,
        MetaFn::IsPub,
        MetaFn::FileText,
        MetaFn::UsesFile,
        MetaFn::BindJumps,
        MetaFn::BeforeReturns,
    ];

    /// Kontrat kaynağında `meta.<ad>` olarak yazılan snake_case ad.
    pub fn name(self) -> &'static str {
        match self {
            MetaFn::ParseExpr => "parse_expr",
            MetaFn::ParseBlock => "parse_block",
            MetaFn::ParseIdent => "parse_ident",
            MetaFn::ExpectWord => "expect_word",
            MetaFn::ExpectSymbol => "expect_symbol",
            MetaFn::PeekWord => "peek_word",
            MetaFn::Declared => "declared",
            MetaFn::Int => "int",
            MetaFn::Name => "name",
            MetaFn::Binary => "binary",
            MetaFn::Call => "call",
            MetaFn::Let => "let",
            MetaFn::Assign => "assign",
            MetaFn::ExprStmt => "expr_stmt",
            MetaFn::Label => "label",
            MetaFn::Goto => "goto",
            MetaFn::IfNotGoto => "if_not_goto",
            MetaFn::Return => "return",
            MetaFn::Block => "block",
            MetaFn::BlockPush => "block_push",
            MetaFn::NewLabel => "new_label",
            MetaFn::NewName => "new_name",
            MetaFn::List => "list",
            MetaFn::ListPush => "list_push",
            MetaFn::ListGet => "list_get",
            MetaFn::ListLen => "list_len",
            MetaFn::Error => "error",
            MetaFn::Is => "is",
            MetaFn::ChildCount => "child_count",
            MetaFn::Child => "child",
            MetaFn::IntValue => "int_value",
            MetaFn::NameEq => "name_eq",
            MetaFn::OpEq => "op_eq",
            MetaFn::TypeOf => "type_of",
            MetaFn::SetType => "set_type",
            MetaFn::Replace => "replace",
            MetaFn::Layer => "layer",
            MetaFn::Map => "map",
            MetaFn::MapGet => "map_get",
            MetaFn::MapSet => "map_set",
            MetaFn::MapHas => "map_has",
            MetaFn::Load => "load",
            MetaFn::Store => "store",
            MetaFn::ParseType => "parse_type",
            MetaFn::LetBuf => "let_buf",
            MetaFn::StaticBuf => "static_buf",
            MetaFn::Kind => "kind",
            MetaFn::KindCode => "kind_code",
            MetaFn::Op => "op",
            MetaFn::OpCode => "op_code",
            MetaFn::MapKeys => "map_keys",
            MetaFn::Parent => "parent",
            MetaFn::PeekSymbol => "peek_symbol",
            MetaFn::SkipNewlines => "skip_newlines",
            MetaFn::NameText => "name_text",
            MetaFn::LayerOf => "layer_of",
            MetaFn::StaticData => "static_data",
            MetaFn::FileOf => "file_of",
            MetaFn::IsPub => "is_pub",
            MetaFn::FileText => "file_text",
            MetaFn::UsesFile => "uses_file",
            MetaFn::BindJumps => "bind_jumps",
            MetaFn::BeforeReturns => "before_returns",
        }
    }

    pub fn from_name(s: &str) -> Option<MetaFn> {
        MetaFn::ALL.into_iter().find(|f| f.name() == s)
    }

    /// Argüman sayısı (tasarım §7 tablosu); kontratın ilk argümanı olan `cur`
    /// dahil.
    pub fn arity(self) -> u32 {
        match self {
            MetaFn::Block | MetaFn::NewLabel | MetaFn::NewName | MetaFn::List | MetaFn::Layer | MetaFn::Map => 0,
            MetaFn::ParseExpr
            | MetaFn::ParseBlock
            | MetaFn::ParseIdent
            | MetaFn::Declared
            | MetaFn::Int
            | MetaFn::Name
            | MetaFn::ExprStmt
            | MetaFn::Label
            | MetaFn::Goto
            | MetaFn::Return
            | MetaFn::ListLen
            | MetaFn::ChildCount
            | MetaFn::IntValue
            | MetaFn::TypeOf
            | MetaFn::ParseType
            | MetaFn::Kind
            | MetaFn::KindCode
            | MetaFn::Op
            | MetaFn::OpCode
            | MetaFn::MapKeys
            | MetaFn::Parent
            | MetaFn::SkipNewlines
            | MetaFn::LayerOf
            | MetaFn::FileOf
            | MetaFn::IsPub => 1,
            MetaFn::ExpectWord
            | MetaFn::ExpectSymbol
            | MetaFn::PeekWord
            | MetaFn::PeekSymbol
            | MetaFn::Call
            | MetaFn::Let
            | MetaFn::Assign
            | MetaFn::IfNotGoto
            | MetaFn::BlockPush
            | MetaFn::ListPush
            | MetaFn::ListGet
            | MetaFn::Error
            | MetaFn::Is
            | MetaFn::Child
            | MetaFn::NameEq
            | MetaFn::OpEq
            | MetaFn::SetType
            | MetaFn::Replace
            | MetaFn::MapGet
            | MetaFn::MapHas
            | MetaFn::Load
            | MetaFn::LetBuf
            | MetaFn::StaticBuf
            | MetaFn::UsesFile
            | MetaFn::BeforeReturns => 2,
            MetaFn::Binary | MetaFn::MapSet | MetaFn::Store | MetaFn::NameText | MetaFn::StaticData | MetaFn::FileText | MetaFn::BindJumps => 3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yeni_metafn_adlari() {
        assert_eq!(MetaFn::from_name("child_count"), Some(MetaFn::ChildCount), "child_count tanınmalı");
        assert_eq!(MetaFn::ChildCount.arity(), 1, "child_count bir argüman alır");
        assert_eq!(MetaFn::from_name("map_set"), Some(MetaFn::MapSet), "map_set tanınmalı");
        assert_eq!(MetaFn::MapSet.arity(), 3, "map_set üç argüman alır");
        assert_eq!(MetaFn::from_name("layer"), Some(MetaFn::Layer), "layer tanınmalı");
        assert_eq!(MetaFn::Layer.arity(), 0, "layer argüman almaz");
        // 00-ortak tablosu: (ad, arity)
        let tablo = [
            ("is", 2), ("child_count", 1), ("child", 2), ("int_value", 1), ("name_eq", 2),
            ("op_eq", 2), ("type_of", 1), ("set_type", 2), ("replace", 2), ("layer", 0),
            ("map", 0), ("map_get", 2), ("map_set", 3), ("map_has", 2), ("load", 2),
            ("store", 3), ("parse_type", 1), ("let_buf", 2), ("static_buf", 2),
        ];
        for (ad, arity) in tablo {
            let f = MetaFn::from_name(ad).unwrap_or_else(|| panic!("`{ad}` tanınmalı"));
            assert_eq!(f.name(), ad, "ad gidiş-dönüş tutmalı");
            assert_eq!(f.arity(), arity, "`{ad}` arity yanlış");
        }
        assert_eq!(MetaFn::ALL.len(), 63, "27 eski + 19 M4-1 + 6 M4-1b + 3 M4-3 + 6 M5 + 1 B1.5 + 1 B2 işlevi olmalı");
    }

    #[test]
    fn yeni_metafn_adlari_m4b() {
        // M4-1b 00-ortak tablosu: (ad, arity)
        let tablo = [("kind", 1), ("kind_code", 1), ("op", 1), ("op_code", 1), ("map_keys", 1), ("parent", 1)];
        for (ad, arity) in tablo {
            let f = MetaFn::from_name(ad).unwrap_or_else(|| panic!("`{ad}` tanınmalı"));
            assert_eq!(f.name(), ad, "ad gidiş-dönüş tutmalı");
            assert_eq!(f.arity(), arity, "`{ad}` arity yanlış");
        }
    }

    #[test]
    fn yeni_metafn_adlari_m43() {
        // M4-3 00-ortak "Rust eklemesi": (ad, arity)
        for (ad, arity) in [("peek_symbol", 2), ("skip_newlines", 1), ("name_text", 3)] {
            let f = MetaFn::from_name(ad).unwrap_or_else(|| panic!("`{ad}` tanınmalı"));
            assert_eq!(f.name(), ad, "ad gidiş-dönüş tutmalı");
            assert_eq!(f.arity(), arity, "`{ad}` arity yanlış");
        }
    }

    #[test]
    fn yeni_metafn_adlari_b15() {
        // B1.5 00-ortak sözleşmesi: bind_jumps(blok, kir, devam).
        let f = MetaFn::from_name("bind_jumps").expect("`bind_jumps` tanınmalı");
        assert_eq!((f.name(), f.arity()), ("bind_jumps", 3), "ad ve arity sözleşmedeki gibi olmalı");
        assert!(MetaFn::ALL.contains(&f), "ALL listesinde olmalı");
    }

    #[test]
    fn yeni_metafn_adlari_m5() {
        // M5 00-ortak sözleşmesi: (ad, arity)
        for (ad, arity) in [("layer_of", 1), ("static_data", 3), ("file_of", 1), ("is_pub", 1), ("file_text", 3), ("uses_file", 2)] {
            let f = MetaFn::from_name(ad).unwrap_or_else(|| panic!("`{ad}` tanınmalı"));
            assert_eq!(f.name(), ad, "ad gidiş-dönüş tutmalı");
            assert_eq!(f.arity(), arity, "`{ad}` arity yanlış");
        }
    }
}
