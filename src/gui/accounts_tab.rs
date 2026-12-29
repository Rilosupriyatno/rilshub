use super::{App, GREEN, Pending, RED, card, primary};
use eframe::egui;
use ghm::config::{Account, config_dir, config_path};
use ghm::login::{DEVICE_URL, GhUser, fetch_user, new_logins, parse_device_code};
use std::io::BufRead;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

/// In-window login: gh's device flow runs in the background, the code is shown here.
pub enum LoginFlow {
    Idle,
    Waiting {
        /// Some(login) when only granting a scope to an existing account
        refresh: Option<String>,
        code: Arc<Mutex<Option<String>>>,
        pid: Arc<Mutex<Option<u32>>>,
        result: Pending<Result<Vec<GhUser>, String>>,
    },
    AskEmail { users: Vec<GhUser>, emails: Vec<String> },
}

fn start_login() -> LoginFlow {
    let args = ["auth", "login", "--hostname", "github.com", "--git-protocol", "https", "--web", "--skip-ssh-key", "--scopes", "workflow"];
    start_gh_flow(args.iter().map(|s| s.to_string()).collect(), None)
}

/// Grant `scope` to an account that is already logged in (same in-window code flow as login).
pub fn start_refresh(login: &str, scope: &str) -> LoginFlow {
    // `gh auth refresh` only touches the active account; logging the same account in again
    // with the scope replaces just its token and leaves the other accounts alone
    let args = ["auth", "login", "--hostname", "github.com", "--git-protocol", "https", "--web", "--skip-ssh-key", "--scopes", scope];
    start_gh_flow(args.iter().map(|s| s.to_string()).collect(), Some(login.to_string()))
}

fn start_gh_flow(args: Vec<String>, refresh: Option<String>) -> LoginFlow {
    let code = Arc::new(Mutex::new(None));
    let pid = Arc::new(Mutex::new(None));
    let (c2, p2) = (code.clone(), pid.clone());
    let is_refresh = refresh.is_some();
    let result = Pending::start(move || -> Result<Vec<GhUser>, String> {
        // compare against gh, not the ghm config: an account can be in the config but not yet in gh
        let known = ghm::setup::gh_accounts();
        let mut child = Command::new(ghm::tokens::gh_bin())
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("gh tidak bisa dijalankan: {e}"))?;
        *p2.lock().unwrap() = Some(child.id());
        let mut last = String::new();
        for line in std::io::BufReader::new(child.stderr.take().unwrap()).lines().map_while(Result::ok) {
            if let Some(c) = parse_device_code(&line) {
                *c2.lock().unwrap() = Some(c);
            }
            if !line.trim().is_empty() {
                last = line;
            }
        }
        let st = child.wait().map_err(|e| e.to_string())?;
        *p2.lock().unwrap() = None;
        if !st.success() {
            return Err(format!("login gagal atau dibatalkan: {last}"));
        }
        if is_refresh {
            return Ok(Vec::new());
        }
        let fresh = new_logins(&ghm::setup::gh_accounts(), &known);
        if fresh.is_empty() {
            return Err("akun ini sudah login sebelumnya — di browser, login dulu sebagai akun yang lain".into());
        }
        fresh.iter().map(|l| fetch_user(l).map_err(|e| e.to_string())).collect()
    });
    LoginFlow::Waiting { refresh, code, pid, result }
}

fn save_accounts(app: &mut App, users: &[GhUser], emails: &[String]) -> String {
    app.reload_config();
    for (u, e) in users.iter().zip(emails) {
        let acct = Account { login: u.login.clone(), name: u.name.clone(), email: e.trim().to_string() };
        match app.cfg.accounts.iter_mut().find(|a| a.login.eq_ignore_ascii_case(&u.login)) {
            Some(existing) => *existing = acct,
            None => app.cfg.accounts.push(acct),
        }
    }
    if let Err(e) = app.cfg.save(&config_path()) {
        return format!("Gagal menyimpan: {e}");
    }
    match restore_git_setup(app) {
        Ok(()) => format!("Akun {} ditambahkan.", users.iter().map(|u| u.login.as_str()).collect::<Vec<_>>().join(", ")),
        Err(e) => format!("Akun disimpan, tapi pengaturan git gagal: {e}"),
    }
}

/// gh login may have changed git's helper; put ghm back and (re)write identity rules.
fn restore_git_setup(app: &App) -> anyhow::Result<()> {
    let exe = std::env::current_exe().and_then(|p| p.canonicalize())?;
    ghm::setup::setup(&app.cfg, &ghm::setup::RealGit, &exe, &config_dir())
}

pub fn login_panel(app: &mut App, ui: &mut egui::Ui) {
    let mut next = None;
    match &mut app.login {
        LoginFlow::Idle => {}
        LoginFlow::Waiting { refresh, code, pid, result } => {
            if let Some(r) = result.poll() {
                next = Some(match r {
                    Ok(_) if refresh.is_some() => {
                        let login = refresh.clone().unwrap_or_default();
                        app.message = match restore_git_setup(app) {
                            Ok(()) => format!("Izin diberikan untuk {login}. Silakan ulangi Push."),
                            Err(e) => format!("Izin diberikan, tapi pengaturan git gagal: {e}"),
                        };
                        app.refresh_accounts();
                        LoginFlow::Idle
                    }
                    Ok(users) => {
                        let emails = users
                            .iter()
                            .map(|u| app.cfg.account(&u.login).map(|a| a.email.clone()).unwrap_or_else(|| u.noreply_email()))
                            .collect();
                        LoginFlow::AskEmail { users, emails }
                    }
                    Err(e) => {
                        app.message = e;
                        LoginFlow::Idle
                    }
                });
            } else {
                ui.group(|ui| {
                    match refresh {
                        Some(l) => ui.strong(format!("Beri izin tambahan untuk {l}")),
                        None => ui.strong("Tambah akun GitHub"),
                    };
                    match code.lock().unwrap().clone() {
                        None => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("menyiapkan kode login…");
                            });
                        }
                        Some(c) => {
                            ui.label(match refresh {
                                Some(l) => format!("1. Pastikan di browser kamu sedang login sebagai {l}."),
                                None => "1. Pastikan di browser kamu sedang login sebagai akun yang ingin ditambahkan.".into(),
                            });
                            ui.label("2. Masukkan kode ini di halaman GitHub:");
                            ui.label(egui::RichText::new(&c).size(32.0).monospace().strong());
                            ui.horizontal(|ui| {
                                if ui.button("Salin & buka GitHub").clicked() {
                                    ui.ctx().copy_text(c.clone());
                                    let _ = ghm::pulls::open_url(DEVICE_URL);
                                }
                                ui.spinner();
                                ui.label("menunggu persetujuan di browser…");
                            });
                        }
                    }
                    if ui.button("Batal").clicked() {
                        if let Some(p) = *pid.lock().unwrap() {
                            let _ = if cfg!(windows) {
                                Command::new("taskkill").args(["/PID", &p.to_string(), "/T", "/F"]).status()
                            } else {
                                Command::new("kill").arg(p.to_string()).status()
                            };
                        }
                    }
                });
            }
        }
        LoginFlow::AskEmail { users, emails } => {
            let mut save = false;
            let mut cancel = false;
            ui.group(|ui| {
                ui.strong("Email commit untuk akun baru");
                for (u, e) in users.iter().zip(emails.iter_mut()) {
                    ui.horizontal(|ui| {
                        ui.label(format!("{} ({})", u.login, u.name));
                        ui.add(egui::TextEdit::singleline(e).desired_width(320.0));
                    });
                }
                ui.small("Default: email noreply GitHub. Ganti dengan email asli akun itu kalau mau.");
                ui.horizontal(|ui| {
                    let valid = emails.iter().all(|e| e.contains('@'));
                    save = ui.add_enabled(valid, egui::Button::new("Simpan akun")).clicked();
                    cancel = ui.button("Batal").clicked();
                });
            });
            if save {
                let (u, e) = (users.clone(), emails.clone());
                app.message = save_accounts(app, &u, &e);
                app.refresh_accounts();
                app.refresh_repos();
                next = Some(LoginFlow::Idle);
            } else if cancel {
                app.message = "Akun sudah login di gh tapi belum ditambahkan ke ghm.".into();
                next = Some(LoginFlow::Idle);
            }
        }
    }
    if let Some(n) = next {
        app.login = n;
    }
}

fn remove(app: &mut App, login: &str) -> String {
    app.reload_config();
    if let Err(e) = ghm::setup::gh_logout(login) {
        return format!("Gagal: {e}");
    }
    match ghm::setup::remove_account(&mut app.cfg, &ghm::setup::RealGit, &config_dir(), login) {
        Ok(a) => match app.cfg.save(&config_path()) {
            Ok(()) => format!("Akun {} dihapus.", a.login),
            Err(e) => format!("Gagal menyimpan: {e}"),
        },
        Err(e) => format!("Gagal: {e}"),
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        let idle = matches!(app.login, LoginFlow::Idle);
        let add = if app.cfg.accounts.is_empty() { primary("Tambah akun GitHub") } else { egui::Button::new("Tambah akun") };
        if ui.add_enabled(idle, add).clicked() {
            app.reload_config();
            app.login = start_login();
        }
        let busy = app.accounts_job.busy();
        if ui.add_enabled(!busy, egui::Button::new("Periksa ulang")).clicked() {
            app.reload_config();
            app.refresh_accounts();
        }
        if busy {
            ui.spinner();
        }
    });
    ui.add_space(8.0);
    login_panel(app, ui);

    if app.cfg.accounts.is_empty() {
        ui.label("Belum ada akun yang terhubung.");
        ui.weak("Tambahkan setiap akun GitHub yang kamu pakai. RilsHub lalu memilih akun yang tepat untuk tiap repo.");
        return;
    }
    let accounts = app.cfg.accounts.clone();
    card(ui, &format!("Akun terhubung ({})", accounts.len()), |ui| egui::Grid::new("accounts").striped(true).num_columns(4).spacing([16.0, 6.0]).min_row_height(30.0).show(ui, |ui| {
        for a in &accounts {
            let check = app.account_checks.iter().find(|c| c.label == a.login);
            match check {
                Some(c) => ui.colored_label(if c.ok { GREEN } else { RED }, if c.ok { "✓" } else { "✗" }),
                None => ui.label("…"),
            };
            ui.strong(&a.login);
            ui.weak(check.map(|c| c.detail.clone()).unwrap_or_else(|| a.email.clone()));
            if app.confirm_remove.as_deref() == Some(a.login.as_str()) {
                ui.horizontal(|ui| {
                    ui.colored_label(RED, "Yakin? Token login akun ini dicabut.");
                    if ui.button("Ya, hapus").clicked() {
                        app.message = remove(app, &a.login);
                        app.confirm_remove = None;
                        app.refresh_accounts();
                        app.refresh_repos();
                    }
                    if ui.button("Batal").clicked() {
                        app.confirm_remove = None;
                    }
                });
            } else if ui.button("Hapus").clicked() {
                app.confirm_remove = Some(a.login.clone());
            }
            ui.end_row();
        }
    }));
}
