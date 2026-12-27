use crate::config::Config;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoId {
    pub owner: String,
    pub repo: String,
}

impl fmt::Display for RepoId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.owner, self.repo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Binding,
    Owner,
    Org,
}

impl Reason {
    pub fn as_str(self) -> &'static str {
        match self {
            Reason::Binding => "binding",
            Reason::Owner => "owner",
            Reason::Org => "org",
        }
    }
}

/// Accepts a github.com HTTPS URL or a credential `path` field (`O/R.git`).
pub fn parse_repo(s: &str) -> Option<RepoId> {
    let s = s.trim();
    let path = if let Some(rest) = s.strip_prefix("https://") {
        // strip optional userinfo, require github.com host
        let (host, path) = rest.split_once('/')?;
        let host = host.rsplit('@').next()?;
        if !host.eq_ignore_ascii_case("github.com") {
            return None;
        }
        path
    } else if s.contains("://") || s.contains(':') || s.starts_with('/') {
        return None;
    } else {
        s
    };
    let mut parts = path.trim_matches('/').split('/');
    let owner = parts.next().filter(|p| !p.is_empty())?;
    let repo = parts.next().filter(|p| !p.is_empty())?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    if repo.is_empty() {
        return None;
    }
    Some(RepoId { owner: owner.to_string(), repo: repo.to_string() })
}

fn lookup<'a>(map: &'a std::collections::BTreeMap<String, String>, key: &str) -> Option<&'a String> {
    map.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
}

/// Order: repo binding → owner == login (case-insensitive) → org binding.
pub fn resolve(cfg: &Config, repo: &RepoId) -> Option<(String, Reason)> {
    if let Some(l) = lookup(&cfg.repo_bindings, &repo.to_string()) {
        return Some((l.clone(), Reason::Binding));
    }
    if let Some(a) = cfg.account(&repo.owner) {
        return Some((a.login.clone(), Reason::Owner));
    }
    lookup(&cfg.org_bindings, &repo.owner).map(|l| (l.clone(), Reason::Org))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Account;

    fn cfg() -> Config {
        let mut c = Config::default();
        for (l, e) in [
            ("Rilosupriyatno", "rilobahtiar21@gmail.com"),
            ("iomedia212000-web", "iomedia212000@gmail.com"),
        ] {
            c.accounts.push(Account { login: l.into(), name: l.into(), email: e.into() });
        }
        c
    }

    fn id(o: &str, r: &str) -> RepoId {
        RepoId { owner: o.into(), repo: r.into() }
    }

    #[test]
    fn parse_variants() {
        for s in [
            "https://github.com/Rilosupriyatno/portfolio.git",
            "https://github.com/Rilosupriyatno/portfolio",
            "https://github.com/Rilosupriyatno/portfolio/",
            "https://x@github.com/Rilosupriyatno/portfolio",
            "Rilosupriyatno/portfolio.git",
        ] {
            assert_eq!(parse_repo(s), Some(id("Rilosupriyatno", "portfolio")), "{s}");
        }
        assert_eq!(parse_repo(""), None);
        assert_eq!(parse_repo("https://github.com"), None);
        assert_eq!(parse_repo("https://github.com/onlyowner"), None);
        assert_eq!(parse_repo("https://gitlab.com/a/b"), None);
        assert_eq!(parse_repo("git@gitlab.com:a/b.git"), None);
        assert_eq!(parse_repo("/Users/me/repos/x"), None);
    }

    #[test]
    fn resolve_owner_case_insensitive() {
        assert_eq!(
            resolve(&cfg(), &id("rilosupriyatno", "p")),
            Some(("Rilosupriyatno".to_string(), Reason::Owner))
        );
    }

    #[test]
    fn resolve_binding_beats_owner() {
        let mut c = cfg();
        c.repo_bindings.insert("Rilosupriyatno/x".into(), "iomedia212000-web".into());
        assert_eq!(
            resolve(&c, &id("rilosupriyatno", "X")),
            Some(("iomedia212000-web".to_string(), Reason::Binding))
        );
    }

    #[test]
    fn resolve_org() {
        let mut c = cfg();
        c.org_bindings.insert("acme".into(), "iomedia212000-web".into());
        assert_eq!(
            resolve(&c, &id("Acme", "x")),
            Some(("iomedia212000-web".to_string(), Reason::Org))
        );
        assert_eq!(resolve(&c, &id("stranger", "x")), None);
    }
}

/// The GitHub repo of `dir`'s `origin` remote, if any.
pub fn repo_of_dir(dir: &std::path::Path) -> Option<RepoId> {
    let o = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["remote", "get-url", "origin"])
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    parse_repo(String::from_utf8_lossy(&o.stdout).trim())
}
