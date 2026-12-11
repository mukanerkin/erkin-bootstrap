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

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub layer: Layer,
    pub target: String,
    pub profile: String,
    pub contracts: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            layer: Layer::Metal,
            target: "x86_64-linux-elf".to_string(),
            profile: "none".to_string(),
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
        let key_span = Span { line: line_no, col: col_of(lead) };
        let Some(eq) = line.find('=') else {
            return Err(diag::expected("`anahtar = değer`", &format!("`{}`", line.trim()), key_span));
        };
        let key = line[..eq].trim();
        let rest = &line[eq + 1..];
        let value = rest.trim();
        let value_lead = rest.len() - rest.trim_start().len();
        let val_span = Span { line: line_no, col: col_of(eq + 1 + value_lead) };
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
            "target" => {
                if value != "x86_64-linux-elf" {
                    return Err(diag::config_bad_value(key, value, val_span));
                }
                cfg.target = value.to_string();
            }
            "profile" => {
                if value != "none" {
                    return Err(diag::config_bad_value(key, value, val_span));
                }
                cfg.profile = value.to_string();
            }
            "contracts" => {
                let inner = value
                    .strip_prefix('[')
                    .and_then(|v| v.strip_suffix(']'))
                    .ok_or_else(|| diag::config_bad_value(key, value, val_span))?;
                if !inner.trim().is_empty() {
                    return Err(diag::contracts_not_yet(val_span));
                }
            }
            _ => return Err(diag::config_unknown_key(key, key_span)),
        }
        seen.push(key);
    }
    Ok(cfg)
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
    fn hedef_yalniz_x86_64_linux_elf() {
        assert_eq!(parse_config("target = arm64").unwrap_err().code, "E0021");
    }

    #[test]
    fn profil_yalniz_none() {
        assert_eq!(parse_config("profile = rocket").unwrap_err().code, "E0021");
    }

    #[test]
    fn kontrat_listesi_bos_olmali() {
        assert_eq!(parse_config("contracts = [while]").unwrap_err().code, "E0022");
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
