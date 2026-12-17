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
    /// `error[KOD]: mesaj` ve konum varsa `  --> yol:satır:sütun` satırı.
    pub fn render(&self, path: &str) -> String {
        let mut out = format!("error[{}]: {}\n", self.code, self.message);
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

/// `uncle new`: ad bir tanımlayıcı değil (giriş dosyasının modül adı olur). `suggestion`:
/// `-` yerine `_` ile geçerli olan ad.
pub fn invalid_new_name(name: &str, suggestion: Option<&str>) -> Diagnostic {
    let hint = suggestion.map(|s| format!("; öneri: `{s}`")).unwrap_or_default();
    bare("E0032", format!("geçersiz proje adı: `{name}`; ad küçük harf ya da `_` ile başlar, yalnız `a-z`, `0-9` ve `_` içerir (giriş dosyası `src/<ad>.erkin` bir modüldür){hint}"))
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

/// `program` kancalarından sonra hâlâ duran `&e.f` / `&e[i]` (M4-3).
pub fn addr_place_without_contract(span: Span) -> Diagnostic {
    form_without_contract("`&` alan/indeks adresi", span)
}

/// Üst seviye bildirim hiçbir `program` kancasınca işlenmedi.
pub fn decl_without_program(keyword: &str, contract: &str, span: Span) -> Diagnostic {
    at("E0054", format!("`{keyword}` bildirimi `{contract}` kontratının `program` kancası tarafından işlenmedi"), span)
}

// ---- M5: çok dosyalı projeler ve ilk değerli static (E0055–E0064) ----

/// `use` satırında dosya adı yerine başka bir şey (boş liste, sonda virgül, anahtar kelime).
pub fn use_syntax(found: &str, span: Span) -> Diagnostic {
    at("E0055", format!("`use` satırında dosya adı bekleniyordu, {found} bulundu (biçim: `use a, b/c`)"), span)
}

/// `use a//b`: yolda boş parça (iki `/` arasında ad yok).
pub fn use_empty_part(span: Span) -> Diagnostic {
    at("E0055", "`use` yolunda boş parça: iki `/` arasında dosya ya da dizin adı olmalı (biçim: `use a/b`)".to_string(), span)
}

/// `use a / b`: yol parçaları arasında boşluk.
pub fn use_path_gap(span: Span) -> Diagnostic {
    at("E0055", "`use` yolunda `/` parçalara bitişik yazılır (biçim: `use a/b`, boşluksuz)".to_string(), span)
}

/// `use` dosyanın başında değil ya da ikinci kez yazılmış.
pub fn use_misplaced(span: Span) -> Diagnostic {
    at("E0055", "`use` yalnız dosyanın başında, `@katman` satırlarından sonra ve en fazla bir kez yazılır".to_string(), span)
}

/// `searched`: aranan bütün yollar, arama sırasıyla (proje `src/`, sonra `lib` kademeleri).
pub fn use_missing_file(module: &str, searched: &[String], span: Span) -> Diagnostic {
    let list: Vec<String> = searched.iter().map(|p| format!("`{p}`")).collect();
    at("E0056", format!("`use {module}`: dosya bulunamadı (aranan: {})", list.join(", ")), span)
}

pub fn use_self(module: &str, span: Span) -> Diagnostic {
    at("E0057", format!("`{module}` dosyası kendini `use` ediyor"), span)
}

/// Başka dosyanın `pub` adı, o dosya `use` edilmeden kullanılmış.
pub fn name_not_used(name: &str, module: &str, span: Span) -> Diagnostic {
    at("E0058", format!("`{name}` `{module}` dosyasında tanımlı ama bu dosya onu `use` etmiyor; ipucu: `use {module}` ekle"), span)
}

/// Başka dosyanın `pub` olmayan adı.
pub fn name_private(name: &str, module: &str, span: Span) -> Diagnostic {
    at("E0059", format!("`{name}` `{module}` dosyasına özel; başka dosyadan kullanmak için `pub` olmalı"), span)
}

/// Aynı `pub` ad iki dosyada: `span` biri, öteki mesajda `yol:satır:sütun` olarak.
pub fn pub_duplicate(name: &str, span: Span, other_path: &str, other: Span) -> Diagnostic {
    at("E0060", format!("`{name}` iki dosyada `pub` olarak tanımlı; öteki tanım: {other_path}:{}:{}", other.line, other.col), span)
}

/// Dosyanın özel adı, `use` edilen dosyanın `pub` adıyla aynı.
pub fn ambiguous_name(name: &str, module: &str, span: Span) -> Diagnostic {
    at("E0061", format!("`{name}` belirsiz: hem bu dosyanın özel adı hem `use` edilen `{module}` dosyasının `pub` adı"), span)
}

/// `entry`: giriş dosyasının yolu.
pub fn main_outside_entry(entry: &str, span: Span) -> Diagnostic {
    at("E0062", format!("`main` yalnız giriş dosyasında (`{entry}`) tanımlanır"), span)
}

pub fn pub_main(span: Span) -> Diagnostic {
    at("E0062", "`main` `pub` olamaz; giriş fonksiyonu başka dosyaya açılmaz".to_string(), span)
}

/// `src/` altında `.erkin` olmayan dosya ya da adı tanımlayıcı olmayan dosya/dizin.
pub fn unknown_src_entry(path: &str) -> Diagnostic {
    bare(
        "E0063",
        format!("`src/` altında tanınmayan dosya ya da dizin: `{path}` (yalnız adı tanımlayıcı olan `.erkin` dosyaları ve dizinler, `contracts/` ve `config.erkin` olur)"),
    )
}

pub fn static_init_byte(name: &str, value: u64, span: Span) -> Diagnostic {
    at("E0064", format!("`{name}` ilk değerinde {value} bir bayta (0..=255) sığmıyor"), span)
}

pub fn static_init_too_many(name: &str, count: usize, size: u64, span: Span) -> Diagnostic {
    at("E0064", format!("`{name}` için {count} ilk değer verildi; boyut {size} bayt"), span)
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
        message: format!("`{contract}` kontratında `meta.{func}`: beklenen: {expected} bekleniyordu"),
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

// ---- E0045: meta-VM iç hataları (IR'da konum yok) ----

/// `idiv` MIN / -1: x86 #DE verir; VM çökmek yerine bunu üretir.
pub fn meta_signed_div_overflow(contract: &str) -> Diagnostic {
    bare("E0045", format!("`{contract}` kontratı: işaretli bölme taşması"))
}

pub fn meta_stack_empty(contract: &str) -> Diagnostic {
    bare("E0045", format!("`{contract}` kontratı: değer yığını boş (bozuk IR)"))
}

pub fn meta_unknown_function(contract: &str, func: usize) -> Diagnostic {
    bare("E0045", format!("`{contract}` kontratı: tanımsız işlev numarası {func}"))
}

/// Kontrat içi işlev yanlış sayıda argümanla çağrıldı.
pub fn meta_fn_arity(contract: &str, func: &str, expected: u64, found: usize) -> Diagnostic {
    bare("E0045", format!("`{contract}` kontratı: `{func}` {expected} argüman alır, {found} verildi"))
}

pub fn meta_unknown_ir_label(contract: &str, label: u64) -> Diagnostic {
    bare("E0045", format!("`{contract}` kontratı: tanımsız etiket {label} (bozuk IR)"))
}

/// `meta.*` işlevi yanlış sayıda argümanla çağrıldı.
pub fn meta_call_arity(contract: &str, func: &str, expected: u64, found: u64) -> Diagnostic {
    bare("E0045", format!("`{contract}` kontratı: `meta.{func}` {expected} argüman alır, {found} verildi"))
}

// ---- E0045: kanca eksikliği ----

pub fn contract_no_lower_hook(contract: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` kontratı: `lower` kancası yok; bu kelime deyim olarak kullanılamaz"), span)
}

pub fn contract_no_parse_hook(contract: &str, word: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` kontratı: `{word}` üst seviyede kullanıldı ama `{contract}` kontratının `parse` kancası yok"), span)
}

pub fn contract_no_hooks(contract: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` kontratı: kontratın `lower` ya da `program` kancası yok"), span)
}

// ---- E0045: meta API kullanım hataları ----

pub fn meta_no_cursor(contract: &str, func: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` kontratı: `meta.{func}` imleç olmadan çağrıldı"), span)
}

pub fn meta_bad_width(contract: &str, func: &str, width: u64, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` kontratı: `meta.{func}`: genişlik 8, 16, 32 ya da 64 olmalı, {width} verildi"), span)
}

/// `meta.binary`'ye verilen işleç adı tanınmadı.
pub fn meta_unknown_binop(contract: &str, op: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` kontratı: bilinmeyen işleç `{op}`"), span)
}

pub fn meta_list_index(contract: &str, index: u64, len: usize, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` kontratı: `meta.list_get`: indeks {index} liste uzunluğunu ({len}) aşıyor"), span)
}

/// `meta.is` / `meta.kind_code`'a verilen düğüm türü adı tanınmadı.
pub fn meta_unknown_kind(contract: &str, func: &str, name: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` kontratı: `meta.{func}`: bilinmeyen düğüm türü `{name}`"), span)
}

pub fn meta_unknown_op_code(contract: &str, name: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` kontratı: `meta.op_code`: bilinmeyen işleç `{name}`"), span)
}

/// Sayı kodu dağıtıcısına başka bir işlev yönlendirildi (iç tutarlılık).
pub fn meta_not_code_fn(contract: &str, func: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` kontratı: `meta.{func}` sayı kodu işlevi değil"), span)
}

// ---- B1.5: yazım kolaylıkları (E0071–E0073) ----

/// `''`: karakter sabiti boş.
pub fn char_empty(span: Span) -> Diagnostic {
    at("E0071", "boş karakter sabiti: tırnakların arasında tek bir karakter olmalı (`'a'`)".to_string(), span)
}

/// `'a` satır ya da dosya sonunda kapanmadı.
pub fn char_unterminated(span: Span) -> Diagnostic {
    at("E0071", "kapanmamış karakter sabiti: `'` aynı satırda kapanmalı".to_string(), span)
}

/// `'ab'`: birden fazla karakter.
pub fn char_too_long(span: Span) -> Diagnostic {
    at("E0071", "karakter sabiti tek karakter alır; birden fazlası için dize (`\"..\"`) kullan".to_string(), span)
}

/// `'ü'`, `'\t'` (sekme karakterinin kendisi): tek basılabilir ASCII baytı değil.
pub fn char_not_byte(c: char, span: Span) -> Diagnostic {
    at(
        "E0071",
        format!("karakter sabiti tek bir basılabilir ASCII baytı (0x20–0x7E) ya da kaçış olmalı; `{}` değil", c.escape_debug()),
        span,
    )
}

/// `const X = <işlem>`: değer tamsayı, karakter, `-tamsayı` ya da başka bir `const` adı olmalı.
pub fn const_bad_value(name: &str, span: Span) -> Diagnostic {
    at(
        "E0072",
        format!("`{name}` const değeri tamsayı literali, karakter sabiti, `-literal` ya da başka bir `const` adı olmalı (çekirdek hesap yapmaz)"),
        span,
    )
}

/// `const A = B`, `const B = A`: çözülemeyen zincir.
pub fn const_cycle(name: &str, span: Span) -> Diagnostic {
    at("E0072", format!("`{name}` const değeri kendine dayanıyor: `const` döngüsü"), span)
}

/// Kontrat dosyasında `const`.
pub fn const_in_contract(span: Span) -> Diagnostic {
    at("E0072", "`const` kontrat dosyasında yazılamaz; yalnız uygulama dosyalarının üst seviyesinde".to_string(), span)
}

/// Fonksiyon gövdesinde `const`.
pub fn const_not_top_level(span: Span) -> Diagnostic {
    at("E0072", "`const` yalnız üst seviyede yazılır (fonksiyon gövdesinde değil)".to_string(), span)
}

/// `W = 3`, `&W`: `const` bir değerdir.
pub fn const_is_value(name: &str, span: Span) -> Diagnostic {
    at("E0036", format!("`{name}` bir `const`; değeri derlemede yerine konur: atanamaz ve `&` alınamaz"), span)
}

/// `static b[x]`, `let b[x]`, `[T; x]`: boyut adı bir `const` değil (ya da sıfırdan büyük değil).
pub fn size_needs_const(name: &str, span: Span) -> Diagnostic {
    at("E0039", format!("boyut olarak yazılan `{name}` sıfırdan büyük değerli bir `const` olmalı"), span)
}

/// Kancalardan sonra kalan `break`/`continue`.
pub fn jump_outside_loop(word: &str, span: Span) -> Diagnostic {
    at(
        "E0073",
        format!("`{word}` bir döngünün içinde değil; ipucu: `while`/`for` config.erkin'deki `contracts` listesinde mi?"),
        span,
    )
}

// ---- B2: profiller (E0074–E0075) ----

/// Profilin `forbid` listesindeki bir yeteneği sağlayan kontrat projeye girdi (doğrudan, profilden
/// ya da `uses`/`extends` zinciriyle). Konum config'teki `profile` değeridir; `with` ile
/// verilmişse konumsuz.
pub fn capability_forbidden(profile: &str, contract: &str, capability: &str, span: Option<Span>) -> Diagnostic {
    Diagnostic {
        code: "E0074",
        message: format!("`{profile}` profili `{capability}` yeteneğini yasaklıyor ama `{contract}` kontratı onu sağlıyor (`provides [{capability}]`)"),
        span,
    }
}

/// Profil dosyası hiçbir kademede yok.
pub fn profile_not_found(name: &str, searched: &[String], span: Option<Span>) -> Diagnostic {
    Diagnostic { code: "E0075", message: format!("profil bulunamadı: `{name}`; aranan yollar: {}", searched.join(", ")), span }
}

/// Profil dosyasının sözdizimi: `profile <ad> { contracts [..]  forbid [..] }`.
pub fn profile_syntax(what: &str, span: Span) -> Diagnostic {
    at("E0075", format!("profil dosyası: {what}; biçim `profile <ad> {{ contracts [..]  forbid [..] }}`"), span)
}

/// Profil dosyasının adı ile içindeki `profile <ad>` farklı.
pub fn profile_name_mismatch(file: &str, want: &str, got: &str, span: Span) -> Diagnostic {
    at("E0075", format!("`{file}` dosyası `{want}` profilini tanımlamalı, `{got}` değil (dosya adı = profil adı)"), span)
}

// ---- B0: meta-VM'in program kipi (`target = vm`, E0065–E0070) ----
// `func`: hatanın olduğu fonksiyonun kullanıcıya görünen adı (iç önek gizlenmiş).

/// x86-64 Linux sistem çağrısı numarasının bilinen adı (E0066 mesajı için).
fn syscall_name(nr: u64) -> Option<&'static str> {
    Some(match nr {
        0 => "read",
        1 => "write",
        2 => "open",
        3 => "close",
        4 => "stat",
        5 => "fstat",
        6 => "lstat",
        7 => "poll",
        8 => "lseek",
        9 => "mmap",
        10 => "mprotect",
        11 => "munmap",
        12 => "brk",
        13 => "rt_sigaction",
        14 => "rt_sigprocmask",
        16 => "ioctl",
        17 => "pread64",
        18 => "pwrite64",
        19 => "readv",
        20 => "writev",
        21 => "access",
        22 => "pipe",
        23 => "select",
        24 => "sched_yield",
        25 => "mremap",
        32 => "dup",
        33 => "dup2",
        35 => "nanosleep",
        39 => "getpid",
        41 => "socket",
        42 => "connect",
        43 => "accept",
        44 => "sendto",
        45 => "recvfrom",
        49 => "bind",
        50 => "listen",
        56 => "clone",
        57 => "fork",
        59 => "execve",
        60 => "exit",
        61 => "wait4",
        62 => "kill",
        63 => "uname",
        72 => "fcntl",
        74 => "fsync",
        76 => "truncate",
        77 => "ftruncate",
        78 => "getdents",
        79 => "getcwd",
        80 => "chdir",
        82 => "rename",
        83 => "mkdir",
        84 => "rmdir",
        87 => "unlink",
        89 => "readlink",
        90 => "chmod",
        96 => "gettimeofday",
        102 => "getuid",
        110 => "getppid",
        186 => "gettid",
        201 => "time",
        217 => "getdents64",
        228 => "clock_gettime",
        230 => "clock_nanosleep",
        231 => "exit_group",
        257 => "openat",
        262 => "newfstatat",
        293 => "pipe2",
        318 => "getrandom",
        _ => return None,
    })
}

fn in_fn(func: &str) -> String {
    format!(" (`{func}` fonksiyonunda)")
}

pub fn vm_raw(func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0065", format!("`vm` hedefi `raw` çalıştıramaz; makine koduna özgü baytlar yorumlanamaz{}", in_fn(func)), span)
}

pub fn vm_unknown_syscall(nr: u64, func: &str, span: Option<Span>) -> Diagnostic {
    let name = syscall_name(nr).map_or(String::new(), |n| format!(" (`{n}`)"));
    maybe_at("E0066", format!("vm: taklit edilmeyen sistem çağrısı {nr}{name}{}", in_fn(func)), span)
}

/// `bits`: desteklenmeyen bayrak bitleri.
pub fn vm_open_flags(bits: u64, func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at(
        "E0066",
        format!("vm: `open` bayrağı desteklenmiyor: {bits:#x} (yalnız O_RDONLY, O_WRONLY, O_RDWR, O_CREAT, O_TRUNC, O_APPEND){}", in_fn(func)),
        span,
    )
}

pub fn vm_mmap_form(prot: u64, flags: u64, fd: u64, off: u64, func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at(
        "E0066",
        format!(
            "vm: `mmap` biçimi desteklenmiyor: koruma {prot:#x}, bayraklar {flags:#x}, fd {}, ofset {off} (yalnız `mmap(0, n, 3, 0x22, -1, 0)`: okunur-yazılır, özel, anonim){}",
            fd as i64,
            in_fn(func)
        ),
        span,
    )
}

pub fn vm_munmap_partial(addr: u64, len: u64, func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0066", format!("vm: `munmap({addr:#x}, {len})` bir bölgenin yalnız bir kısmını kaldırıyor; vm bölgeleri bütün olarak kaldırır{}", in_fn(func)), span)
}

/// `write`: yazma mı okuma mı; `len`: erişilen bayt sayısı.
pub fn vm_bad_access(write: bool, len: u64, addr: u64, func: &str, span: Option<Span>) -> Diagnostic {
    let kind = if write { "yazma" } else { "okuma" };
    maybe_at("E0067", format!("vm: geçersiz bellek erişimi: {len} bayt {kind}, adres {addr:#x}{}", in_fn(func)), span)
}

pub fn vm_div_zero(func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0068", format!("vm: sıfıra bölme{}", in_fn(func)), span)
}

pub fn vm_signed_div_overflow(func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0068", format!("vm: işaretli bölme taşması (en küçük sayı / -1){}", in_fn(func)), span)
}

/// `callee`: çağrılırken yığını taşıran fonksiyon.
pub fn vm_stack_overflow(callee: &str, func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0069", format!("vm: yığın taştı: çerçeveler 8 MiB'ı aştı, `{callee}` çağrılırken{}", in_fn(func)), span)
}

pub fn vm_compile_only() -> Diagnostic {
    bare("E0070", "`vm` hedefi yalnız `run` ve `test` ile çalışır; `compile` makine kodu hedefi ister".to_string())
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
        let d = in_contract_code(unknown_name("x", Span::new(2, 3)), "while");
        assert!(d.message.ends_with("(`while` kontratının açtığı kodda)"), "{}", d.message);
        assert_eq!(d.code, "E0007", "kod değişmemeli");
    }

    #[test]
    fn render_konumlu() {
        let d = unknown_name("x", Span::new(3, 7));
        assert_eq!(
            d.render("src/a.erkin"),
            "error[E0007]: tanımsız ad: `x`\n  --> src/a.erkin:3:7\n",
            "konumlu teşhis iki satır olmalı"
        );
    }

    #[test]
    fn render_konumsuz() {
        let d = missing_main();
        assert_eq!(d.render("a.erkin"), "error[E0010]: `main` fonksiyonu yok\n");
    }

    #[test]
    fn her_kurucu_kendi_kodunu_tasir() {
        let s = Span::new(1, 1);
        let kodlar = [
            (capability_forbidden("p", "k", "heap", None).code, "E0074"),
            (profile_not_found("p", &[], None).code, "E0075"),
            (profile_syntax("x", s).code, "E0075"),
            (profile_name_mismatch("p.erkin", "p", "q", s).code, "E0075"),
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
            (invalid_new_name("a-b", Some("a_b")).code, "E0032"),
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
    fn yeni_teshis_kodlari() {
        let s = Span::new(4, 9);
        let durumlar = [
            (use_syntax("`fn`", s), "E0055", "fn"),
            (use_misplaced(s), "E0055", "use"),
            (use_missing_file("ozet", &["src/ozet.erkin".into(), "/ev/.erkin/lib/ozet.erkin".into()], s), "E0056", "`src/ozet.erkin`, `/ev/.erkin/lib/ozet.erkin`"),
            (use_self("nesne", s), "E0057", "nesne"),
            (name_not_used("yaz", "nesne", s), "E0058", "use nesne"),
            (name_private("yardimci", "nesne", s), "E0059", "`yardimci` `nesne` dosyasına özel"),
            (pub_duplicate("yaz", s, "src/b.erkin", Span::new(7, 3)), "E0060", "src/b.erkin:7:3"),
            (ambiguous_name("yaz", "nesne", s), "E0061", "nesne"),
            (main_outside_entry("src/p.erkin", s), "E0062", "src/p.erkin"),
            (pub_main(s), "E0062", "pub"),
            (static_init_byte("t", 256, s), "E0064", "256"),
            (static_init_too_many("t", 5, 4, s), "E0064", "4"),
        ];
        for (d, kod, parca) in durumlar {
            assert_eq!(d.code, kod, "yanlış kod: {}", d.message);
            assert!(d.message.contains(parca), "{kod} mesajı `{parca}` içermeli: {}", d.message);
            assert_eq!(d.span, Some(s), "{kod} konum taşımalı");
        }
        let d = unknown_src_entry("src/notlar.txt");
        assert_eq!((d.code, d.span), ("E0063", None), "E0063 konumsuz");
        assert!(d.message.contains("src/notlar.txt"), "yol anılmalı: {}", d.message);
    }

    #[test]
    fn kontrat_motoru_kurucu_kodlari() {
        let s = Span::new(1, 1);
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
        let s = Span::new(1, 1);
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

    /// M4-1b Görev 3: `diag.rs` dışından taşınan metinler kelimesi kelimesine
    /// korunur. Beklenen metinler taşınmadan önceki çağrı yerlerinden alındı.
    #[test]
    fn tasinan_kontrat_metinleri_aynen_korunur() {
        let s = Span::new(2, 5);
        let durumlar: [(Diagnostic, &str, &str, Option<Span>); 17] = [
            (meta_signed_div_overflow("k"), "E0045", "`k` kontratı: işaretli bölme taşması", None),
            (meta_stack_empty("k"), "E0045", "`k` kontratı: değer yığını boş (bozuk IR)", None),
            (meta_unknown_function("k", 7), "E0045", "`k` kontratı: tanımsız işlev numarası 7", None),
            (meta_fn_arity("k", "f", 2, 3), "E0045", "`k` kontratı: `f` 2 argüman alır, 3 verildi", None),
            (meta_unknown_ir_label("k", 4), "E0045", "`k` kontratı: tanımsız etiket 4 (bozuk IR)", None),
            (meta_call_arity("k", "child", 2, 1), "E0045", "`k` kontratı: `meta.child` 2 argüman alır, 1 verildi", None),
            (contract_no_lower_hook("k", s), "E0045", "`k` kontratı: `lower` kancası yok; bu kelime deyim olarak kullanılamaz", Some(s)),
            (contract_no_parse_hook("k", "struct", s), "E0045", "`k` kontratı: `struct` üst seviyede kullanıldı ama `k` kontratının `parse` kancası yok", Some(s)),
            (contract_no_hooks("k", s), "E0045", "`k` kontratı: kontratın `lower` ya da `program` kancası yok", Some(s)),
            (meta_no_cursor("k", "expect_word", s), "E0045", "`k` kontratı: `meta.expect_word` imleç olmadan çağrıldı", Some(s)),
            (meta_bad_width("k", "load", 12, s), "E0045", "`k` kontratı: `meta.load`: genişlik 8, 16, 32 ya da 64 olmalı, 12 verildi", Some(s)),
            (meta_unknown_binop("k", "**", s), "E0045", "`k` kontratı: bilinmeyen işleç `**`", Some(s)),
            (meta_list_index("k", 5, 2, s), "E0045", "`k` kontratı: `meta.list_get`: indeks 5 liste uzunluğunu (2) aşıyor", Some(s)),
            (meta_unknown_kind("k", "kind_code", "yok", s), "E0045", "`k` kontratı: `meta.kind_code`: bilinmeyen düğüm türü `yok`", Some(s)),
            (meta_unknown_op_code("k", "**", s), "E0045", "`k` kontratı: `meta.op_code`: bilinmeyen işleç `**`", Some(s)),
            (meta_not_code_fn("k", "child", s), "E0045", "`k` kontratı: `meta.child` sayı kodu işlevi değil", Some(s)),
            (bad_handle("k", "child", "düğüm", Some(s)), "E0050", "`k` kontratında `meta.child`: beklenen: düğüm bekleniyordu", Some(s)),
        ];
        for (d, kod, metin, konum) in durumlar {
            assert_eq!(d.code, kod, "yanlış kod: {}", d.message);
            assert_eq!(d.message, metin, "taşınan metin değişmemeli");
            assert_eq!(d.span, konum, "konum korunmalı: {}", d.message);
        }
    }

    #[test]
    fn yeni_teshis_kodlari_b15() {
        let s = Span::new(3, 8);
        let durumlar = [
            (char_empty(s), "E0071", vec!["boş"]),
            (char_unterminated(s), "E0071", vec!["kapanmamış"]),
            (char_too_long(s), "E0071", vec!["tek"]),
            (char_not_byte('ü', s), "E0071", vec!["ü", "bayt"]),
            (const_bad_value("W", s), "E0072", vec!["`W`", "tamsayı"]),
            (const_cycle("A", s), "E0072", vec!["`A`", "döngü"]),
            (const_in_contract(s), "E0072", vec!["kontrat"]),
            (const_not_top_level(s), "E0072", vec!["üst seviye"]),
            (const_is_value("W", s), "E0036", vec!["`W`", "const"]),
            (size_needs_const("n", s), "E0039", vec!["`n`", "const"]),
            (jump_outside_loop("break", s), "E0073", vec!["`break`", "while", "for", "contracts"]),
        ];
        for (d, kod, parcalar) in durumlar {
            assert_eq!(d.code, kod, "yanlış kod: {}", d.message);
            for p in parcalar {
                assert!(d.message.contains(p), "{kod} mesajı `{p}` içermeli: {}", d.message);
            }
            assert_eq!(d.span, Some(s), "{kod} konum taşımalı");
        }
    }

    #[test]
    fn yeni_teshis_kodlari_b0() {
        let s = Some(Span::new(12, 9));
        let durumlar = [
            (vm_raw("kur", s), "E0065", vec!["raw", "`kur` fonksiyonunda"]),
            (vm_unknown_syscall(39, "main", s), "E0066", vec!["39", "getpid", "`main` fonksiyonunda"]),
            (vm_unknown_syscall(999, "main", s), "E0066", vec!["999"]),
            (vm_open_flags(0x10000, "ac", s), "E0066", vec!["open", "0x10000", "`ac` fonksiyonunda"]),
            (vm_mmap_form(3, 0x21, u64::MAX, 0, "m", s), "E0066", vec!["mmap", "0x21"]),
            (vm_munmap_partial(0x1000, 16, "m", s), "E0066", vec!["munmap", "0x1000"]),
            (vm_bad_access(false, 8, 0x1f40, "topla", s), "E0067", vec!["geçersiz bellek erişimi", "8 bayt okuma", "0x1f40", "(`topla` fonksiyonunda)"]),
            (vm_bad_access(true, 1, 0x10, "f", s), "E0067", vec!["1 bayt yazma", "0x10"]),
            (vm_div_zero("bol", s), "E0068", vec!["sıfıra bölme", "`bol` fonksiyonunda"]),
            (vm_signed_div_overflow("bol", s), "E0068", vec!["taşma"]),
            (vm_stack_overflow("derin", "f", s), "E0069", vec!["yığın taştı", "8 MiB", "`derin`", "`f` fonksiyonunda"]),
        ];
        for (d, kod, parcalar) in durumlar {
            assert_eq!(d.code, kod, "yanlış kod: {}", d.message);
            for p in parcalar {
                assert!(d.message.contains(p), "{kod} mesajı `{p}` içermeli: {}", d.message);
            }
            assert_eq!(d.span, s, "{kod} konum taşımalı");
        }
        assert!(vm_bad_access(false, 8, 0x1f40, "f", s).message.starts_with("vm: "), "VM teşhisleri `vm:` ile başlar");
        let d = vm_compile_only();
        assert_eq!((d.code, d.span), ("E0070", None), "E0070 konumsuz");
        assert!(d.message.contains("run") && d.message.contains("test"), "E0070 `run` ve `test`'i anmalı: {}", d.message);
    }
}
