//! Diagnostic catalogue. Every diagnostic text shown to the user lives only in the
//! constructors of this module; no text is written anywhere else.

use crate::lexer::Tok;
use crate::span::Span;

/// A single diagnostic: code, English message and (if any) source location.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub span: Option<Span>,
}

impl Diagnostic {
    /// `error[CODE]: message`, plus a `  --> path:line:col` line when there is a location.
    pub fn render(&self, path: &str) -> String {
        let mut out = format!("error[{}]: {}\n", self.code, self.message);
        if let Some(s) = self.span {
            out.push_str(&format!("  --> {}:{}:{}\n", path, s.line, s.col));
        }
        out
    }
}

/// Describes a token for the "found" part of `expected` diagnostics.
pub fn describe(tok: &Tok) -> String {
    match tok {
        Tok::Ident(n) => format!("`{n}`"),
        Tok::Int(_) | Tok::Float(_) => "a number".to_string(),
        Tok::Str(_) => "a string".to_string(),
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
        Tok::Newline => "end of line".to_string(),
        Tok::Other(c) => format!("`{c}`"),
        Tok::Eof => "end of file".to_string(),
    }
}

fn at(code: &'static str, message: String, span: Span) -> Diagnostic {
    Diagnostic { code, message, span: Some(span) }
}

fn bare(code: &'static str, message: String) -> Diagnostic {
    Diagnostic { code, message, span: None }
}

pub fn unexpected_char(c: char, span: Span) -> Diagnostic {
    at("E0001", format!("unexpected character `{c}`"), span)
}

pub fn unterminated_string(span: Span) -> Diagnostic {
    at("E0002", "unterminated string".to_string(), span)
}

pub fn unknown_escape(c: char, span: Span) -> Diagnostic {
    at("E0003", format!("unknown escape `\\{c}`"), span)
}

pub fn number_overflow(text: &str, span: Span) -> Diagnostic {
    at("E0004", format!("number does not fit in 64 bits: `{text}`"), span)
}

pub fn expected(what: &str, found: &str, span: Span) -> Diagnostic {
    at("E0005", format!("expected {what}, found {found}"), span)
}

pub fn not_in_core_yet(word: &str, span: Span) -> Diagnostic {
    at("E0006", format!("`{word}` is not in the core; it needs a contract"), span)
}

/// An unowned word: not in the core and no contract claims it.
pub fn no_contract_for(word: &str, span: Span) -> Diagnostic {
    at(
        "E0006",
        format!("no contract recognises the `{word}` syntax; did you forget to add it to the `contracts` list in config.erkin?"),
        span,
    )
}

pub fn unknown_name(name: &str, span: Span) -> Diagnostic {
    at("E0007", format!("undefined name: `{name}`"), span)
}

pub fn duplicate_name(name: &str, span: Span) -> Diagnostic {
    at("E0008", format!("name already defined: `{name}`"), span)
}

pub fn arity(name: &str, expected: usize, found: usize, span: Span) -> Diagnostic {
    at("E0009", format!("`{name}` expects {expected} arguments, {found} given"), span)
}

pub fn missing_main() -> Diagnostic {
    bare("E0010", "no `main` function".to_string())
}

pub fn layer_too_low(config: &str, found: &str, span: Span) -> Diagnostic {
    at("E0011", format!("the config layer is `{config}`, but the source requires the `{found}` layer"), span)
}

pub fn unknown_layer(name: &str, span: Span) -> Diagnostic {
    at("E0012", format!("unknown layer: `{name}`"), span)
}

pub fn len_needs_string(span: Span) -> Diagnostic {
    at("E0013", "`len` takes only a string literal".to_string(), span)
}

pub fn too_many_syscall_args(n: usize, span: Span) -> Diagnostic {
    at("E0014", format!("syscall takes at most 6 arguments, {n} given"), span)
}

pub fn config_unknown_key(key: &str, span: Span) -> Diagnostic {
    at("E0020", format!("unknown config key: `{key}`"), span)
}

pub fn config_bad_value(key: &str, value: &str, span: Span) -> Diagnostic {
    at("E0021", format!("invalid value for `{key}`: `{value}`"), span)
}

pub fn with_bad_option(key: &str, value: &str) -> Diagnostic {
    bare("E0021", format!("invalid option for `with`: `-{key}:{value}` (in M1 only `-layer:metal|sys|app|script`)"))
}

pub fn run_takes_no_to() -> Diagnostic {
    bare("E0021", "`run` takes no output directory; `to` cannot be used".to_string())
}

pub fn io(path: &str, err: impl std::fmt::Display) -> Diagnostic {
    bare("E0030", format!("could not read/write `{path}`: {err}"))
}

pub fn project_entry_missing(path: &str) -> Diagnostic {
    bare("E0031", format!("entry file missing: `{path}`"))
}

pub fn invalid_project_name(name: &str) -> Diagnostic {
    bare("E0032", format!("invalid project name: `{name}`; only `a-z`, `0-9`, `_` and `-` may be used"))
}

/// `uncle new`: the name is not an identifier (it becomes the entry file's module name).
/// `suggestion`: the name made valid by using `_` instead of `-`.
pub fn invalid_new_name(name: &str, suggestion: Option<&str>) -> Diagnostic {
    let hint = suggestion.map(|s| format!("; suggestion: `{s}`")).unwrap_or_default();
    bare("E0032", format!("invalid project name: `{name}`; a name starts with a lowercase letter or `_` and contains only `a-z`, `0-9` and `_` (the entry file `src/<name>.erkin` is a module){hint}"))
}

pub fn path_exists(path: &str) -> Diagnostic {
    bare("E0033", format!("`{path}` already exists; nothing was overwritten"))
}

pub fn no_value(name: &str, span: Span) -> Diagnostic {
    at("E0034", format!("`{name}` produces no value; it cannot be used inside an expression"), span)
}

pub fn unknown_label(name: &str, span: Span) -> Diagnostic {
    at("E0035", format!("undefined label: `{name}`"), span)
}

pub fn static_is_address(name: &str, span: Span) -> Diagnostic {
    at("E0036", format!("`{name}` is a `static` or a buffer; its name is already an address: it cannot be assigned and `&` cannot be taken"), span)
}

pub fn function_is_address(name: &str, span: Span) -> Diagnostic {
    at("E0036", format!("`{name}` is a function; it cannot be assigned (`&{name}` is its address)"), span)
}

pub fn raw_byte_range(value: u64, span: Span) -> Diagnostic {
    at("E0037", format!("a `raw` byte must be 0..=255, {value} given"), span)
}

pub fn bad_clobber(name: &str, span: Span) -> Diagnostic {
    at("E0038", format!("invalid register in `clobbers`: `{name}` (unknown, or the frame depends on it: `rsp`/`rbp` cannot be written)"), span)
}

pub fn static_size_zero(name: &str, span: Span) -> Diagnostic {
    at("E0039", format!("the size of `static {name}` cannot be zero"), span)
}

/// `let name[N]`: N must be an integer literal greater than zero (the local twin of E0039).
pub fn let_buf_size(name: &str, span: Span) -> Diagnostic {
    at("E0039", format!("the size of `let {name}[..]` must be an integer literal greater than zero"), span)
}

/// `/` and `%`: the core reads them, a type contract gives them meaning.
pub fn op_without_contract(op: &str, span: Span) -> Diagnostic {
    at(
        "E0006",
        format!("no contract gives meaning to the `{op}` operator; did you forget to add `types` to the `contracts` list in config.erkin?"),
        span,
    )
}

/// A type annotation (`: T`, `-> T`) still present after the `program` hooks.
pub fn type_without_contract(span: Span) -> Diagnostic {
    at(
        "E0052",
        "no contract gives meaning to the type annotation; did you forget to add `types` to the `contracts` list in config.erkin?".to_string(),
        span,
    )
}

/// A form still present after the `program` hooks: `kind` ∈ {"`.` field access",
/// "`[]` index", "`as` conversion"}.
pub fn form_without_contract(kind: &str, span: Span) -> Diagnostic {
    at(
        "E0053",
        format!("no contract gives meaning to the {kind} form; did you forget to add `types` to the `contracts` list in config.erkin?"),
        span,
    )
}

/// `&e.f` / `&e[i]` still present after the `program` hooks (M4-3).
pub fn addr_place_without_contract(span: Span) -> Diagnostic {
    form_without_contract("`&` field/index address", span)
}

/// A top-level declaration that no `program` hook handled.
pub fn decl_without_program(keyword: &str, contract: &str, span: Span) -> Diagnostic {
    at("E0054", format!("the `{keyword}` declaration was not handled by the `program` hook of the `{contract}` contract"), span)
}

// ---- M5: multi-file projects and initialised statics (E0055–E0064) ----

/// Step 4.5: a core feature (`types`, `while`, `for`, `match`, `enum`) named in a `contracts` list or a profile.
pub fn core_contract_listed(name: &str, span: Option<Span>) -> Diagnostic {
    Diagnostic {
        code: "E0082",
        message: format!(
            "`{name}` is part of the core since step 4.5 and is always on; remove it from the `contracts` list (a project needs no entry for `types`, `while`, `for`, `match` or `enum`)"
        ),
        span,
    }
}

/// `use lib { a, b }` names something the library does not export (`pub`).
pub fn use_name_not_exported(name: &str, module: &str, span: Span) -> Diagnostic {
    at("E0083", format!("`{name}` is not exported by `{module}`: the file `{module}` has no `pub` item of that name (in `use {module} {{ … }}`)"), span)
}

/// `use lib { }`: a selective `use` that lists nothing.
pub fn use_empty_list(module: &str, span: Span) -> Diagnostic {
    at("E0084", format!("the list in `use {module} {{ }}` is empty; list the names to use, or write `use {module}` for all of its `pub` names"), span)
}

/// A name that `module` exports but the file's `use module {{ … }}` does not list (the unknown-name case of a selective `use`).
pub fn name_not_listed(name: &str, module: &str, span: Span) -> Diagnostic {
    at(
        "E0058",
        format!("unknown name `{name}`: `{module}` exports it, but the `use {module} {{ … }}` line of this file does not list it; hint: add `{name}` to that list"),
        span,
    )
}

/// Step 4.5 (§1.6): `lib.name` where the used file `lib` has no `pub` item `name`.
pub fn qualified_unknown(name: &str, module: &str, span: Span) -> Diagnostic {
    at("E0085", format!("unknown name `{module}.{name}`: the file `{module}` has no `pub` function, static, constant or type `{name}`"), span)
}

/// Step 4.5 (§1.6): a bare name that two (or more) used libraries export; `modules` are the libraries in file order.
pub fn ambiguous_use(name: &str, modules: &[&str], span: Span) -> Diagnostic {
    let named: Vec<String> = modules.iter().map(|m| format!("`{m}`")).collect();
    let forms: Vec<String> = modules.iter().map(|m| format!("`{m}.{name}`")).collect();
    at(
        "E0086",
        format!("`{name}` is exported by {}; write {} to say which one", named.join(" and "), forms.join(" or ")),
        span,
    )
}

/// Step 4.5 (§1.6): a local, parameter, static, function or constant named like a library the file `use`s, which would make
/// `name.x` ambiguous between the library and a struct value.
pub fn library_name_taken(name: &str, what: &str, span: Span) -> Diagnostic {
    at("E0087", format!("`{name}` is the name of a library this file `use`s, so it cannot also name {what}; `{name}.x` always means the library's `x` (rename it)"), span)
}

/// Something other than a file name in a `use` line (empty list, trailing comma, keyword).
pub fn use_syntax(found: &str, span: Span) -> Diagnostic {
    at("E0055", format!("expected a file name in the `use` line, found {found} (form: `use a, b/c`)"), span)
}

/// `use a//b`: an empty part in the path (no name between two `/`).
pub fn use_empty_part(span: Span) -> Diagnostic {
    at("E0055", "empty part in a `use` path: there must be a file or directory name between two `/` (form: `use a/b`)".to_string(), span)
}

/// `use a / b`: whitespace between path parts.
pub fn use_path_gap(span: Span) -> Diagnostic {
    at("E0055", "in a `use` path, `/` is written right next to the parts (form: `use a/b`, no spaces)".to_string(), span)
}

/// `use` not at the start of the file, or written a second time.
pub fn use_misplaced(span: Span) -> Diagnostic {
    at("E0055", "`use` may only appear at the start of the file, after the `@layer` lines, and at most once".to_string(), span)
}

/// `searched`: every path searched, in search order (project `src/`, then the `lib` tiers).
pub fn use_missing_file(module: &str, searched: &[String], span: Span) -> Diagnostic {
    let list: Vec<String> = searched.iter().map(|p| format!("`{p}`")).collect();
    at("E0056", format!("`use {module}`: file not found (searched: {})", list.join(", ")), span)
}

pub fn use_self(module: &str, span: Span) -> Diagnostic {
    at("E0057", format!("the file `{module}` uses itself"), span)
}

/// Another file's `pub` name used without `use`-ing that file.
pub fn name_not_used(name: &str, module: &str, span: Span) -> Diagnostic {
    at("E0058", format!("`{name}` is defined in the file `{module}`, but this file does not `use` it; hint: add `use {module}`"), span)
}

/// Another file's non-`pub` name.
pub fn name_private(name: &str, module: &str, span: Span) -> Diagnostic {
    at("E0059", format!("`{name}` is private to the file `{module}`; it must be `pub` to be used from another file"), span)
}

/// The same `pub` name in two files: `span` is one, the other is in the message as `path:line:col`.
pub fn pub_duplicate(name: &str, span: Span, other_path: &str, other: Span) -> Diagnostic {
    at("E0060", format!("`{name}` is defined as `pub` in two files; the other definition: {other_path}:{}:{}", other.line, other.col), span)
}

/// A private name of the file is the same as a `pub` name of a `use`d file.
pub fn ambiguous_name(name: &str, module: &str, span: Span) -> Diagnostic {
    at("E0061", format!("`{name}` is ambiguous: it is both a private name of this file and a `pub` name of the used file `{module}`"), span)
}

/// `entry`: the path of the entry file.
pub fn main_outside_entry(entry: &str, span: Span) -> Diagnostic {
    at("E0062", format!("`main` may only be defined in the entry file (`{entry}`)"), span)
}

pub fn pub_main(span: Span) -> Diagnostic {
    at("E0062", "`main` cannot be `pub`; the entry function is not exposed to other files".to_string(), span)
}

/// A non-`.erkin` file under `src/`, or a file/directory whose name is not an identifier.
pub fn unknown_src_entry(path: &str) -> Diagnostic {
    bare(
        "E0063",
        format!("unrecognised file or directory under `src/`: `{path}` (only `.erkin` files and directories whose names are identifiers, `contracts/` and `config.erkin` are allowed)"),
    )
}

pub fn static_init_byte(name: &str, value: u64, span: Span) -> Diagnostic {
    at("E0064", format!("{value} in the initial value of `{name}` does not fit in a byte (0..=255)"), span)
}

pub fn static_init_too_many(name: &str, count: usize, size: u64, span: Span) -> Diagnostic {
    at("E0064", format!("{count} initial values given for `{name}`; its size is {size} bytes"), span)
}

/// `what`: `meta.`, `base.` or `contract`.
pub fn outside_contract(what: &str, span: Span) -> Diagnostic {
    at("E0040", format!("`{what}` is meaningful only in a contract file"), span)
}

pub fn core_word_owned(word: &str, span: Span) -> Diagnostic {
    at("E0043", format!("`{word}` is a core word; a contract cannot claim it"), span)
}

pub fn word_owned_twice(word: &str, first: &str, second: &str, span: Span) -> Diagnostic {
    at("E0044", format!("the word `{word}` is claimed by two contracts: `{first}` and `{second}`"), span)
}

/// `searched`: all the paths searched, in search order.
pub fn contract_not_found(name: &str, searched: &[String], span: Span) -> Diagnostic {
    at("E0046", format!("contract not found: `{name}`; searched paths: {}", searched.join(", ")), span)
}

pub fn extends_not_found(contract: &str, target: &str, searched: &[String], span: Span) -> Diagnostic {
    at(
        "E0047",
        format!("the `extends` target of the `{contract}` contract was not found: `{target}`; searched paths: {}", searched.join(", ")),
        span,
    )
}

/// A `base.<hook>` call: there is no underlying contract, or it does not define that hook.
pub fn base_hook_missing(contract: &str, hook: &str, span: Span) -> Diagnostic {
    at("E0047", format!("`base.{hook}` cannot be called in the `{contract}` contract: there is no underlying contract or it has no `{hook}` hook"), span)
}

/// The file found by a name reference declares a different contract name (`contract bar` in `foo.erkin`).
pub fn contract_name_mismatch(file: &str, expected: &str, found: &str, span: Span) -> Diagnostic {
    at("E0051", format!("the file `{file}` was searched as the `{expected}` contract but declares `{found}`; the name must match the file name"), span)
}

/// Adds a note naming the source to a core error in code opened by a contract.
pub fn in_contract_code(mut d: Diagnostic, contract: &str) -> Diagnostic {
    d.message.push_str(&format!(" (in code opened by the `{contract}` contract)"));
    d
}

/// Adds to a contract diagnostic without a location the contract file it came from.
pub fn in_contract_file(mut d: Diagnostic, file: &str) -> Diagnostic {
    d.message.push_str(&format!(" (contract file: {file})"));
    d
}

pub fn self_uses(name: &str, span: Span) -> Diagnostic {
    at("E0048", format!("the `{name}` contract uses itself through `uses`"), span)
}

/// `chain`: the contract names forming the cycle, the first name repeated at the end (`a → b → a`).
pub fn uses_cycle(chain: &[String], span: Span) -> Diagnostic {
    at("E0049", format!("`uses` cycle: {}", chain.join(" → ")), span)
}

/// A meta call received a handle of the wrong kind. `span` is empty when the call site is unknown.
pub fn bad_handle(contract: &str, func: &str, expected: &str, span: Option<Span>) -> Diagnostic {
    Diagnostic {
        code: "E0050",
        message: format!("`meta.{func}` in the `{contract}` contract: expected {expected}"),
        span,
    }
}

/// Same as `at`, but the location is optional: the IR carries no location information.
fn maybe_at(code: &'static str, message: String, span: Option<Span>) -> Diagnostic {
    Diagnostic { code, message, span }
}

pub fn contract_forbidden_op(contract: &str, func: &str, what: &str) -> Diagnostic {
    bare("E0041", format!("the `{contract}` contract cannot use `{what}` at compile time (in function `{func}`)"))
}

pub fn contract_step_limit(contract: &str, limit: u64) -> Diagnostic {
    bare("E0042", format!("the `{contract}` contract exceeded the limit: a single hook call may take at most {limit} steps and at most 100000 nested calls"))
}

/// The contract's own error (`meta.error`); `span` is the source location of the handle.
pub fn contract_error(contract: &str, message: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0045", format!("`{contract}` contract: {message}"), span)
}

/// A meta function that belongs only to the `program` hook was called in another hook.
pub fn meta_program_only(contract: &str, func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0045", format!("`{contract}` contract: `meta.{func}` can only be used in the `program` hook"), span)
}

pub fn contract_bad_address(contract: &str, addr: u64) -> Diagnostic {
    bare("E0045", format!("`{contract}` contract: invalid contract memory address: {addr:#x}"))
}

pub fn contract_div_zero(contract: &str) -> Diagnostic {
    bare("E0045", format!("`{contract}` contract: division by zero"))
}

// ---- E0045: meta-VM internal errors (no location in the IR) ----

/// `idiv` MIN / -1: x86 raises #DE; the VM produces this instead of crashing.
pub fn meta_signed_div_overflow(contract: &str) -> Diagnostic {
    bare("E0045", format!("`{contract}` contract: signed division overflow"))
}

pub fn meta_stack_empty(contract: &str) -> Diagnostic {
    bare("E0045", format!("`{contract}` contract: value stack empty (corrupt IR)"))
}

pub fn meta_unknown_function(contract: &str, func: usize) -> Diagnostic {
    bare("E0045", format!("`{contract}` contract: undefined function number {func}"))
}

/// A function inside the contract was called with the wrong number of arguments.
pub fn meta_fn_arity(contract: &str, func: &str, expected: u64, found: usize) -> Diagnostic {
    bare("E0045", format!("`{contract}` contract: `{func}` takes {expected} arguments, {found} given"))
}

pub fn meta_unknown_ir_label(contract: &str, label: u64) -> Diagnostic {
    bare("E0045", format!("`{contract}` contract: undefined label {label} (corrupt IR)"))
}

/// A `meta.*` function was called with the wrong number of arguments.
pub fn meta_call_arity(contract: &str, func: &str, expected: u64, found: u64) -> Diagnostic {
    bare("E0045", format!("`{contract}` contract: `meta.{func}` takes {expected} arguments, {found} given"))
}

// ---- E0045: missing hooks ----

pub fn contract_no_lower_hook(contract: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` contract: no `lower` hook; this word cannot be used as a statement"), span)
}

pub fn contract_no_parse_hook(contract: &str, word: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` contract: `{word}` was used at the top level, but the `{contract}` contract has no `parse` hook"), span)
}

pub fn contract_no_hooks(contract: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` contract: the contract has no `lower` or `program` hook"), span)
}

// ---- E0045: meta API misuse ----

pub fn meta_no_cursor(contract: &str, func: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` contract: `meta.{func}` called without a cursor"), span)
}

pub fn meta_bad_width(contract: &str, func: &str, width: u64, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` contract: `meta.{func}`: width must be 8, 16, 32 or 64, {width} given"), span)
}

/// The operator name given to `meta.binary` was not recognised.
pub fn meta_unknown_binop(contract: &str, op: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` contract: unknown operator `{op}`"), span)
}

pub fn meta_list_index(contract: &str, index: u64, len: usize, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` contract: `meta.list_get`: index {index} exceeds the list length ({len})"), span)
}

/// The node kind name given to `meta.is` / `meta.kind_code` was not recognised.
pub fn meta_unknown_kind(contract: &str, func: &str, name: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` contract: `meta.{func}`: unknown node kind `{name}`"), span)
}

pub fn meta_unknown_op_code(contract: &str, name: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` contract: `meta.op_code`: unknown operator `{name}`"), span)
}

/// Another function was routed to the number-code dispatcher (internal consistency).
pub fn meta_not_code_fn(contract: &str, func: &str, span: Span) -> Diagnostic {
    at("E0045", format!("`{contract}` contract: `meta.{func}` is not a number-code function"), span)
}

// ---- B1.5: writing conveniences (E0071–E0073) ----

/// `''`: empty character literal.
pub fn char_empty(span: Span) -> Diagnostic {
    at("E0071", "empty character literal: there must be a single character between the quotes (`'a'`)".to_string(), span)
}

/// `'a` not closed before the end of the line or file.
pub fn char_unterminated(span: Span) -> Diagnostic {
    at("E0071", "unterminated character literal: `'` must be closed on the same line".to_string(), span)
}

/// `'ab'`: more than one character.
pub fn char_too_long(span: Span) -> Diagnostic {
    at("E0071", "a character literal takes a single character; use a string (`\"..\"`) for more".to_string(), span)
}

/// `'é'`, `'\t'` (the tab character itself): not a single printable ASCII byte.
pub fn char_not_byte(c: char, span: Span) -> Diagnostic {
    at(
        "E0071",
        format!("a character literal must be a single printable ASCII byte (0x20–0x7E) or an escape; `{}` is not", c.escape_debug()),
        span,
    )
}

/// `const X = <operation>`: the value must be an integer, a character, `-integer` or another `const` name.
pub fn const_bad_value(name: &str, span: Span) -> Diagnostic {
    at(
        "E0072",
        format!("the const value of `{name}` must be an integer literal, a character literal, `-literal` or another `const` name (the core does no arithmetic)"),
        span,
    )
}

/// `const A = B`, `const B = A`: an unresolvable chain.
pub fn const_cycle(name: &str, span: Span) -> Diagnostic {
    at("E0072", format!("the const value of `{name}` depends on itself: a `const` cycle"), span)
}

/// `const` in a contract file.
pub fn const_in_contract(span: Span) -> Diagnostic {
    at("E0072", "`const` cannot be written in a contract file; only at the top level of application files".to_string(), span)
}

/// `const` in a function body.
pub fn const_not_top_level(span: Span) -> Diagnostic {
    at("E0072", "`const` may only be written at the top level (not in a function body)".to_string(), span)
}

/// `W = 3`, `&W`: a `const` is a value.
pub fn const_is_value(name: &str, span: Span) -> Diagnostic {
    at("E0036", format!("`{name}` is a `const`; its value is substituted at compile time: it cannot be assigned and `&` cannot be taken"), span)
}

/// `static b[x]`, `let b[x]`, `[T; x]`: the size name is not a `const` (or not greater than zero).
pub fn size_needs_const(name: &str, span: Span) -> Diagnostic {
    at("E0039", format!("`{name}`, written as a size, must be a `const` with a value greater than zero"), span)
}

/// A `break`/`continue` left over after the hooks.
pub fn jump_outside_loop(word: &str, span: Span) -> Diagnostic {
    at(
        "E0073",
        format!("`{word}` is not inside a loop; hint: are `while`/`for` in the `contracts` list in config.erkin?"),
        span,
    )
}

// ---- B2: profiles (E0074–E0075) ----

/// A contract that provides a capability in the profile's `forbid` list entered the project
/// (directly, from the profile, or through a `uses`/`extends` chain). The location is the
/// `profile` value in the config; none if it was given with `with`.
pub fn capability_forbidden(profile: &str, contract: &str, capability: &str, span: Option<Span>) -> Diagnostic {
    Diagnostic {
        code: "E0074",
        message: format!("the `{profile}` profile forbids the `{capability}` capability, but the `{contract}` contract provides it (`provides [{capability}]`)"),
        span,
    }
}

/// The profile file exists in no tier.
pub fn profile_not_found(name: &str, searched: &[String], span: Option<Span>) -> Diagnostic {
    Diagnostic { code: "E0075", message: format!("profile not found: `{name}`; searched paths: {}", searched.join(", ")), span }
}

/// Profile file syntax: `profile <name> { contracts [..]  forbid [..]  target <name>  layer <name>  memory <name>  rules [] }`.
pub fn profile_syntax(what: &str, span: Span) -> Diagnostic {
    at(
        "E0075",
        format!("profile file: {what}; form `profile <name> {{ contracts [..]  forbid [..]  target <name>  layer <name>  memory <name>  rules [] }}`"),
        span,
    )
}

/// Step 4.5: a profile's `rules` list is not empty. The key exists, but no rule sets are defined yet.
pub fn profile_rules_not_empty(rule: &str, span: Span) -> Diagnostic {
    at(
        "E0088",
        format!("profile file: the rule set `{rule}` is not defined; `rules` accepts only an empty list `rules []` until rule sets exist"),
        span,
    )
}

/// Step 4.5: `memory <name>` in a profile or in `config.erkin` names no memory model (`region`, `alloc`).
pub fn unknown_memory_model(name: &str, span: Option<Span>) -> Diagnostic {
    Diagnostic { code: "E0021", message: format!("`{name}` is not a memory model (`memory` takes `region` or `alloc`)"), span }
}

/// The profile file's name differs from the `profile <name>` inside it.
pub fn profile_name_mismatch(file: &str, want: &str, got: &str, span: Span) -> Diagnostic {
    at("E0075", format!("the file `{file}` must define the `{want}` profile, not `{got}` (file name = profile name)"), span)
}

// ---- B0: the meta-VM's program mode (`target = vm`, E0065–E0070) ----
// `func`: the user-visible name of the function where the error happened (internal prefix hidden).

/// The known name of an x86-64 Linux system call number (for the E0066 message).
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
    format!(" (in function `{func}`)")
}

pub fn vm_raw(func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0065", format!("the `vm` target cannot run `raw`; machine-code-specific bytes cannot be interpreted{}", in_fn(func)), span)
}

pub fn vm_unknown_syscall(nr: u64, func: &str, span: Option<Span>) -> Diagnostic {
    let name = syscall_name(nr).map_or(String::new(), |n| format!(" (`{n}`)"));
    maybe_at("E0066", format!("vm: system call {nr}{name} is not emulated{}", in_fn(func)), span)
}

/// `bits`: the unsupported flag bits.
pub fn vm_open_flags(bits: u64, func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at(
        "E0066",
        format!("vm: unsupported `open` flag: {bits:#x} (only O_RDONLY, O_WRONLY, O_RDWR, O_CREAT, O_TRUNC, O_APPEND){}", in_fn(func)),
        span,
    )
}

pub fn vm_mmap_form(prot: u64, flags: u64, fd: u64, off: u64, func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at(
        "E0066",
        format!(
            "vm: unsupported `mmap` form: protection {prot:#x}, flags {flags:#x}, fd {}, offset {off} (only `mmap(0, n, 3, 0x22, -1, 0)`: read-write, private, anonymous){}",
            fd as i64,
            in_fn(func)
        ),
        span,
    )
}

pub fn vm_munmap_partial(addr: u64, len: u64, func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0066", format!("vm: `munmap({addr:#x}, {len})` removes only part of a region; the vm removes regions whole{}", in_fn(func)), span)
}

/// `write`: write or read; `len`: the number of bytes accessed.
pub fn vm_bad_access(write: bool, len: u64, addr: u64, func: &str, span: Option<Span>) -> Diagnostic {
    let kind = if write { "write" } else { "read" };
    maybe_at("E0067", format!("vm: invalid memory access: {len}-byte {kind} at address {addr:#x}{}", in_fn(func)), span)
}

pub fn vm_div_zero(func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0068", format!("vm: division by zero{}", in_fn(func)), span)
}

pub fn vm_signed_div_overflow(func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0068", format!("vm: signed division overflow (smallest number / -1){}", in_fn(func)), span)
}

/// `callee`: the function whose call overflowed the stack.
pub fn vm_stack_overflow(callee: &str, func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0069", format!("vm: stack overflow: frames exceeded 8 MiB while calling `{callee}`{}", in_fn(func)), span)
}

/// B3: `call` to an address that is not the start of a function.
pub fn vm_call_bad_address(addr: u64, func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0076", format!("vm: `call` to address {addr:#x}, which is not the start of a function{}", in_fn(func)), span)
}

/// B3: `call` with `given` arguments to a function (`callee`) that takes `want`.
pub fn vm_call_arity(callee: &str, given: u64, want: u64, func: &str, span: Option<Span>) -> Diagnostic {
    maybe_at("E0077", format!("vm: `call` passes {given} arguments to `{callee}`, which takes {want}{}", in_fn(func)), span)
}

/// B4: a float literal that is not `digits.digits[e[+-]digits]` or that overflows binary64.
pub fn float_malformed(text: &str, why: &str, span: Span) -> Diagnostic {
    at("E0080", format!("malformed float literal `{text}`: {why} (a float literal is `digits.digits` with an optional exponent, e.g. `1.5`, `6.02e23`)"), span)
}

/// B4: a float literal where only integers may be written (`what`: `raw`, a byte `static` initializer, a `match` pattern).
pub fn float_not_allowed(what: &str, span: Span) -> Diagnostic {
    at("E0081", format!("a float literal is not allowed in {what}"), span)
}

pub fn vm_compile_only() -> Diagnostic {
    bare("E0070", "the `vm` target works only with `run` and `test`; `compile` needs a machine-code target".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_file_note_is_appended() {
        let d = in_contract_file(contract_forbidden_op("k", "lower", "syscall"), "src/contracts/k.erkin");
        assert!(d.message.ends_with("(contract file: src/contracts/k.erkin)"), "{}", d.message);
    }

    #[test]
    fn opened_code_note_is_appended() {
        let d = in_contract_code(unknown_name("x", Span::new(2, 3)), "while");
        assert!(d.message.ends_with("(in code opened by the `while` contract)"), "{}", d.message);
        assert_eq!(d.code, "E0007", "the code must not change");
    }

    #[test]
    fn render_with_location() {
        let d = unknown_name("x", Span::new(3, 7));
        assert_eq!(
            d.render("src/a.erkin"),
            "error[E0007]: undefined name: `x`\n  --> src/a.erkin:3:7\n",
            "a diagnostic with a location is two lines"
        );
    }

    #[test]
    fn render_without_location() {
        let d = missing_main();
        assert_eq!(d.render("a.erkin"), "error[E0010]: no `main` function\n");
    }

    #[test]
    fn every_constructor_carries_its_own_code() {
        let s = Span::new(1, 1);
        let codes = [
            (capability_forbidden("p", "k", "heap", None).code, "E0074"),
            (profile_not_found("p", &[], None).code, "E0075"),
            (profile_syntax("x", s).code, "E0075"),
            (profile_name_mismatch("p.erkin", "p", "q", s).code, "E0075"),
            (profile_rules_not_empty("r", s).code, "E0088"),
            (unknown_memory_model("heap", None).code, "E0021"),
            (unexpected_char('#', s).code, "E0001"),
            (unterminated_string(s).code, "E0002"),
            (unknown_escape('q', s).code, "E0003"),
            (number_overflow("99", s).code, "E0004"),
            (expected("`}`", "end", s).code, "E0005"),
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
            (io("a", "missing").code, "E0030"),
            (project_entry_missing("a/src/a.erkin").code, "E0031"),
            (invalid_project_name("A b").code, "E0032"),
            (invalid_new_name("a-b", Some("a_b")).code, "E0032"),
            (path_exists("p").code, "E0033"),
            (no_value("store8", s).code, "E0034"),
            (unknown_label("top", s).code, "E0035"),
            (static_is_address("buf", s).code, "E0036"),
            (function_is_address("f", s).code, "E0036"),
            (vm_call_bad_address(12345, "main", None).code, "E0076"),
            (vm_call_arity("add", 1, 2, "main", None).code, "E0077"),
            (float_malformed("1.", "digits are needed after the dot", s).code, "E0080"),
            (float_not_allowed("`raw`", s).code, "E0081"),
            (core_contract_listed("while", None).code, "E0082"),
            (use_name_not_exported("x", "m", s).code, "E0083"),
            (use_empty_list("m", s).code, "E0084"),
            (qualified_unknown("x", "m", s).code, "E0085"),
            (ambiguous_use("x", &["a", "b"], s).code, "E0086"),
            (library_name_taken("m", "a local", s).code, "E0087"),
            (name_not_listed("x", "m", s).code, "E0058"),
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
            (bad_handle("for", "parse_expr", "an expression", Some(s)).code, "E0050"),
            (no_contract_for("while", s).code, "E0006"),
            (let_buf_size("b", s).code, "E0039"),
            (op_without_contract("/", s).code, "E0006"),
            (type_without_contract(s).code, "E0052"),
            (form_without_contract("`[]` index", s).code, "E0053"),
            (decl_without_program("struct", "types", s).code, "E0054"),
        ];
        for (code, expected) in codes {
            assert_eq!(code, expected, "the constructor returned the wrong code");
        }
    }

    #[test]
    fn new_diagnostic_codes() {
        let s = Span::new(4, 9);
        let cases = [
            (use_syntax("`fn`", s), "E0055", "fn"),
            (use_misplaced(s), "E0055", "use"),
            (use_missing_file("digest", &["src/digest.erkin".into(), "/home/.erkin/lib/digest.erkin".into()], s), "E0056", "`src/digest.erkin`, `/home/.erkin/lib/digest.erkin`"),
            (use_self("object", s), "E0057", "object"),
            (name_not_used("write", "object", s), "E0058", "use object"),
            (name_private("helper", "object", s), "E0059", "`helper` is private to the file `object`"),
            (pub_duplicate("write", s, "src/b.erkin", Span::new(7, 3)), "E0060", "src/b.erkin:7:3"),
            (ambiguous_name("write", "object", s), "E0061", "object"),
            (main_outside_entry("src/p.erkin", s), "E0062", "src/p.erkin"),
            (pub_main(s), "E0062", "pub"),
            (static_init_byte("t", 256, s), "E0064", "256"),
            (static_init_too_many("t", 5, 4, s), "E0064", "4"),
        ];
        for (d, code, part) in cases {
            assert_eq!(d.code, code, "wrong code: {}", d.message);
            assert!(d.message.contains(part), "the {code} message must contain `{part}`: {}", d.message);
            assert_eq!(d.span, Some(s), "{code} must carry a location");
        }
        let d = unknown_src_entry("src/notes.txt");
        assert_eq!((d.code, d.span), ("E0063", None), "E0063 has no location");
        assert!(d.message.contains("src/notes.txt"), "the path must be named: {}", d.message);
    }

    #[test]
    fn contract_engine_constructor_codes() {
        let s = Span::new(1, 1);
        assert_eq!(contract_forbidden_op("while", "f", "syscall").code, "E0041");
        assert_eq!(contract_step_limit("while", 10).code, "E0042");
        assert_eq!(contract_error("while", "m", Some(s)).code, "E0045");
        assert_eq!(contract_error("while", "m", Some(s)).span, Some(s), "a contract error must carry the given location");
        assert_eq!(contract_bad_address("while", 0).code, "E0045");
        assert_eq!(contract_div_zero("while").code, "E0045");
        let p = meta_program_only("types", "child", Some(s));
        assert_eq!(p.code, "E0045");
        assert_eq!(p.span, Some(s), "the program-only diagnostic must carry the location");
        assert!(p.message.contains("meta.child") && p.message.contains("program"), "the message must name the function and the hook: {}", p.message);
    }

    #[test]
    fn messages_contain_the_values() {
        let s = Span::new(1, 1);
        assert!(not_in_core_yet("while", s).message.contains("while"));
        assert!(arity("f", 1, 2, s).message.contains('f'));
        assert!(layer_too_low("metal", "sys", s).message.contains("sys"));
        assert!(no_value("store8", s).message.contains("store8"));
        assert!(unknown_label("top", s).message.contains("top"));
        assert!(raw_byte_range(300, s).message.contains("300"));
        assert!(bad_clobber("rsp", s).message.contains("rsp"));
        assert!(no_contract_for("while", s).message.contains("contracts"), "the hint must name `contracts`");
        let paths = ["src/contracts/x.erkin".to_string(), "~/.erkin/contracts/x.erkin".to_string()];
        let m = contract_not_found("x", &paths, s).message;
        assert!(m.contains("src/contracts/x.erkin") && m.contains("~/.erkin/contracts/x.erkin"), "the searched paths must be listed: {m}");
        assert!(type_without_contract(s).message.contains("types"), "the E0052 hint must name `types`");
        assert!(form_without_contract("`as` conversion", s).message.contains("`as` conversion"));
        assert!(op_without_contract("%", s).message.contains('%') && op_without_contract("%", s).message.contains("types"));
        let m = decl_without_program("struct", "types", s).message;
        assert!(m.contains("struct") && m.contains("types") && m.contains("program"), "the word and the contract must be named: {m}");
        assert!(static_is_address("b", s).message.contains("buffer"), "E0036 must also name buffers");
        assert!(uses_cycle(&["a".to_string(), "b".to_string(), "a".to_string()], s).message.contains("a → b → a"));
    }

    /// M4-1b task 3: texts moved here from outside `diag.rs` keep their exact wording.
    /// The expected texts are the English renderings of the texts at the former call sites.
    #[test]
    fn moved_contract_texts_are_kept_verbatim() {
        let s = Span::new(2, 5);
        let cases: [(Diagnostic, &str, &str, Option<Span>); 17] = [
            (meta_signed_div_overflow("k"), "E0045", "`k` contract: signed division overflow", None),
            (meta_stack_empty("k"), "E0045", "`k` contract: value stack empty (corrupt IR)", None),
            (meta_unknown_function("k", 7), "E0045", "`k` contract: undefined function number 7", None),
            (meta_fn_arity("k", "f", 2, 3), "E0045", "`k` contract: `f` takes 2 arguments, 3 given", None),
            (meta_unknown_ir_label("k", 4), "E0045", "`k` contract: undefined label 4 (corrupt IR)", None),
            (meta_call_arity("k", "child", 2, 1), "E0045", "`k` contract: `meta.child` takes 2 arguments, 1 given", None),
            (contract_no_lower_hook("k", s), "E0045", "`k` contract: no `lower` hook; this word cannot be used as a statement", Some(s)),
            (contract_no_parse_hook("k", "struct", s), "E0045", "`k` contract: `struct` was used at the top level, but the `k` contract has no `parse` hook", Some(s)),
            (contract_no_hooks("k", s), "E0045", "`k` contract: the contract has no `lower` or `program` hook", Some(s)),
            (meta_no_cursor("k", "expect_word", s), "E0045", "`k` contract: `meta.expect_word` called without a cursor", Some(s)),
            (meta_bad_width("k", "load", 12, s), "E0045", "`k` contract: `meta.load`: width must be 8, 16, 32 or 64, 12 given", Some(s)),
            (meta_unknown_binop("k", "**", s), "E0045", "`k` contract: unknown operator `**`", Some(s)),
            (meta_list_index("k", 5, 2, s), "E0045", "`k` contract: `meta.list_get`: index 5 exceeds the list length (2)", Some(s)),
            (meta_unknown_kind("k", "kind_code", "none", s), "E0045", "`k` contract: `meta.kind_code`: unknown node kind `none`", Some(s)),
            (meta_unknown_op_code("k", "**", s), "E0045", "`k` contract: `meta.op_code`: unknown operator `**`", Some(s)),
            (meta_not_code_fn("k", "child", s), "E0045", "`k` contract: `meta.child` is not a number-code function", Some(s)),
            (bad_handle("k", "child", "a node", Some(s)), "E0050", "`meta.child` in the `k` contract: expected a node", Some(s)),
        ];
        for (d, code, text, span) in cases {
            assert_eq!(d.code, code, "wrong code: {}", d.message);
            assert_eq!(d.message, text, "a moved text must not change");
            assert_eq!(d.span, span, "the location must be kept: {}", d.message);
        }
    }

    #[test]
    fn new_diagnostic_codes_b15() {
        let s = Span::new(3, 8);
        let cases = [
            (char_empty(s), "E0071", vec!["empty"]),
            (char_unterminated(s), "E0071", vec!["unterminated"]),
            (char_too_long(s), "E0071", vec!["single"]),
            (char_not_byte('é', s), "E0071", vec!["é", "byte"]),
            (const_bad_value("W", s), "E0072", vec!["`W`", "integer"]),
            (const_cycle("A", s), "E0072", vec!["`A`", "cycle"]),
            (const_in_contract(s), "E0072", vec!["contract"]),
            (const_not_top_level(s), "E0072", vec!["top level"]),
            (const_is_value("W", s), "E0036", vec!["`W`", "const"]),
            (size_needs_const("n", s), "E0039", vec!["`n`", "const"]),
            (jump_outside_loop("break", s), "E0073", vec!["`break`", "while", "for", "contracts"]),
        ];
        for (d, code, parts) in cases {
            assert_eq!(d.code, code, "wrong code: {}", d.message);
            for p in parts {
                assert!(d.message.contains(p), "the {code} message must contain `{p}`: {}", d.message);
            }
            assert_eq!(d.span, Some(s), "{code} must carry a location");
        }
    }

    #[test]
    fn new_diagnostic_codes_b0() {
        let s = Some(Span::new(12, 9));
        let cases = [
            (vm_raw("setup", s), "E0065", vec!["raw", "in function `setup`"]),
            (vm_unknown_syscall(39, "main", s), "E0066", vec!["39", "getpid", "in function `main`"]),
            (vm_unknown_syscall(999, "main", s), "E0066", vec!["999"]),
            (vm_open_flags(0x10000, "open_file", s), "E0066", vec!["open", "0x10000", "in function `open_file`"]),
            (vm_mmap_form(3, 0x21, u64::MAX, 0, "m", s), "E0066", vec!["mmap", "0x21"]),
            (vm_munmap_partial(0x1000, 16, "m", s), "E0066", vec!["munmap", "0x1000"]),
            (vm_bad_access(false, 8, 0x1f40, "sum", s), "E0067", vec!["invalid memory access", "8-byte read", "0x1f40", "(in function `sum`)"]),
            (vm_bad_access(true, 1, 0x10, "f", s), "E0067", vec!["1-byte write", "0x10"]),
            (vm_div_zero("divide", s), "E0068", vec!["division by zero", "in function `divide`"]),
            (vm_signed_div_overflow("divide", s), "E0068", vec!["overflow"]),
            (vm_stack_overflow("deep", "f", s), "E0069", vec!["stack overflow", "8 MiB", "`deep`", "in function `f`"]),
        ];
        for (d, code, parts) in cases {
            assert_eq!(d.code, code, "wrong code: {}", d.message);
            for p in parts {
                assert!(d.message.contains(p), "the {code} message must contain `{p}`: {}", d.message);
            }
            assert_eq!(d.span, s, "{code} must carry a location");
        }
        assert!(vm_bad_access(false, 8, 0x1f40, "f", s).message.starts_with("vm: "), "VM diagnostics start with `vm:`");
        let d = vm_compile_only();
        assert_eq!((d.code, d.span), ("E0070", None), "E0070 has no location");
        assert!(d.message.contains("run") && d.message.contains("test"), "E0070 must name `run` and `test`: {}", d.message);
    }
}
