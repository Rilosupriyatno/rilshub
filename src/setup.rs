use crate::config::Config;
use crate::identity::{identity_contents, identity_file};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

pub const HELPER_KEY: &str = "credential.https://github.com.helper";
pub const HTTPPATH_KEY: &str = "credential.https://github.com.useHttpPath";

/// Global git config access (`git config --global`).
pub trait Git {
    fn get_all(&self, key: &str) -> Vec<String>;
    /// All global entries as (key, value). Keys as git prints them.
    fn list(&self) -> Vec<(String, String)>;
    fn add(&self, key: &str, value: &str) -> anyhow::Result<()>;
    fn unset_all(&self, key: &str) -> anyhow::Result<()>;
}

pub struct RealGit;

fn git_global(args: &[&str]) -> anyhow::Result<std::process::Output> {
    Ok(Command::new("git").arg("config").arg("--global").args(args).output()?)
}

impl Git for RealGit {
    fn get_all(&self, key: &str) -> Vec<String> {
        git_global(&["--get-all", key])
            .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(String::from).collect())
            .unwrap_or_default()
    }
    fn list(&self) -> Vec<(String, String)> {
        let Ok(o) = git_global(&["--null", "--list"]) else { return Vec::new() };
        String::from_utf8_lossy(&o.stdout)
            .split('\0')
            .filter(|e| !e.is_empty())
            .map(|e| match e.split_once('\n') {
                Some((k, v)) => (k.to_string(), v.to_string()),
                None => (e.to_string(), String::new()),
            })
            .collect()
    }
    fn add(&self, key: &str, value: &str) -> anyhow::Result<()> {
        let o = git_global(&["--add", key, value])?;
        anyhow::ensure!(o.status.success(), "git config --add {key} gagal");
        Ok(())
    }
    fn unset_all(&self, key: &str) -> anyhow::Result<()> {
        let o = git_global(&["--unset-all", key])?;
        // exit 5 = key not present
        anyhow::ensure!(o.status.success() || o.status.code() == Some(5), "git config --unset-all {key} gagal");
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Backup {
    pub helpers: Vec<String>,
}

pub fn is_ghm_helper(v: &str) -> bool {
    let v = v.trim_end();
    let Some(cmd) = v.strip_suffix(" credential") else { return false };
    let exe = cmd.trim_end_matches('\'');
    exe.ends_with("/ghm") || exe.ends_with("/ghm.exe") || exe.ends_with("\\ghm.exe") || exe == "!ghm"
}

/// git runs `!` helpers through sh (Git Bash on Windows): forward slashes, single-quoted.
pub fn helper_value(ghm_exe: &Path) -> String {
    let p = ghm_exe.display().to_string().replace('\\', "/").replace('\'', "'\\''");
    format!("!'{p}' credential")
}

/// git's `hasconfig` glob is case-sensitive, so cover the login as typed, lowercased,
/// and URLs with userinfo (`https://user@github.com/...`).
pub fn includeif_keys(login: &str) -> Vec<String> {
    let mut owners = vec![login.to_string()];
    if login.to_ascii_lowercase() != login {
        owners.push(login.to_ascii_lowercase());
    }
    let mut keys = Vec::new();
    for o in &owners {
        for prefix in ["https://", "https://*@"] {
            keys.push(format!("includeIf.hasconfig:remote.*.url:{prefix}github.com/{o}/**.path"));
        }
    }
    keys
}

/// Point git at ghm and add per-account identity includes. Idempotent.
/// `dir` is the ghm config dir (identity files and backup.toml live there).
pub fn setup(cfg: &Config, git: &dyn Git, ghm_exe: &Path, dir: &Path) -> anyhow::Result<()> {
    anyhow::ensure!(
        !cfg.accounts.is_empty(),
        "belum ada akun — login dulu dengan `gh auth login`, lalu jalankan ghm setup lagi"
    );
    std::fs::create_dir_all(dir)?;
    let ours = helper_value(ghm_exe);
    let current = git.get_all(HELPER_KEY);
    if current != ["".to_string(), ours.clone()] {
        let backup = dir.join("backup.toml");
        if !backup.exists() && !current.iter().any(|v| is_ghm_helper(v)) {
            std::fs::write(&backup, toml::to_string(&Backup { helpers: current })?)?;
        }
        git.unset_all(HELPER_KEY)?;
        // empty entry resets helpers inherited from system config
        git.add(HELPER_KEY, "")?;
        git.add(HELPER_KEY, &ours)?;
    }
    set_single(git, HTTPPATH_KEY, "true")?;
    for acct in &cfg.accounts {
        let f = identity_file(dir, &acct.login);
        std::fs::create_dir_all(f.parent().unwrap())?;
        std::fs::write(&f, identity_contents(acct))?;
        for k in includeif_keys(&acct.login) {
            set_single(git, &k, &f.display().to_string())?;
        }
    }
    Ok(())
}

fn set_single(git: &dyn Git, key: &str, value: &str) -> anyhow::Result<()> {
    if git.get_all(key) != [value.to_string()] {
        git.unset_all(key)?;
        git.add(key, value)?;
    }
    Ok(())
}

/// Restore the backed-up helpers and remove everything ghm added.
pub fn uninstall(git: &dyn Git, dir: &Path) -> anyhow::Result<()> {
    let backup = dir.join("backup.toml");
    let saved: Option<Backup> = match std::fs::read_to_string(&backup) {
        Ok(s) => Some(toml::from_str(&s)?),
        Err(_) => None,
    };
    match &saved {
        Some(b) => {
            git.unset_all(HELPER_KEY)?;
            for h in &b.helpers {
                git.add(HELPER_KEY, h)?;
            }
        }
        // no backup: only drop ghm's own entries, never the user's helpers
        None => {
            let current = git.get_all(HELPER_KEY);
            if current.iter().any(|v| is_ghm_helper(v)) {
                git.unset_all(HELPER_KEY)?;
                for h in current.iter().filter(|v| !is_ghm_helper(v) && !v.is_empty()) {
                    git.add(HELPER_KEY, h)?;
                }
            }
        }
    }
    git.unset_all(HTTPPATH_KEY)?;
    let id_dir = dir.join("identity").display().to_string();
    for (k, v) in git.list() {
        if k.to_ascii_lowercase().starts_with("includeif.hasconfig:remote.*.url:https://")
            && v.starts_with(&id_dir)
        {
            git.unset_all(&k)?;
        }
    }
    let _ = std::fs::remove_dir_all(dir.join("identity"));
    if saved.is_some() {
        std::fs::remove_file(&backup)?;
    }
    Ok(())
}

/// Remove an account from the config and its identity rules from git.
/// Signing out of gh is the caller's job (and only when gh knows the account).
pub fn remove_account(cfg: &mut Config, git: &dyn Git, dir: &Path, login: &str) -> anyhow::Result<crate::config::Account> {
    let a = cfg.account(login).cloned().ok_or_else(|| anyhow::anyhow!("akun {login} tidak ada"))?;
    cfg.accounts.retain(|x| x.login != a.login);
    cfg.repo_bindings.retain(|_, v| !v.eq_ignore_ascii_case(&a.login));
    cfg.org_bindings.retain(|_, v| !v.eq_ignore_ascii_case(&a.login));
    for k in includeif_keys(&a.login) {
        git.unset_all(&k)?;
    }
    let _ = std::fs::remove_file(identity_file(dir, &a.login));
    Ok(a)
}

/// Sign the account out of gh if gh knows it. Ok(false) = it was not in gh.
pub fn gh_logout(login: &str) -> anyhow::Result<bool> {
    if !gh_accounts().iter().any(|g| g.eq_ignore_ascii_case(login)) {
        return Ok(false);
    }
    let o = Command::new(crate::tokens::gh_bin())
        .args(["auth", "logout", "--hostname", "github.com", "--user", login])
        .stdin(std::process::Stdio::null())
        .output()?;
    anyhow::ensure!(o.status.success(), "gh auth logout gagal: {}", String::from_utf8_lossy(&o.stderr).trim());
    Ok(true)
}

/// Logins from `gh auth status` output.
pub fn parse_gh_status(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.split_once(" account ").map(|(_, r)| r))
        .filter_map(|r| r.split_whitespace().next())
        .map(String::from)
        .collect()
}

/// Accounts gh knows about.
pub fn gh_accounts() -> Vec<String> {
    let Ok(o) = Command::new(crate::tokens::gh_bin()).args(["auth", "status", "--hostname", "github.com"]).output() else {
        return Vec::new();
    };
    // gh prints status on stdout or stderr depending on version
    let mut t = String::from_utf8_lossy(&o.stdout).to_string();
    t.push_str(&String::from_utf8_lossy(&o.stderr));
    parse_gh_status(&t)
}

/// GitHub logins with a github.com password in the macOS Keychain
/// (numeric ids are mapped to logins through the public API).
pub fn keychain_github_accounts() -> Vec<String> {
    if !cfg!(target_os = "macos") {
        return Vec::new();
    }
    let Ok(o) = Command::new("security").args(["find-internet-password", "-s", "github.com"]).output() else {
        return Vec::new();
    };
    parse_keychain_acct(&String::from_utf8_lossy(&o.stdout))
        .into_iter()
        .filter_map(|a| {
            if a.chars().all(|c| c.is_ascii_digit()) {
                let v: serde_json::Value = ureq::get(&format!("https://api.github.com/user/{a}"))
                    .call()
                    .ok()?
                    .body_mut()
                    .read_json()
                    .ok()?;
                v["login"].as_str().map(String::from)
            } else {
                Some(a)
            }
        })
        .collect()
}

/// `"acct"<blob>="..."` values from `security find-internet-password` output.
pub fn parse_keychain_acct(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("\"acct\"<blob>=\""))
        .filter_map(|r| r.strip_suffix('"'))
        .map(String::from)
        .collect()
}

#[cfg(test)]
pub mod fake {
    use super::Git;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct FakeGit(pub RefCell<Vec<(String, String)>>);

    impl Git for FakeGit {
        fn get_all(&self, key: &str) -> Vec<String> {
            self.0.borrow().iter().filter(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.clone()).collect()
        }
        fn list(&self) -> Vec<(String, String)> {
            self.0.borrow().clone()
        }
        fn add(&self, key: &str, value: &str) -> anyhow::Result<()> {
            self.0.borrow_mut().push((key.into(), value.into()));
            Ok(())
        }
        fn unset_all(&self, key: &str) -> anyhow::Result<()> {
            self.0.borrow_mut().retain(|(k, _)| !k.eq_ignore_ascii_case(key));
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::FakeGit;
    use super::*;
    use crate::config::Account;

    const GH: &str = "!/opt/homebrew/bin/gh auth git-credential";

    fn cfg() -> Config {
        let mut c = Config::default();
        for (l, e) in [("Rilosupriyatno", "rilobahtiar21@gmail.com"), ("iomedia212000-web", "iomedia212000@gmail.com")] {
            c.accounts.push(Account { login: l.into(), name: l.into(), email: e.into() });
        }
        c
    }

    fn git_with_gh() -> FakeGit {
        let g = FakeGit::default();
        g.add(HELPER_KEY, "").unwrap();
        g.add(HELPER_KEY, GH).unwrap();
        g.add("user.email", "rilobahtiar21@gmail.com").unwrap();
        g
    }

    #[test]
    fn setup_sets_helper_and_usehttppath() {
        let d = tempfile::tempdir().unwrap();
        let g = git_with_gh();
        setup(&cfg(), &g, Path::new("/x/ghm"), d.path()).unwrap();
        assert_eq!(g.get_all(HELPER_KEY), ["", "!'/x/ghm' credential"]);
        assert_eq!(g.get_all(HTTPPATH_KEY), ["true"]);
    }

    #[test]
    fn setup_writes_identity_and_includeif() {
        let d = tempfile::tempdir().unwrap();
        let g = git_with_gh();
        setup(&cfg(), &g, Path::new("/x/ghm"), d.path()).unwrap();
        let f = identity_file(d.path(), "Rilosupriyatno");
        assert!(std::fs::read_to_string(&f).unwrap().contains("email = \"rilobahtiar21@gmail.com\""));
        assert_eq!(g.get_all(&includeif_keys("Rilosupriyatno")[0]), [f.display().to_string()]);
        assert_eq!(g.get_all(&includeif_keys("iomedia212000-web")[0]).len(), 1);
    }

    #[test]
    fn setup_twice_is_idempotent() {
        let d = tempfile::tempdir().unwrap();
        let g = git_with_gh();
        setup(&cfg(), &g, Path::new("/x/ghm"), d.path()).unwrap();
        let before = g.list();
        setup(&cfg(), &g, Path::new("/x/ghm"), d.path()).unwrap();
        assert_eq!(g.list().len(), before.len());
        let b: Backup = toml::from_str(&std::fs::read_to_string(d.path().join("backup.toml")).unwrap()).unwrap();
        assert_eq!(b.helpers, ["", GH]);
    }

    #[test]
    fn uninstall_restores_backup() {
        let d = tempfile::tempdir().unwrap();
        let g = git_with_gh();
        setup(&cfg(), &g, Path::new("/x/ghm"), d.path()).unwrap();
        uninstall(&g, d.path()).unwrap();
        assert_eq!(g.get_all(HELPER_KEY), ["", GH]);
        assert!(g.get_all(HTTPPATH_KEY).is_empty());
        assert!(g.get_all(&includeif_keys("Rilosupriyatno")[0]).is_empty());
        assert_eq!(g.get_all("user.email"), ["rilobahtiar21@gmail.com"]);
    }

    #[test]
    fn uninstall_without_backup_keeps_foreign_helper() {
        let d = tempfile::tempdir().unwrap();
        let g = git_with_gh();
        uninstall(&g, d.path()).unwrap();
        assert_eq!(g.get_all(HELPER_KEY), ["", GH]);
    }

    #[test]
    fn setup_refuses_without_accounts() {
        let d = tempfile::tempdir().unwrap();
        let g = git_with_gh();
        assert!(setup(&Config::default(), &g, Path::new("/x/ghm"), d.path()).is_err());
        assert_eq!(g.get_all(HELPER_KEY), ["", GH]);
    }

    #[test]
    fn includeif_covers_lowercase_and_userinfo() {
        let keys = includeif_keys("Rilosupriyatno");
        assert!(keys.contains(&"includeIf.hasconfig:remote.*.url:https://github.com/Rilosupriyatno/**.path".to_string()));
        assert!(keys.contains(&"includeIf.hasconfig:remote.*.url:https://github.com/rilosupriyatno/**.path".to_string()));
        assert!(keys.contains(&"includeIf.hasconfig:remote.*.url:https://*@github.com/Rilosupriyatno/**.path".to_string()));
        let d = tempfile::tempdir().unwrap();
        let g = git_with_gh();
        setup(&cfg(), &g, Path::new("/x/ghm"), d.path()).unwrap();
        for k in &keys {
            assert_eq!(g.get_all(k).len(), 1, "{k}");
        }
        uninstall(&g, d.path()).unwrap();
        for k in &keys {
            assert!(g.get_all(k).is_empty(), "{k}");
        }
    }

    #[test]
    fn remove_account_clears_config_and_identity() {
        let d = tempfile::tempdir().unwrap();
        let g = git_with_gh();
        let mut c = cfg();
        c.bind_org("acme", "Rilosupriyatno");
        c.bind_repo("x/y", "iomedia212000-web");
        setup(&c, &g, Path::new("/x/ghm"), d.path()).unwrap();
        let removed = remove_account(&mut c, &g, d.path(), "rilosupriyatno").unwrap();
        assert_eq!(removed.login, "Rilosupriyatno");
        assert!(c.account("Rilosupriyatno").is_none());
        assert!(c.org_bindings.is_empty());
        assert_eq!(c.repo_bindings.len(), 1);
        for k in includeif_keys("Rilosupriyatno") {
            assert!(g.get_all(&k).is_empty(), "{k}");
        }
        assert!(!identity_file(d.path(), "Rilosupriyatno").exists());
        assert_eq!(g.get_all(&includeif_keys("iomedia212000-web")[0]).len(), 1);
        assert!(remove_account(&mut c, &g, d.path(), "nobody").is_err());
    }

    #[test]
    fn parse_gh_status_logins() {
        let t = "github.com\n  ✓ Logged in to github.com account iomedia212000-web (keyring)\n  - Active account: true\n  ✓ Logged in to github.com account Rilosupriyatno (keyring)\n";
        assert_eq!(parse_gh_status(t), ["iomedia212000-web", "Rilosupriyatno"]);
    }

    #[test]
    fn parse_keychain() {
        let t = "keychain: \"x\"\nattributes:\n    \"acct\"<blob>=\"45519950\"\n    \"srvr\"<blob>=\"github.com\"\n";
        assert_eq!(parse_keychain_acct(t), ["45519950"]);
        assert!(parse_keychain_acct("nothing").is_empty());
    }
}

#[cfg(test)]
mod portable_tests {
    use super::*;

    #[test]
    fn helper_value_quotes_and_uses_forward_slashes() {
        assert_eq!(helper_value(Path::new("/Users/x/.cargo/bin/ghm")), "!'/Users/x/.cargo/bin/ghm' credential");
        assert_eq!(
            helper_value(Path::new(r"C:\Users\Rilo B\.cargo\bin\ghm.exe")),
            "!'C:/Users/Rilo B/.cargo/bin/ghm.exe' credential"
        );
    }

    #[test]
    fn recognizes_helper_on_every_os() {
        assert!(is_ghm_helper("!/x/ghm credential"));
        assert!(is_ghm_helper("!'C:/a b/ghm.exe' credential"));
        assert!(is_ghm_helper("!'/x/ghm' credential"));
        assert!(!is_ghm_helper("!/opt/homebrew/bin/gh auth git-credential"));
    }
}
