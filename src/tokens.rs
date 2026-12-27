use anyhow::{Context, bail};
use std::process::Command;

pub trait TokenSource {
    fn token(&self, login: &str) -> anyhow::Result<String>;
}

/// Tokens live in gh (macOS Keychain); ghm never stores them.
pub struct GhCli;

/// Absolute path to gh: git, launchd and Finder-launched apps often run with a minimal PATH.
pub fn gh_bin() -> String {
    gh_bin_from(std::env::var("PATH").unwrap_or_default().split(':'))
}

fn gh_bin_from<'a>(path_dirs: impl Iterator<Item = &'a str>) -> String {
    let fixed = ["/opt/homebrew/bin", "/usr/local/bin"];
    fixed
        .into_iter()
        .chain(path_dirs)
        .map(|d| std::path::Path::new(d).join("gh"))
        .find(|p| p.is_file())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "gh".into())
}

impl TokenSource for GhCli {
    fn token(&self, login: &str) -> anyhow::Result<String> {
        let out = Command::new(gh_bin())
            .args(["auth", "token", "--hostname", "github.com", "--user", login])
            .output()
            .context("gh tidak bisa dijalankan")?;
        let tok = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !out.status.success() || tok.is_empty() {
            bail!("ghm: akun {login} belum login di gh — jalankan gh auth login");
        }
        Ok(tok)
    }
}
