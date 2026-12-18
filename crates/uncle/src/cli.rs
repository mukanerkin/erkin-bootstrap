//! Command-line parsing.
//!
//! Format (B0 design §3, user decision):
//! `uncle <compile|run|check> <source> [to:<dir>] [as:<name>] [with k:v (and|,) k:v ...]`.
//! `to:` and `as:` are single tokens, each at most once, before `with`. After `with` come
//! `key:value` items; between them stands the word `and` or `,` (as a separate token or at the
//! end of an item). Keys: `layer`, `target`, `profile`, `contracts`, `args`. A multi-part
//! value comes as one token through the shell's quotes (`args:"input:a.txt, repeat:5"`) and is split at
//! commas with `split_list`; `args` here, `contracts` in the build. Since `check` produces no output
//! it takes no `to:`/`as:`; `args` only with `run`.

use std::path::PathBuf;

/// The `with` keys that override config (`profile < config < command`).
pub const CONFIG_KEYS: [&str; 5] = ["layer", "target", "profile", "contracts", "memory"];

/// Splits a multi-part value at commas and trims the blanks around each item. Blanks inside an item
/// are kept. `{{ … }}` is a literal group: its inside (commas, blanks, leading/trailing blanks included)
/// stays as it is, `{{` and `}}` are dropped; it may appear anywhere in an item and more than once.
/// `}}` cannot be written inside a group, and a comma cannot appear in an item outside a group (known limits).
/// A value of only blanks is the empty list. An empty item (`a,,b`, `a, `), an unclosed `{{` and an unmatched
/// `}}` are errors; `Err` carries the reason to show the user.
pub fn split_list(value: &str) -> Result<Vec<String>, String> {
    if value.trim().is_empty() {
        return Ok(vec![]);
    }
    // Each item is collected as a sequence of (character, from a group?); trimming touches only what is outside a group.
    let mut items: Vec<Vec<(char, bool)>> = vec![vec![]];
    let mut rest = value;
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("{{") {
            let Some(end) = after.find("}}") else {
                return Err("unclosed `{{` (a group is closed with `}}`)".to_string());
            };
            items.last_mut().unwrap().extend(after[..end].chars().map(|c| (c, true)));
            rest = &after[end + 2..];
        } else if rest.starts_with("}}") {
            return Err("unmatched `}}` (a group is opened with `{{`)".to_string());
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
            return Err("empty item; items are separated by commas".to_string());
        };
        let end = item.iter().rposition(|&(c, g)| g || !c.is_whitespace()).unwrap();
        out.push(item[start..=end].iter().map(|&(c, _)| c).collect());
    }
    Ok(out)
}

/// Arguments shared by the `compile`, `run` and `check` commands.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildArgs {
    pub source: PathBuf,
    pub to: Option<PathBuf>,
    pub as_name: Option<String>,
    /// Config keys in the order given (values are checked in the build).
    pub with: Vec<(String, String)>,
    /// The program's arguments (`argv(1)` onwards); `run` only.
    pub args: Vec<String>,
}

/// The subcommands of uncle.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Help,
    New { name: String },
    Compile(BuildArgs),
    Run(BuildArgs),
    /// Checks without compiling; produces no output (no `to:`/`as:`).
    Check(BuildArgs),
    Test { source: PathBuf },
}

/// Turns the argument list, without the program name, into a command.
/// On error returns the message to show the user.
pub fn parse_args(args: &[String]) -> Result<Command, String> {
    let Some((cmd, rest)) = args.split_first() else {
        return Ok(Command::Help);
    };
    match cmd.as_str() {
        "help" | "-h" | "--help" => Ok(Command::Help),
        "new" => match rest {
            [name] => Ok(Command::New { name: name.clone() }),
            [] => Err("`new` expects a project name".into()),
            _ => Err("`new` takes only one project name".into()),
        },
        "compile" | "run" | "check" => {
            let (args, saw_args) = parse_build(rest)?;
            if saw_args && cmd != "run" {
                return Err(format!("`args` is given only with `run`; `{cmd}` does not run the program"));
            }
            match cmd.as_str() {
                "compile" => Ok(Command::Compile(args)),
                "run" => Ok(Command::Run(args)),
                _ => {
                    if args.to.is_some() || args.as_name.is_some() {
                        return Err("`check` produces no output; `to:` and `as:` cannot be given".into());
                    }
                    Ok(Command::Check(args))
                }
            }
        }
        "test" => match rest {
            [source] => Ok(Command::Test { source: source.into() }),
            [] => Err("`test` expects a project directory".into()),
            _ => Err("`test` takes only one project directory".into()),
        },
        other => Err(format!("unknown command: `{other}` (for help: uncle help)")),
    }
}

/// Parses what comes after the source; the second value is whether an `args` item was given
/// (an empty `args:` counts as given, so that it is an error for `compile`/`check`).
fn parse_build(rest: &[String]) -> Result<(BuildArgs, bool), String> {
    let Some((source, mut rest)) = rest.split_first() else {
        return Err("expected a source (example: uncle compile .)".into());
    };
    let mut out = BuildArgs { source: source.into(), to: None, as_name: None, with: vec![], args: vec![] };
    while let Some((word, tail)) = rest.split_first() {
        if word == "with" {
            let saw_args = parse_with(tail, &mut out)?;
            return Ok((out, saw_args));
        }
        if word == "to" || word == "as" {
            let example = tail.first().map_or(if word == "to" { "out" } else { "name" }, |v| v.as_str());
            return Err(format!("`{word}` is now written as a single token: `{word}:{example}`"));
        }
        let (key, value) = word.split_once(':').unwrap_or((word, ""));
        if key != "to" && key != "as" {
            return Err(format!("unexpected argument: `{word}` (expected `to:<dir>`, `as:<name>` or `with`)"));
        }
        if value.is_empty() {
            return Err(format!("`{key}:` expects a value (example: `{key}:{}`)", if key == "to" { "out" } else { "name" }));
        }
        let dup = if key == "to" {
            out.to.replace(value.into()).is_some()
        } else {
            out.as_name.replace(value.to_string()).is_some()
        };
        if dup {
            return Err(format!("`{key}:` was given more than once"));
        }
        rest = tail;
    }
    Ok((out, false))
}

/// Processes the items after `with` into `out`. Returns `true` if `args` was given.
fn parse_with(items: &[String], out: &mut BuildArgs) -> Result<bool, String> {
    let mut seen: Vec<String> = Vec::new();
    // Whether the next token must be an item (yes at the start and after every separator).
    let mut want_item = true;
    for tok in items {
        if tok == "and" || tok == "," {
            if want_item {
                return Err(match seen.last() {
                    None => format!("`{tok}` cannot come right after `with`; first write a `key:value` item"),
                    Some(k) => format!("two separators in a row after item `{k}` (`{tok}`)"),
                });
            }
            want_item = true;
            continue;
        }
        if !want_item {
            return Err(format!("`and` or `,` is missing between items: before `{tok}`"));
        }
        if tok == "with" {
            return Err("`with` was given more than once".into());
        }
        // A comma at the end of an item is a separator: `layer:sys,`.
        let (item, sep) = match tok.strip_suffix(',') {
            Some(i) => (i, true),
            None => (tok.as_str(), false),
        };
        want_item = sep;
        if let Some(old) = item.strip_prefix('-') {
            return Err(format!("`{item}` is the old form; write `{old}` (example: `with layer:sys`)"));
        }
        let Some((key, value)) = item.split_once(':') else {
            return Err(format!("`{item}` is invalid; the form is `key:value` (example: `layer:sys`)"));
        };
        if key.is_empty() {
            return Err(format!("`{item}` is invalid; the key is missing (form `key:value`)"));
        }
        if key == "to" || key == "as" {
            return Err(format!("`{key}:` is written before `with` (example: `uncle compile . {key}:… with layer:sys`)"));
        }
        if key != "args" && !CONFIG_KEYS.contains(&key) {
            return Err(format!(
                "unknown key for `with`: `{key}` (keys: layer, target, profile, contracts, memory, args)"
            ));
        }
        if seen.iter().any(|k| k == key) {
            return Err(format!("`with` key `{key}` was given more than once"));
        }
        seen.push(key.to_string());
        if key == "args" {
            out.args = split_list(value).map_err(|why| format!("`args:{value}` is invalid: {why} (example: `args:\"a, b\"`)"))?;
        } else if value.is_empty() && key != "contracts" {
            return Err(format!("`{key}:` expects a value"));
        } else {
            out.with.push((key.to_string(), value.to_string()));
        }
    }
    if want_item {
        return Err(match seen.last() {
            None => "`with` expects at least one `key:value` (example: `with layer:sys`)".into(),
            Some(k) => format!("there is a separator after item `{k}` but no item"),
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
    fn new_form_is_parsed() {
        let got = parse_args(&s(&[
            "run", ".", "to:out", "as:x", "with", "target:x86_64-linux-elf", "and", "layer:sys,", "args:a, b",
        ]));
        // `run` takes no `to:`, but that is the build's job (E0021), not this parser's; here the fields are tested.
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
    fn compile_forms() {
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
    fn old_form_gives_hint() {
        let e = parse_args(&s(&["compile", ".", "to", "out"])).unwrap_err();
        assert!(e.contains("`to:out`"), "the hint must show the new form: {e}");
        let e = parse_args(&s(&["compile", ".", "as", "name"])).unwrap_err();
        assert!(e.contains("`as:name`"), "the hint must show the new form: {e}");
        let e = parse_args(&s(&["compile", ".", "with", "-layer:sys"])).unwrap_err();
        assert!(e.contains("`layer:sys`"), "the hint must show the new form: {e}");
    }

    #[test]
    fn separator_errors() {
        let e = parse_args(&s(&["compile", ".", "with", "layer:sys", "target:x"])).unwrap_err();
        assert!(e.contains("`and`") && e.contains("target:x"), "named by the missing separator: {e}");
        for bad in [
            &["compile", ".", "with", "and", "layer:sys"][..],
            &["compile", ".", "with", ",", "layer:sys"],
            &["compile", ".", "with", "layer:sys", "and"],
            &["compile", ".", "with", "layer:sys,"],
            &["compile", ".", "with", "layer:sys", "and", "and", "profile:none"],
            &["compile", ".", "with", "layer:sys,", ",", "profile:none"],
            &["compile", ".", "with"],
        ] {
            assert!(parse_args(&s(bad)).is_err(), "must be rejected: {bad:?}");
        }
    }

    #[test]
    fn unknown_and_repeated_key() {
        let e = parse_args(&s(&["run", ".", "with", "targt:vm"])).unwrap_err();
        assert!(e.contains("`targt`"), "the key must be in the message: {e}");
        let e = parse_args(&s(&["run", ".", "with", "layer:sys", "and", "layer:app"])).unwrap_err();
        assert!(e.contains("`layer`") && e.contains("more than once"), "the repeated key must be in the message: {e}");
        let e = parse_args(&s(&["run", ".", "with", ":sys"])).unwrap_err();
        assert!(e.contains("`:sys`"), "an item without a key must be rejected: {e}");
        let e = parse_args(&s(&["run", ".", "with", "layer"])).unwrap_err();
        assert!(e.contains("`layer`"), "an item without a value must be rejected: {e}");
        assert!(parse_args(&s(&["run", ".", "with", "layer:"])).is_err(), "an empty layer must be rejected");
    }

    #[test]
    fn to_as_errors() {
        assert!(parse_args(&s(&["compile", "x", "to:a", "to:b"])).unwrap_err().contains("more than once"));
        assert!(parse_args(&s(&["compile", "x", "as:a", "as:b"])).unwrap_err().contains("more than once"));
        assert!(parse_args(&s(&["compile", "x", "to:"])).is_err(), "an empty `to:` must be rejected");
        assert!(parse_args(&s(&["compile", "x", "as:"])).is_err(), "an empty `as:` must be rejected");
        assert!(parse_args(&s(&["compile", "x", "with", "layer:sys", "and", "to:y"])).unwrap_err().contains("before `with`"));
        assert!(parse_args(&s(&["compile", "x", "with", "layer:sys", "with", "profile:none"])).is_err());
        assert!(parse_args(&s(&["compile", "x", "extra"])).unwrap_err().contains("unexpected argument"));
    }

    #[test]
    fn args_and_contracts_are_split() {
        assert_eq!(
            parse_args(&s(&["run", "x", "with", "args:", "and", "contracts:"])),
            Ok(Command::Run(BuildArgs { with: vec![kv("contracts", "")], ..build("x") }))
        );
        assert_eq!(
            parse_args(&s(&["run", "x", "with", "args: input:input.txt ,repeat:5, two words ", ",", "contracts:dbc, region"])),
            Ok(Command::Run(BuildArgs {
                with: vec![kv("contracts", "dbc, region")],
                args: vec!["input:input.txt".into(), "repeat:5".into(), "two words".into()],
                ..build("x")
            }))
        );
        assert_eq!(
            parse_args(&s(&["run", "x", "with", "args:  "])),
            Ok(Command::Run(build("x"))),
            "only blanks means no arguments"
        );
    }

    fn items(v: &str) -> Result<Vec<String>, String> {
        split_list(v)
    }

    #[test]
    fn group_keeps_comma() {
        assert_eq!(
            items("title:{{Hello, world}}, repeat:5"),
            Ok(vec!["title:Hello, world".to_string(), "repeat:5".to_string()])
        );
        // More than one group in an item, anywhere in the item.
        assert_eq!(items("{{a,}}b{{,c}}, d"), Ok(vec!["a,b,c".to_string(), "d".to_string()]));
    }

    #[test]
    fn group_keeps_blanks() {
        // Leading/trailing blanks inside a group stay; those outside are trimmed.
        assert_eq!(items("  {{ a  b }}  , x"), Ok(vec![" a  b ".to_string(), "x".to_string()]));
        assert_eq!(items("t: {{ y }} "), Ok(vec!["t:  y ".to_string()]));
    }

    #[test]
    fn unclosed_group_is_rejected() {
        let e = items("a, {{b, c").unwrap_err();
        assert!(e.contains("unclosed") && e.contains("{{"), "{e}");
        let e = parse_args(&s(&["run", "x", "with", "args:{{a"])).unwrap_err();
        assert!(e.contains("unclosed"), "{e}");
    }

    #[test]
    fn unmatched_close_is_rejected() {
        let e = items("a}}, b").unwrap_err();
        assert!(e.contains("unmatched") && e.contains("}}"), "{e}");
        let e = items("{{a}}}}").unwrap_err();
        assert!(e.contains("unmatched"), "{e}");
        assert!(parse_args(&s(&["run", "x", "with", "args:b}}"])).unwrap_err().contains("unmatched"));
    }

    #[test]
    fn args_empty_item_is_rejected() {
        for bad in ["args:a,,b", "args:a, ", "args:,a"] {
            let e = parse_args(&s(&["run", "x", "with", bad])).unwrap_err();
            assert!(e.contains("empty item"), "{bad}: {e}");
        }
    }

    #[test]
    fn args_only_with_run() {
        for cmd in ["compile", "check"] {
            let e = parse_args(&s(&[cmd, "x", "with", "args:a"])).unwrap_err();
            assert!(e.contains("`args`") && e.contains("run"), "{cmd}: {e}");
        }
    }

    #[test]
    fn unknown_command_is_rejected() {
        assert!(parse_args(&s(&["build", "x"])).unwrap_err().contains("build"));
    }

    #[test]
    fn check_form() {
        assert_eq!(parse_args(&s(&["check", "x"])), Ok(Command::Check(build("x"))));
        assert_eq!(
            parse_args(&s(&["check", "x", "with", "layer:sys"])),
            Ok(Command::Check(BuildArgs { with: vec![kv("layer", "sys")], ..build("x") }))
        );
        assert!(parse_args(&s(&["check", "x", "to:y"])).unwrap_err().contains("produces no output"));
        assert!(parse_args(&s(&["check", "x", "as:y"])).is_err());
    }

    #[test]
    fn empty_arguments_is_help() {
        assert_eq!(parse_args(&[]), Ok(Command::Help));
    }

    #[test]
    fn new_and_test() {
        assert_eq!(parse_args(&s(&["new", "p"])), Ok(Command::New { name: "p".into() }));
        assert_eq!(parse_args(&s(&["test", "p"])), Ok(Command::Test { source: "p".into() }));
        assert!(parse_args(&s(&["new"])).is_err());
    }
}
