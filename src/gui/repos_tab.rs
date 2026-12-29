use super::{App, GREEN, Pending, RED, card, primary};
use eframe::egui;
use ghm::config::config_path;
use ghm::gitops::{self, Branch, FileChange, MergeOutcome};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Live state of the selected repo; every git call runs on a worker thread.
pub struct RepoView {
    pub path: PathBuf,
    /// a scope GitHub said the account lacks on the last operation (e.g. workflow)
    pub needs_scope: Option<&'static str>,
    pub branches: Vec<Branch>,
    pub changes: Vec<FileChange>,
    pub checked: BTreeSet<String>,
    pub selected_file: Option<(String, bool)>,
    pub diff: String,
    pub commit_msg: String,
    pub new_branch: String,
    pub history_rev: String,
    pub conflicts: Vec<String>,
    pub pr_form: bool,
    pub pr_title: String,
    pub pr_body: String,
    snapshot: Pending<(Vec<Branch>, Vec<FileChange>)>,
    diff_job: Pending<String>,
    op: Pending<Result<String, String>>,
    op_name: String,
}

impl RepoView {
    fn new(path: PathBuf) -> Self {
        let mut v = RepoView {
            path,
            needs_scope: None,
            branches: Vec::new(),
            changes: Vec::new(),
            checked: BTreeSet::new(),
            selected_file: None,
            diff: String::new(),
            commit_msg: String::new(),
            new_branch: String::new(),
            history_rev: "HEAD".into(),
            conflicts: Vec::new(),
            pr_form: false,
            pr_title: String::new(),
            pr_body: String::new(),
            snapshot: Pending::idle(),
            diff_job: Pending::idle(),
            op: Pending::idle(),
            op_name: String::new(),
        };
        v.reload();
        v
    }

    fn reload(&mut self) {
        let p = self.path.clone();
        self.snapshot = Pending::start(move || {
            (gitops::branches(&p).unwrap_or_default(), gitops::status(&p).unwrap_or_default())
        });
    }

    fn busy(&self) -> bool {
        self.op.busy()
    }

    /// Run a git operation off the UI thread; result lands in the status message.
    fn run(&mut self, name: &str, f: impl FnOnce(&Path) -> anyhow::Result<String> + Send + 'static) {
        let p = self.path.clone();
        self.op_name = name.to_string();
        self.op = Pending::start(move || f(&p).map_err(|e| format!("{e:#}")));
    }

    fn show_diff(&mut self, file: String, staged: bool) {
        let p = self.path.clone();
        self.selected_file = Some((file.clone(), staged));
        self.diff_job = Pending::start(move || gitops::diff(&p, &file, staged).unwrap_or_else(|e| e.to_string()));
    }
}

pub fn poll(app: &mut App) {
    let mut reload_history = false;
    if let Some(v) = app.view.as_mut() {
        if let Some((b, c)) = v.snapshot.poll() {
            let paths: BTreeSet<String> = c.iter().map(|f| f.path.clone()).collect();
            let seen: BTreeSet<String> = v.changes.iter().map(|f| f.path.clone()).collect();
            v.checked.retain(|p| paths.contains(p));
            // newly appearing files start checked, like GitHub Desktop
            v.checked.extend(paths.difference(&seen).cloned());
            v.conflicts = c.iter().filter(|f| f.conflicted()).map(|f| f.path.clone()).collect();
            v.branches = b;
            v.changes = c;
        }
        if let Some(d) = v.diff_job.poll() {
            v.diff = d;
        }
        if let Some(r) = v.op.poll() {
            v.needs_scope = r.as_ref().err().and_then(|e| ghm::login::missing_scope(e));
            app.message = match r {
                Ok(m) => m,
                Err(e) => format!("{} gagal: {e}", v.op_name),
            };
            v.reload();
            reload_history = true;
        }
    }
    if reload_history {
        load_history(app);
    }
}

fn load_history(app: &mut App) {
    let Some(v) = &app.view else { return };
    let email = expected_email(&app.cfg, &app.repos, &v.path);
    let (p, rev) = (v.path.clone(), v.history_rev.clone());
    app.commits_job = Pending::start(move || ghm::doctor::commits_at(&p, &rev, &email, 100));
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        let busy = app.repos_job.busy();
        if ui.add_enabled(!busy, egui::Button::new("Periksa ulang")).clicked() {
            app.reload_config();
            app.refresh_repos();
        }
        if ui.button("Clone…").clicked() {
            app.clone_dialog = Some(super::clone_dialog::CloneDialog::new(&app.cfg));
        }
        if ui.button("Publish folder…").on_hover_text("jadikan folder mana pun repo GitHub baru").clicked() {
            app.publish_dialog = Some(super::publish_dialog::PublishDialog::new(app, None));
        }
        if busy {
            ui.spinner();
            ui.label("memeriksa…");
        }
    });
    ui.separator();

    egui::SidePanel::left("repo_list").resizable(true).min_width(200.0).default_width(240.0).show_inside(ui, |ui| {
        if app.repos.is_empty() && !app.repos_job.busy() {
            ui.weak("Belum ada repo ditemukan. Klik \"Clone…\" atau \"Publish folder…\" untuk mulai.");
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                for i in 0..app.repos.len() {
                    let r = &app.repos[i];
                    let name = r.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let (color, state) = if r.ok() { (GREEN, "semua beres") } else { (RED, "perlu perhatian") };
                    let mut text = egui::text::LayoutJob::default();
                    let body = egui::TextStyle::Body.resolve(ui.style());
                    text.append("● ", 0.0, egui::TextFormat::simple(body.clone(), color));
                    text.append(&name, 0.0, egui::TextFormat::simple(body, ui.visuals().text_color()));
                    let sel = app.view.as_ref().is_some_and(|v| v.path == r.path);
                    let hint = format!("{}\n{state}{}", r.path.display(), r.account.as_deref().map(|a| format!(" · akun {a}")).unwrap_or_default());
                    if ui.add(egui::SelectableLabel::new(sel, text)).on_hover_text(hint).clicked() {
                        select(app, i);
                    }
                }
            });
        });
    });

    if app.view.is_none() {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 3.0);
            ui.label("Pilih repo di sebelah kiri.");
            ui.weak("Titik hijau: akun dan email sudah benar. Merah: ada yang perlu dibereskan.");
        });
        return;
    }
    egui::ScrollArea::vertical().id_salt("repo_main").auto_shrink(false).show(ui, |ui| {
        header(app, ui);
        scope_panel(app, ui);
        ui.add_space(8.0);
        changes_panel(app, ui);
        ui.add_space(8.0);
        branches_panel(app, ui);
        ui.add_space(8.0);
        history_panel(app, ui);
    });
}

/// GitHub refused for lack of a permission: explain it and grant it right here.
fn scope_panel(app: &mut App, ui: &mut egui::Ui) {
    if !matches!(app.login, super::accounts_tab::LoginFlow::Idle) {
        super::accounts_tab::login_panel(app, ui);
        return;
    }
    let Some(v) = &app.view else { return };
    let Some(scope) = v.needs_scope else { return };
    let account = app.repos.iter().find(|r| r.path == v.path).and_then(|r| r.account.clone());
    ui.group(|ui| {
        ui.colored_label(RED, format!("GitHub menolak: akun belum punya izin \"{scope}\"."));
        ui.label("Izin ini dibutuhkan untuk mengubah file .github/workflows (GitHub Actions). Cukup diberikan sekali.");
        match account {
            Some(login) => {
                if ui.button(format!("Beri izin {scope} untuk {login}…")).clicked() {
                    app.login = super::accounts_tab::start_refresh(&login, scope);
                    if let Some(v) = app.view.as_mut() {
                        v.needs_scope = None;
                    }
                }
            }
            None => {
                ui.label("Repo ini belum terhubung ke akun. Klik Periksa ulang dulu.");
            }
        }
    });
}

fn open(url: &str) {
    let _ = ghm::pulls::open_url(url);
}

fn header(app: &mut App, ui: &mut egui::Ui) {
    let Some(status) = app.repos.iter().find(|r| app.view.as_ref().is_some_and(|v| v.path == r.path)).cloned() else {
        return;
    };
    if status.repo.is_none() {
        ui.strong(status.path.display().to_string());
        ui.label("Belum ada di GitHub.");
        if ui.button("Publish ke GitHub…").clicked() {
            app.publish_dialog = Some(super::publish_dialog::PublishDialog::new(app, Some(&status.path)));
        }
        return;
    }
    let v = app.view.as_mut().unwrap();
    ui.horizontal(|ui| {
        ui.heading(status.repo.as_ref().map(|x| x.to_string()).unwrap_or_else(|| status.path.display().to_string()));
        if let Some(a) = &status.account {
            ui.weak(format!("lewat akun {a}"));
        }
    });
    let current = v.branches.iter().find(|b| b.current).cloned();
    ui.horizontal(|ui| {
        let enabled = !v.busy();
        if ui.add_enabled(enabled, egui::Button::new("Fetch")).clicked() {
            v.run("Fetch", |p| gitops::fetch(p).map(|_| "Fetch selesai.".into()));
        }
        let pull_label = match &current {
            Some(b) if b.behind > 0 => format!("Pull ↓{}", b.behind),
            _ => "Pull".into(),
        };
        if ui.add_enabled(enabled, egui::Button::new(pull_label)).clicked() {
            v.run("Pull", |p| gitops::pull(p).map(|_| "Pull selesai.".into()));
        }
        let push_label = match &current {
            Some(b) if b.upstream.is_none() => "Publish branch".to_string(),
            Some(b) if b.ahead > 0 => format!("Push ↑{}", b.ahead),
            _ => "Push".into(),
        };
        let has_outgoing = current.as_ref().is_some_and(|b| b.upstream.is_none() || b.ahead > 0);
        let push_btn = if has_outgoing { primary(push_label) } else { egui::Button::new(push_label) };
        if ui.add_enabled(enabled, push_btn).clicked() {
            v.run("Push", |p| gitops::push(p).map(|_| "Push selesai.".into()));
        }
        ui.separator();
        let repo = status.repo.clone().unwrap();
        let url = ghm::pulls::repo_url(&repo);
        if ui.button("Buka di GitHub").on_hover_text("issue, Actions, pengaturan repo").clicked() {
            open(&url);
        }
        if ui.button("Daftar PR").clicked() {
            open(&format!("{url}/pulls"));
        }
        let can_pr = current.as_ref().is_some_and(|b| b.upstream.is_some());
        if ui
            .add_enabled(enabled && can_pr, egui::Button::new("Buat PR…"))
            .on_disabled_hover_text("push branch ini dulu")
            .clicked()
        {
            v.pr_form = !v.pr_form;
            if v.pr_title.is_empty() {
                v.pr_title = current.as_ref().map(|b| b.name.replace(['-', '_'], " ")).unwrap_or_default();
            }
        }
        if v.busy() {
            ui.spinner();
            ui.label(format!("{}…", v.op_name));
        }
    });
    if v.pr_form {
        let head = current.as_ref().map(|b| b.name.clone()).unwrap_or_default();
        ui.group(|ui| {
            ui.label(format!("Pull request dari {head} ke branch default"));
            ui.add(egui::TextEdit::singleline(&mut v.pr_title).hint_text("Judul PR").desired_width(f32::INFINITY));
            ui.add(egui::TextEdit::multiline(&mut v.pr_body).hint_text("Deskripsi (opsional)").desired_rows(3).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                if ui.add_enabled(!v.busy() && !v.pr_title.trim().is_empty(), primary("Buat pull request")).clicked() {
                    let (repo, login) = (status.repo.clone().unwrap(), status.account.clone().unwrap_or_default());
                    let (title, body) = (v.pr_title.clone(), v.pr_body.clone());
                    v.pr_form = false;
                    v.pr_title.clear();
                    v.pr_body.clear();
                    v.run("Buat PR", move |_| {
                        use ghm::tokens::TokenSource;
                        let tok = ghm::tokens::GhCli.token(&login)?;
                        let api = ghm::doctor::UreqApi;
                        let base = ghm::pulls::default_branch(&api, &tok, &repo)?;
                        let url = ghm::pulls::create_pr(&api, &tok, &repo, &head, &base, &title, &body)?;
                        let _ = ghm::pulls::open_url(&url);
                        Ok(format!("PR dibuat: {url}"))
                    });
                }
                if ui.button("Batal").clicked() {
                    v.pr_form = false;
                }
            });
        });
    }
    for c in status.checks.iter().filter(|c| !c.ok || c.warn) {
        ui.colored_label(if c.ok { ui.visuals().warn_fg_color } else { RED }, format!("{}: {}", c.label, c.detail));
    }
    if let (Some(repo), false) = (&status.repo, status.ok()) {
        bind_row(app, ui, &repo.to_string(), &status.path);
    }
}

fn bind_row(app: &mut App, ui: &mut egui::Ui, repo: &str, path: &Path) {
    ui.horizontal(|ui| {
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
            app.message = bind(app, repo, &login, path);
            app.refresh_repos();
        }
    });
}

fn branches_panel(app: &mut App, ui: &mut egui::Ui) {
    let mut history = None;
    let v = app.view.as_mut().unwrap();
    let title = format!("Branch ({})", v.branches.iter().filter(|b| !b.remote).count());
    card(ui, &title, |ui| {
            let busy = v.busy();
            let has_conflicts = !v.conflicts.is_empty();
            ui.weak("Klik nama branch untuk melihat riwayatnya dan pilihan pindah atau merge.");
            egui::Grid::new("branches").striped(true).num_columns(4).spacing([12.0, 4.0]).min_row_height(28.0).show(ui, |ui| {
                for b in v.branches.clone() {
                    let label = if b.current { format!("● {}", b.name) } else { b.name.clone() };
                    let text = if b.current { egui::RichText::new(label).strong() } else { egui::RichText::new(label) };
                    let picked = v.history_rev == b.name;
                    if ui.selectable_label(picked, text).clicked() {
                        history = Some(b.name.clone());
                    }
                    let sync = match (&b.upstream, b.ahead, b.behind) {
                        _ if b.current => "aktif".to_string(),
                        _ if b.remote => "di GitHub".to_string(),
                        (None, ..) => "belum di-push".into(),
                        (Some(_), 0, 0) => "sinkron".into(),
                        (Some(_), a, bh) => format!("↑{a} ↓{bh}"),
                    };
                    ui.weak(sync);
                    // actions only for the branch you picked, so the list stays readable
                    let show = picked && !b.current;
                    if show && ui.add_enabled(!busy, egui::Button::new("Pindah ke sini")).clicked() {
                        let n = b.name.clone();
                        v.run("Pindah branch", move |p| gitops::switch(p, &n).map(|_| format!("Sekarang di branch {n}.")));
                    } else if !show {
                        ui.label("");
                    }
                    if show && ui.add_enabled(!busy && !has_conflicts, egui::Button::new("Merge ke branch aktif")).clicked() {
                        let n = b.name.clone();
                        v.run("Merge", move |p| {
                            Ok(match gitops::merge(p, &n)? {
                                MergeOutcome::Merged => format!("{n} di-merge ke branch aktif."),
                                MergeOutcome::UpToDate => "Sudah up to date.".into(),
                                MergeOutcome::Conflicts(c) => format!("Merge konflik di {} file — lihat panel Branch.", c.len()),
                            })
                        });
                    } else if !show {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut v.new_branch).hint_text("nama branch baru").desired_width(200.0));
                if ui.add_enabled(!busy && !v.new_branch.trim().is_empty(), egui::Button::new("Buat branch")).clicked() {
                    let n = v.new_branch.trim().to_string();
                    v.new_branch.clear();
                    v.run("Buat branch", move |p| gitops::create_branch(p, &n).map(|_| format!("Branch {n} dibuat dan aktif.")));
                }
            });
            if has_conflicts {
                ui.colored_label(RED, format!("Merge konflik di: {}", v.conflicts.join(", ")));
                ui.label("Selesaikan di editor, centang file-nya di bawah lalu commit — atau batalkan merge.");
                if ui.add_enabled(!busy, egui::Button::new("Batalkan merge")).clicked() {
                    v.run("Batalkan merge", |p| gitops::merge_abort(p).map(|_| "Merge dibatalkan.".into()));
                }
            }
        });
    if let Some(h) = history {
        v.history_rev = h;
        load_history(app);
    }
}

fn changes_panel(app: &mut App, ui: &mut egui::Ui) {
    let v = app.view.as_mut().unwrap();
    card(ui, &format!("Perubahan ({})", v.changes.len()), |ui| {
        if v.changes.is_empty() {
            ui.weak("Tidak ada perubahan. Semua sudah di-commit.");
            return;
        }
        let mut open_diff = None;
        egui::ScrollArea::vertical().id_salt("changes").max_height(180.0).show(ui, |ui| {
            for f in v.changes.clone() {
                ui.horizontal(|ui| {
                    let mut on = v.checked.contains(&f.path);
                    if ui.checkbox(&mut on, "").changed() {
                        if on {
                            v.checked.insert(f.path.clone());
                        } else {
                            v.checked.remove(&f.path);
                        }
                    }
                    let kind = match (f.index, f.worktree) {
                        ('?', _) => "baru",
                        (_, 'D') | ('D', _) => "dihapus",
                        ('A', _) => "baru",
                        ('R', _) => "rename",
                        _ if f.conflicted() => "konflik",
                        _ => "diubah",
                    };
                    let color = if f.conflicted() { RED } else { ui.visuals().text_color() };
                    let sel = v.selected_file.as_ref().is_some_and(|(p, _)| p == &f.path);
                    if ui.selectable_label(sel, egui::RichText::new(format!("{}  ({kind})", f.path)).color(color)).clicked() {
                        open_diff = Some((f.path.clone(), f.staged() && f.worktree == ' '));
                    }
                });
            }
        });
        if let Some((p, staged)) = open_diff {
            v.show_diff(p, staged);
        }
        if v.selected_file.is_some() {
            egui::ScrollArea::both().id_salt("diff").max_height(260.0).show(ui, |ui| {
                for line in v.diff.lines() {
                    let color = if line.starts_with('+') && !line.starts_with("+++") {
                        GREEN
                    } else if line.starts_with('-') && !line.starts_with("---") {
                        RED
                    } else {
                        ui.visuals().weak_text_color()
                    };
                    ui.label(egui::RichText::new(line).monospace().color(color));
                }
            });
        }
        ui.add(egui::TextEdit::multiline(&mut v.commit_msg).hint_text("Pesan commit").desired_rows(2).desired_width(f32::INFINITY));
        let can = !v.busy() && !v.checked.is_empty() && !v.commit_msg.trim().is_empty();
        let branch = v.branches.iter().find(|b| b.current).map(|b| b.name.clone()).unwrap_or_default();
        if ui
            .add_enabled(can, primary(format!("Commit {} file ke {branch}", v.checked.len())))
            .on_disabled_hover_text("centang file dan tulis pesan commit dulu")
            .clicked()
        {
            let all: Vec<String> = v.changes.iter().map(|f| f.path.clone()).collect();
            let picked: Vec<String> = v.checked.iter().cloned().collect();
            let unpicked: Vec<String> = all.into_iter().filter(|p| !v.checked.contains(p)).collect();
            let msg = v.commit_msg.clone();
            v.commit_msg.clear();
            v.run("Commit", move |p| {
                // stage exactly the checked files
                let staged: Vec<String> = gitops::status(p)?.into_iter().filter(|f| f.staged()).map(|f| f.path).collect();
                let to_unstage: Vec<String> = staged.into_iter().filter(|s| unpicked.contains(s)).collect();
                if !to_unstage.is_empty() {
                    gitops::unstage(p, &to_unstage)?;
                }
                gitops::stage(p, &picked)?;
                let h = gitops::commit(p, &msg)?;
                Ok(format!("Commit {h} dibuat."))
            });
        }
    });
}

fn history_panel(app: &mut App, ui: &mut egui::Ui) {
    let rev = app.view.as_ref().map(|v| v.history_rev.clone()).unwrap_or_default();
    let title = if rev == "HEAD" { "Riwayat commit (branch aktif)".to_string() } else { format!("Riwayat commit: {rev}") };
    card(ui, &title, |ui| {
        if app.commits_job.busy() {
            ui.spinner();
            return;
        }
        if app.commits.iter().any(|c| !c.matches) {
            ui.colored_label(RED, "Commit bertanda ✗ memakai email yang tidak cocok dengan akun repo ini.");
        }
        egui::Grid::new("commits").striped(true).num_columns(4).spacing([12.0, 4.0]).show(ui, |ui| {
            for c in &app.commits {
                if c.matches {
                    ui.label("");
                    ui.weak(&c.date);
                    ui.label(&c.subject);
                    ui.weak(&c.email);
                } else {
                    ui.colored_label(RED, "✗");
                    ui.colored_label(RED, &c.date);
                    ui.colored_label(RED, &c.subject);
                    ui.colored_label(RED, &c.email);
                }
                ui.end_row();
            }
        });
    });
}

/// Email the repo's commits should carry, from the latest repo check (not the one at selection time).
fn expected_email(cfg: &ghm::config::Config, repos: &[ghm::doctor::RepoStatus], path: &Path) -> String {
    repos
        .iter()
        .find(|r| r.path == path)
        .and_then(|r| r.account.as_deref())
        .and_then(|l| cfg.account(l))
        .map(|a| a.email.clone())
        .unwrap_or_default()
}

pub fn select(app: &mut App, i: usize) {
    app.view = Some(RepoView::new(app.repos[i].path.clone()));
    app.commits.clear();
    load_history(app);
}

/// Repo checks were refreshed: recolor the open history with the new account.
pub fn repos_refreshed(app: &mut App) {
    load_history(app);
}

fn bind(app: &mut App, repo: &str, login: &str, path: &Path) -> String {
    app.reload_config();
    let Some(acct) = app.cfg.account(login).cloned() else { return format!("Akun {login} tidak ada") };
    app.cfg.bind_repo(repo, &acct.login);
    if let Err(e) = app.cfg.save(&config_path()) {
        return format!("Gagal menyimpan: {e}");
    }
    match ghm::identity::fix_repo(path, &acct) {
        Ok(()) => format!("{repo} diikat ke {}", acct.login),
        Err(e) => format!("Diikat, tapi identitas gagal diatur: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ghm::config::{Account, Config};
    use ghm::doctor::RepoStatus;

    #[test]
    fn expected_email_follows_latest_repo_status() {
        let mut cfg = Config::default();
        cfg.accounts.push(Account { login: "Alice".into(), name: "A".into(), email: "a@example.com".into() });
        let p = PathBuf::from("/r/one");
        let mut repos = vec![RepoStatus { path: p.clone(), repo: None, account: None, checks: vec![] }];
        assert_eq!(expected_email(&cfg, &repos, &p), "");
        // after a push/recheck the repo gets its account: history must use it
        repos[0].account = Some("alice".into());
        assert_eq!(expected_email(&cfg, &repos, &p), "a@example.com");
    }
}
