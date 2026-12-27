//! Pull requests through the GitHub REST API, plus opening pages in the browser.
use crate::doctor::Api;
use crate::resolve::RepoId;

pub fn repo_url(repo: &RepoId) -> String {
    format!("https://github.com/{}/{}", repo.owner, repo.repo)
}

pub fn default_branch(api: &dyn Api, token: &str, repo: &RepoId) -> anyhow::Result<String> {
    let (v, _) = api.get(token, &format!("/repos/{}/{}", repo.owner, repo.repo))?;
    v["default_branch"].as_str().map(String::from).ok_or_else(|| anyhow::anyhow!("GitHub tidak memberi default branch"))
}

/// Open a PR from `head` into `base`; returns its web URL.
pub fn create_pr(api: &dyn Api, token: &str, repo: &RepoId, head: &str, base: &str, title: &str, body: &str) -> anyhow::Result<String> {
    anyhow::ensure!(!title.trim().is_empty(), "judul PR kosong");
    anyhow::ensure!(head != base, "branch {head} sama dengan base — pindah ke branch fitur dulu");
    let req = serde_json::json!({"title": title.trim(), "head": head, "base": base, "body": body});
    let v = api
        .post(token, &format!("/repos/{}/{}/pulls", repo.owner, repo.repo), &req)
        .map_err(|e| anyhow::anyhow!("gagal membuat PR (sudah ada PR untuk branch ini, atau branch belum di-push?): {e}"))?;
    v["html_url"].as_str().map(String::from).ok_or_else(|| anyhow::anyhow!("jawaban GitHub tanpa html_url"))
}

/// Open a URL in the default browser (macOS, Windows, Linux).
pub fn open_url(url: &str) -> anyhow::Result<()> {
    let mut c = browser_command(url);
    c.spawn()?;
    Ok(())
}

fn browser_command(url: &str) -> std::process::Command {
    if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    } else if cfg!(windows) {
        // empty title argument so `start` does not treat the URL as a window title
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", url]);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake {
        posted: Mutex<Option<(String, serde_json::Value)>>,
    }
    impl Api for Fake {
        fn get(&self, _: &str, path: &str) -> anyhow::Result<(serde_json::Value, Option<String>)> {
            assert_eq!(path, "/repos/me/proj");
            Ok((serde_json::json!({"default_branch": "main"}), None))
        }
        fn post(&self, _: &str, path: &str, body: &serde_json::Value) -> anyhow::Result<serde_json::Value> {
            *self.posted.lock().unwrap() = Some((path.into(), body.clone()));
            Ok(serde_json::json!({"html_url": "https://github.com/me/proj/pull/1"}))
        }
    }

    fn repo() -> RepoId {
        RepoId { owner: "me".into(), repo: "proj".into() }
    }

    #[test]
    fn creates_pr_into_default_branch() {
        let f = Fake { posted: Mutex::new(None) };
        let base = default_branch(&f, "t", &repo()).unwrap();
        assert_eq!(base, "main");
        let url = create_pr(&f, "t", &repo(), "fitur", &base, " Tambah fitur ", "isi").unwrap();
        assert_eq!(url, "https://github.com/me/proj/pull/1");
        let (path, body) = f.posted.lock().unwrap().clone().unwrap();
        assert_eq!(path, "/repos/me/proj/pulls");
        assert_eq!(body["head"], "fitur");
        assert_eq!(body["base"], "main");
        assert_eq!(body["title"], "Tambah fitur");
    }

    #[test]
    fn refuses_empty_title_or_same_branch() {
        let f = Fake { posted: Mutex::new(None) };
        assert!(create_pr(&f, "t", &repo(), "fitur", "main", "  ", "").is_err());
        assert!(create_pr(&f, "t", &repo(), "main", "main", "x", "").is_err());
        assert!(f.posted.lock().unwrap().is_none());
    }

    #[test]
    fn browser_command_per_platform() {
        let c = browser_command("https://x");
        let prog = c.get_program().to_string_lossy().to_string();
        let expect = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "cmd" } else { "xdg-open" };
        assert_eq!(prog, expect);
        assert_eq!(c.get_args().last().unwrap(), "https://x");
    }
}
