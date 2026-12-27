use super::{App, Pending, RED};
use eframe::egui;
use ghm::config::expand_tilde;
use ghm::publish::{PublishRequest, valid_name};

pub struct PublishDialog {
    dir: String,
    account: Option<String>,
    name: String,
    /// README heading, e.g. "RilsHub"
    title: String,
    description: String,
    private: bool,
    readme: String,
    /// one feature per line, goes into the README's Fitur section
    features: String,
    /// folder already has a README.md
    has_readme: bool,
    replace_readme: bool,
    job: Pending<Result<String, String>>,
    error: String,
}

impl PublishDialog {
    pub fn new(app: &App, dir: Option<&std::path::Path>) -> Self {
        let mut d = PublishDialog {
            dir: dir.map(|p| p.display().to_string()).unwrap_or_default(),
            account: app.cfg.accounts.first().map(|a| a.login.clone()),
            name: String::new(),
            title: String::new(),
            description: String::new(),
            private: true,
            readme: String::new(),
            features: String::new(),
            has_readme: false,
            replace_readme: false,
            job: Pending::idle(),
            error: String::new(),
        };
        d.rescan();
        d
    }

    /// Read the folder's manifests: fills name/description and a fresh README.
    fn rescan(&mut self) {
        let dir = expand_tilde(self.dir.trim());
        if self.dir.trim().is_empty() || !dir.is_dir() {
            return;
        }
        let info = ghm::readme::detect(&dir);
        self.title = info.title.clone();
        self.name = info.name.chars().map(|c| if valid_name(&c.to_string()) { c } else { '-' }).collect();
        self.description = info.description.clone();
        self.has_readme = dir.join("README.md").exists();
        self.regenerate();
    }

    fn regenerate(&mut self) {
        let dir = expand_tilde(self.dir.trim());
        let mut info = ghm::readme::detect(&dir);
        info.name = self.name.clone();
        info.private = self.private;
        info.title = if self.title.trim().is_empty() { self.name.clone() } else { self.title.trim().to_string() };
        info.description = self.description.clone();
        info.features = self.features.lines().map(|l| l.trim().trim_start_matches(['-', '*']).trim().to_string()).filter(|l| !l.is_empty()).collect();
        let owner = self.account.clone().unwrap_or_default();
        self.readme = ghm::readme::generate(&info, &format!("{owner}/{}", self.name));
    }
}

/// Returns false when the dialog should close.
pub fn show(app: &mut App, ctx: &egui::Context) -> bool {
    let Some(d) = app.publish_dialog.as_mut() else { return false };
    let mut open = true;
    let mut done = None;
    if let Some(r) = d.job.poll() {
        match r {
            Ok(url) => done = Some(url),
            Err(e) => d.error = e,
        }
    }
    let logins: Vec<String> = app.cfg.accounts.iter().map(|a| a.login.clone()).collect();
    egui::Window::new("Publish ke GitHub").open(&mut open).default_size([620.0, 600.0]).show(ctx, |ui| {
        let busy = d.job.busy();
        egui::Grid::new("pub_form").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label("Folder proyek:");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut d.dir).desired_width(360.0).hint_text("~/Development/proyek"));
                if ui.button("Baca folder").clicked() {
                    d.rescan();
                }
            });
            ui.end_row();
            ui.label("Simpan di akun:");
            let before = d.account.clone();
            egui::ComboBox::from_id_salt("pub_acct")
                .selected_text(d.account.clone().unwrap_or_else(|| "pilih akun".into()))
                .show_ui(ui, |ui| {
                    for l in &logins {
                        ui.selectable_value(&mut d.account, Some(l.clone()), l);
                    }
                });
            if d.account != before {
                d.regenerate();
            }
            ui.end_row();
            ui.label("Nama repo:");
            ui.text_edit_singleline(&mut d.name);
            ui.end_row();
            ui.label("Deskripsi:");
            ui.add(egui::TextEdit::singleline(&mut d.description).desired_width(360.0));
            ui.end_row();
            ui.label("Judul README:");
            ui.add(egui::TextEdit::singleline(&mut d.title).desired_width(360.0));
            ui.end_row();
            ui.label("Fitur:");
            ui.add(egui::TextEdit::multiline(&mut d.features).desired_rows(3).desired_width(360.0).hint_text("satu fitur per baris — masuk ke bagian Fitur"));
            ui.end_row();
            ui.label("Visibilitas:");
            let was = d.private;
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.private, true, "🔒 Private");
                ui.radio_value(&mut d.private, false, "Public");
            });
            if d.private != was {
                d.regenerate();
            }
            ui.end_row();
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("README");
            if d.has_readme {
                ui.checkbox(&mut d.replace_readme, "ganti README.md yang sudah ada dengan hasil generator");
            }
            if ui.button("Buat ulang").on_hover_text("isi ulang dari nama, deskripsi dan isi folder").clicked() {
                d.regenerate();
            }
        });
        if d.has_readme && !d.replace_readme {
            ui.label("README.md yang sudah ada dipakai apa adanya.");
        } else {
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut d.readme).code_editor().desired_width(f32::INFINITY));
            });
        }
        ui.separator();
        let dir = expand_tilde(d.dir.trim());
        let name_ok = valid_name(d.name.trim());
        if !d.dir.trim().is_empty() && !dir.is_dir() {
            ui.colored_label(RED, "Folder tidak ditemukan.");
        }
        if !d.name.is_empty() && !name_ok {
            ui.colored_label(RED, "Nama repo hanya boleh huruf, angka, -, _ atau .");
        }
        if !d.error.is_empty() {
            ui.colored_label(RED, &d.error);
        }
        ui.horizontal(|ui| {
            let can = !busy && dir.is_dir() && name_ok && d.account.is_some();
            let vis = if d.private { "private" } else { "public" };
            let label = format!("Buat repo {vis} di {} lalu push", d.account.clone().unwrap_or_default());
            if ui.add_enabled(can, egui::Button::new(label)).clicked() {
                d.error.clear();
                let login = d.account.clone().unwrap();
                let acct = app.cfg.account(&login).cloned();
                let req = PublishRequest {
                    name: d.name.trim().to_string(),
                    description: d.description.trim().to_string(),
                    private: d.private,
                    readme: (!d.has_readme || d.replace_readme).then(|| d.readme.clone()),
                };
                d.job = Pending::start(move || {
                    use ghm::tokens::TokenSource;
                    let acct = acct.ok_or_else(|| format!("akun {login} tidak ada di konfigurasi"))?;
                    let tok = ghm::tokens::GhCli.token(&acct.login).map_err(|e| e.to_string())?;
                    ghm::publish::publish(&ghm::doctor::UreqApi, &tok, &acct, &dir, &req).map_err(|e| format!("{e:#}"))
                });
            }
            if busy {
                ui.spinner();
                ui.label("membuat repo dan push…");
            }
        });
    });
    if let Some(url) = done {
        app.message = format!("Repo dibuat dan di-push: {url}");
        app.refresh_repos();
        return false;
    }
    open
}
