use anyhow::{Context, bail};
use std::process::Command;

pub trait TokenSource {
    fn token(&self, login: &str) -> anyhow::Result<String>;
}

/// Tokens live in gh (OS keychain / credential store); ghm never stores them.
pub struct GhCli;

pub const GH_EXE: &str = if cfg!(windows) { "gh.exe" } else { "gh" };

/// Absolute path to gh: git, launchd and Finder-launched apps often run with a minimal PATH.
pub fn gh_bin() -> String {
    let fixed: &[&str] = if cfg!(windows) {
        &[r"C:\Program Files\GitHub CLI", r"C:\Program Files (x86)\GitHub CLI"]
    } else {
        &["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/home/linuxbrew/.linuxbrew/bin"]
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    gh_bin_from(fixed.iter().map(std::path::PathBuf::from).chain(std::env::split_paths(&path)).collect())
}

fn gh_bin_from(dirs: Vec<std::path::PathBuf>) -> String {
    dirs.into_iter()
        .map(|d| d.join(GH_EXE))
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

#[cfg(test)]
mod portable_tests {
    #[test]
    fn finds_gh_in_given_dirs() {
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join(super::GH_EXE);
        std::fs::write(&exe, "").unwrap();
        let found = super::gh_bin_from(vec![d.path().to_path_buf()]);
        assert_eq!(found, exe.display().to_string());
    }
}
