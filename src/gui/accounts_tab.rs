use super::{App, GREEN, RED, run_in_terminal};
use eframe::egui;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.heading("Akun");
        if ui.button("Tambah akun").clicked() {
            app.message = match run_in_terminal("login") {
                Ok(()) => "Lanjutkan login di jendela Terminal, lalu klik Periksa ulang.".into(),
                Err(e) => format!("Gagal membuka Terminal: {e}"),
            };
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
    ui.separator();

    if app.cfg.accounts.is_empty() {
        ui.label("Belum ada akun. Jalankan `ghm setup` di Terminal.");
        return;
    }
    let accounts = app.cfg.accounts.clone();
    egui::Grid::new("accounts").striped(true).num_columns(4).spacing([16.0, 6.0]).show(ui, |ui| {
        for a in &accounts {
            let check = app.account_checks.iter().find(|c| c.label == a.login);
            match check {
                Some(c) => ui.colored_label(if c.ok { GREEN } else { RED }, if c.ok { "✓" } else { "✗" }),
                None => ui.label("…"),
            };
            ui.strong(&a.login);
            ui.label(check.map(|c| c.detail.clone()).unwrap_or_else(|| a.email.clone()));
            if ui.button("Hapus").clicked() {
                app.message = match run_in_terminal(&format!("logout '{}'", a.login)) {
                    Ok(()) => format!("Konfirmasi penghapusan {} di Terminal.", a.login),
                    Err(e) => format!("Gagal membuka Terminal: {e}"),
                };
            }
            ui.end_row();
        }
    });
}
