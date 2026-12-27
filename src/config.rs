use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub login: String,
    pub name: String,
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub accounts: Vec<Account>,
    /// "owner/repo" -> login
    pub repo_bindings: BTreeMap<String, String>,
    /// "org" -> login
    pub org_bindings: BTreeMap<String, String>,
    pub scan_roots: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            accounts: Vec::new(),
            repo_bindings: BTreeMap::new(),
            org_bindings: BTreeMap::new(),
            scan_roots: vec!["~/Development".to_string()],
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> anyhow::Result<Config> {
        match std::fs::read_to_string(path) {
            Ok(s) => Ok(toml::from_str(&s)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// Atomic write: temp file in the same dir, then rename.
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, toml::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Bind "owner/repo" to a login, replacing any binding that differs only in case.
    pub fn bind_repo(&mut self, repo: &str, login: &str) {
        self.repo_bindings.retain(|k, _| !k.eq_ignore_ascii_case(repo));
        self.repo_bindings.insert(repo.to_string(), login.to_string());
    }

    pub fn bind_org(&mut self, org: &str, login: &str) {
        self.org_bindings.retain(|k, _| !k.eq_ignore_ascii_case(org));
        self.org_bindings.insert(org.to_string(), login.to_string());
    }

    /// GitHub logins are case-insensitive.
    pub fn account(&self, login: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.login.eq_ignore_ascii_case(login))
    }
}

fn home() -> PathBuf {
    dirs::home_dir().expect("no home dir")
}

pub fn config_dir() -> PathBuf {
    home().join(".config/ghm")
}
pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}
pub fn log_path() -> PathBuf {
    home().join(".local/state/ghm/activity.jsonl")
}

/// Expand a leading `~/`.
pub fn expand_tilde(p: &str) -> PathBuf {
    match p.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None if p == "~" => home(),
        None => PathBuf::from(p),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Config {
        let mut c = Config::default();
        c.accounts.push(Account {
            login: "Rilosupriyatno".into(),
            name: "Rilo Supriyatno".into(),
            email: "rilobahtiar21@gmail.com".into(),
        });
        c.repo_bindings.insert("acme/x".into(), "Rilosupriyatno".into());
        c
    }

    #[test]
    fn roundtrip_save_load() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sub/config.toml");
        let c = sample();
        c.save(&p).unwrap();
        assert_eq!(Config::load(&p).unwrap(), c);
    }

    #[test]
    fn missing_file_gives_default() {
        let dir = tempfile::tempdir().unwrap();
        let c = Config::load(&dir.path().join("nope.toml")).unwrap();
        assert_eq!(c.scan_roots, vec!["~/Development".to_string()]);
        assert!(c.accounts.is_empty());
    }

    #[test]
    fn rebinding_with_other_case_replaces() {
        let mut c = sample();
        c.bind_org("Acme", "A");
        c.bind_org("acme", "B");
        assert_eq!(c.org_bindings.len(), 1);
        assert_eq!(c.org_bindings.get("acme").map(String::as_str), Some("B"));
        c.bind_repo("ACME/X", "B");
        assert_eq!(c.repo_bindings.len(), 1);
        assert_eq!(c.repo_bindings.get("ACME/X").map(String::as_str), Some("B"));
    }

    #[test]
    fn account_lookup_case_insensitive() {
        let c = sample();
        assert_eq!(c.account("rilosupriyatno").unwrap().login, "Rilosupriyatno");
        assert!(c.account("other").is_none());
    }
}
