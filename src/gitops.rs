//! Repository operations through the git CLI (auth goes through ghm's credential helper).
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq)]
pub struct FileChange {
    pub path: String,
    /// porcelain X (index) and Y (worktree) status letters
    pub index: char,
    pub worktree: char,
}

impl FileChange {
    pub fn staged(&self) -> bool {
        !matches!(self.index, ' ' | '?')
    }
    pub fn conflicted(&self) -> bool {
        self.index == 'U' || self.worktree == 'U' || (self.index == 'A' && self.worktree == 'A') || (self.index == 'D' && self.worktree == 'D')
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    pub name: String,
    pub remote: bool,
    pub current: bool,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
}

/// Run git in `dir`; Err carries git's stderr. Never prompts.
pub fn git(dir: &Path, args: &[&str]) -> anyhow::Result<String> {
    let o = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .output()?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).to_string())
    } else {
        let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
        let out = String::from_utf8_lossy(&o.stdout).trim().to_string();
        anyhow::bail!("{}", if err.is_empty() { out } else { err })
    }
}

pub fn status(dir: &Path) -> anyhow::Result<Vec<FileChange>> {
    let out = git(dir, &["status", "--porcelain=v1", "-z", "--untracked-files=all"])?;
    let mut items = out.split('\0').filter(|e| !e.is_empty());
    let mut v = Vec::new();
    while let Some(e) = items.next() {
        let mut c = e.chars();
        let (x, y) = (c.next().unwrap_or(' '), c.next().unwrap_or(' '));
        if x == 'R' || x == 'C' {
            items.next(); // original path of a rename/copy
        }
        v.push(FileChange { path: e.get(3..).unwrap_or("").to_string(), index: x, worktree: y });
    }
    Ok(v)
}

/// Diff of one file: staged (`--cached`) or working tree. Untracked files show as all-added.
pub fn diff(dir: &Path, file: &str, staged: bool) -> anyhow::Result<String> {
    let untracked = !staged && status(dir)?.iter().any(|f| f.path == file && f.index == '?');
    if untracked {
        // exit code 1 means "differences found"
        let o = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["diff", "--no-index", "--", "/dev/null", file])
            .output()?;
        return Ok(String::from_utf8_lossy(&o.stdout).to_string());
    }
    let mut args = vec!["diff"];
    if staged {
        args.push("--cached");
    }
    args.extend(["--", file]);
    git(dir, &args)
}

pub fn stage(dir: &Path, files: &[String]) -> anyhow::Result<()> {
    let mut args = vec!["add", "--"];
    args.extend(files.iter().map(String::as_str));
    git(dir, &args).map(|_| ())
}

pub fn unstage(dir: &Path, files: &[String]) -> anyhow::Result<()> {
    // `restore --staged` fails before the first commit; `rm --cached` handles that case
    let mut args = vec!["restore", "--staged", "--"];
    args.extend(files.iter().map(String::as_str));
    if git(dir, &args).is_err() {
        let mut args = vec!["rm", "--cached", "-q", "--"];
        args.extend(files.iter().map(String::as_str));
        git(dir, &args)?;
    }
    Ok(())
}

/// Commit what is staged. Empty message or nothing staged is an error.
pub fn commit(dir: &Path, message: &str) -> anyhow::Result<String> {
    anyhow::ensure!(!message.trim().is_empty(), "pesan commit tidak boleh kosong");
    anyhow::ensure!(status(dir)?.iter().any(|f| f.staged()), "belum ada file yang dipilih untuk commit");
    git(dir, &["commit", "-q", "-m", message.trim()])?;
    Ok(git(dir, &["rev-parse", "--short", "HEAD"])?.trim().to_string())
}

pub fn branches(dir: &Path) -> anyhow::Result<Vec<Branch>> {
    let fmt = "%(refname)%09%(HEAD)%09%(upstream:short)%09%(upstream:track,nobracket)";
    let out = git(dir, &["for-each-ref", &format!("--format={fmt}"), "refs/heads", "refs/remotes"])?;
    let num = |track: &str, key: &str| -> u32 {
        track
            .split(',')
            .find_map(|p| p.trim().strip_prefix(key).map(|n| n.trim().parse().unwrap_or(0)))
            .unwrap_or(0)
    };
    Ok(out
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let (refname, head, up, track) = (f.first()?, f.get(1)?, f.get(2)?, f.get(3).unwrap_or(&""));
            let (name, remote) = if let Some(n) = refname.strip_prefix("refs/heads/") {
                (n, false)
            } else {
                (refname.strip_prefix("refs/remotes/")?, true)
            };
            if remote && name.ends_with("/HEAD") {
                return None;
            }
            Some(Branch {
                name: name.to_string(),
                remote,
                current: *head == "*",
                upstream: (!up.is_empty()).then(|| up.to_string()),
                ahead: num(track, "ahead "),
                behind: num(track, "behind "),
            })
        })
        .collect())
}

pub fn current_branch(dir: &Path) -> Option<String> {
    let b = git(dir, &["branch", "--show-current"]).ok()?.trim().to_string();
    (!b.is_empty()).then_some(b)
}

/// Switch branch; a remote branch (`origin/x`) creates a local tracking branch `x`.
/// Refuses when there are uncommitted changes.
pub fn switch(dir: &Path, name: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        status(dir)?.iter().all(|f| f.index == '?' && f.worktree == '?'),
        "ada perubahan yang belum di-commit — commit dulu sebelum pindah branch"
    );
    let remote = branches(dir)?.into_iter().find(|b| b.remote && b.name == name);
    match remote {
        Some(b) => {
            let local = b.name.split_once('/').map(|(_, n)| n).unwrap_or(&b.name).to_string();
            if branches(dir)?.iter().any(|x| !x.remote && x.name == local) {
                git(dir, &["switch", &local])?;
            } else {
                git(dir, &["switch", "-c", &local, "--track", &b.name])?;
            }
        }
        None => {
            git(dir, &["switch", name])?;
        }
    }
    Ok(())
}

pub fn create_branch(dir: &Path, name: &str) -> anyhow::Result<()> {
    git(dir, &["check-ref-format", "--branch", name]).map_err(|_| anyhow::anyhow!("nama branch tidak valid: {name}"))?;
    git(dir, &["switch", "-c", name]).map(|_| ())
}

#[derive(Debug, PartialEq)]
pub enum MergeOutcome {
    Merged,
    UpToDate,
    Conflicts(Vec<String>),
}

pub fn merge(dir: &Path, from: &str) -> anyhow::Result<MergeOutcome> {
    match git(dir, &["merge", "--no-edit", from]) {
        Ok(out) if out.contains("Already up to date") => Ok(MergeOutcome::UpToDate),
        Ok(_) => Ok(MergeOutcome::Merged),
        Err(e) => {
            let conflicts: Vec<String> = status(dir)?.into_iter().filter(|f| f.conflicted()).map(|f| f.path).collect();
            if conflicts.is_empty() { Err(e) } else { Ok(MergeOutcome::Conflicts(conflicts)) }
        }
    }
}

pub fn merge_abort(dir: &Path) -> anyhow::Result<()> {
    git(dir, &["merge", "--abort"]).map(|_| ())
}

pub fn fetch(dir: &Path) -> anyhow::Result<()> {
    git(dir, &["fetch", "--prune", "-q"]).map(|_| ())
}

/// Fast-forward only; never creates a merge silently.
pub fn pull(dir: &Path) -> anyhow::Result<()> {
    git(dir, &["pull", "--ff-only", "-q"])
        .map(|_| ())
        .map_err(|e| anyhow::anyhow!("pull tidak bisa fast-forward (ada commit lokal dan remote yang berbeda) — merge branch remote secara manual. Detail: {e}"))
}

/// Push the current branch; sets upstream to origin when missing.
pub fn push(dir: &Path) -> anyhow::Result<()> {
    let branch = current_branch(dir).ok_or_else(|| anyhow::anyhow!("tidak sedang di branch mana pun"))?;
    let has_upstream = git(dir, &["rev-parse", "--abbrev-ref", "@{u}"]).is_ok();
    if has_upstream {
        git(dir, &["push", "-q"])?;
    } else {
        git(dir, &["push", "-q", "-u", "origin", &branch])?;
    }
    Ok(())
}

/// Clone into `dest`, which must not exist yet.
pub fn clone(url: &str, dest: &Path) -> anyhow::Result<()> {
    anyhow::ensure!(!dest.exists(), "folder {} sudah ada", dest.display());
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p)?;
    }
    let o = Command::new("git")
        .args(["clone", "-q", url])
        .arg(dest)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .output()?;
    anyhow::ensure!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr).trim());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sh(dir: &Path, args: &[&str]) {
        let o = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    }

    /// bare "remote" + a clone with one commit on main, pushed.
    fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let remote = d.path().join("remote.git");
        sh(d.path(), &["init", "-q", "--bare", "-b", "main", remote.to_str().unwrap()]);
        let w = d.path().join("work");
        clone(remote.to_str().unwrap(), &w).unwrap();
        for (k, v) in [("user.email", "t@example.com"), ("user.name", "t")] {
            sh(&w, &["config", k, v]);
        }
        std::fs::write(w.join("a.txt"), "one\n").unwrap();
        stage(&w, &["a.txt".into()]).unwrap();
        commit(&w, "first").unwrap();
        push(&w).unwrap();
        (d, remote, w)
    }

    #[test]
    fn status_stage_unstage_diff() {
        let (_d, _r, w) = setup();
        std::fs::write(w.join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(w.join("new file.txt"), "hi\n").unwrap();
        let s = status(&w).unwrap();
        assert_eq!(s.len(), 2);
        let a = s.iter().find(|f| f.path == "a.txt").unwrap();
        assert!(!a.staged());
        assert!(s.iter().any(|f| f.path == "new file.txt" && f.index == '?'));
        assert!(diff(&w, "a.txt", false).unwrap().contains("+two"));
        assert!(diff(&w, "new file.txt", false).unwrap().contains("+hi"));
        stage(&w, &["a.txt".into()]).unwrap();
        assert!(status(&w).unwrap().iter().find(|f| f.path == "a.txt").unwrap().staged());
        assert!(diff(&w, "a.txt", true).unwrap().contains("+two"));
        unstage(&w, &["a.txt".into()]).unwrap();
        assert!(!status(&w).unwrap().iter().find(|f| f.path == "a.txt").unwrap().staged());
    }

    #[test]
    fn commit_rejects_empty_message_and_nothing_staged() {
        let (_d, _r, w) = setup();
        std::fs::write(w.join("a.txt"), "x\n").unwrap();
        stage(&w, &["a.txt".into()]).unwrap();
        assert!(commit(&w, "   ").is_err());
        commit(&w, "second").unwrap();
        assert!(commit(&w, "third").is_err());
    }

    #[test]
    fn branches_track_ahead_behind() {
        let (d, remote, w) = setup();
        std::fs::write(w.join("a.txt"), "local\n").unwrap();
        stage(&w, &["a.txt".into()]).unwrap();
        commit(&w, "local").unwrap();
        // another clone pushes a commit → we are 1 behind after fetch
        let other = d.path().join("other");
        clone(remote.to_str().unwrap(), &other).unwrap();
        sh(&other, &["-c", "user.email=o@x", "-c", "user.name=o", "commit", "-q", "--allow-empty", "-m", "remote"]);
        sh(&other, &["push", "-q"]);
        fetch(&w).unwrap();
        let b = branches(&w).unwrap();
        let main = b.iter().find(|b| b.name == "main" && !b.remote).unwrap();
        assert!(main.current);
        assert_eq!((main.ahead, main.behind), (1, 1));
        assert_eq!(main.upstream.as_deref(), Some("origin/main"));
        assert!(b.iter().any(|b| b.name == "origin/main" && b.remote));
        assert!(!b.iter().any(|b| b.name.ends_with("HEAD")));
        // diverged: pull --ff-only refuses
        assert!(pull(&w).is_err());
    }

    #[test]
    fn create_switch_and_new_branch_push() {
        let (d, remote, w) = setup();
        create_branch(&w, "fitur").unwrap();
        assert_eq!(current_branch(&w).as_deref(), Some("fitur"));
        sh(&w, &["commit", "-q", "--allow-empty", "-m", "f"]);
        push(&w).unwrap(); // no upstream yet → -u
        let b = branches(&w).unwrap();
        assert_eq!(b.iter().find(|b| b.name == "fitur").unwrap().upstream.as_deref(), Some("origin/fitur"));
        switch(&w, "main").unwrap();
        // remote branch → local tracking branch in a fresh clone
        let other = d.path().join("other");
        clone(remote.to_str().unwrap(), &other).unwrap();
        switch(&other, "origin/fitur").unwrap();
        assert_eq!(current_branch(&other).as_deref(), Some("fitur"));
    }

    #[test]
    fn switch_refuses_with_uncommitted_changes() {
        let (_d, _r, w) = setup();
        create_branch(&w, "b").unwrap();
        switch(&w, "main").unwrap();
        std::fs::write(w.join("a.txt"), "dirty\n").unwrap();
        let e = switch(&w, "b").unwrap_err().to_string();
        assert!(e.contains("belum di-commit"), "{e}");
        assert_eq!(current_branch(&w).as_deref(), Some("main"));
    }

    #[test]
    fn merge_clean_conflict_and_abort() {
        let (_d, _r, w) = setup();
        create_branch(&w, "b").unwrap();
        std::fs::write(w.join("b.txt"), "b\n").unwrap();
        stage(&w, &["b.txt".into()]).unwrap();
        commit(&w, "b").unwrap();
        switch(&w, "main").unwrap();
        assert_eq!(merge(&w, "b").unwrap(), MergeOutcome::Merged);
        assert_eq!(merge(&w, "b").unwrap(), MergeOutcome::UpToDate);

        create_branch(&w, "c").unwrap();
        std::fs::write(w.join("a.txt"), "from c\n").unwrap();
        stage(&w, &["a.txt".into()]).unwrap();
        commit(&w, "c").unwrap();
        switch(&w, "main").unwrap();
        std::fs::write(w.join("a.txt"), "from main\n").unwrap();
        stage(&w, &["a.txt".into()]).unwrap();
        commit(&w, "m").unwrap();
        assert_eq!(merge(&w, "c").unwrap(), MergeOutcome::Conflicts(vec!["a.txt".into()]));
        assert!(status(&w).unwrap().iter().any(|f| f.conflicted()));
        merge_abort(&w).unwrap();
        assert!(status(&w).unwrap().is_empty());
    }

    #[test]
    fn clone_refuses_existing_dest() {
        let (d, remote, _w) = setup();
        let dest = d.path().join("exists");
        std::fs::create_dir(&dest).unwrap();
        assert!(clone(remote.to_str().unwrap(), &dest).is_err());
    }

    #[test]
    fn pull_fast_forwards() {
        let (d, remote, w) = setup();
        let other = d.path().join("other");
        clone(remote.to_str().unwrap(), &other).unwrap();
        sh(&other, &["-c", "user.email=o@x", "-c", "user.name=o", "commit", "-q", "--allow-empty", "-m", "r"]);
        sh(&other, &["push", "-q"]);
        pull(&w).unwrap();
        let main = branches(&w).unwrap().into_iter().find(|b| b.name == "main").unwrap();
        assert_eq!((main.ahead, main.behind), (0, 0));
    }
}
