//! Komut satırı ayrıştırma.
//!
//! Biçim tasarım belgesi §6'dakidir:
//! `uncle compile <kaynak> [to <dizin>] [as <ad>] [with -anahtar:değer ...]`;
//! `uncle check <kaynak> [with ...]` çıktı üretmediği için `to`/`as` almaz.
//! `to`, `as` ve `with` herhangi bir sırada gelebilir, her biri en fazla bir kez.

use std::path::PathBuf;

/// `compile` ve `run` komutlarının ortak argümanları.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildArgs {
    pub source: PathBuf,
    pub to: Option<PathBuf>,
    pub as_name: Option<String>,
    pub with: Vec<(String, String)>,
}

/// uncle'ın alt komutları.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Help,
    New { name: String },
    Compile(BuildArgs),
    Run(BuildArgs),
    /// Derlemeden denetler; çıktı üretmez (`to`/`as` yok).
    Check(BuildArgs),
    Test { source: PathBuf },
}

/// Program adı hariç argüman listesini bir komuta çevirir.
/// Hata durumunda kullanıcıya gösterilecek Türkçe mesajı döndürür.
pub fn parse_args(args: &[String]) -> Result<Command, String> {
    let Some((cmd, rest)) = args.split_first() else {
        return Ok(Command::Help);
    };
    match cmd.as_str() {
        "help" | "-h" | "--help" => Ok(Command::Help),
        "new" => match rest {
            [name] => Ok(Command::New { name: name.clone() }),
            [] => Err("`new` bir proje adı bekliyor".into()),
            _ => Err("`new` yalnız bir proje adı alır".into()),
        },
        "compile" => parse_build(rest).map(Command::Compile),
        "run" => parse_build(rest).map(Command::Run),
        "check" => {
            let args = parse_build(rest)?;
            if args.to.is_some() || args.as_name.is_some() {
                return Err("`check` çıktı üretmez; `to` ve `as` verilemez".into());
            }
            Ok(Command::Check(args))
        }
        "test" => match rest {
            [source] => Ok(Command::Test { source: source.into() }),
            [] => Err("`test` bir proje dizini bekliyor".into()),
            _ => Err("`test` yalnız bir proje dizini alır".into()),
        },
        other => Err(format!("bilinmeyen komut: `{other}` (yardım için: uncle help)")),
    }
}

fn parse_build(rest: &[String]) -> Result<BuildArgs, String> {
    let Some((source, mut rest)) = rest.split_first() else {
        return Err("kaynak bekleniyordu (örnek: uncle compile .)".into());
    };
    let mut out = BuildArgs {
        source: source.into(),
        to: None,
        as_name: None,
        with: vec![],
    };
    let mut seen_with = false;
    while let Some((word, tail)) = rest.split_first() {
        match word.as_str() {
            "to" | "as" => {
                let Some((value, tail2)) = tail.split_first() else {
                    return Err(format!("`{word}` bir değer bekliyor"));
                };
                let dup = if word == "to" {
                    out.to.replace(value.into()).is_some()
                } else {
                    out.as_name.replace(value.clone()).is_some()
                };
                if dup {
                    return Err(format!("`{word}` birden fazla kez verildi"));
                }
                rest = tail2;
            }
            "with" => {
                if seen_with {
                    return Err("`with` birden fazla kez verildi".into());
                }
                seen_with = true;
                let n = tail.iter().take_while(|w| w.starts_with('-')).count();
                if n == 0 {
                    return Err("`with` en az bir `-anahtar:değer` bekliyor".into());
                }
                for w in &tail[..n] {
                    let (k, v) = w[1..]
                        .split_once(':')
                        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
                        .ok_or_else(|| format!("`{w}` geçersiz; biçim `-anahtar:değer`"))?;
                    out.with.push((k.to_string(), v.to_string()));
                }
                rest = &tail[n..];
            }
            other => return Err(format!("beklenmeyen argüman: `{other}`")),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(a: &[&str]) -> Vec<String> {
        a.iter().map(|x| x.to_string()).collect()
    }

    fn build(source: &str) -> BuildArgs {
        BuildArgs { source: source.into(), to: None, as_name: None, with: vec![] }
    }

    #[test]
    fn compile_dort_bicim() {
        assert_eq!(parse_args(&s(&["compile", "x"])), Ok(Command::Compile(build("x"))));
        assert_eq!(
            parse_args(&s(&["compile", "x", "to", "y"])),
            Ok(Command::Compile(BuildArgs { to: Some("y".into()), ..build("x") }))
        );
        assert_eq!(
            parse_args(&s(&["compile", "x", "as", "z"])),
            Ok(Command::Compile(BuildArgs { as_name: Some("z".into()), ..build("x") }))
        );
        assert_eq!(
            parse_args(&s(&["compile", "x", "to", "y", "as", "z", "with", "-os:linux"])),
            Ok(Command::Compile(BuildArgs {
                to: Some("y".into()),
                as_name: Some("z".into()),
                with: vec![("os".into(), "linux".into())],
                ..build("x")
            }))
        );
    }

    #[test]
    fn sira_serbest() {
        assert_eq!(
            parse_args(&s(&["run", "x", "with", "-layer:sys", "as", "z"])),
            Ok(Command::Run(BuildArgs {
                as_name: Some("z".into()),
                with: vec![("layer".into(), "sys".into())],
                ..build("x")
            }))
        );
    }

    #[test]
    fn bilinmeyen_komut_reddedilir() {
        assert!(parse_args(&s(&["derle", "x"])).unwrap_err().contains("derle"));
    }

    #[test]
    fn with_bicimsiz_deger_reddedilir() {
        assert!(parse_args(&s(&["compile", "x", "with", "os"])).is_err());
        assert!(parse_args(&s(&["compile", "x", "with", "-os"])).is_err());
    }

    #[test]
    fn tekrarlanan_to_reddedilir() {
        assert!(parse_args(&s(&["compile", "x", "to", "a", "to", "b"])).is_err());
    }

    #[test]
    fn check_bicimi() {
        assert_eq!(parse_args(&s(&["check", "x"])), Ok(Command::Check(build("x"))));
        assert_eq!(
            parse_args(&s(&["check", "x", "with", "-layer:sys"])),
            Ok(Command::Check(BuildArgs { with: vec![("layer".into(), "sys".into())], ..build("x") }))
        );
        assert!(parse_args(&s(&["check", "x", "to", "y"])).unwrap_err().contains("çıktı üretmez"));
        assert!(parse_args(&s(&["check", "x", "as", "y"])).is_err());
    }

    #[test]
    fn bos_arguman_help_dir() {
        assert_eq!(parse_args(&[]), Ok(Command::Help));
    }

    #[test]
    fn new_ve_test() {
        assert_eq!(parse_args(&s(&["new", "p"])), Ok(Command::New { name: "p".into() }));
        assert_eq!(parse_args(&s(&["test", "p"])), Ok(Command::Test { source: "p".into() }));
        assert!(parse_args(&s(&["new"])).is_err());
    }
}
