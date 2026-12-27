//! Account login through `gh auth login --web`, usable from the GUI.
use crate::tokens::{GhCli, TokenSource, gh_bin};
use std::process::Command;

pub const DEVICE_URL: &str = "https://github.com/login/device";

/// The one-time code from gh's device-flow output (`XXXX-XXXX`).
pub fn parse_device_code(line: &str) -> Option<String> {
    if !line.to_ascii_lowercase().contains("one-time code") {
        return None;
    }
    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .find(|w| {
            let b = w.as_bytes();
            b.len() == 9 && b[4] == b'-' && w.chars().filter(|c| *c != '-').all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
        .map(String::from)
}

#[derive(Debug, Clone, PartialEq)]
pub struct GhUser {
    pub login: String,
    pub name: String,
    pub id: String,
}

impl GhUser {
    pub fn noreply_email(&self) -> String {
        format!("{}+{}@users.noreply.github.com", self.id, self.login)
    }
}

/// Parse `login\nname\nid` printed by the `gh api user --jq` call in `fetch_user`.
pub fn parse_user_info(out: &str, expected_login: &str) -> Option<GhUser> {
    let l: Vec<&str> = out.lines().collect();
    if l.len() != 3 || !l[0].eq_ignore_ascii_case(expected_login) || !l[2].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(GhUser { login: l[0].into(), name: l[1].into(), id: l[2].into() })
}

/// Profile of a gh account (uses that account's own token).
pub fn fetch_user(login: &str) -> anyhow::Result<GhUser> {
    let tok = GhCli.token(login)?;
    let o = Command::new(gh_bin())
        .args(["api", "user", "--jq", "[.login, (.name // .login), (.id|tostring)] | join(\"\\n\")"])
        .env("GH_TOKEN", tok)
        .output()?;
    let text = String::from_utf8_lossy(&o.stdout);
    match (o.status.success(), parse_user_info(&text, login)) {
        (true, Some(u)) => Ok(u),
        _ => anyhow::bail!(
            "data akun {login} tidak bisa dibaca dari GitHub (token kedaluwarsa atau offline?) — coba `gh auth refresh` lalu ulangi"
        ),
    }
}

/// gh logins that are not in `known` (case-insensitive).
pub fn new_logins(gh: &[String], known: &[String]) -> Vec<String> {
    gh.iter().filter(|g| !known.iter().any(|k| k.eq_ignore_ascii_case(g))).cloned().collect()
}

/// The OAuth scope GitHub said the token lacks, from a git/gh error message.
pub fn missing_scope(err: &str) -> Option<&'static str> {
    err.contains("without `workflow` scope").then_some("workflow")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_missing_scope_in_push_error() {
        let e = "Push gagal: ! [remote rejected] b -> b (refusing to allow an OAuth App to create or update workflow `.github/workflows/ci.yml` without `workflow` scope)";
        assert_eq!(missing_scope(e), Some("workflow"));
        assert_eq!(missing_scope("Push gagal: rejected (non-fast-forward)"), None);
    }

    #[test]
    fn device_code_from_gh_line() {
        assert_eq!(parse_device_code("! One-time code (AB12-CD34) copied to clipboard"), Some("AB12-CD34".into()));
        assert_eq!(parse_device_code("! First copy your one-time code: 9F0A-11ZZ"), Some("9F0A-11ZZ".into()));
        assert_eq!(parse_device_code("Open this URL to continue in your web browser: https://github.com/login/device"), None);
        assert_eq!(parse_device_code(""), None);
    }

    #[test]
    fn user_info_parsed_and_checked() {
        let u = parse_user_info("Rilosupriyatno\nRilo Supriyatno\n45519950\n", "rilosupriyatno").unwrap();
        assert_eq!(u, GhUser { login: "Rilosupriyatno".into(), name: "Rilo Supriyatno".into(), id: "45519950".into() });
        assert_eq!(u.noreply_email(), "45519950+Rilosupriyatno@users.noreply.github.com");
        assert_eq!(parse_user_info("{\"message\":\"Bad credentials\"}", "x"), None);
        assert_eq!(parse_user_info("", "x"), None);
        assert_eq!(parse_user_info("other\nn\n1\n", "x"), None);
    }

    #[test]
    fn only_new_logins() {
        let gh = vec!["iomedia212000-web".to_string(), "Rilosupriyatno".to_string()];
        assert_eq!(new_logins(&gh, &["IOMEDIA212000-web".to_string()]), ["Rilosupriyatno"]);
    }
}
