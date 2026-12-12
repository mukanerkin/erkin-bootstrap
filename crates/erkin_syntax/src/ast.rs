//! Soyut sözdizimi ağacı (çekirdek).

use crate::span::Span;

/// Bir kaynak dosya ya da birleşik program: `@katman` satırları, `use`, `static`lar ve fonksiyonlar.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub layers: Vec<(String, Span)>,
    pub statics: Vec<StaticDef>,
    pub functions: Vec<FnDef>,
    /// Üst seviye kontrat biçimleri; yalnız `program` kancaları görür.
    pub decls: Vec<Decl>,
    /// Kontratlara devredilen biçimler: (kelimenin kaynak konumu, kontrat adı).
    pub expansions: Vec<(Span, String)>,
    /// `use a, b` satırındaki dosya adları ve konumları.
    pub uses: Vec<(String, Span)>,
    /// Birleşik programın dosya tablosu (indeks = `Span.file`); tek dosyada boş.
    pub files: Vec<FileInfo>,
    /// `const AD = değer` tanımları (B1.5). Birleştirme onları kancalardan önce yerine koyar ve
    /// listeyi boşaltır; kontratlar ve `lower` `const` görmez.
    pub consts: Vec<ConstDef>,
}

/// `[pub] const AD = değer`: yalnız üst seviyede.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstDef {
    pub name: String,
    pub value: ConstValue,
    pub public: bool,
    /// `const` kelimesinin konumu.
    pub span: Span,
    /// Adın konumu.
    pub name_span: Span,
}

/// `const` değeri: çekirdek hesap yapmaz, yalnız bu biçimler yazılır.
#[derive(Debug, Clone, PartialEq)]
pub enum ConstValue {
    /// Tamsayı literali ya da karakter sabiti.
    Int(u64, Span),
    /// `-literal`; yerine konduğunda yine `-literal` olur (tür kontratının literal kuralı için).
    Neg(u64, Span),
    /// Başka bir `const` adı.
    Name(String, Span),
}

/// Birleşik programda bir kaynak dosya: modül adı, yolu ve `@katman`'ı.
#[derive(Debug, Clone, PartialEq)]
pub struct FileInfo {
    pub module: String,
    pub path: String,
    pub layer: Option<String>,
}

/// Bir kontrat dosyası: `@katman` satırları ve tam bir `contract` bildirimi.
#[derive(Debug, Clone, PartialEq)]
pub struct ContractFile {
    pub layers: Vec<(String, Span)>,
    pub contract: ContractDef,
}

/// B2: profil dosyası `profile <ad> { contracts [..]  forbid [..] }`.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileFile {
    pub name: String,
    /// Adın konumu.
    pub name_span: Span,
    /// Getirilen kontratlar, yazıldığı sırayla.
    pub contracts: Vec<(String, Span)>,
    /// Yasaklanan yetenekler.
    pub forbid: Vec<(String, Span)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExtendsTarget {
    Name(String),
    Path(String),
}

/// `contract ad [extends ..] { keywords/uses/provides/libs/parse/lower/fn }`.
#[derive(Debug, Clone, PartialEq)]
pub struct ContractDef {
    pub name: String,
    pub extends: Option<(ExtendsTarget, Span)>,
    pub keywords: Vec<(String, Span)>,
    pub uses: Vec<(String, Span)>,
    /// B2: `provides [heap]`: kontratın sağladığı yetenekler (profilin `forbid`'i bunlara bakar).
    pub provides: Vec<(String, Span)>,
    /// B2: `libs [mem]`: açılan kodun dayandığı kütüphane modülleri (`use` yolu biçiminde).
    pub libs: Vec<(String, Span)>,
    /// `FnDef.name == "parse"`, tek parametre.
    pub parse_hook: Option<FnDef>,
    /// `FnDef.name == "lower"`, tek parametre.
    pub lower_hook: Option<FnDef>,
    /// `FnDef.name == "program"`, tek parametre.
    pub program_hook: Option<FnDef>,
    pub helpers: Vec<FnDef>,
    pub span: Span,
}

/// `static ad[boyut]`: BSS'te `boyut` baytlık sıfırlı alan; `static ad: T`: türlü
/// (anlamı bir kontrattan gelir). `size` ile `ty`'den tam biri `Some`'dır.
#[derive(Debug, Clone, PartialEq)]
pub struct StaticDef {
    pub name: String,
    pub size: Option<u64>,
    /// `static ad[AD]`: boyut yerinde yazılan `const` adı; birleştirme `size`'a çevirir.
    pub size_const: Option<(String, Span)>,
    pub ty: Option<TypeExpr>,
    /// `static ad[N] = [b0, ..]`: öğeler ve konumları; aralık ve sayı denetimi `lower`'da.
    pub init: Option<Vec<(u64, Span)>>,
    /// Türlü `static ad: T = ..`; anlamını (ve indirmesini) bir kontrat verir.
    pub init_expr: Option<StaticInit>,
    /// `pub static`
    pub public: bool,
    pub span: Span,
}

/// Türlü static'in ilk değeri: `= 5` ya da `= [a, b, c]` (liste yalnız burada okunur).
#[derive(Debug, Clone, PartialEq)]
pub enum StaticInit {
    Scalar(Expr),
    /// Öğeler ve `[` konumu.
    List(Vec<Expr>, Span),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FnDef {
    pub name: String,
    pub params: Vec<String>,
    /// `params` ile aynı uzunlukta; işaretsiz parametre `None`.
    pub param_types: Vec<Option<TypeExpr>>,
    /// `params` ile aynı uzunlukta; her parametre adının konumu.
    pub param_spans: Vec<Span>,
    /// `-> T`
    pub ret: Option<TypeExpr>,
    pub body: Vec<Stmt>,
    /// `pub fn`
    pub public: bool,
    pub span: Span,
}

/// Tür ifadesi: `ad` · `*T` · `[T; N]`. Çekirdek okur, anlamlandırmaz.
#[derive(Debug, Clone, PartialEq)]
pub enum TypeExpr {
    Name(String, Span),
    Ptr(Box<TypeExpr>, Span),
    Array(Box<TypeExpr>, u64, Span),
    /// `[T; AD]`: boyutu bir `const` adı; birleştirme `Array`'e çevirir, kontratlar görmez.
    ArrayConst(Box<TypeExpr>, String, Span),
}

impl TypeExpr {
    pub fn span(&self) -> Span {
        match self {
            TypeExpr::Name(_, s) | TypeExpr::Ptr(_, s) | TypeExpr::Array(_, _, s) | TypeExpr::ArrayConst(_, _, s) => *s,
        }
    }
}

/// Üst seviye kontrat biçimi (`struct P { .. }` gibi): kelime, sahibi kontrat ve
/// kontratın `parse` kancasının okuduğu biçim.
#[derive(Debug, Clone, PartialEq)]
pub struct Decl {
    pub keyword: String,
    pub contract: String,
    pub form: Form,
    /// `pub` ile başlayan bildirim (`pub struct ..`); görünürlüğü kontrat uygular.
    pub public: bool,
    pub span: Span,
}

/// Bir bildirimin ayrıştırılmış biçimi.
#[derive(Debug, Clone, PartialEq)]
pub enum Form {
    Int(u64, Span),
    Name(String, Span),
    Expr(Expr),
    Type(TypeExpr),
    List(Vec<Form>, Span),
    Block(Vec<Stmt>, Span),
}

/// Tekli işleçler: `-x`, `~x`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnOp {
    Neg,
    Not,
}

/// İkili işleçler. Hepsi işaretsizdir; işaretli olanlar adla yazılır.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    /// `&&`: kısa devreli mantıksal ve; sonuç 0 ya da 1.
    LogAnd,
    /// `||`: kısa devreli mantıksal veya; sonuç 0 ya da 1.
    LogOr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    /// `let ad [: T] [= e]`; `value` `None` ise `ty` `Some`'dır.
    Let { name: String, ty: Option<TypeExpr>, value: Option<Expr>, span: Span },
    /// `let ad[N]`: yığında N baytlık sıfırlı tampon; `ad` adresidir. `let ad[AD]`'de
    /// `size_const` boyut yerinde yazılan `const` adıdır; birleştirme `size`'a çevirir.
    LetBuf { name: String, size: u64, size_const: Option<(String, Span)>, span: Span },
    Assign { name: String, value: Expr, span: Span },
    /// `yer = e`; `place` bir `Field` ya da `Index`'tir.
    Set { place: Expr, value: Expr, span: Span },
    Return { value: Expr, span: Span },
    Expr(Expr),
    /// `else if` → `els = Some(vec![Stmt::If { .. }])`.
    If { cond: Expr, then: Vec<Stmt>, els: Option<Vec<Stmt>>, span: Span },
    Label { name: String, span: Span },
    Goto { name: String, span: Span },
    /// Aralık denetimi (0..=255) ve yazmaç denetimi indirmede yapılır.
    Raw { bytes: Vec<(u64, Span)>, clobbers: Vec<(String, Span)>, span: Span },
    /// `break`: çekirdek okur, anlamı döngü kontratından (`meta.bind_jumps`); kalırsa E0073.
    Break(Span),
    /// `continue`: `break` gibi.
    Continue(Span),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(u64, Span),
    Str(Vec<u8>, Span),
    Name(String, Span),
    Call { name: String, args: Vec<Expr>, span: Span },
    Unary { op: UnOp, expr: Box<Expr>, span: Span },
    Binary { op: BinOp, lhs: Box<Expr>, rhs: Box<Expr>, span: Span },
    /// `&ad`
    AddrOf(String, Span),
    /// `&ad.f`, `&ad[i]`, `&ad.f[i].g` (M4-3): `place` sonek zinciridir (`Field`/`Index`).
    /// Çekirdek anlamlandırmaz; bir kontrat (`types`) çevirir, kalırsa E0053.
    AddrOfPlace { place: Box<Expr>, span: Span },
    /// `meta.ad(..)` / `base.ad(..)`; yalnız kontrat dosyasında. `ns`: "meta" | "base".
    QualCall { ns: String, name: String, args: Vec<Expr>, span: Span },
    /// `e.ad`
    Field { base: Box<Expr>, name: String, span: Span },
    /// `e[i]`
    Index { base: Box<Expr>, index: Box<Expr>, span: Span },
    /// `e as T`
    Cast { expr: Box<Expr>, ty: TypeExpr, span: Span },
}
