use super::{App, Pending, RED};
use eframe::egui;
use ghm::config::{Config, expand_tilde};
use ghm::remote::RemoteRepo;
use std::path::PathBuf;

pub struct CloneDialog {
    account: Option<String>,
    repos: Vec<RemoteRepo>,
    list_job: Pending<Result<Vec<RemoteRepo>, String>>,
    filter: String,
    picked: Option<RemoteRepo>,
    dest: String,
    clone_job: Pending<Result<PathBuf, String>>,
    error: String,
}

impl CloneDialog {
    pub fn new(cfg: &Config) -> Self {
        let mut d = CloneDialog {
            account: None,
            repos: Vec::new(),
            list_job: Pending::idle(),
            filter: String::new(),
            picked: None,
            dest: String::new(),
            clone_job: Pending::idle(),
            error: String::new(),
        };
        if let Some(a) = cfg.accounts.first() {
            d.load(a.login.clone());
        }
        d
    }

    fn load(&mut self, login: String) {
        self.account = Some(login.clone());
        self.repos.clear();
        self.picked = None;
        self.list_job = Pending::start(move || {
            use ghm::tokens::TokenSource;
            let tok = ghm::tokens::GhCli.token(&login).map_err(|e| e.to_string())?;
            ghm::remote::list_repos(&ghm::doctor::UreqApi, &tok).map_err(|e| e.to_string())
        });
    }
}

fn default_root(cfg: &Config) -> String {
    cfg.scan_roots.first().cloned().unwrap_or_else(|| "~/Development".into())
}

/// Returns false when the dialog should close.
pub fn show(app: &mut App, ctx: &egui::Context) -> bool {
    let Some(d) = app.clone_dialog.as_mut() else { return false };
    let mut open = true;
    let mut done: Option<PathBuf> = None;
    if let Some(r) = d.list_job.poll() {
        match r {
            Ok(v) => d.repos = v,
            Err(e) => d.error = e,
        }
    }
    if let Some(r) = d.clone_job.poll() {
        match r {
            Ok(p) => done = Some(p),
            Err(e) => d.error = e,
        }
    }
    let root = default_root(&app.cfg);
    let logins: Vec<String> = app.cfg.accounts.iter().map(|a| a.login.clone()).collect();
    egui::Window::new("Clone repo").open(&mut open).default_size([560.0, 480.0]).show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label("Akun:");
            let mut choice = d.account.clone();
            egui::ComboBox::from_id_salt("clone_acct")
                .selected_text(choice.clone().unwrap_or_else(|| "pilih akun".into()))
                .show_ui(ui, |ui| {
                    for l in &logins {
                        ui.selectable_value(&mut choice, Some(l.clone()), l);
                    }
                });
            if choice != d.account {
                if let Some(l) = choice {
                    d.load(l);
                }
            }
            ui.add(egui::TextEdit::singleline(&mut d.filter).hint_text("cari repo").desired_width(200.0));
        });
        ui.separator();
        if d.list_job.busy() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("mengambil daftar repo…");
            });
        }
        let f = d.filter.to_lowercase();
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for r in d.repos.iter().filter(|r| f.is_empty() || r.full_name.to_lowercase().contains(&f)) {
                let label = format!("{}{}", r.full_name, if r.private { "  🔒" } else { "" });
                let sel = d.picked.as_ref().is_some_and(|p| p.full_name == r.full_name);
                if ui.selectable_label(sel, label).on_hover_text(&r.description).clicked() {
                    let name = r.full_name.rsplit('/').next().unwrap_or(&r.full_name);
                    d.dest = format!("{}/{name}", root.trim_end_matches('/'));
                    d.picked = Some(r.clone());
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Simpan di:");
            ui.add(egui::TextEdit::singleline(&mut d.dest).desired_width(380.0));
        });
        let dest = expand_tilde(d.dest.trim());
        let exists = !d.dest.trim().is_empty() && dest.exists();
        if exists {
            ui.colored_label(RED, "Folder ini sudah ada — pilih nama lain.");
        }
        if !d.error.is_empty() {
            ui.colored_label(RED, &d.error);
        }
        ui.horizontal(|ui| {
            let can = d.picked.is_some() && !exists && !d.dest.trim().is_empty() && !d.clone_job.busy();
            if ui.add_enabled(can, egui::Button::new("Clone")).clicked() {
                let url = d.picked.as_ref().unwrap().clone_url.clone();
                let dest = dest.clone();
                d.error.clear();
                d.clone_job = Pending::start(move || ghm::gitops::clone(&url, &dest).map(|_| dest).map_err(|e| format!("{e:#}")));
            }
            if d.clone_job.busy() {
                ui.spinner();
                ui.label("meng-clone…");
            }
        });
    });
    if let Some(p) = done {
        app.message = format!("Repo di-clone ke {}", p.display());
        if !app.cfg.scan_roots.iter().any(|r| p.starts_with(expand_tilde(r))) {
            app.message += " (di luar folder yang dipindai, jadi tidak muncul di daftar)";
        }
        app.refresh_repos();
        return false;
    }
    open
}
