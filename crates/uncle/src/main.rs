//! uncle — UNiversal Computer Language Erkin.
//!
//! Erkin'in İsviçre çakısı: derleyici, çalıştırıcı, test koşucusu ve proje
//! oluşturucu tek ikilide.

mod cli;

use cli::{parse_args, Command};
use std::process::ExitCode;

const HELP: &str = "\
uncle — Erkin araç zinciri

Kullanım:
  uncle new <ad>                         yeni proje oluşturur
  uncle compile <kaynak> [to <dizin>] [as <ad>] [with -anahtar:değer ...]
                                         projeyi derler (varsayılan çıktı: target/)
  uncle run <kaynak> [as <ad>] [with ...]
                                         derler ve çalıştırır (çıktı: cache/)
  uncle test <kaynak>                    tests/ altındaki programları sınar
  uncle help                             bu yardımı gösterir

<kaynak> bir proje dizinidir; bulunduğun dizin için `.` yeter.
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
        // Sessizlik yasağı: henüz yazılmamış komut adıyla reddedilir.
        Command::New { .. } => not_yet("new"),
        Command::Compile(_) => not_yet("compile"),
        Command::Run(_) => not_yet("run"),
        Command::Test { .. } => not_yet("test"),
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("hata: {msg}");
    ExitCode::from(2)
}

fn not_yet(cmd: &str) -> ExitCode {
    fail(&format!("`{cmd}` henüz uygulanmadı"))
}
