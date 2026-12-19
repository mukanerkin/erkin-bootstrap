//! uncle — UNiversal Computer Language Erkin.
//!
//! Erkin's Swiss army knife: compiler, runner, test runner and project
//! generator in a single binary.

mod build;
mod cli;
mod new;
mod profiles;
mod sources;
mod stdlib;
mod test;

use cli::{parse_args, Command};
use std::process::ExitCode;

const HELP: &str = "\
uncle — the Erkin toolchain

Usage:
  uncle new <name>                       creates a new project
  uncle compile <source> [to:<dir>] [as:<name>] [with key:value and ...]
                                         compiles the project (default output: target/)
  uncle run <source> [as:<name>] [with ... and args:\"a, b\"]
                                         compiles and runs with arguments (output: cache/)
  uncle check <source> [with key:value and ...]
                                         checks without compiling; writes no file
  uncle test <source>                    runs the programs under tests/ on both targets
  uncle help                             shows this help

<source> is a project directory; `.` is enough for the current directory.
`with` items are separated by `and` or `,`; keys: layer, target, profile, contracts, memory
(override config) and args (run only; the program's arguments). A multi-part value is quoted;
items are separated by commas and surrounding blanks are trimmed. {{ … }} is a literal
group: commas and blanks inside stay as they are (}} cannot appear inside a group):
  uncle run . as:example with layer:sys, args:\"input:in.txt, repeat:5\"
  uncle run . with args:\"title:{{Hello, world}}, repeat:5\"
  uncle run . with contracts:\"dbc, region\"

Targets: x86_64-linux-elf (machine code, default) and vm (uncle's meta-VM: memory access is
checked, errors carry file:line and function name). vm works only with run and test:
  uncle run . with target:vm
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = match parse_args(&args) {
        Ok(c) => c,
        Err(msg) => return fail(&msg),
    };
    match cmd {
        Command::Help => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Command::New { name } => {
            let cwd = match std::env::current_dir() {
                Ok(d) => d,
                Err(e) => return report(erkin_syntax::diag::io(".", e), "."),
            };
            match new::create_project(&cwd, &name) {
                Ok(root) => {
                    println!("created project: {}", root.display());
                    ExitCode::SUCCESS
                }
                Err(d) => report(d, &name),
            }
        }
        Command::Compile(args) => match build::compile(&args) {
            Ok(out) => {
                println!("compiled: {}", out.display());
                ExitCode::SUCCESS
            }
            Err(()) => ExitCode::from(2),
        },
        Command::Run(args) => ExitCode::from(build::run(&args) as u8),
        Command::Check(args) => ExitCode::from(build::check(&args) as u8),
        Command::Test { source } => ExitCode::from(test::test(&source) as u8),
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::from(2)
}

/// Prints the diagnostic to stderr, exit code 2.
fn report(d: erkin_syntax::diag::Diagnostic, path: &str) -> ExitCode {
    eprint!("{}", d.render(path));
    ExitCode::from(2)
}
