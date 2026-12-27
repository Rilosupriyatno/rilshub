use crate::activity::{self, Event};
use crate::config::Config;
use crate::resolve::{parse_repo, resolve};
use crate::tokens::TokenSource;
use std::path::Path;

/// Map a git command line to an operation name.
pub fn op_from_args(args: &str) -> &'static str {
    let mut words = args.split_whitespace();
    // only look at the word right after the `git` executable
    while let Some(w) = words.next() {
        if w == "git" || w.ends_with("/git") {
            return match words.find(|a| !a.starts_with('-')) {
                Some("push") => "push",
                Some("fetch") | Some("pull") | Some("remote") => "fetch",
                Some("clone") => "clone",
                _ => "access",
            };
        }
    }
    "access"
}

/// Walk up to 3 ancestor processes looking for the git command.
#[cfg(not(unix))]
pub fn detect_op() -> String {
    // the parent git command is only used for the activity log; Windows has no cheap `ps`
    "access".to_string()
}

#[cfg(unix)]
pub fn detect_op() -> String {
    use std::process::Command;
    let ps = |args: &[&str]| -> Option<String> {
        let o = Command::new("ps").args(args).output().ok()?;
        Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let mut pid = std::os::unix::process::parent_id().to_string();
    for _ in 0..3 {
        let Some(args) = ps(&["-o", "args=", "-p", &pid]) else { break };
        let op = op_from_args(&args);
        if op != "access" {
            return op.to_string();
        }
        match ps(&["-o", "ppid=", "-p", &pid]) {
            Some(p) if !p.is_empty() && p != "1" => pid = p,
            _ => break,
        }
    }
    "access".to_string()
}

/// Git credential-helper protocol. Returns (stdout, stderr).
pub fn handle(
    op: &str,
    input: &str,
    cfg: &Config,
    tokens: &dyn TokenSource,
    log: &Path,
    git_op: &str,
) -> (String, Option<String>) {
    let field = |k: &str| {
        input.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix('=')))
    };
    if !field("host").is_some_and(|h| h.eq_ignore_ascii_case("github.com")) {
        return (String::new(), None);
    }
    let repo = field("path").and_then(parse_repo);
    let resolved = repo.as_ref().and_then(|r| resolve(cfg, r));
    let mut out = String::new();
    let mut errs: Vec<String> = Vec::new();

    let result = match (op, &resolved) {
        ("get", None) => {
            let what = repo.as_ref().map(|r| r.to_string()).unwrap_or_else(|| "repo ini".into());
            errs.push(format!(
                "ghm: tidak tahu akun untuk {what} — jalankan ghm bind <akun> {what} (atau ghm bind-org <pemilik> <akun>)"
            ));
            out = "quit=1\n".into();
            "unknown_account"
        }
        ("get", Some((login, _))) => match tokens.token(login) {
            Ok(t) => {
                out = format!("username={login}\npassword={t}\n");
                "given"
            }
            Err(e) => {
                errs.push(e.to_string());
                out = "quit=1\n".into();
                "no_token"
            }
        },
        ("store", _) => "accepted",
        ("erase", _) => "rejected",
        _ => return (String::new(), None),
    };

    let event = Event {
        ts: chrono::Local::now(),
        repo: repo.map(|r| r.to_string()),
        account: resolved.as_ref().map(|(l, _)| l.clone()),
        reason: resolved.map(|(_, r)| r.as_str().to_string()),
        op: git_op.to_string(),
        result: result.to_string(),
    };
    if let Err(e) = activity::append(log, &event) {
        errs.push(format!("ghm: peringatan — riwayat gagal ditulis: {e}"));
    }
    (out, if errs.is_empty() { None } else { Some(errs.join("\n")) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Account;
    use std::path::PathBuf;

    struct Fake(bool);
    impl TokenSource for Fake {
        fn token(&self, login: &str) -> anyhow::Result<String> {
            if self.0 {
                Ok("FAKE".into())
            } else {
                anyhow::bail!("ghm: akun {login} belum login di gh — jalankan gh auth login")
            }
        }
    }

    fn cfg() -> Config {
        let mut c = Config::default();
        c.accounts.push(Account {
            login: "Rilosupriyatno".into(),
            name: "Rilo".into(),
            email: "rilobahtiar21@gmail.com".into(),
        });
        c
    }

    fn input(path: Option<&str>) -> String {
        let mut s = "protocol=https\nhost=github.com\n".to_string();
        if let Some(p) = path {
            s += &format!("path={p}\n");
        }
        s + "\n"
    }

    fn last(log: &PathBuf) -> Event {
        activity::read_recent(log, 1).pop().unwrap()
    }

    #[test]
    fn get_known_repo_returns_token() {
        let d = tempfile::tempdir().unwrap();
        let log = d.path().join("a.jsonl");
        let (out, err) = handle("get", &input(Some("Rilosupriyatno/portfolio.git")), &cfg(), &Fake(true), &log, "push");
        assert!(out.contains("username=Rilosupriyatno\n"), "{out}");
        assert!(out.contains("password=FAKE\n"));
        assert!(err.is_none());
        let e = last(&log);
        assert_eq!((e.result.as_str(), e.op.as_str()), ("given", "push"));
        assert_eq!(e.repo.as_deref(), Some("Rilosupriyatno/portfolio"));
    }

    #[test]
    fn get_without_path_fails_safely() {
        let d = tempfile::tempdir().unwrap();
        let log = d.path().join("a.jsonl");
        let (out, err) = handle("get", &input(None), &cfg(), &Fake(true), &log, "access");
        assert_eq!(out, "quit=1\n");
        assert!(err.unwrap().contains("tidak tahu akun"));
        assert_eq!(last(&log).result, "unknown_account");
    }

    #[test]
    fn get_unknown_owner_fails_safely() {
        let d = tempfile::tempdir().unwrap();
        let log = d.path().join("a.jsonl");
        let (out, err) = handle("get", &input(Some("stranger/x.git")), &cfg(), &Fake(true), &log, "fetch");
        assert_eq!(out, "quit=1\n");
        let err = err.unwrap();
        assert!(err.contains("tidak tahu akun untuk stranger/x"));
        assert!(err.contains("ghm bind <akun> stranger/x"), "{err}");
        assert_eq!(last(&log).result, "unknown_account");
    }

    #[test]
    fn get_no_token() {
        let d = tempfile::tempdir().unwrap();
        let log = d.path().join("a.jsonl");
        let (out, err) = handle("get", &input(Some("Rilosupriyatno/p")), &cfg(), &Fake(false), &log, "fetch");
        assert_eq!(out, "quit=1\n");
        assert!(err.unwrap().contains("belum login di gh"));
        assert_eq!(last(&log).result, "no_token");
    }

    #[test]
    fn erase_logs_rejected() {
        let d = tempfile::tempdir().unwrap();
        let log = d.path().join("a.jsonl");
        let (out, _) = handle("erase", &input(Some("Rilosupriyatno/p")), &cfg(), &Fake(true), &log, "push");
        assert!(out.is_empty());
        assert_eq!(last(&log).result, "rejected");
    }

    #[test]
    fn store_logs_accepted() {
        let d = tempfile::tempdir().unwrap();
        let log = d.path().join("a.jsonl");
        handle("store", &input(Some("Rilosupriyatno/p")), &cfg(), &Fake(true), &log, "push");
        assert_eq!(last(&log).result, "accepted");
    }

    #[test]
    fn other_host_ignored() {
        let d = tempfile::tempdir().unwrap();
        let log = d.path().join("a.jsonl");
        let (out, err) = handle("get", "protocol=https\nhost=gitlab.com\npath=a/b\n", &cfg(), &Fake(true), &log, "push");
        assert!(out.is_empty() && err.is_none());
        assert!(!log.exists());
    }

    #[test]
    fn log_failure_still_gives_token() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let ro = d.path().join("ro");
        std::fs::create_dir(&ro).unwrap();
        std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o500)).unwrap();
        let log = ro.join("sub/a.jsonl");
        let (out, err) = handle("get", &input(Some("Rilosupriyatno/p")), &cfg(), &Fake(true), &log, "push");
        assert!(out.contains("password=FAKE"));
        assert!(err.unwrap().contains("riwayat"));
    }

    #[test]
    fn op_mapping() {
        assert_eq!(op_from_args("git push origin main"), "push");
        assert_eq!(op_from_args("/usr/bin/git pull"), "fetch");
        assert_eq!(op_from_args("git fetch --all"), "fetch");
        assert_eq!(op_from_args("git clone https://x"), "clone");
        assert_eq!(op_from_args("git-remote-https origin https://x"), "access");
    }
}
