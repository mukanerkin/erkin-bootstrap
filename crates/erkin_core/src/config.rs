//! Proje ayarları (`src/config.erkin`).
//!
//! Dilbilgisi satır tabanlıdır: `anahtar = değer`, `anahtar = [a, b]`,
//! `//` yorumu ve boş satır. Bu ayrıştırıcı lexer'dan bağımsız ve küçüktür;
//! config M3'te tam Erkin olunca lexer'a taşınır.

use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::span::Span;

/// Katmanlar; sıra tasarım §4.5.1'deki gibi: `Metal < Sys < App < Script`.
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

    /// `parse`'ın tersi: config ve teşhislerde görünen ad.
    pub fn name(self) -> &'static str {
        match self {
            Layer::Metal => "metal",
            Layer::Sys => "sys",
            Layer::App => "app",
            Layer::Script => "script",
        }
    }
}

/// `contracts` listesindeki bir başvuru: çıplak ad aranır, tırnaklı değer tam yoldur.
#[derive(Debug, Clone, PartialEq)]
pub enum ContractRef {
    Name(String, Span),
    Path(String, Span),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub layer: Layer,
    pub target: String,
    /// Profil adı; `none` hiçbir şey getirmez (B2).
    pub profile: String,
    /// Config'teki `profile` değerinin konumu; satır yoksa ya da değer `with`'ten geldiyse `None`.
    pub profile_span: Option<Span>,
    pub contracts: Vec<ContractRef>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            layer: Layer::Metal,
            target: "x86_64-linux-elf".to_string(),
            profile: "none".to_string(),
            profile_span: None,
            contracts: Vec::new(),
        }
    }
}

pub fn parse_config(text: &str) -> Result<Config, Diagnostic> {
    let mut cfg = Config::default();
    let mut seen: Vec<&str> = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx as u32 + 1;
        // `//` yorumunu at.
        let line = match raw.find("//") {
            Some(i) => &raw[..i],
            None => raw,
        };
        if line.trim().is_empty() {
            continue;
        }
        // Sütun karakter sayar; baştaki boşluklar da sayılır.
        let col_of = |byte: usize| raw[..byte].chars().count() as u32 + 1;
        let lead = line.len() - line.trim_start().len();
        let key_span = Span::new(line_no, col_of(lead));
        let Some(eq) = line.find('=') else {
            return Err(diag::expected("`anahtar = değer`", &format!("`{}`", line.trim()), key_span));
        };
        let key = line[..eq].trim();
        let rest = &line[eq + 1..];
        let value = rest.trim();
        let value_lead = rest.len() - rest.trim_start().len();
        let val_span = Span::new(line_no, col_of(eq + 1 + value_lead));
        if key.is_empty() {
            return Err(diag::expected("config anahtarı", "`=`", key_span));
        }
        if seen.contains(&key) {
            return Err(diag::duplicate_name(key, key_span));
        }
        match key {
            "layer" => {
                cfg.layer = Layer::parse(value).ok_or_else(|| diag::unknown_layer(value, val_span))?;
            }
            // `vm`: program uncle'ın meta-VM'inde koşar (Basamak 0); yalnız `run` ve `test`.
            "target" => {
                if value != "x86_64-linux-elf" && value != "vm" {
                    return Err(diag::config_bad_value(key, value, val_span));
                }
                cfg.target = value.to_string();
            }
            // B2: her tanımlayıcı bir profil adıdır; dosyası uncle'da aranır (bulunamazsa E0075).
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
                // `inner`, `value`'nun `[`'den sonrasıdır: bayt konumu `value` başına göre.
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

/// `a, b, "yol"` listesi. Çıplak ad `[A-Za-z_][A-Za-z0-9_]*`; tırnak içi kaçışsız yoldur.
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
    fn tam_config() {
        let c = parse_config("layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = []\n// yorum\n").unwrap();
        assert_eq!(c.layer, Layer::Sys);
        assert_eq!(c.target, "x86_64-linux-elf");
        assert_eq!(c.profile, "none");
        assert!(c.contracts.is_empty());
    }

    #[test]
    fn bos_config_varsayilanlar() {
        let c = parse_config("").unwrap();
        assert_eq!(c.layer, Layer::Metal, "varsayılan katman metal olmalı");
        assert_eq!(c.target, "x86_64-linux-elf");
        assert_eq!(c.profile, "none");
        assert!(c.contracts.is_empty());
    }

    #[test]
    fn bilinmeyen_anahtar() {
        assert_eq!(parse_config("arch = x").unwrap_err().code, "E0020");
    }

    #[test]
    fn hedef_yalniz_x86_64_linux_elf_ya_da_vm() {
        assert_eq!(parse_config("target = arm64").unwrap_err().code, "E0021");
        assert_eq!(parse_config("target = vm").unwrap().target, "vm", "`vm` hedefi kabul edilmeli");
        assert_eq!(parse_config("target = x86_64-linux-elf").unwrap().target, "x86_64-linux-elf");
    }

    #[test]
    fn profil_adi_tanimlayici() {
        let c = parse_config("layer = sys\nprofile = web").unwrap();
        assert_eq!(c.profile, "web", "her tanımlayıcı profil adı olabilmeli");
        assert_eq!(c.profile_span, Some(Span::new(2, 11)), "konum profil değerinin yeri olmalı");
        assert_eq!(parse_config("profile = 1x").unwrap_err().code, "E0021");
        assert_eq!(parse_config("profile = a-b").unwrap_err().code, "E0021");
        assert_eq!(parse_config("").unwrap().profile_span, None, "satır yoksa konum yok");
    }

    #[test]
    fn config_kontrat_ad_ve_yol() {
        let c = parse_config("contracts = [while, \"v/x.erkin\"]").unwrap();
        assert_eq!(c.contracts.len(), 2);
        assert!(matches!(&c.contracts[0], ContractRef::Name(n, s) if n == "while" && s.line == 1 && s.col == 14));
        assert!(matches!(&c.contracts[1], ContractRef::Path(p, _) if p == "v/x.erkin"));
    }

    #[test]
    fn config_kontrat_tekrari() {
        assert_eq!(parse_config("contracts = [while, for, while]").unwrap_err().code, "E0008");
        assert_eq!(parse_config("contracts = [\"a.erkin\", \"a.erkin\"]").unwrap_err().code, "E0008");
        // Aynı yazım farklı türdür: ad ile yol çakışmaz.
        assert!(parse_config("contracts = [a, \"a\"]").is_ok());
    }

    #[test]
    fn config_kontrat_gecersiz_biciimler() {
        assert_eq!(parse_config("contracts = [a,,b]").unwrap_err().code, "E0021");
        assert_eq!(parse_config("contracts = [1x]").unwrap_err().code, "E0021");
        assert_eq!(parse_config("contracts = [\"yarim]").unwrap_err().code, "E0021");
        assert_eq!(parse_config("contracts = while").unwrap_err().code, "E0021");
    }

    #[test]
    fn katman_sirasi() {
        assert!(Layer::Metal < Layer::Sys && Layer::App < Layer::Script, "katman sırası metal<sys<app<script olmalı");
    }

    #[test]
    fn bilinmeyen_katman() {
        assert_eq!(parse_config("layer = kernel").unwrap_err().code, "E0012");
    }

    #[test]
    fn bicimsiz_satir_ve_konum() {
        let e = parse_config("layer = sys\nmerhaba\n").unwrap_err();
        assert_eq!(e.code, "E0005");
        assert_eq!(e.span.map(|s| s.line), Some(2), "hata ikinci satırı göstermeli");
    }

    #[test]
    fn yinelenen_anahtar() {
        assert_eq!(parse_config("layer = sys\nlayer = app").unwrap_err().code, "E0008");
    }

    #[test]
    fn layer_parse_dort_katman() {
        assert_eq!(Layer::parse("metal"), Some(Layer::Metal));
        assert_eq!(Layer::parse("script"), Some(Layer::Script));
        assert_eq!(Layer::parse("kernel"), None);
    }
}
