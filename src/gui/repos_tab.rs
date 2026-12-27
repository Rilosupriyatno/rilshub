use super::{App, GREEN, Pending, RED};
use eframe::egui;
use ghm::config::config_path;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.heading("Repo");
        let busy = app.repos_job.busy();
        if ui.add_enabled(!busy, egui::Button::new("Periksa ulang")).clicked() {
            app.reload_config();
            app.refresh_repos();
        }
        if busy {
            ui.spinner();
            ui.label("memeriksa…");
        }
    });
    ui.separator();

    egui::SidePanel::left("repo_list").resizable(true).default_width(260.0).show_inside(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            for i in 0..app.repos.len() {
                let r = &app.repos[i];
                let name = r.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let (mark, color) = if r.ok() { ("✓", GREEN) } else { ("✗", RED) };
                let text = egui::RichText::new(format!("{mark} {name}")).color(color);
                if ui.selectable_label(app.selected == Some(i), text).clicked() {
                    select(app, i);
                }
            }
        });
    });

    let Some(i) = app.selected else {
        ui.label("Pilih repo di kiri untuk melihat detail dan riwayat commit.");
        return;
    };
    let r = app.repos[i].clone();
    ui.strong(r.repo.as_ref().map(|x| x.to_string()).unwrap_or_else(|| r.path.display().to_string()));
    ui.label(r.path.display().to_string());
    for c in &r.checks {
        let color = if c.ok { GREEN } else { RED };
        ui.colored_label(color, format!("{} {}: {}", if c.ok { "✓" } else { "✗" }, c.label, c.detail));
    }

    ui.horizontal(|ui| {
        if let Some(login) = &r.account {
            if ui.button("Perbaiki identitas").clicked() {
                app.message = match app.cfg.account(login) {
                    Some(a) => match ghm::identity::fix_repo(&r.path, a) {
                        Ok(()) => format!("Identitas commit diatur ke {}", a.email),
                        Err(e) => format!("Gagal: {e}"),
                    },
                    None => format!("Akun {login} tidak ada"),
                };
                app.refresh_repos();
            }
        }
        if let Some(repo) = &r.repo {
            let logins: Vec<String> = app.cfg.accounts.iter().map(|a| a.login.clone()).collect();
            egui::ComboBox::from_id_salt("bind")
                .selected_text(app.bind_choice.clone().unwrap_or_else(|| "pilih akun".into()))
                .show_ui(ui, |ui| {
                    for l in logins {
                        ui.selectable_value(&mut app.bind_choice, Some(l.clone()), l);
                    }
                });
            if ui.add_enabled(app.bind_choice.is_some(), egui::Button::new("Ikat ke akun")).clicked() {
                let login = app.bind_choice.clone().unwrap();
                app.message = bind(app, &repo.to_string(), &login, &r.path);
                app.refresh_repos();
            }
        }
    });

    ui.separator();
    ui.strong("Riwayat commit (100 terakhir)");
    if app.commits_job.busy() {
        ui.spinner();
        return;
    }
    egui::ScrollArea::vertical().id_salt("commits").auto_shrink(false).show(ui, |ui| {
        egui::Grid::new("commits").striped(true).num_columns(4).spacing([12.0, 4.0]).show(ui, |ui| {
            for c in &app.commits {
                let color = if c.matches { ui.visuals().text_color() } else { RED };
                ui.colored_label(color, if c.matches { "✓" } else { "✗" });
                ui.colored_label(color, &c.date);
                ui.colored_label(color, &c.subject);
                ui.colored_label(color, &c.email);
                ui.end_row();
            }
        });
    });
}

fn select(app: &mut App, i: usize) {
    app.selected = Some(i);
    app.commits.clear();
    let r = &app.repos[i];
    let expected = r
        .account
        .as_deref()
        .and_then(|l| app.cfg.account(l))
        .map(|a| a.email.clone())
        .unwrap_or_default();
    let path = r.path.clone();
    app.commits_job = Pending::start(move || ghm::doctor::commits(&path, &expected, 100));
}

fn bind(app: &mut App, repo: &str, login: &str, path: &std::path::Path) -> String {
    app.reload_config();
    let Some(acct) = app.cfg.account(login).cloned() else { return format!("Akun {login} tidak ada") };
    app.cfg.repo_bindings.insert(repo.to_string(), acct.login.clone());
    if let Err(e) = app.cfg.save(&config_path()) {
        return format!("Gagal menyimpan: {e}");
    }
    match ghm::identity::fix_repo(path, &acct) {
        Ok(()) => format!("{repo} diikat ke {}", acct.login),
        Err(e) => format!("Diikat, tapi identitas gagal diatur: {e}"),
    }
}
