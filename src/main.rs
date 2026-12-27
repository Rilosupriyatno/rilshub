use clap::{Parser, Subcommand};
use ghm::config::{Config, config_path, log_path};
use std::io::Read;
use std::process::ExitCode;

mod cmd;
mod gui;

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
    /// Pasang ghm ke git (cadangkan pengaturan lama) dan impor akun dari gh
    Setup,
    /// Kembalikan pengaturan git seperti sebelum ghm
    Uninstall,
    /// Daftar akun
    Accounts,
    /// Tambah akun lewat `gh auth login`
    Login,
    /// Hapus akun
    Logout { login: String },
    /// Ikat repo ke akun (repo di folder ini, atau owner/repo sebelum clone)
    Bind { login: String, repo: Option<String> },
    /// Ikat organisasi ke akun
    BindOrg { org: String, login: String },
    /// Atur nama/email commit repo ini sesuai akunnya
    Fix,
    /// Buka jendela ghm (sama dengan tanpa argumen)
    Gui,
    /// Periksa akun, pengaturan git, dan semua repo
    Doctor,
    /// Jalankan gh dengan akun repo ini (atau --as <akun>)
    Gh {
        #[arg(long = "as")]
        as_login: Option<String>,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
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
            let cfg = match Config::load(&config_path()) {
                Ok(c) => c,
                Err(e) => {
                    // stop git instead of letting it fall back to another account
                    if op == "get" {
                        print!("quit=1\n");
                    }
                    eprintln!("ghm: pengaturan rusak ({}): {e:#}", config_path().display());
                    return Ok(ExitCode::SUCCESS);
                }
            };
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
        Some(Cmd::Setup) => {
            cmd::setup()?;
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Uninstall) => {
            ghm::setup::uninstall(&ghm::setup::RealGit, &ghm::config::config_dir())?;
            println!("Pengaturan git dikembalikan seperti sebelum ghm.");
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Accounts) => {
            cmd::accounts()?;
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Login) => {
            cmd::login()?;
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Logout { login }) => {
            cmd::logout(&login)?;
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Bind { login, repo }) => {
            cmd::bind(&login, repo.as_deref())?;
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::BindOrg { org, login }) => {
            cmd::bind_org(&org, &login)?;
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Fix) => {
            cmd::fix()?;
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Gh { as_login, args }) => cmd::gh(as_login.as_deref(), &args),
        Some(Cmd::Doctor) => cmd::doctor(),
        Some(Cmd::Gui) | None => {
            hide_console();
            gui::run()?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Windows: ghm is a console program (git reads the credential helper's stdout), so the
/// GUI detaches from the console window it was started with.
#[cfg(windows)]
fn hide_console() {
    unsafe extern "system" {
        fn FreeConsole() -> i32;
    }
    unsafe {
        FreeConsole();
    }
}

#[cfg(not(windows))]
fn hide_console() {}
