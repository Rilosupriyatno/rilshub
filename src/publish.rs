//! Publish a local project as a new GitHub repo under a chosen account.
use crate::config::Account;
use crate::doctor::Api;
use crate::gitops::{self, git};
use std::path::Path;

pub struct PublishRequest {
    pub name: String,
    pub description: String,
    pub private: bool,
    /// README.md contents to write and commit; None leaves the folder's README alone.
    pub readme: Option<String>,
}

/// Valid GitHub repo name: letters, digits, `-`, `_`, `.`; not `.`/`..`.
pub fn valid_name(n: &str) -> bool {
    !n.is_empty()
        && n != "."
        && n != ".."
        && n.len() <= 100
        && n.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// Create the repo on GitHub, wire `origin`, set the account's identity,
/// commit the README if given, push `main` (when present) then the current branch.
/// Returns the repo's web URL.
pub fn publish(api: &dyn Api, token: &str, acct: &Account, dir: &Path, req: &PublishRequest) -> anyhow::Result<String> {
    anyhow::ensure!(valid_name(&req.name), "nama repo tidak valid: pakai huruf, angka, -, _ atau .");
    let is_repo = dir.join(".git").exists();
    if is_repo {
        anyhow::ensure!(
            git(dir, &["remote", "get-url", "origin"]).is_err(),
            "repo ini sudah punya remote origin — tidak di-publish ulang"
        );
    }
    let has_commit = is_repo && git(dir, &["rev-parse", "--verify", "-q", "HEAD"]).is_ok();
    anyhow::ensure!(has_commit || req.readme.is_some(), "belum ada commit — sertakan README untuk commit pertama");

    // Everything above is checked before anything is created on GitHub.
    let body = serde_json::json!({
        "name": req.name,
        "description": req.description,
        "private": req.private,
        "auto_init": false,
    });
    let created = api
        .post(token, "/user/repos", &body)
        .map_err(|e| anyhow::anyhow!("gagal membuat repo di GitHub (nama sudah dipakai?): {e}"))?;
    let clone_url = created["clone_url"].as_str().ok_or_else(|| anyhow::anyhow!("jawaban GitHub tanpa clone_url"))?;
    let html_url = created["html_url"].as_str().unwrap_or(clone_url).to_string();

    if !is_repo {
        git(dir, &["init", "-q", "-b", "main"])?;
    }
    git(dir, &["remote", "add", "origin", clone_url])?;
    crate::identity::fix_repo(dir, acct)?;

    if let Some(readme) = &req.readme {
        std::fs::write(dir.join("README.md"), readme)?;
        if !git(dir, &["status", "--porcelain", "--", "README.md"])?.trim().is_empty() {
            git(dir, &["add", "--", "README.md"])?;
            git(dir, &["commit", "-q", "-m", "Tambah README", "--", "README.md"])?;
        }
    }

    let current = gitops::current_branch(dir);
    let has_main = git(dir, &["rev-parse", "--verify", "-q", "refs/heads/main"]).is_ok();
    if has_main && current.as_deref() != Some("main") {
        // pushed first so GitHub makes it the default branch
        git(dir, &["push", "-q", "-u", "origin", "main"])?;
    }
    gitops::push(dir)?;
    Ok(html_url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use std::sync::Mutex;

    struct Fake {
        clone_url: String,
        body: Mutex<Option<serde_json::Value>>,
    }
    impl Api for Fake {
        fn get(&self, _: &str, _: &str) -> anyhow::Result<(serde_json::Value, Option<String>)> {
            unreachable!()
        }
        fn post(&self, _: &str, path: &str, body: &serde_json::Value) -> anyhow::Result<serde_json::Value> {
            assert_eq!(path, "/user/repos");
            *self.body.lock().unwrap() = Some(body.clone());
            Ok(serde_json::json!({"clone_url": self.clone_url, "html_url": "https://github.com/me/proj"}))
        }
    }

    fn sh(dir: &Path, args: &[&str]) -> String {
        let o = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    }

    fn acct() -> Account {
        Account { login: "me".into(), name: "Me Person".into(), email: "me@example.com".into() }
    }

    fn setup() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf, Fake) {
        let d = tempfile::tempdir().unwrap();
        let remote = d.path().join("remote.git");
        sh(d.path(), &["init", "-q", "--bare", remote.to_str().unwrap()]);
        let w = d.path().join("proj");
        std::fs::create_dir(&w).unwrap();
        let fake = Fake { clone_url: remote.to_str().unwrap().into(), body: Mutex::new(None) };
        (d, remote, w, fake)
    }

    #[test]
    fn publishes_existing_repo_with_readme() {
        let (_d, remote, w, fake) = setup();
        sh(&w, &["init", "-q", "-b", "main"]);
        sh(&w, &["-c", "user.email=x@y", "-c", "user.name=x", "commit", "-q", "--allow-empty", "-m", "init"]);
        sh(&w, &["switch", "-q", "-c", "feature"]);
        let req = PublishRequest { name: "proj".into(), description: "d".into(), private: true, readme: Some("# proj\n".into()) };
        let url = publish(&fake, "tok", &acct(), &w, &req).unwrap();
        assert_eq!(url, "https://github.com/me/proj");
        let body = fake.body.lock().unwrap().clone().unwrap();
        assert_eq!(body["name"], "proj");
        assert_eq!(body["private"], true);
        assert_eq!(body["auto_init"], false);
        assert_eq!(sh(&w, &["config", "user.email"]), "me@example.com");
        assert_eq!(sh(&w, &["log", "-1", "--format=%ae %s"]), "me@example.com Tambah README");
        // main pushed (becomes the default branch), feature pushed with upstream
        assert!(sh(&remote, &["branch"]).contains("main"));
        assert!(sh(&remote, &["branch"]).contains("feature"));
        assert_eq!(sh(&w, &["rev-parse", "--abbrev-ref", "@{u}"]), "origin/feature");
    }

    #[test]
    fn publishes_plain_folder_with_only_readme() {
        let (_d, remote, w, fake) = setup();
        std::fs::write(w.join("secret.txt"), "x").unwrap();
        let req = PublishRequest { name: "proj".into(), description: "".into(), private: false, readme: Some("# proj\n".into()) };
        publish(&fake, "tok", &acct(), &w, &req).unwrap();
        // only README is committed; other files stay for the user to pick
        assert_eq!(sh(&remote, &["ls-tree", "--name-only", "main"]), "README.md");
        assert!(sh(&w, &["status", "--porcelain"]).contains("secret.txt"));
    }

    #[test]
    fn refuses_when_origin_exists_or_name_invalid() {
        let (_d, _r, w, fake) = setup();
        sh(&w, &["init", "-q"]);
        sh(&w, &["remote", "add", "origin", "https://example.com/x.git"]);
        let req = PublishRequest { name: "proj".into(), description: "".into(), private: true, readme: None };
        assert!(publish(&fake, "tok", &acct(), &w, &req).is_err());
        assert!(fake.body.lock().unwrap().is_none(), "nothing created on GitHub");
        assert!(!valid_name("my repo"));
        assert!(valid_name("my-repo_1.x"));
    }

    #[test]
    fn plain_folder_without_readme_is_refused() {
        let (_d, _r, w, fake) = setup();
        let req = PublishRequest { name: "proj".into(), description: "".into(), private: true, readme: None };
        assert!(publish(&fake, "tok", &acct(), &w, &req).is_err());
        assert!(fake.body.lock().unwrap().is_none());
    }
}
