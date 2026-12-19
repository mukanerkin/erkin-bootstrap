//! Project settings (`src/config.erkin`).
//!
//! The grammar is line based: `key = value`, `key = [a, b]`, `//` comments and
//! blank lines. This parser is small and independent of the lexer; it moves to the
//! lexer once config becomes full Erkin in M3.

use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::span::Span;

/// Layers; the order is as in design §4.5.1: `Metal < Sys < App < Script`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    Metal,
    Sys,
    App,
    Script,
}

impl Layer {
    pub fn parse(s: &str) -> Option<Layer> {
        match s {
            "metal" => Some(Layer::Metal),
            "sys" => Some(Layer::Sys),
            "app" => Some(Layer::App),
            "script" => Some(Layer::Script),
            _ => None,
        }
    }

    /// The inverse of `parse`: the name seen in the config and in diagnostics.
    pub fn name(self) -> &'static str {
        match self {
            Layer::Metal => "metal",
            Layer::Sys => "sys",
            Layer::App => "app",
            Layer::Script => "script",
        }
    }
}

/// A reference in the `contracts` list: a bare name is searched for, a quoted value is a full path.
#[derive(Debug, Clone, PartialEq)]
pub enum ContractRef {
    Name(String, Span),
    Path(String, Span),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub layer: Layer,
    pub target: String,
    /// The profile name; `none` brings in nothing (B2).
    pub profile: String,
    /// Location of the `profile` value in the config; `None` if there is no line or the value came from `with`.
    pub profile_span: Option<Span>,
    pub contracts: Vec<ContractRef>,
    /// Step 4.5: the config (or `with`) set `layer` / `target` itself, so a profile's value does not apply.
    pub layer_set: bool,
    pub target_set: bool,
    /// Step 4.5: `memory = region | alloc`, the memory model chosen in the config (or `with`); same as listing that contract.
    pub memory: Option<String>,
    /// Location of the `memory` value in the config; `None` if there is no line or the value came from `with`.
    pub memory_span: Option<Span>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            layer: Layer::Metal,
            target: "x86_64-linux-elf".to_string(),
            profile: "none".to_string(),
            profile_span: None,
            contracts: Vec::new(),
            layer_set: false,
            target_set: false,
            memory: None,
            memory_span: None,
        }
    }
}

/// The targets `target` can name.
pub const TARGETS: [&str; 2] = ["x86_64-linux-elf", "vm"];

/// The memory models `memory` can name; each is the contract of the same name.
pub const MEMORY_MODELS: [&str; 2] = ["region", "alloc"];

pub fn parse_config(text: &str) -> Result<Config, Diagnostic> {
    let mut cfg = Config::default();
    let mut seen: Vec<&str> = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx as u32 + 1;
        // Drop the `//` comment.
        let line = match raw.find("//") {
            Some(i) => &raw[..i],
            None => raw,
        };
        if line.trim().is_empty() {
            continue;
        }
        // The column counts characters; leading whitespace counts too.
        let col_of = |byte: usize| raw[..byte].chars().count() as u32 + 1;
        let lead = line.len() - line.trim_start().len();
        let key_span = Span::new(line_no, col_of(lead));
        let Some(eq) = line.find('=') else {
            return Err(diag::expected("`key = value`", &format!("`{}`", line.trim()), key_span));
        };
        let key = line[..eq].trim();
        let rest = &line[eq + 1..];
        let value = rest.trim();
        let value_lead = rest.len() - rest.trim_start().len();
        let val_span = Span::new(line_no, col_of(eq + 1 + value_lead));
        if key.is_empty() {
            return Err(diag::expected("a config key", "`=`", key_span));
        }
        if seen.contains(&key) {
            return Err(diag::duplicate_name(key, key_span));
        }
        match key {
            "layer" => {
                cfg.layer = Layer::parse(value).ok_or_else(|| diag::unknown_layer(value, val_span))?;
                cfg.layer_set = true;
            }
            // `vm`: the program runs on uncle's meta-VM (step 0); only `run` and `test`.
            "target" => {
                if !TARGETS.contains(&value) {
                    return Err(diag::config_bad_value(key, value, val_span));
                }
                cfg.target = value.to_string();
                cfg.target_set = true;
            }
            "memory" => {
                if !MEMORY_MODELS.contains(&value) {
                    return Err(diag::unknown_memory_model(value, Some(val_span)));
                }
                cfg.memory = Some(value.to_string());
                cfg.memory_span = Some(val_span);
            }
            // B2: every identifier is a profile name; its file is searched for by uncle (E0075 if not found).
            "profile" => {
                if !is_ident(value) {
                    return Err(diag::config_bad_value(key, value, val_span));
                }
                cfg.profile = value.to_string();
                cfg.profile_span = Some(val_span);
            }
            "contracts" => {
                let inner = value
                    .strip_prefix('[')
                    .and_then(|v| v.strip_suffix(']'))
                    .ok_or_else(|| diag::config_bad_value(key, value, val_span))?;
                // `inner` is what follows the `[` of `value`: byte positions are relative to the start of `value`.
                let inner_at = eq + 1 + value_lead + 1;
                cfg.contracts = parse_contract_refs(inner, key, value, line_no, |b| col_of(inner_at + b), val_span)?;
            }
            _ => return Err(diag::config_unknown_key(key, key_span)),
        }
        seen.push(key);
    }
    Ok(cfg)
}

/// `[A-Za-z_][A-Za-z0-9_]*`
fn is_ident(word: &str) -> bool {
    let mut cs = word.chars();
    cs.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A `a, b, "path"` list. A bare name is `[A-Za-z_][A-Za-z0-9_]*`; a quoted one is a path without escapes.
fn parse_contract_refs(
    inner: &str,
    key: &str,
    value: &str,
    line: u32,
    col_at: impl Fn(usize) -> u32,
    val_span: Span,
) -> Result<Vec<ContractRef>, Diagnostic> {
    let bad = || diag::config_bad_value(key, value, val_span);
    let mut out: Vec<ContractRef> = Vec::new();
    if inner.trim().is_empty() {
        return Ok(out);
    }
    let bytes = inner.as_bytes();
    let mut i = 0;
    loop {
        while i < bytes.len() && bytes[i] == b' ' {
            i += 1;
        }
        let span = Span::new(line, col_at(i));
        let item = if bytes.get(i) == Some(&b'"') {
            let rest = &inner[i + 1..];
            let end = rest.find('"').ok_or_else(bad)?;
            i += end + 2;
            ContractRef::Path(rest[..end].to_string(), span)
        } else {
            let start = i;
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            let word = inner[start..i].trim();
            if !is_ident(word) {
                return Err(bad());
            }
            ContractRef::Name(word.to_string(), span)
        };
        let dup = out.iter().any(|r| match (r, &item) {
            (ContractRef::Name(a, _), ContractRef::Name(b, _)) | (ContractRef::Path(a, _), ContractRef::Path(b, _)) => a == b,
            _ => false,
        });
        if dup {
            let (ContractRef::Name(n, sp) | ContractRef::Path(n, sp)) = &item;
            return Err(diag::duplicate_name(n, *sp));
        }
        out.push(item);
        while i < bytes.len() && bytes[i] == b' ' {
            i += 1;
        }
        match bytes.get(i) {
            None => return Ok(out),
            Some(b',') => i += 1,
            Some(_) => return Err(bad()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_config() {
        let c = parse_config("layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = []\n// comment\n").unwrap();
        assert_eq!(c.layer, Layer::Sys);
        assert_eq!(c.target, "x86_64-linux-elf");
        assert_eq!(c.profile, "none");
        assert!(c.contracts.is_empty());
    }

    #[test]
    fn empty_config_defaults() {
        let c = parse_config("").unwrap();
        assert_eq!(c.layer, Layer::Metal, "the default layer must be metal");
        assert_eq!(c.target, "x86_64-linux-elf");
        assert_eq!(c.profile, "none");
        assert!(c.contracts.is_empty());
    }

    #[test]
    fn unknown_key() {
        assert_eq!(parse_config("arch = x").unwrap_err().code, "E0020");
    }

    #[test]
    fn target_only_x86_64_linux_elf_or_vm() {
        assert_eq!(parse_config("target = arm64").unwrap_err().code, "E0021");
        assert_eq!(parse_config("target = vm").unwrap().target, "vm", "the `vm` target must be accepted");
        assert_eq!(parse_config("target = x86_64-linux-elf").unwrap().target, "x86_64-linux-elf");
    }

    #[test]
    fn profile_name_is_an_identifier() {
        let c = parse_config("layer = sys\nprofile = web").unwrap();
        assert_eq!(c.profile, "web", "any identifier can be a profile name");
        assert_eq!(c.profile_span, Some(Span::new(2, 11)), "the location must be the place of the profile value");
        assert_eq!(parse_config("profile = 1x").unwrap_err().code, "E0021");
        assert_eq!(parse_config("profile = a-b").unwrap_err().code, "E0021");
        assert_eq!(parse_config("").unwrap().profile_span, None, "no line, no location");
    }

    #[test]
    fn config_contract_name_and_path() {
        let c = parse_config("contracts = [while, \"v/x.erkin\"]").unwrap();
        assert_eq!(c.contracts.len(), 2);
        assert!(matches!(&c.contracts[0], ContractRef::Name(n, s) if n == "while" && s.line == 1 && s.col == 14));
        assert!(matches!(&c.contracts[1], ContractRef::Path(p, _) if p == "v/x.erkin"));
    }

    #[test]
    fn config_contract_repeated() {
        assert_eq!(parse_config("contracts = [while, for, while]").unwrap_err().code, "E0008");
        assert_eq!(parse_config("contracts = [\"a.erkin\", \"a.erkin\"]").unwrap_err().code, "E0008");
        // The same spelling in different kinds: a name and a path do not clash.
        assert!(parse_config("contracts = [a, \"a\"]").is_ok());
    }

    #[test]
    fn config_contract_malformed_forms() {
        assert_eq!(parse_config("contracts = [a,,b]").unwrap_err().code, "E0021");
        assert_eq!(parse_config("contracts = [1x]").unwrap_err().code, "E0021");
        assert_eq!(parse_config("contracts = [\"half]").unwrap_err().code, "E0021");
        assert_eq!(parse_config("contracts = while").unwrap_err().code, "E0021");
    }

    #[test]
    fn layer_order() {
        assert!(Layer::Metal < Layer::Sys && Layer::App < Layer::Script, "the layer order must be metal<sys<app<script");
    }

    #[test]
    fn unknown_layer() {
        assert_eq!(parse_config("layer = kernel").unwrap_err().code, "E0012");
    }

    #[test]
    fn malformed_line_and_location() {
        let e = parse_config("layer = sys\nhello\n").unwrap_err();
        assert_eq!(e.code, "E0005");
        assert_eq!(e.span.map(|s| s.line), Some(2), "the error must point at the second line");
    }

    #[test]
    fn repeated_key() {
        assert_eq!(parse_config("layer = sys\nlayer = app").unwrap_err().code, "E0008");
    }

    #[test]
    fn layer_parse_four_layers() {
        assert_eq!(Layer::parse("metal"), Some(Layer::Metal));
        assert_eq!(Layer::parse("script"), Some(Layer::Script));
        assert_eq!(Layer::parse("kernel"), None);
    }
}
