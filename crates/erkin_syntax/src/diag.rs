//! Teşhis kataloğu. Kullanıcıya gösterilen bütün teşhis metinleri yalnız
//! bu modüldeki kurucularda durur; başka hiçbir yerde metin yazılmaz.

use crate::lexer::Tok;
use crate::span::Span;

/// Tek bir teşhis: kod, Türkçe mesaj ve (varsa) kaynak konumu.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub span: Option<Span>,
}

impl Diagnostic {
    /// `hata[KOD]: mesaj` ve konum varsa `  --> yol:satır:sütun` satırı.
    pub fn render(&self, path: &str) -> String {
        let mut out = format!("hata[{}]: {}\n", self.code, self.message);
        if let Some(s) = self.span {
            out.push_str(&format!("  --> {}:{}:{}\n", path, s.line, s.col));
        }
        out
    }
}

/// Bir belirteci `expected` teşhislerinin "bulundu" kısmı için tarif eder.
pub fn describe(tok: &Tok) -> String {
    match tok {
        Tok::Ident(n) => format!("`{n}`"),
        Tok::Int(_) => "sayı".to_string(),
        Tok::Str(_) => "dize".to_string(),
        Tok::At => "`@`".to_string(),
        Tok::LParen => "`(`".to_string(),
        Tok::RParen => "`)`".to_string(),
        Tok::LBrace => "`{`".to_string(),
        Tok::RBrace => "`}`".to_string(),
        Tok::LBracket => "`[`".to_string(),
        Tok::RBracket => "`]`".to_string(),
        Tok::Op(o) => format!("`{o}`"),
        Tok::Comma => "`,`".to_string(),
        Tok::Eq => "`=`".to_string(),
        Tok::Newline => "satır sonu".to_string(),
        Tok::Other(c) => format!("`{c}`"),
        Tok::Eof => "dosya sonu".to_string(),
    }
}

fn at(code: &'static str, message: String, span: Span) -> Diagnostic {
    Diagnostic { code, message, span: Some(span) }
}

fn bare(code: &'static str, message: String) -> Diagnostic {
    Diagnostic { code, message, span: None }
}

pub fn unexpected_char(c: char, span: Span) -> Diagnostic {
    at("E0001", format!("beklenmeyen karakter `{c}`"), span)
}

pub fn unterminated_string(span: Span) -> Diagnostic {
    at("E0002", "kapanmamış dize".to_string(), span)
}

pub fn unknown_escape(c: char, span: Span) -> Diagnostic {
    at("E0003", format!("bilinmeyen kaçış `\\{c}`"), span)
}

pub fn number_overflow(text: &str, span: Span) -> Diagnostic {
    at("E0004", format!("sayı 64 bite sığmıyor: `{text}`"), span)
}

pub fn expected(what: &str, found: &str, span: Span) -> Diagnostic {
    at("E0005", format!("{what} bekleniyordu, {found} bulundu"), span)
}

pub fn not_in_core_yet(word: &str, span: Span) -> Diagnostic {
    at("E0006", format!("`{word}` çekirdekte yok; bir kontrat gerektirir"), span)
}

/// Sahipsiz kelime: çekirdekte yok ve hiçbir kontrat sahiplenmiyor.
pub fn no_contract_for(word: &str, span: Span) -> Diagnostic {
    at(
        "E0006",
        format!("`{word}` sözdizimini tanıyan bir kontrat yok; config.erkin'deki `contracts` listesine eklemeyi unuttun mu?"),
        span,
    )
}

pub fn unknown_name(name: &str, span: Span) -> Diagnostic {
    at("E0007", format!("tanımsız ad: `{name}`"), span)
}

pub fn duplicate_name(name: &str, span: Span) -> Diagnostic {
    at("E0008", format!("ad zaten tanımlı: `{name}`"), span)
}

pub fn arity(name: &str, expected: usize, found: usize, span: Span) -> Diagnostic {
    at("E0009", format!("`{name}` {expected} argüman bekliyor, {found} verildi"), span)
}

pub fn missing_main() -> Diagnostic {
    bare("E0010", "`main` fonksiyonu yok".to_string())
}

pub fn layer_too_low(config: &str, found: &str, span: Span) -> Diagnostic {
    at("E0011", format!("config katmanı `{config}`, kaynak ise `{found}` katmanını istiyor"), span)
}

pub fn unknown_layer(name: &str, span: Span) -> Diagnostic {
    at("E0012", format!("tanınmayan katman: `{name}`"), span)
}

pub fn len_needs_string(span: Span) -> Diagnostic {
    at("E0013", "`len` yalnız dize sabiti alır".to_string(), span)
}

pub fn too_many_syscall_args(n: usize, span: Span) -> Diagnostic {
    at("E0014", format!("syscall en fazla 6 argüman alır, {n} verildi"), span)
}

pub fn config_unknown_key(key: &str, span: Span) -> Diagnostic {
    at("E0020", format!("bilinmeyen config anahtarı: `{key}`"), span)
}

pub fn config_bad_value(key: &str, value: &str, span: Span) -> Diagnostic {
    at("E0021", format!("`{key}` için geçersiz değer: `{value}`"), span)
}

pub fn with_bad_option(key: &str, value: &str) -> Diagnostic {
    bare("E0021", format!("`with` için geçersiz seçenek: `-{key}:{value}` (M1'de yalnız `-layer:metal|sys|app|script`)"))
}

pub fn run_takes_no_to() -> Diagnostic {
    bare("E0021", "`run` çıktı dizini almaz; `to` kullanılamaz".to_string())
}

pub fn io(path: &str, err: impl std::fmt::Display) -> Diagnostic {
    bare("E0030", format!("`{path}` okunamadı/yazılamadı: {err}"))
}

pub fn project_entry_missing(path: &str) -> Diagnostic {
    bare("E0031", format!("giriş dosyası yok: `{path}`"))
}

pub fn invalid_project_name(name: &str) -> Diagnostic {
    bare("E0032", format!("geçersiz proje adı: `{name}`; yalnız `a-z`, `0-9`, `_` ve `-` kullanılabilir"))
}

pub fn path_exists(path: &str) -> Diagnostic {
    bare("E0033", format!("`{path}` zaten var; hiçbir şey ezilmedi"))
}

pub fn no_value(name: &str, span: Span) -> Diagnostic {
    at("E0034", format!("`{name}` değer üretmez; bir ifadenin içinde kullanılamaz"), span)
}

pub fn unknown_label(name: &str, span: Span) -> Diagnostic {
    at("E0035", format!("tanımsız etiket: `{name}`"), span)
}

pub fn static_is_address(name: &str, span: Span) -> Diagnostic {
    at("E0036", format!("`{name}` bir `static` ya da tampon; adı zaten adrestir: atanamaz ve `&` alınamaz"), span)
}

pub fn raw_byte_range(value: u64, span: Span) -> Diagnostic {
    at("E0037", format!("`raw` baytı 0..=255 olmalı, {value} verildi"), span)
}

pub fn bad_clobber(name: &str, span: Span) -> Diagnostic {
    at("E0038", format!("`clobbers` içinde geçersiz yazmaç: `{name}` (bilinmiyor ya da çerçeve ona dayanıyor: `rsp`/`rbp` yazılamaz)"), span)
}

pub fn static_size_zero(name: &str, span: Span) -> Diagnostic {
    at("E0039", format!("`static {name}` boyutu sıfır olamaz"), span)
}

/// `let ad[N]`: N sıfırdan büyük bir tamsayı literali olmalı (E0039'un yerel eşi).
pub fn let_buf_size(name: &str, span: Span) -> Diagnostic {
    at("E0039", format!("`let {name}[..]` boyutu sıfırdan büyük bir tamsayı literali olmalı"), span)
}

/// `/` ve `%`: çekirdek okur, anlamını bir tür kontratı verir.
pub fn op_without_contract(op: &str, span: Span) -> Diagnostic {
    at(
        "E0006",
        format!("`{op}` işlecini anlamlandıran bir kontrat yok; config.erkin'deki `contracts` listesine `types` eklemeyi unuttun mu?"),
        span,
    )
}

/// `program` kancalarından sonra hâlâ duran tür işareti (`: T`, `-> T`).
pub fn type_without_contract(span: Span) -> Diagnostic {
    at(
        "E0052",
        "tür işaretini anlamlandıran bir kontrat yok; config.erkin'deki `contracts` listesine `types` eklemeyi unuttun mu?".to_string(),
        span,
    )
}

/// `program` kancalarından sonra hâlâ duran biçim: `kind` ∈ {"`.` alan erişimi",
/// "`[]` indeks", "`as` dönüşümü"}.
pub fn form_without_contract(kind: &str, span: Span) -> Diagnostic {
    at(
        "E0053",
        format!("{kind} biçimini anlamlandıran bir kontrat yok; config.erkin'deki `contracts` listesine `types` eklemeyi unuttun mu?"),
        span,
    )
}

/// Üst seviye bildirim hiçbir `program` kancasınca işlenmedi.
pub fn decl_without_program(keyword: &str, contract: &str, span: Span) -> Diagnostic {
    at("E0054", format!("`{keyword}` bildirimi `{contract}` kontratının `program` kancası tarafından işlenmedi"), span)
}

/// `what`: `meta.`, `base.` ya da `contract`.
pub fn outside_contract(what: &str, span: Span) -> Diagnostic {
    at("E0040", format!("`{what}` yalnız kontrat dosyasında anlamlıdır"), span)
}

pub fn core_word_owned(word: &str, span: Span) -> Diagnostic {
    at("E0043", format!("`{word}` çekirdek kelimesidir; bir kontrat onu sahiplenemez"), span)
}

pub fn word_owned_twice(word: &str, first: &str, second: &str, span: Span) -> Diagnostic {
    at("E0044", format!("`{word}` kelimesini iki kontrat sahipleniyor: `{first}` ve `{second}`"), span)
}

/// `searched`: aranan yolların tamamı, aranma sırasıyla.
pub fn contract_not_found(name: &str, searched: &[String], span: Span) -> Diagnostic {
    at("E0046", format!("kontrat bulunamadı: `{name}`; aranan yollar: {}", searched.join(", ")), span)
}

pub fn extends_not_found(contract: &str, target: &str, searched: &[String], span: Span) -> Diagnostic {
    at(
        "E0047",
        format!("`{contract}` kontratının `extends` hedefi bulunamadı: `{target}`; aranan yollar: {}", searched.join(", ")),
        span,
    )
}

/// `base.<kanca>` çağrısı: alttaki kontrat yok ya da o kancayı yazmamış.
pub fn base_hook_missing(contract: &str, hook: &str, span: Span) -> Diagnostic {
    at("E0047", format!("`{contract}` kontratında `base.{hook}` çağrılamaz: alttaki kontrat yok ya da `{hook}` kancası yok"), span)
}

/// Ad başvurusuyla bulunan dosyada başka bir kontrat adı bildirilmiş (`foo.erkin` içinde `contract bar`).
pub fn contract_name_mismatch(file: &str, expected: &str, found: &str, span: Span) -> Diagnostic {
    at("E0051", format!("`{file}` dosyası `{expected}` kontratı olarak aranırken içinde `{found}` bildirilmiş; ad dosya adıyla aynı olmalı"), span)
}

/// Bir kontratın açtığı koddaki çekirdek hatasının mesajına kaynağı belirten not ekler.
pub fn in_contract_code(mut d: Diagnostic, contract: &str) -> Diagnostic {
    d.message.push_str(&format!(" (`{contract}` kontratının açtığı kodda)"));
    d
}

/// Konumu olmayan bir kontrat teşhisine hangi kontrat dosyasından geldiğini ekler.
pub fn in_contract_file(mut d: Diagnostic, file: &str) -> Diagnostic {
    d.message.push_str(&format!(" (kontrat dosyası: {file})"));
    d
}

pub fn self_uses(name: &str, span: Span) -> Diagnostic {
    at("E0048", format!("`{name}` kontratı kendini `uses` ile kullanıyor"), span)
}

/// `chain`: döngüyü oluşturan kontrat adları, ilk ad sonda tekrarlanmış (`a → b → a`).
pub fn uses_cycle(chain: &[String], span: Span) -> Diagnostic {
    at("E0049", format!("`uses` döngüsü: {}", chain.join(" → ")), span)
}

/// Meta çağrısına yanlış türde tutamaç geldi. Çağrı kaynağı bilinmiyorsa `span` boş olur.
pub fn bad_handle(contract: &str, func: &str, expected: &str, span: Option<Span>) -> Diagnostic {
    Diagnostic {
        code: "E0050",
        message: format!("`{contract}` kontratında `meta.{func}`: {expected} bekleniyordu"),
        span,
    }
}

/// `at` ile aynı, ama konum isteğe bağlı: IR'da konum bilgisi yoktur.
fn maybe_at(code: &'static str, message: String, span: Option<Span>) -> Diagnostic {
    Diagnostic { code, message, span }
}

pub fn contract_forbidden_op(contract: &str, func: &str, what: &str) -> Diagnostic {
    bare("E0041", format!("`{contract}` kontratı derleme anında `{what}` kullanamaz (`{func}` işlevinde)"))
}

pub fn contract_step_limit(contract: &str, limit: u64) -> Diagnostic {
    bare("E0042", format!("`{contract}` kontratı sınırı aştı: tek kanca çağrısında en fazla {limit} adım ve en fazla 100000 iç içe çağrı yapılabilir"))
}

/// Kontratın kendi hatası (`meta.error`); `span` tutamacın kaynak konumudur.
pub fn contract_error(contract: &str, message: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0045", format!("`{contract}` kontratı: {message}"), span)
}

/// Yalnız `program` kancasına ait bir meta işlevi başka bir kancada çağrıldı.
pub fn meta_program_only(contract: &str, func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0045", format!("`{contract}` kontratı: `meta.{func}` yalnız `program` kancasında kullanılabilir"), span)
}

pub fn contract_bad_address(contract: &str, addr: u64) -> Diagnostic {
    bare("E0045", format!("`{contract}` kontratı: kontrat geçersiz bellek adresi: {addr:#x}"))
}

pub fn contract_div_zero(contract: &str) -> Diagnostic {
    bare("E0045", format!("`{contract}` kontratı: sıfıra bölme"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kontrat_dosyasi_notu_eklenir() {
        let d = in_contract_file(contract_forbidden_op("k", "lower", "syscall"), "src/contracts/k.erkin");
        assert!(d.message.ends_with("(kontrat dosyası: src/contracts/k.erkin)"), "{}", d.message);
    }

    #[test]
    fn acilan_kodda_not_eklenir() {
        let d = in_contract_code(unknown_name("x", Span { line: 2, col: 3 }), "while");
        assert!(d.message.ends_with("(`while` kontratının açtığı kodda)"), "{}", d.message);
        assert_eq!(d.code, "E0007", "kod değişmemeli");
    }

    #[test]
    fn render_konumlu() {
        let d = unknown_name("x", Span { line: 3, col: 7 });
        assert_eq!(
            d.render("src/a.erkin"),
            "hata[E0007]: tanımsız ad: `x`\n  --> src/a.erkin:3:7\n",
            "konumlu teşhis iki satır olmalı"
        );
    }

    #[test]
    fn render_konumsuz() {
        let d = missing_main();
        assert_eq!(d.render("a.erkin"), "hata[E0010]: `main` fonksiyonu yok\n");
    }

    #[test]
    fn her_kurucu_kendi_kodunu_tasir() {
        let s = Span { line: 1, col: 1 };
        let kodlar = [
            (unexpected_char('#', s).code, "E0001"),
            (unterminated_string(s).code, "E0002"),
            (unknown_escape('q', s).code, "E0003"),
            (number_overflow("99", s).code, "E0004"),
            (expected("`}`", "sonu", s).code, "E0005"),
            (not_in_core_yet("while", s).code, "E0006"),
            (unknown_name("x", s).code, "E0007"),
            (duplicate_name("x", s).code, "E0008"),
            (arity("f", 1, 2, s).code, "E0009"),
            (missing_main().code, "E0010"),
            (layer_too_low("metal", "sys", s).code, "E0011"),
            (unknown_layer("kernel", s).code, "E0012"),
            (len_needs_string(s).code, "E0013"),
            (too_many_syscall_args(7, s).code, "E0014"),
            (config_unknown_key("arch", s).code, "E0020"),
            (config_bad_value("target", "arm64", s).code, "E0021"),
            (io("a", "yok").code, "E0030"),
            (project_entry_missing("a/src/a.erkin").code, "E0031"),
            (invalid_project_name("A b").code, "E0032"),
            (path_exists("p").code, "E0033"),
            (no_value("store8", s).code, "E0034"),
            (unknown_label("top", s).code, "E0035"),
            (static_is_address("buf", s).code, "E0036"),
            (raw_byte_range(300, s).code, "E0037"),
            (bad_clobber("rsp", s).code, "E0038"),
            (static_size_zero("buf", s).code, "E0039"),
            (outside_contract("meta", s).code, "E0040"),
            (core_word_owned("if", s).code, "E0043"),
            (word_owned_twice("for", "a", "b", s).code, "E0044"),
            (contract_not_found("for", &["a".to_string()], s).code, "E0046"),
            (extends_not_found("for", "x", &["a".to_string()], s).code, "E0047"),
            (self_uses("for", s).code, "E0048"),
            (uses_cycle(&["a".to_string(), "b".to_string(), "a".to_string()], s).code, "E0049"),
            (bad_handle("for", "parse_expr", "ifade", Some(s)).code, "E0050"),
            (no_contract_for("while", s).code, "E0006"),
            (let_buf_size("b", s).code, "E0039"),
            (op_without_contract("/", s).code, "E0006"),
            (type_without_contract(s).code, "E0052"),
            (form_without_contract("`[]` indeks", s).code, "E0053"),
            (decl_without_program("struct", "types", s).code, "E0054"),
        ];
        for (kod, beklenen) in kodlar {
            assert_eq!(kod, beklenen, "kurucu yanlış kod döndürdü");
        }
    }

    #[test]
    fn kontrat_motoru_kurucu_kodlari() {
        let s = Span { line: 1, col: 1 };
        assert_eq!(contract_forbidden_op("while", "f", "syscall").code, "E0041");
        assert_eq!(contract_step_limit("while", 10).code, "E0042");
        assert_eq!(contract_error("while", "m", Some(s)).code, "E0045");
        assert_eq!(contract_error("while", "m", Some(s)).span, Some(s), "kontrat hatası verilen konumu taşımalı");
        assert_eq!(contract_bad_address("while", 0).code, "E0045");
        assert_eq!(contract_div_zero("while").code, "E0045");
        let p = meta_program_only("types", "child", Some(s));
        assert_eq!(p.code, "E0045");
        assert_eq!(p.span, Some(s), "program-only teşhisi konumu taşımalı");
        assert!(p.message.contains("meta.child") && p.message.contains("program"), "mesaj işlevi ve kancayı anmalı: {}", p.message);
    }

    #[test]
    fn mesajlar_degerleri_icerir() {
        let s = Span { line: 1, col: 1 };
        assert!(not_in_core_yet("while", s).message.contains("while"));
        assert!(arity("f", 1, 2, s).message.contains('f'));
        assert!(layer_too_low("metal", "sys", s).message.contains("sys"));
        assert!(no_value("store8", s).message.contains("store8"));
        assert!(unknown_label("top", s).message.contains("top"));
        assert!(raw_byte_range(300, s).message.contains("300"));
        assert!(bad_clobber("rsp", s).message.contains("rsp"));
        assert!(no_contract_for("while", s).message.contains("contracts"), "ipucu `contracts` anmalı");
        let yollar = ["src/contracts/x.erkin".to_string(), "~/.erkin/contracts/x.erkin".to_string()];
        let m = contract_not_found("x", &yollar, s).message;
        assert!(m.contains("src/contracts/x.erkin") && m.contains("~/.erkin/contracts/x.erkin"), "aranan yollar listelenmeli: {m}");
        assert!(type_without_contract(s).message.contains("types"), "E0052 ipucu `types` anmalı");
        assert!(form_without_contract("`as` dönüşümü", s).message.contains("`as` dönüşümü"));
        assert!(op_without_contract("%", s).message.contains('%') && op_without_contract("%", s).message.contains("types"));
        let m = decl_without_program("struct", "types", s).message;
        assert!(m.contains("struct") && m.contains("types") && m.contains("program"), "kelime ve kontrat anılmalı: {m}");
        assert!(static_is_address("b", s).message.contains("tampon"), "E0036 tamponu da anmalı");
        assert!(uses_cycle(&["a".to_string(), "b".to_string(), "a".to_string()], s).message.contains("a → b → a"));
    }
}
