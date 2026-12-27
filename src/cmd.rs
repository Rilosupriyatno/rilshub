//! Interactive CLI commands (thin wrappers over the library).
use anyhow::{Context, bail};
use ghm::config::{Account, Config, config_dir, config_path};
use ghm::identity::{fix_repo, identity_file};
use ghm::resolve::{repo_of_dir, resolve};
use ghm::setup::{self, RealGit, gh_accounts, includeif_keys, is_ghm_helper, keychain_github_accounts};
use ghm::tokens::{GhCli, TokenSource};
use std::io::Write;
use std::process::Command;

fn load() -> anyhow::Result<Config> {
    Config::load(&config_path())
}

fn prompt(q: &str, default: &str) -> anyhow::Result<String> {
    print!("{q} [{default}]: ");
    std::io::stdout().flush()?;
    let mut s = String::new();
    std::io::stdin().read_line(&mut s)?;
    let s = s.trim();
    Ok(if s.is_empty() { default.to_string() } else { s.to_string() })
}

/// Add every gh account that is not yet in the config (asks for the commit email).
fn import_gh_accounts(cfg: &mut Config) -> anyhow::Result<()> {
    for login in gh_accounts() {
        if cfg.account(&login).is_some() {
            continue;
        }
        let tok = GhCli.token(&login)?;
        let o = Command::new(ghm::tokens::gh_bin())
            .args(["api", "user", "--jq", "[.login, (.name // .login), (.id|tostring)] | join(\"\\n\")"])
            .env("GH_TOKEN", &tok)
            .output()?;
        let info = String::from_utf8_lossy(&o.stdout);
        let l: Vec<&str> = info.lines().collect();
        if !o.status.success() || l.len() != 3 || !l[0].eq_ignore_ascii_case(&login) {
            bail!("data akun {login} tidak bisa dibaca dari GitHub (token kedaluwarsa atau offline?) — coba `gh auth refresh` lalu ulangi");
        }
        let (real_login, name, id) = (l[0].to_string(), l[1].to_string(), l[2].to_string());
        let noreply = format!("{id}+{real_login}@users.noreply.github.com");
        let email = prompt(&format!("Email commit untuk akun {real_login}"), &noreply)?;
        println!("  + akun {real_login} <{email}>");
        cfg.accounts.push(Account { login: real_login, name, email });
    }
    Ok(())
}

fn exe() -> anyhow::Result<std::path::PathBuf> {
    Ok(std::env::current_exe()?.canonicalize()?)
}

pub fn setup() -> anyhow::Result<()> {
    let mut cfg = load()?;
    import_gh_accounts(&mut cfg)?;
    cfg.save(&config_path())?;
    setup::setup(&cfg, &RealGit, &exe()?, &config_dir())?;
    println!("ghm terpasang sebagai pengelola login git untuk github.com.");
    for a in &cfg.accounts {
        println!("  {} → {}", a.login, a.email);
    }
    let in_gh = gh_accounts();
    for k in keychain_github_accounts() {
        if !in_gh.iter().any(|g| g.eq_ignore_ascii_case(&k)) {
            println!("Akun {k} belum ada di gh. Jalankan: ghm login");
        }
    }
    println!("Periksa hasilnya dengan: ghm doctor");
    Ok(())
}

pub fn accounts() -> anyhow::Result<()> {
    let cfg = load()?;
    let in_gh = gh_accounts();
    if cfg.accounts.is_empty() {
        println!("Belum ada akun. Jalankan: ghm setup");
    }
    for a in &cfg.accounts {
        let ok = in_gh.iter().any(|g| g.eq_ignore_ascii_case(&a.login));
        println!("{} {:<24} {}", if ok { "✓" } else { "✗" }, a.login, a.email);
    }
    Ok(())
}

fn installed() -> bool {
    use ghm::setup::Git;
    RealGit.get_all(setup::HELPER_KEY).iter().any(|v| is_ghm_helper(v))
}

pub fn login() -> anyhow::Result<()> {
    let st = Command::new(ghm::tokens::gh_bin())
        .args(["auth", "login", "--hostname", "github.com", "--git-protocol", "https", "--web", "--skip-ssh-key"])
        .status()
        .context("gh tidak bisa dijalankan")?;
    if !st.success() {
        bail!("gh auth login gagal");
    }
    let mut cfg = load()?;
    import_gh_accounts(&mut cfg)?;
    cfg.save(&config_path())?;
    // gh may have re-installed its own git helper; put ghm back
    if installed() || !cfg.accounts.is_empty() {
        setup::setup(&cfg, &RealGit, &exe()?, &config_dir())?;
    }
    Ok(())
}

pub fn logout(login: &str) -> anyhow::Result<()> {
    use ghm::setup::Git;
    let mut cfg = load()?;
    let Some(a) = cfg.account(login).cloned() else { bail!("akun {login} tidak ada") };
    let ans = prompt(&format!("Hapus akun {} dari ghm dan gh (token dicabut)? ketik ya", a.login), "tidak")?;
    if ans != "ya" {
        println!("Dibatalkan.");
        return Ok(());
    }
    let st = Command::new(ghm::tokens::gh_bin())
        .args(["auth", "logout", "--hostname", "github.com", "--user", &a.login])
        .status()?;
    if !st.success() {
        bail!("gh auth logout gagal — akun {} tidak dihapus", a.login);
    }
    cfg.accounts.retain(|x| x.login != a.login);
    cfg.repo_bindings.retain(|_, v| !v.eq_ignore_ascii_case(&a.login));
    cfg.org_bindings.retain(|_, v| !v.eq_ignore_ascii_case(&a.login));
    cfg.save(&config_path())?;
    for k in includeif_keys(&a.login) {
        RealGit.unset_all(&k)?;
    }
    let _ = std::fs::remove_file(identity_file(&config_dir(), &a.login));
    println!("Akun {} dihapus.", a.login);
    Ok(())
}

fn cwd_repo() -> anyhow::Result<ghm::resolve::RepoId> {
    repo_of_dir(&std::env::current_dir()?).context("folder ini bukan repo GitHub (remote origin)")
}

/// `repo` given → bind that "owner/repo" (works before the first clone);
/// otherwise bind the repo in the current folder and set its identity.
pub fn bind(login: &str, repo: Option<&str>) -> anyhow::Result<()> {
    let mut cfg = load()?;
    let a = cfg.account(login).cloned().with_context(|| format!("akun {login} tidak ada — ghm accounts"))?;
    let (repo, here) = match repo {
        Some(r) => (ghm::resolve::parse_repo(r).with_context(|| format!("{r} bukan owner/repo"))?, false),
        None => (cwd_repo()?, true),
    };
    cfg.bind_repo(&repo.to_string(), &a.login);
    cfg.save(&config_path())?;
    if here {
        fix_repo(&std::env::current_dir()?, &a)?;
    }
    println!("{repo} → {} ({})", a.login, a.email);
    Ok(())
}

pub fn bind_org(org: &str, login: &str) -> anyhow::Result<()> {
    let mut cfg = load()?;
    let a = cfg.account(login).cloned().with_context(|| format!("akun {login} tidak ada — ghm accounts"))?;
    cfg.bind_org(org, &a.login);
    cfg.save(&config_path())?;
    println!("Organisasi {org} → {}. Jalankan `ghm fix` di tiap repo organisasi ini.", a.login);
    Ok(())
}

pub fn fix() -> anyhow::Result<()> {
    let cfg = load()?;
    let repo = cwd_repo()?;
    let (login, _) = resolve(&cfg, &repo).with_context(|| format!("tidak tahu akun untuk {repo} — ghm bind <akun>"))?;
    let a = cfg.account(&login).with_context(|| format!("akun {login} tidak ada"))?;
    fix_repo(&std::env::current_dir()?, a)?;
    println!("{repo}: commit memakai {} <{}>", a.name, a.email);
    Ok(())
}

pub fn gh(as_login: Option<&str>, args: &[String]) -> anyhow::Result<std::process::ExitCode> {
    use ghm::activity::{Event, append};
    let cfg = load()?;
    let origin = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let repo = origin.as_deref().and_then(ghm::resolve::parse_repo).map(|r| r.to_string());
    let op = format!("gh {}", args.first().map(String::as_str).unwrap_or(""));
    let log = |account: Option<&str>, result: &str| {
        let e = Event {
            ts: chrono::Local::now(),
            repo: repo.clone(),
            account: account.map(String::from),
            reason: Some(if as_login.is_some() { "as" } else { "owner" }.into()),
            op: op.trim().to_string(),
            result: result.into(),
        };
        if let Err(err) = append(&ghm::config::log_path(), &e) {
            eprintln!("ghm: peringatan — riwayat gagal ditulis: {err}");
        }
    };
    let login = match ghm::ghwrap::pick_account(&cfg, as_login, origin.as_deref()) {
        Ok(l) => l,
        Err(m) => {
            log(None, "unknown_account");
            eprintln!("{m}");
            return Ok(std::process::ExitCode::FAILURE);
        }
    };
    let tok = match GhCli.token(&login) {
        Ok(t) => t,
        Err(e) => {
            log(Some(&login), "no_token");
            eprintln!("{e}");
            return Ok(std::process::ExitCode::FAILURE);
        }
    };
    log(Some(&login), "given");
    let st = Command::new(ghm::tokens::gh_bin()).args(args).env("GH_TOKEN", tok).status().context("gh tidak bisa dijalankan")?;
    Ok(std::process::ExitCode::from(st.code().unwrap_or(1).clamp(0, 255) as u8))
}

pub fn doctor() -> anyhow::Result<std::process::ExitCode> {
    use ghm::doctor::{UreqApi, check_accounts, check_git_global, check_repo, render, scan_repos};
    let cfg = load()?;
    let accounts = check_accounts(&cfg, &GhCli, &UreqApi);
    let git = check_git_global(&RealGit);
    let paths = scan_repos(&cfg.scan_roots, 3);
    let repos: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = paths.iter().map(|p| s.spawn(|| check_repo(&cfg, p, &GhCli, &UreqApi))).collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let (text, ok) = render(&accounts, &git, &repos);
    print!("{text}");
    Ok(if ok { std::process::ExitCode::SUCCESS } else { std::process::ExitCode::FAILURE })
}
