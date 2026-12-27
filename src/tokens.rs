use anyhow::{Context, bail};
use std::process::Command;

pub trait TokenSource {
    fn token(&self, login: &str) -> anyhow::Result<String>;
}

/// Tokens live in gh (macOS Keychain); ghm never stores them.
pub struct GhCli;

impl TokenSource for GhCli {
    fn token(&self, login: &str) -> anyhow::Result<String> {
        let out = Command::new("gh")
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
