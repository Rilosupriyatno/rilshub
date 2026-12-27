use clap::{Parser, Subcommand};
use ghm::config::{Config, config_path, log_path};
use std::io::Read;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "ghm", version, about = "Banyak akun GitHub, otomatis per repo")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// (dipanggil git) credential helper: get | store | erase
    Credential { op: String },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("ghm: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> anyhow::Result<ExitCode> {
    match cli.cmd {
        Some(Cmd::Credential { op }) => {
            let mut input = String::new();
            std::io::stdin().read_to_string(&mut input)?;
            let cfg = Config::load(&config_path())?;
            let git_op = ghm::credential::detect_op();
            let (out, err) =
                ghm::credential::handle(&op, &input, &cfg, &ghm::tokens::GhCli, &log_path(), &git_op);
            print!("{out}");
            if let Some(e) = err {
                eprintln!("{e}");
            }
            // always exit 0: git falls through to its own failure message
            Ok(ExitCode::SUCCESS)
        }
        None => {
            eprintln!("GUI belum tersedia");
            Ok(ExitCode::FAILURE)
        }
    }
}
