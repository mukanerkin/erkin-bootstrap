### Task 2: Locations, the diagnostic catalogue and config

**Files:**
- Create: `crates/erkin_syntax/src/span.rs`, `crates/erkin_syntax/src/diag.rs`
- Create: `crates/erkin_core/src/config.rs`

**Interfaces:**
- Produces (`erkin_syntax::span`):
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub struct Span { pub line: u32, pub col: u32 }`
  - Line and column are 1-based. The column counts **characters**, not bytes.
- Produces (`erkin_syntax::diag`):
  - `pub struct Diagnostic { pub code: &'static str, pub message: String, pub span: Option<Span> }`
  - `impl Diagnostic { pub fn render(&self, path: &str) -> String }`
  - The catalogue = the `pub fn` constructors in this module. Each returns a single code. These are the codes this plan uses; later tasks call only these, and if they add a new one, they add it here:

| Code | Constructor | Message (gist) |
|---|---|---|
| E0001 | `unexpected_char(c, span)` | unexpected character `c` |
| E0002 | `unterminated_string(span)` | unterminated string |
| E0003 | `unknown_escape(c, span)` | unknown escape `\c` |
| E0004 | `number_overflow(text, span)` | number does not fit in 64 bits |
| E0005 | `expected(what, found, span)` | expected `what`, found `found` |
| E0006 | `not_in_core_yet(word, span)` | `word` is not in the core; it needs a contract |
| E0007 | `unknown_name(name, span)` | undefined name |
| E0008 | `duplicate_name(name, span)` | name already defined |
| E0009 | `arity(name, expected, found, span)` | argument count does not match |
| E0010 | `missing_main()` | no `main` function |
| E0011 | `layer_too_low(config, found, span)` | config layer lower than the source's |
| E0012 | `unknown_layer(name, span)` | unrecognised layer |
| E0013 | `len_needs_string(span)` | `len` takes only a string literal |
| E0014 | `too_many_syscall_args(n, span)` | syscall takes at most 6 arguments |
| E0020 | `config_unknown_key(key, span)` | unknown config key |
| E0021 | `config_bad_value(key, value, span)` | invalid value |
| E0022 | `contracts_not_yet(span)` | the contract engine comes in M3; `contracts` must be empty |
| E0030 | `io(path, err)` | file could not be read/written |
| E0031 | `project_entry_missing(path)` | no entry file |

- Produces (`erkin_core::config`):
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)] pub enum Layer { Metal, Sys, App, Script }`. The order is as in design §4.5.1.
  - `impl Layer { pub fn parse(s: &str) -> Option<Layer> }`
  - `pub struct Config { pub layer: Layer, pub target: String, pub profile: String, pub contracts: Vec<String> }`
  - Defaults: `Metal`, `"x86_64-linux-elf"`, `"none"`, empty.
  - `pub fn parse_config(text: &str) -> Result<Config, Diagnostic>`

- [ ] **Step 1: Write the failing tests.**

```rust
// diag.rs
#[test] fn render_with_location() {
    let d = unknown_name("x", Span{line:3,col:7});
    assert_eq!(d.render("src/a.erkin"), "error[E0007]: undefined name: `x`\n  --> src/a.erkin:3:7\n");
}
// config.rs
#[test] fn full_config() {
    let c = parse_config("layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = []\n// comment\n").unwrap();
    assert_eq!(c.layer, Layer::Sys);
}
#[test] fn empty_config_defaults() { assert_eq!(parse_config("").unwrap().layer, Layer::Metal); }
#[test] fn unknown_key() { assert_eq!(parse_config("arch = x").unwrap_err().code, "E0020"); }
#[test] fn target_only_x86_64_linux_elf() { assert_eq!(parse_config("target = arm64").unwrap_err().code, "E0021"); }
#[test] fn profile_only_none() { assert_eq!(parse_config("profile = rocket").unwrap_err().code, "E0021"); }
#[test] fn contract_list_must_be_empty() { assert_eq!(parse_config("contracts = [while]").unwrap_err().code, "E0022"); }
#[test] fn layer_order() { assert!(Layer::Metal < Layer::Sys && Layer::App < Layer::Script); }
```

- [ ] **Step 2:** `cargo test -p erkin_syntax -p erkin_core` → FAIL.
- [ ] **Step 3: Implement.**
  - The config grammar is line-based: `key = value`, `key = [a, b]`, `//` comments, blank lines.
  - This parser is independent of the lexer, small and hand-written. When config becomes full Erkin in M3, it moves to the lexer.
- [ ] **Step 4:** tests PASS.
- [ ] **Step 5: Commit** ("M0: diagnostic catalogue and config").
