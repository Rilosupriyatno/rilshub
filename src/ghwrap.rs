use crate::config::Config;
use crate::resolve::{parse_repo, resolve};

pub const NO_ACCOUNT: &str = "ghm: tidak tahu akun — jalankan di dalam repo atau pakai --as <akun>";

/// `--as` wins, then the current repo's origin.
pub fn pick_account(cfg: &Config, as_login: Option<&str>, origin_url: Option<&str>) -> Result<String, String> {
    if let Some(l) = as_login {
        return cfg
            .account(l)
            .map(|a| a.login.clone())
            .ok_or_else(|| format!("ghm: akun {l} tidak ada — lihat ghm accounts"));
    }
    let Some(repo) = origin_url.and_then(parse_repo) else { return Err(NO_ACCOUNT.into()) };
    resolve(cfg, &repo)
        .map(|(l, _)| l)
        .ok_or_else(|| format!("ghm: tidak tahu akun untuk {repo} — jalankan ghm bind <akun> atau pakai --as <akun>"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Account;

    fn cfg() -> Config {
        let mut c = Config::default();
        for l in ["Rilosupriyatno", "iomedia212000-web"] {
            c.accounts.push(Account { login: l.into(), name: l.into(), email: "e".into() });
        }
        c
    }

    #[test]
    fn as_flag_wins() {
        let r = pick_account(&cfg(), Some("iomedia212000-web"), Some("https://github.com/Rilosupriyatno/p.git"));
        assert_eq!(r, Ok("iomedia212000-web".into()));
    }

    #[test]
    fn as_flag_unknown_account_is_error() {
        assert!(pick_account(&cfg(), Some("nobody"), None).unwrap_err().contains("nobody"));
    }

    #[test]
    fn origin_used() {
        assert_eq!(pick_account(&cfg(), None, Some("https://github.com/rilosupriyatno/p")), Ok("Rilosupriyatno".into()));
    }

    #[test]
    fn none_is_error_with_message() {
        assert_eq!(pick_account(&cfg(), None, None), Err(NO_ACCOUNT.into()));
        assert!(pick_account(&cfg(), None, Some("https://github.com/stranger/x")).unwrap_err().contains("stranger/x"));
    }
}
