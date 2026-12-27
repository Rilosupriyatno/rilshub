use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub ts: DateTime<Local>,
    pub repo: Option<String>,
    pub account: Option<String>,
    pub reason: Option<String>,
    /// push | fetch | clone | access | gh <sub>
    pub op: String,
    /// given | accepted | rejected | unknown_account | no_token
    pub result: String,
}

/// Append one JSON line; rotate to `<file>.1` when the log exceeds 5 MB.
pub fn append(path: &Path, e: &Event) -> anyhow::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if std::fs::metadata(path).map(|m| m.len() > MAX_LOG_BYTES).unwrap_or(false) {
        let mut rotated = path.as_os_str().to_owned();
        rotated.push(".1");
        std::fs::rename(path, rotated)?;
    }
    let mut line = serde_json::to_string(e)?;
    line.push('\n');
    // single write of one line with O_APPEND keeps concurrent writers from interleaving
    std::fs::OpenOptions::new().create(true).append(true).open(path)?.write_all(line.as_bytes())?;
    Ok(())
}

/// Newest first, at most `limit`, skipping unparseable lines.
pub fn read_recent(path: &Path, limit: usize) -> Vec<Event> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    text.lines()
        .rev()
        .filter_map(|l| serde_json::from_str(l).ok())
        .take(limit)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn ev(op: &str) -> Event {
        Event {
            ts: Local::now(),
            repo: Some("a/b".into()),
            account: Some("x".into()),
            reason: Some("owner".into()),
            op: op.into(),
            result: "given".into(),
        }
    }

    #[test]
    fn rotate_over_5mb() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("activity.jsonl");
        std::fs::write(&p, vec![b'x'; MAX_LOG_BYTES as usize + 1]).unwrap();
        append(&p, &ev("push")).unwrap();
        assert!(d.path().join("activity.jsonl.1").exists());
        assert_eq!(std::fs::read_to_string(&p).unwrap().lines().count(), 1);
    }

    #[test]
    fn read_recent_newest_first_skips_garbage() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sub/activity.jsonl");
        append(&p, &ev("fetch")).unwrap();
        std::fs::OpenOptions::new().append(true).open(&p).unwrap();
        std::fs::write(&p, format!("{}not json\n", std::fs::read_to_string(&p).unwrap())).unwrap();
        append(&p, &ev("push")).unwrap();
        let r = read_recent(&p, 10);
        assert_eq!(r.iter().map(|e| e.op.as_str()).collect::<Vec<_>>(), ["push", "fetch"]);
        assert_eq!(read_recent(&p, 1).len(), 1);
        assert!(read_recent(&d.path().join("missing"), 10).is_empty());
    }
}
