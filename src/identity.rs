use crate::config::Account;
use std::path::{Path, PathBuf};

/// `<dir>/identity/<login>.gitconfig`
pub fn identity_file(dir: &Path, login: &str) -> PathBuf {
    dir.join("identity").join(format!("{login}.gitconfig"))
}

pub fn identity_contents(acct: &Account) -> String {
    format!("[user]\n\tname = {}\n\temail = {}\n", acct.name, acct.email)
}

/// Set user.name / user.email in the repo's local config.
pub fn fix_repo(repo_dir: &Path, acct: &Account) -> anyhow::Result<()> {
    for (k, v) in [("user.name", &acct.name), ("user.email", &acct.email)] {
        let st = std::process::Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["config", "--local", k, v])
            .status()?;
        anyhow::ensure!(st.success(), "git config {k} gagal di {}", repo_dir.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fix_repo_sets_local_identity() {
        let d = tempfile::tempdir().unwrap();
        assert!(std::process::Command::new("git").args(["init", "-q"]).arg(d.path()).status().unwrap().success());
        let a = Account { login: "iomedia212000-web".into(), name: "iomedia".into(), email: "iomedia212000@gmail.com".into() };
        fix_repo(d.path(), &a).unwrap();
        let out = std::process::Command::new("git").arg("-C").arg(d.path()).args(["config", "--local", "user.email"]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "iomedia212000@gmail.com");
    }
}
