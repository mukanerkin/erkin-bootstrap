//! Komut satırı ayrıştırma.
//!
//! Biçim (B0 tasarımı §3, kullanıcı kararı):
//! `uncle <compile|run|check> <kaynak> [to:<dizin>] [as:<ad>] [with k:v (and|,) k:v ...]`.
//! `to:` ve `as:` tek token, her biri en fazla bir kez, `with`'ten önce. `with`'ten sonra
//! `anahtar:değer` öğeleri gelir; aralarında `and` kelimesi ya da `,` (ayrı token ya da öğenin
//! sonunda) durur. Anahtarlar: `layer`, `target`, `profile`, `contracts`, `args`. Çok parçalı
//! değer kabuğun tırnağıyla tek token gelir (`args:"input:a.txt, repeat:5"`) ve `split_list` ile
//! virgüllerden bölünür; `args` burada, `contracts` build'de. `check` çıktı üretmediği için
//! `to:`/`as:` almaz; `args` yalnız `run`'da.

use std::path::PathBuf;

/// Config'i ezen `with` anahtarları (`profil < config < komut`).
pub const CONFIG_KEYS: [&str; 4] = ["layer", "target", "profile", "contracts"];

/// Çok parçalı değeri virgüllerden böler, her öğenin kenar boşluklarını kırpar. Öğe içindeki
/// boşluk korunur. `{{ … }}` değişmez bir gruptur: içi (virgül, boşluk, baş/son boşluk dahil)
/// olduğu gibi kalır, `{{` ve `}}` atılır; öğenin herhangi bir yerinde ve birden çok kez olabilir.
/// Grubun içinde `}}` yazılamaz, grup dışında öğe içinde virgül olamaz (bilinen sınırlar).
/// Yalnız boşluktan oluşan değer boş listedir. Boş öğe (`a,,b`, `a, `), kapanmamış `{{` ve eşi
/// olmayan `}}` hatadır; `Err` kullanıcıya gösterilecek nedeni taşır.
pub fn split_list(value: &str) -> Result<Vec<String>, String> {
    if value.trim().is_empty() {
        return Ok(vec![]);
    }
    // Her öğe (karakter, gruptan mı) dizisi olarak toplanır; kırpma yalnız grup dışındakine dokunur.
    let mut items: Vec<Vec<(char, bool)>> = vec![vec![]];
    let mut rest = value;
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("{{") {
            let Some(end) = after.find("}}") else {
                return Err("kapanmamış `{{` (grup `}}` ile kapanır)".to_string());
            };
            items.last_mut().unwrap().extend(after[..end].chars().map(|c| (c, true)));
            rest = &after[end + 2..];
        } else if rest.starts_with("}}") {
            return Err("eşi olmayan `}}` (grup `{{` ile açılır)".to_string());
        } else {
            if c == ',' {
                items.push(vec![]);
            } else {
                items.last_mut().unwrap().push((c, false));
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    let mut out = Vec::new();
    for item in items {
        let start = item.iter().position(|&(c, g)| g || !c.is_whitespace());
        let Some(start) = start else {
            return Err("boş öğe var; öğeler virgülle ayrılır".to_string());
        };
        let end = item.iter().rposition(|&(c, g)| g || !c.is_whitespace()).unwrap();
        out.push(item[start..=end].iter().map(|&(c, _)| c).collect());
    }
    Ok(out)
}

/// `compile`, `run` ve `check` komutlarının ortak argümanları.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildArgs {
    pub source: PathBuf,
    pub to: Option<PathBuf>,
    pub as_name: Option<String>,
    /// Config anahtarları, verildiği sırayla (değerler build'de denetlenir).
    pub with: Vec<(String, String)>,
    /// Programın argümanları (`argv(1)` ve sonrası); yalnız `run`.
    pub args: Vec<String>,
}

/// uncle'ın alt komutları.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Help,
    New { name: String },
    Compile(BuildArgs),
    Run(BuildArgs),
    /// Derlemeden denetler; çıktı üretmez (`to:`/`as:` yok).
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
        "compile" | "run" | "check" => {
            let (args, saw_args) = parse_build(rest)?;
            if saw_args && cmd != "run" {
                return Err(format!("`args` yalnız `run` ile verilir; `{cmd}` programı çalıştırmaz"));
            }
            match cmd.as_str() {
                "compile" => Ok(Command::Compile(args)),
                "run" => Ok(Command::Run(args)),
                _ => {
                    if args.to.is_some() || args.as_name.is_some() {
                        return Err("`check` çıktı üretmez; `to:` ve `as:` verilemez".into());
                    }
                    Ok(Command::Check(args))
                }
            }
        }
        "test" => match rest {
            [source] => Ok(Command::Test { source: source.into() }),
            [] => Err("`test` bir proje dizini bekliyor".into()),
            _ => Err("`test` yalnız bir proje dizini alır".into()),
        },
        other => Err(format!("bilinmeyen komut: `{other}` (yardım için: uncle help)")),
    }
}

/// Kaynaktan sonrasını ayrıştırır; ikinci değer `args` öğesinin verilip verilmediğidir
/// (boş `args:` da verilmiş sayılır, `compile`/`check`'te hata olsun diye).
fn parse_build(rest: &[String]) -> Result<(BuildArgs, bool), String> {
    let Some((source, mut rest)) = rest.split_first() else {
        return Err("kaynak bekleniyordu (örnek: uncle compile .)".into());
    };
    let mut out = BuildArgs { source: source.into(), to: None, as_name: None, with: vec![], args: vec![] };
    while let Some((word, tail)) = rest.split_first() {
        if word == "with" {
            let saw_args = parse_with(tail, &mut out)?;
            return Ok((out, saw_args));
        }
        if word == "to" || word == "as" {
            let example = tail.first().map_or(if word == "to" { "out" } else { "ad" }, |v| v.as_str());
            return Err(format!("`{word}` artık tek token yazılır: `{word}:{example}`"));
        }
        let (key, value) = word.split_once(':').unwrap_or((word, ""));
        if key != "to" && key != "as" {
            return Err(format!("beklenmeyen argüman: `{word}` (`to:<dizin>`, `as:<ad>` ya da `with` bekleniyordu)"));
        }
        if value.is_empty() {
            return Err(format!("`{key}:` bir değer bekliyor (örnek: `{key}:{}`)", if key == "to" { "out" } else { "ad" }));
        }
        let dup = if key == "to" {
            out.to.replace(value.into()).is_some()
        } else {
            out.as_name.replace(value.to_string()).is_some()
        };
        if dup {
            return Err(format!("`{key}:` birden fazla kez verildi"));
        }
        rest = tail;
    }
    Ok((out, false))
}

/// `with`'ten sonraki öğeleri `out`'a işler. `args` verildiyse `true` döner.
fn parse_with(items: &[String], out: &mut BuildArgs) -> Result<bool, String> {
    let mut seen: Vec<String> = Vec::new();
    // Sıradaki token bir öğe olmalı mı (başta ve her ayırıcıdan sonra evet).
    let mut want_item = true;
    for tok in items {
        if tok == "and" || tok == "," {
            if want_item {
                return Err(match seen.last() {
                    None => format!("`with`'ten hemen sonra `{tok}` gelemez; önce bir `anahtar:değer` yaz"),
                    Some(k) => format!("`{k}` öğesinden sonra art arda iki ayırıcı var (`{tok}`)"),
                });
            }
            want_item = true;
            continue;
        }
        if !want_item {
            return Err(format!("öğeler arasında `and` ya da `,` eksik: `{tok}` öncesi"));
        }
        if tok == "with" {
            return Err("`with` birden fazla kez verildi".into());
        }
        // Öğenin sonundaki virgül ayırıcıdır: `layer:sys,`.
        let (item, sep) = match tok.strip_suffix(',') {
            Some(i) => (i, true),
            None => (tok.as_str(), false),
        };
        want_item = sep;
        if let Some(old) = item.strip_prefix('-') {
            return Err(format!("`{item}` eski biçim; `{old}` yaz (örnek: `with layer:sys`)"));
        }
        let Some((key, value)) = item.split_once(':') else {
            return Err(format!("`{item}` geçersiz; biçim `anahtar:değer` (örnek: `layer:sys`)"));
        };
        if key.is_empty() {
            return Err(format!("`{item}` geçersiz; anahtar eksik (biçim `anahtar:değer`)"));
        }
        if key == "to" || key == "as" {
            return Err(format!("`{key}:` `with`'ten önce yazılır (örnek: `uncle compile . {key}:… with layer:sys`)"));
        }
        if key != "args" && !CONFIG_KEYS.contains(&key) {
            return Err(format!(
                "`with` için bilinmeyen anahtar: `{key}` (anahtarlar: layer, target, profile, contracts, args)"
            ));
        }
        if seen.iter().any(|k| k == key) {
            return Err(format!("`with` anahtarı `{key}` birden fazla kez verildi"));
        }
        seen.push(key.to_string());
        if key == "args" {
            out.args = split_list(value).map_err(|why| format!("`args:{value}` geçersiz: {why} (örnek: `args:\"a, b\"`)"))?;
        } else if value.is_empty() && key != "contracts" {
            return Err(format!("`{key}:` bir değer bekliyor"));
        } else {
            out.with.push((key.to_string(), value.to_string()));
        }
    }
    if want_item {
        return Err(match seen.last() {
            None => "`with` en az bir `anahtar:değer` bekliyor (örnek: `with layer:sys`)".into(),
            Some(k) => format!("`{k}` öğesinden sonra ayırıcı var ama öğe yok"),
        });
    }
    Ok(seen.iter().any(|k| k == "args"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(a: &[&str]) -> Vec<String> {
        a.iter().map(|x| x.to_string()).collect()
    }

    fn build(source: &str) -> BuildArgs {
        BuildArgs { source: source.into(), to: None, as_name: None, with: vec![], args: vec![] }
    }

    fn kv(k: &str, v: &str) -> (String, String) {
        (k.to_string(), v.to_string())
    }

    #[test]
    fn yeni_bicim_ayristirilir() {
        let got = parse_args(&s(&[
            "run", ".", "to:out", "as:x", "with", "target:x86_64-linux-elf", "and", "layer:sys,", "args:a, b",
        ]));
        // `run` `to:` almaz ama bu ayrıştırıcının değil build'in işi (E0021); burada alanlar sınanır.
        assert_eq!(
            got,
            Ok(Command::Run(BuildArgs {
                to: Some("out".into()),
                as_name: Some("x".into()),
                with: vec![kv("target", "x86_64-linux-elf"), kv("layer", "sys")],
                args: vec!["a".into(), "b".into()],
                ..build(".")
            }))
        );
    }

    #[test]
    fn compile_bicimleri() {
        assert_eq!(parse_args(&s(&["compile", "x"])), Ok(Command::Compile(build("x"))));
        assert_eq!(
            parse_args(&s(&["compile", "x", "to:y"])),
            Ok(Command::Compile(BuildArgs { to: Some("y".into()), ..build("x") }))
        );
        assert_eq!(
            parse_args(&s(&["compile", "x", "as:z", "to:y", "with", "layer:sys", ",", "profile:none"])),
            Ok(Command::Compile(BuildArgs {
                to: Some("y".into()),
                as_name: Some("z".into()),
                with: vec![kv("layer", "sys"), kv("profile", "none")],
                ..build("x")
            }))
        );
    }

    #[test]
    fn eski_bicim_ipucu_verir() {
        let e = parse_args(&s(&["compile", ".", "to", "out"])).unwrap_err();
        assert!(e.contains("`to:out`"), "ipucu yeni biçimi göstermeli: {e}");
        let e = parse_args(&s(&["compile", ".", "as", "ad"])).unwrap_err();
        assert!(e.contains("`as:ad`"), "ipucu yeni biçimi göstermeli: {e}");
        let e = parse_args(&s(&["compile", ".", "with", "-layer:sys"])).unwrap_err();
        assert!(e.contains("`layer:sys`"), "ipucu yeni biçimi göstermeli: {e}");
    }

    #[test]
    fn ayirici_hatalari() {
        let e = parse_args(&s(&["compile", ".", "with", "layer:sys", "target:x"])).unwrap_err();
        assert!(e.contains("`and`") && e.contains("target:x"), "eksik ayırıcı adıyla: {e}");
        for bad in [
            &["compile", ".", "with", "and", "layer:sys"][..],
            &["compile", ".", "with", ",", "layer:sys"],
            &["compile", ".", "with", "layer:sys", "and"],
            &["compile", ".", "with", "layer:sys,"],
            &["compile", ".", "with", "layer:sys", "and", "and", "profile:none"],
            &["compile", ".", "with", "layer:sys,", ",", "profile:none"],
            &["compile", ".", "with"],
        ] {
            assert!(parse_args(&s(bad)).is_err(), "reddedilmeli: {bad:?}");
        }
    }

    #[test]
    fn bilinmeyen_ve_tekrar_anahtar() {
        let e = parse_args(&s(&["run", ".", "with", "targt:vm"])).unwrap_err();
        assert!(e.contains("`targt`"), "anahtar mesajda olmalı: {e}");
        let e = parse_args(&s(&["run", ".", "with", "layer:sys", "and", "layer:app"])).unwrap_err();
        assert!(e.contains("`layer`") && e.contains("birden fazla"), "tekrar anahtar mesajda olmalı: {e}");
        let e = parse_args(&s(&["run", ".", "with", ":sys"])).unwrap_err();
        assert!(e.contains("`:sys`"), "anahtarsız öğe reddedilmeli: {e}");
        let e = parse_args(&s(&["run", ".", "with", "layer"])).unwrap_err();
        assert!(e.contains("`layer`"), "değersiz öğe reddedilmeli: {e}");
        assert!(parse_args(&s(&["run", ".", "with", "layer:"])).is_err(), "boş katman reddedilmeli");
    }

    #[test]
    fn to_as_hatalari() {
        assert!(parse_args(&s(&["compile", "x", "to:a", "to:b"])).unwrap_err().contains("birden fazla"));
        assert!(parse_args(&s(&["compile", "x", "as:a", "as:b"])).unwrap_err().contains("birden fazla"));
        assert!(parse_args(&s(&["compile", "x", "to:"])).is_err(), "boş `to:` reddedilmeli");
        assert!(parse_args(&s(&["compile", "x", "as:"])).is_err(), "boş `as:` reddedilmeli");
        assert!(parse_args(&s(&["compile", "x", "with", "layer:sys", "and", "to:y"])).unwrap_err().contains("önce"));
        assert!(parse_args(&s(&["compile", "x", "with", "layer:sys", "with", "profile:none"])).is_err());
        assert!(parse_args(&s(&["compile", "x", "fazla"])).unwrap_err().contains("fazla"));
    }

    #[test]
    fn args_ve_contracts_bolunur() {
        assert_eq!(
            parse_args(&s(&["run", "x", "with", "args:", "and", "contracts:"])),
            Ok(Command::Run(BuildArgs { with: vec![kv("contracts", "")], ..build("x") }))
        );
        assert_eq!(
            parse_args(&s(&["run", "x", "with", "args: input:girdi.txt ,repeat:5, iki kelime ", ",", "contracts:while, for"])),
            Ok(Command::Run(BuildArgs {
                with: vec![kv("contracts", "while, for")],
                args: vec!["input:girdi.txt".into(), "repeat:5".into(), "iki kelime".into()],
                ..build("x")
            }))
        );
        assert_eq!(
            parse_args(&s(&["run", "x", "with", "args:  "])),
            Ok(Command::Run(build("x"))),
            "yalnız boşluk argümansızdır"
        );
    }

    fn liste(v: &str) -> Result<Vec<String>, String> {
        split_list(v)
    }

    #[test]
    fn grup_virgulu_korur() {
        assert_eq!(
            liste("title:{{Merhaba, dünya}}, repeat:5"),
            Ok(vec!["title:Merhaba, dünya".to_string(), "repeat:5".to_string()])
        );
        // Bir öğede birden fazla grup, öğenin herhangi bir yerinde.
        assert_eq!(liste("{{a,}}b{{,c}}, d"), Ok(vec!["a,b,c".to_string(), "d".to_string()]));
    }

    #[test]
    fn grup_boslugu_korur() {
        // Grubun içindeki baş/son boşluk kalır; dışındaki kırpılır.
        assert_eq!(liste("  {{ a  b }}  , x"), Ok(vec![" a  b ".to_string(), "x".to_string()]));
        assert_eq!(liste("t: {{ y }} "), Ok(vec!["t:  y ".to_string()]));
    }

    #[test]
    fn kapanmamis_grup_reddedilir() {
        let e = liste("a, {{b, c").unwrap_err();
        assert!(e.contains("kapanmamış") && e.contains("{{"), "{e}");
        let e = parse_args(&s(&["run", "x", "with", "args:{{a"])).unwrap_err();
        assert!(e.contains("kapanmamış"), "{e}");
    }

    #[test]
    fn esi_olmayan_kapanis_reddedilir() {
        let e = liste("a}}, b").unwrap_err();
        assert!(e.contains("eşi olmayan") && e.contains("}}"), "{e}");
        let e = liste("{{a}}}}").unwrap_err();
        assert!(e.contains("eşi olmayan"), "{e}");
        assert!(parse_args(&s(&["run", "x", "with", "args:b}}"])).unwrap_err().contains("eşi olmayan"));
    }

    #[test]
    fn args_bos_oge_reddedilir() {
        for bad in ["args:a,,b", "args:a, ", "args:,a"] {
            let e = parse_args(&s(&["run", "x", "with", bad])).unwrap_err();
            assert!(e.contains("boş öğe"), "{bad}: {e}");
        }
    }

    #[test]
    fn args_yalniz_run_da() {
        for cmd in ["compile", "check"] {
            let e = parse_args(&s(&[cmd, "x", "with", "args:a"])).unwrap_err();
            assert!(e.contains("`args`") && e.contains("run"), "{cmd}: {e}");
        }
    }

    #[test]
    fn bilinmeyen_komut_reddedilir() {
        assert!(parse_args(&s(&["derle", "x"])).unwrap_err().contains("derle"));
    }

    #[test]
    fn check_bicimi() {
        assert_eq!(parse_args(&s(&["check", "x"])), Ok(Command::Check(build("x"))));
        assert_eq!(
            parse_args(&s(&["check", "x", "with", "layer:sys"])),
            Ok(Command::Check(BuildArgs { with: vec![kv("layer", "sys")], ..build("x") }))
        );
        assert!(parse_args(&s(&["check", "x", "to:y"])).unwrap_err().contains("çıktı üretmez"));
        assert!(parse_args(&s(&["check", "x", "as:y"])).is_err());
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
