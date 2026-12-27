use crate::config::{Config, expand_tilde};
use crate::resolve::{RepoId, repo_of_dir, resolve};
use crate::setup::{Git, HELPER_KEY, HTTPPATH_KEY, is_ghm_helper};
use crate::tokens::TokenSource;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub label: String,
    pub ok: bool,
    /// Shown but does not fail doctor (e.g. old commits, which are never rewritten).
    pub warn: bool,
    pub detail: String,
}

fn check(label: impl Into<String>, ok: bool, detail: impl Into<String>) -> Check {
    Check { label: label.into(), ok, warn: false, detail: detail.into() }
}

#[derive(Debug, Clone)]
pub struct RepoStatus {
    pub path: PathBuf,
    pub repo: Option<RepoId>,
    pub account: Option<String>,
    pub checks: Vec<Check>,
}

impl RepoStatus {
    pub fn ok(&self) -> bool {
        self.checks.iter().all(|c| c.ok)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommitRow {
    pub hash: String,
    pub date: String,
    pub subject: String,
    pub email: String,
    pub matches: bool,
}

/// GitHub REST access. Returns the JSON body and the `X-OAuth-Scopes` header.
pub trait Api: Sync {
    fn get(&self, token: &str, path: &str) -> anyhow::Result<(serde_json::Value, Option<String>)>;
    fn post(&self, _token: &str, _path: &str, _body: &serde_json::Value) -> anyhow::Result<serde_json::Value> {
        anyhow::bail!("POST tidak didukung")
    }
}

pub struct UreqApi;

impl Api for UreqApi {
    fn get(&self, token: &str, path: &str) -> anyhow::Result<(serde_json::Value, Option<String>)> {
        let mut r = ureq::get(&format!("https://api.github.com{path}"))
            .header("Authorization", &format!("Bearer {token}"))
            .header("User-Agent", "ghm")
            .header("Accept", "application/vnd.github+json")
            .call()?;
        let scopes = r.headers().get("x-oauth-scopes").and_then(|v| v.to_str().ok()).map(String::from);
        Ok((r.body_mut().read_json()?, scopes))
    }

    fn post(&self, token: &str, path: &str, body: &serde_json::Value) -> anyhow::Result<serde_json::Value> {
        let mut r = ureq::post(&format!("https://api.github.com{path}"))
            .header("Authorization", &format!("Bearer {token}"))
            .header("User-Agent", "ghm")
            .header("Accept", "application/vnd.github+json")
            .send_json(body)?;
        Ok(r.body_mut().read_json()?)
    }
}

/// Directories containing `.git`, up to `depth` levels below each root.
/// Does not descend into repos, hidden dirs, `node_modules` or `target`.
pub fn scan_repos(roots: &[String], depth: usize) -> Vec<PathBuf> {
    fn walk(dir: &Path, level: usize, depth: usize, out: &mut Vec<PathBuf>) {
        if dir.join(".git").exists() {
            out.push(dir.to_path_buf());
            return;
        }
        if level == depth {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let name = e.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || name == "node_modules" || name == "target" {
                continue;
            }
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                walk(&e.path(), level + 1, depth, out);
            }
        }
    }
    let mut out = Vec::new();
    for r in roots {
        walk(&expand_tilde(r), 0, depth, &mut out);
    }
    out
}

pub fn check_accounts(cfg: &Config, tokens: &dyn TokenSource, api: &dyn Api) -> Vec<Check> {
    if cfg.accounts.is_empty() {
        return vec![check("akun", false, "belum ada akun — jalankan ghm setup")];
    }
    cfg.accounts
        .iter()
        .map(|a| {
            let tok = match tokens.token(&a.login) {
                Ok(t) => t,
                Err(e) => return check(&a.login, false, e.to_string()),
            };
            match api.get(&tok, "/user") {
                Err(e) => check(&a.login, false, format!("token ditolak GitHub: {e}")),
                Ok((v, scopes)) => {
                    let login = v["login"].as_str().unwrap_or("");
                    let has_repo = scopes
                        .as_deref()
                        .is_some_and(|s| s.split(',').any(|x| x.trim() == "repo"));
                    if !login.eq_ignore_ascii_case(&a.login) {
                        check(&a.login, false, format!("token milik {login}, bukan {}", a.login))
                    } else if !has_repo {
                        check(&a.login, false, "token tanpa izin `repo` — jalankan gh auth refresh -s repo")
                    } else {
                        check(&a.login, true, format!("token valid · {}", a.email))
                    }
                }
            }
        })
        .collect()
}

pub fn check_git_global(git: &dyn Git) -> Vec<Check> {
    let helper = git.get_all(HELPER_KEY).iter().any(|v| is_ghm_helper(v));
    let http_path = git.get_all(HTTPPATH_KEY) == ["true".to_string()];
    vec![
        check("pengelola login git", helper, if helper { "ghm" } else { "bukan ghm — jalankan ghm setup" }),
        check("useHttpPath", http_path, if http_path { "aktif" } else { "mati — jalankan ghm setup" }),
    ]
}

fn git_out(path: &Path, args: &[&str]) -> Option<String> {
    let o = std::process::Command::new("git").arg("-C").arg(path).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

pub fn check_repo(cfg: &Config, path: &Path, tokens: &dyn TokenSource, api: &dyn Api) -> RepoStatus {
    let repo = repo_of_dir(path);
    let mut st = RepoStatus { path: path.to_path_buf(), repo: repo.clone(), account: None, checks: Vec::new() };
    let Some(repo) = repo else {
        st.checks.push(check("remote", true, "tanpa remote GitHub — dilewati"));
        return st;
    };
    let Some((login, reason)) = resolve(cfg, &repo) else {
        st.checks.push(check("akun", false, format!("tidak tahu akun untuk {repo} — jalankan ghm bind <akun>")));
        return st;
    };
    st.account = Some(login.clone());
    st.checks.push(check("akun", true, format!("{login} ({})", reason.as_str())));
    match tokens.token(&login) {
        Err(e) => st.checks.push(check("akses push", false, e.to_string())),
        Ok(tok) => {
            let push = api
                .get(&tok, &format!("/repos/{}/{}", repo.owner, repo.repo))
                .map(|(v, _)| v["permissions"]["push"].as_bool().unwrap_or(false));
            st.checks.push(match push {
                Ok(true) => check("akses push", true, "bisa push"),
                Ok(false) => check("akses push", false, format!("{login} tidak punya izin push ke {repo}")),
                Err(e) => check("akses push", false, format!("tidak bisa dicek: {e}")),
            });
        }
    }
    if let Some(acct) = cfg.account(&login) {
        let email = git_out(path, &["config", "user.email"]).unwrap_or_default();
        st.checks.push(if email.eq_ignore_ascii_case(&acct.email) {
            check("email commit", true, email)
        } else {
            check("email commit", false, format!("{email}, seharusnya {} — jalankan ghm fix", acct.email))
        });
        let recent = commits(path, &acct.email, 100);
        let bad = recent.iter().filter(|c| !c.matches).count();
        if bad > 0 {
            let mut w = check(
                "commit lama",
                true,
                format!("{bad} dari {} commit terakhir memakai email lain (tidak diubah)", recent.len()),
            );
            w.warn = true;
            st.checks.push(w);
        }
    }
    st
}

/// Last `limit` commits, each flagged by whether the author email matches.
pub fn commits(path: &Path, expected_email: &str, limit: usize) -> Vec<CommitRow> {
    commits_at(path, "HEAD", expected_email, limit)
}

/// Like `commits`, for any branch or revision.
pub fn commits_at(path: &Path, rev: &str, expected_email: &str, limit: usize) -> Vec<CommitRow> {
    let n = format!("-n{limit}");
    let Some(out) = git_out(path, &["log", rev, &n, "--format=%h%x1f%ad%x1f%s%x1f%ae", "--date=format:%d %b %Y %H:%M"]) else {
        return Vec::new();
    };
    out.lines()
        .filter_map(|l| {
            let mut f = l.split('\x1f');
            let (hash, date, subject, email) = (f.next()?, f.next()?, f.next()?, f.next()?);
            Some(CommitRow {
                hash: hash.into(),
                date: date.into(),
                subject: subject.into(),
                email: email.into(),
                matches: email.eq_ignore_ascii_case(expected_email),
            })
        })
        .collect()
}

/// Text report as shown by `ghm doctor`; the bool is true when every check passed.
pub fn render(accounts: &[Check], git: &[Check], repos: &[RepoStatus]) -> (String, bool) {
    use std::fmt::Write;
    let mark = |ok: bool| if ok { "✓" } else { "✗" };
    let mut s = String::new();
    let mut all = true;
    for (title, checks) in [("Akun", accounts), ("Konfigurasi git", git)] {
        let _ = writeln!(s, "{title}");
        for c in checks {
            all &= c.ok;
            let _ = writeln!(s, "  {} {:<22} {}", mark(c.ok), c.label, c.detail);
        }
    }
    let _ = writeln!(s, "Repo");
    for r in repos {
        all &= r.ok();
        let name = r.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let acct = r.account.as_deref().map(|a| format!("→ {a}")).unwrap_or_default();
        let _ = writeln!(s, "  {} {:<22} {}", mark(r.ok()), name, acct);
        for c in r.checks.iter().filter(|c| !c.ok || c.warn) {
            let m = if c.ok { "!" } else { "✗" };
            let _ = writeln!(s, "      {m} {}: {}", c.label, c.detail);
        }
    }
    (s, all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Account;
    use std::process::Command;

    const MINE: &str = "owner@example.com";
    const OTHER: &str = "other@example.com";

    struct Tok;
    impl TokenSource for Tok {
        fn token(&self, _: &str) -> anyhow::Result<String> {
            Ok("T".into())
        }
    }
    struct FakeApi {
        push: bool,
    }
    impl Api for FakeApi {
        fn get(&self, _: &str, path: &str) -> anyhow::Result<(serde_json::Value, Option<String>)> {
            if path == "/user" {
                Ok((serde_json::json!({"login": "Rilosupriyatno"}), Some("gist, repo".into())))
            } else {
                Ok((serde_json::json!({"permissions": {"push": self.push}}), None))
            }
        }
    }

    fn git(dir: &Path, args: &[&str]) {
        assert!(Command::new("git").arg("-C").arg(dir).args(args).status().unwrap().success());
    }

    fn cfg() -> Config {
        let mut c = Config::default();
        c.accounts.push(Account { login: "Rilosupriyatno".into(), name: "R".into(), email: MINE.into() });
        c
    }

    fn repo(d: &Path, email: &str) -> PathBuf {
        let p = d.join("r");
        std::fs::create_dir_all(&p).unwrap();
        git(&p, &["init", "-q"]);
        git(&p, &["remote", "add", "origin", "https://github.com/Rilosupriyatno/p.git"]);
        git(&p, &["config", "user.email", email]);
        git(&p, &["config", "user.name", "t"]);
        p
    }

    #[test]
    fn scan_finds_nested_skips_node_modules() {
        let d = tempfile::tempdir().unwrap();
        for p in ["a/.git", "b/c/.git", "x/node_modules/m/.git", "a/inner/.git", "d1/d2/d3/d4/.git"] {
            std::fs::create_dir_all(d.path().join(p)).unwrap();
        }
        let mut got = scan_repos(&[d.path().display().to_string()], 3);
        got.sort();
        assert_eq!(got, [d.path().join("a"), d.path().join("b/c")]);
    }

    #[test]
    fn commit_mismatch_flagged() {
        let d = tempfile::tempdir().unwrap();
        let p = repo(d.path(), MINE);
        git(&p, &["commit", "-q", "--allow-empty", "-m", "fix typo"]);
        let c = commits(&p, OTHER, 100);
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].subject.as_str(), c[0].matches), ("fix typo", false));
        assert!(commits(&p, "OWNER@example.com", 100)[0].matches);
    }

    #[test]
    fn doctor_warns_old_mismatched_commits() {
        let d = tempfile::tempdir().unwrap();
        let p = repo(d.path(), "old@example.com");
        git(&p, &["commit", "-q", "--allow-empty", "-m", "old"]);
        git(&p, &["config", "user.email", &cfg().accounts[0].email]);
        let s = check_repo(&cfg(), &p, &Tok, &FakeApi { push: true });
        assert!(s.ok(), "old commits must not fail doctor: {:?}", s.checks);
        let w = s.checks.iter().find(|c| c.warn).expect("warning");
        assert!(w.detail.contains("1 dari 1"), "{}", w.detail);
        let (text, _) = render(&[], &[], &[s]);
        assert!(text.contains("! commit lama"), "{text}");
    }

    #[test]
    fn repo_without_push_permission_fails() {
        let d = tempfile::tempdir().unwrap();
        let p = repo(d.path(), MINE);
        let ok = check_repo(&cfg(), &p, &Tok, &FakeApi { push: true });
        assert!(ok.ok(), "{:?}", ok.checks);
        assert_eq!(ok.account.as_deref(), Some("Rilosupriyatno"));
        let bad = check_repo(&cfg(), &p, &Tok, &FakeApi { push: false });
        assert!(!bad.ok());
    }

    #[test]
    fn repo_wrong_email_fails() {
        let d = tempfile::tempdir().unwrap();
        let p = repo(d.path(), OTHER);
        let s = check_repo(&cfg(), &p, &Tok, &FakeApi { push: true });
        assert!(s.checks.iter().any(|c| !c.ok && c.detail.contains("ghm fix")), "{:?}", s.checks);
    }

    #[test]
    fn accounts_check_scope_and_login() {
        let c = check_accounts(&cfg(), &Tok, &FakeApi { push: true });
        assert!(!c.is_empty() && c.iter().all(|c| c.ok), "{c:?}");
    }

    #[test]
    fn doctor_exit_code_nonzero_on_failure() {
        let good = vec![check("a", true, "")];
        let (_, ok) = render(&good, &good, &[]);
        assert!(ok);
        let (text, ok) = render(&good, &[check("helper", false, "jalankan ghm setup")], &[]);
        assert!(!ok);
        assert!(text.contains("✗") && text.contains("jalankan ghm setup"));
    }
}
