use super::{App, GREEN, RED};
use eframe::egui;

fn result_label(r: &str) -> (&'static str, egui::Color32) {
    match r {
        "given" => ("✓ diberikan", GREEN),
        "accepted" => ("✓ berhasil", GREEN),
        "rejected" => ("✗ ditolak GitHub", RED),
        "unknown_account" => ("✗ akun tidak diketahui", RED),
        "no_token" => ("✗ akun belum login di gh", RED),
        _ => ("?", RED),
    }
}

fn filter_combo(ui: &mut egui::Ui, id: &str, label: &str, sel: &mut Option<String>, items: Vec<String>) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(sel.clone().unwrap_or_else(|| format!("Semua {label}")))
        .show_ui(ui, |ui| {
            ui.selectable_value(sel, None, format!("Semua {label}"));
            for i in items {
                ui.selectable_value(sel, Some(i.clone()), i);
            }
        });
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let mut accounts: Vec<String> = app.events.iter().filter_map(|e| e.account.clone()).collect();
    accounts.sort();
    accounts.dedup();
    let mut repos: Vec<String> = app.events.iter().filter_map(|e| e.repo.clone()).collect();
    repos.sort();
    repos.dedup();

    ui.horizontal(|ui| {
        ui.label("Tampilkan:");
        filter_combo(ui, "f_acct", "akun", &mut app.filter_account, accounts);
        filter_combo(ui, "f_repo", "repo", &mut app.filter_repo, repos);
    });
    ui.add_space(4.0);

    let rows: Vec<_> = app
        .events
        .iter()
        .filter(|e| app.filter_account.as_ref().is_none_or(|a| e.account.as_ref() == Some(a)))
        .filter(|e| app.filter_repo.as_ref().is_none_or(|r| e.repo.as_ref() == Some(r)))
        .collect();
    if rows.is_empty() {
        ui.label("Belum ada aktivitas.");
        ui.weak("Setiap kali git atau `ghm gh` menghubungi GitHub, catatannya muncul di sini.");
        return;
    }
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        egui::Grid::new("activity").striped(true).num_columns(5).spacing([16.0, 4.0]).show(ui, |ui| {
            for h in ["Waktu", "Operasi", "Repo", "Akun", "Hasil"] {
                ui.strong(h);
            }
            ui.end_row();
            for e in rows {
                let (text, color) = result_label(&e.result);
                ui.label(e.ts.format("%d %b %H:%M:%S").to_string());
                ui.label(&e.op);
                ui.label(e.repo.as_deref().unwrap_or("—"));
                ui.label(e.account.as_deref().unwrap_or("—"));
                ui.colored_label(color, text);
                ui.end_row();
            }
        });
    });
}
