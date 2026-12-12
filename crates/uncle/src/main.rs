//! uncle — UNiversal Computer Language Erkin.
//!
//! Erkin'in İsviçre çakısı: derleyici, çalıştırıcı, test koşucusu ve proje
//! oluşturucu tek ikilide.

mod build;
mod cli;
mod new;
mod sources;
mod test;

use cli::{parse_args, Command};
use std::process::ExitCode;

const HELP: &str = "\
uncle — Erkin araç zinciri

Kullanım:
  uncle new <ad>                         yeni proje oluşturur
  uncle compile <kaynak> [to:<dizin>] [as:<ad>] [with anahtar:değer and ...]
                                         projeyi derler (varsayılan çıktı: target/)
  uncle run <kaynak> [as:<ad>] [with ... and args:\"a, b\"]
                                         derler ve argümanlarla çalıştırır (çıktı: cache/)
  uncle check <kaynak> [with anahtar:değer and ...]
                                         derlemeden denetler; hiçbir dosya yazmaz
  uncle test <kaynak>                    tests/ altındaki programları iki hedefte sınar
  uncle help                             bu yardımı gösterir

<kaynak> bir proje dizinidir; bulunduğun dizin için `.` yeter.
`with` öğeleri `and` ya da `,` ile ayrılır; anahtarlar: layer, target, profile, contracts
(config'i ezer) ve args (yalnız run; programın argümanları). Çok parçalı değer tırnak içinde
yazılır; öğeler virgülle ayrılır, kenar boşlukları kırpılır. {{ … }} değişmez gruptur: içindeki
virgül ve boşluk olduğu gibi kalır (grubun içinde }} yazılamaz):
  uncle run . as:ornek with layer:sys, args:\"input:girdi.txt, repeat:5\"
  uncle run . with args:\"title:{{Merhaba, dünya}}, repeat:5\"
  uncle run . with contracts:\"while, for\"

Hedefler: x86_64-linux-elf (makine kodu, varsayılan) ve vm (uncle'ın meta-VM'i: bellek erişimi
denetlenir, hatalar dosya:satır ve fonksiyon adıyla). vm yalnız run ve test ile çalışır:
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
                    println!("proje oluşturuldu: {}", root.display());
                    ExitCode::SUCCESS
                }
                Err(d) => report(d, &name),
            }
        }
        Command::Compile(args) => match build::compile(&args) {
            Ok(out) => {
                println!("derlendi: {}", out.display());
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
    eprintln!("hata: {msg}");
    ExitCode::from(2)
}

/// Teşhisi stderr'e basar, çıkış kodu 2.
fn report(d: erkin_syntax::diag::Diagnostic, path: &str) -> ExitCode {
    eprint!("{}", d.render(path));
    ExitCode::from(2)
}
