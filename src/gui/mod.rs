//! Small status window. All logic lives in the library; slow work runs off the UI thread.
mod accounts_tab;
mod activity_tab;
mod clone_dialog;
mod publish_dialog;
mod repos_tab;

use eframe::egui;
use ghm::activity::{Event, read_recent};
use ghm::config::{Config, config_path, log_path};
use ghm::doctor::{Check, CommitRow, RepoStatus};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

pub const RED: egui::Color32 = egui::Color32::from_rgb(220, 70, 70);
pub const GREEN: egui::Color32 = egui::Color32::from_rgb(70, 170, 90);
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(38, 110, 200);

/// The one button a screen wants you to press next: filled with the accent color.
pub fn primary(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text.into()).color(egui::Color32::WHITE)).fill(ACCENT)
}

/// A titled, padded block that groups one part of a screen.
pub fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .inner_margin(egui::Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(title).strong().size(15.0));
            ui.add_space(4.0);
            add(ui)
        })
        .inner
}

/// A value being computed on a worker thread.
pub struct Pending<T>(Option<Receiver<T>>);

impl<T: Send + 'static> Pending<T> {
    pub fn idle() -> Self {
        Pending(None)
    }
    pub fn start(f: impl FnOnce() -> T + Send + 'static) -> Self {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
        Pending(Some(rx))
    }
    pub fn busy(&self) -> bool {
        self.0.is_some()
    }
    /// Take the result once it is ready.
    pub fn poll(&mut self) -> Option<T> {
        let v = self.0.as_ref()?.try_recv().ok()?;
        self.0 = None;
        Some(v)
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Activity,
    Repos,
    Accounts,
}

pub struct App {
    tab: Tab,
    pub cfg: Config,
    pub message: String,
    // activity
    pub events: Vec<Event>,
    last_load: Option<Instant>,
    pub filter_account: Option<String>,
    pub filter_repo: Option<String>,
    // repos
    pub repos: Vec<RepoStatus>,
    pub repos_job: Pending<Vec<RepoStatus>>,
    pub view: Option<repos_tab::RepoView>,
    pub clone_dialog: Option<clone_dialog::CloneDialog>,
    pub publish_dialog: Option<publish_dialog::PublishDialog>,
    pub commits: Vec<CommitRow>,
    pub commits_job: Pending<Vec<CommitRow>>,
    pub bind_choice: Option<String>,
    // accounts
    pub account_checks: Vec<Check>,
    pub accounts_job: Pending<Vec<Check>>,
    pub login: accounts_tab::LoginFlow,
    pub confirm_remove: Option<String>,
}

impl App {
    fn new() -> Self {
        let cfg = Config::load(&config_path()).unwrap_or_default();
        let mut app = App {
            tab: Tab::Repos,
            cfg,
            message: String::new(),
            events: Vec::new(),
            last_load: None,
            filter_account: None,
            filter_repo: None,
            repos: Vec::new(),
            repos_job: Pending::idle(),
            view: None,
            clone_dialog: None,
            publish_dialog: None,
            commits: Vec::new(),
            commits_job: Pending::idle(),
            bind_choice: None,
            account_checks: Vec::new(),
            accounts_job: Pending::idle(),
            login: accounts_tab::LoginFlow::Idle,
            confirm_remove: None,
        };
        app.refresh_repos();
        app.refresh_accounts();
        app
    }

    pub fn reload_config(&mut self) {
        self.cfg = Config::load(&config_path()).unwrap_or_default();
    }

    pub fn refresh_repos(&mut self) {
        let cfg = self.cfg.clone();
        self.repos_job = Pending::start(move || {
            use ghm::doctor::{UreqApi, check_repo, scan_repos};
            let paths = scan_repos(&cfg.scan_roots, 3);
            std::thread::scope(|s| {
                let hs: Vec<_> = paths
                    .iter()
                    .map(|p| s.spawn(|| check_repo(&cfg, p, &ghm::tokens::GhCli, &UreqApi)))
                    .collect();
                hs.into_iter().filter_map(|h| h.join().ok()).collect()
            })
        });
    }

    pub fn refresh_accounts(&mut self) {
        let cfg = self.cfg.clone();
        self.accounts_job = Pending::start(move || {
            ghm::doctor::check_accounts(&cfg, &ghm::tokens::GhCli, &ghm::doctor::UreqApi)
        });
    }

    fn poll_jobs(&mut self) {
        if let Some(r) = self.repos_job.poll() {
            self.repos = r;
            repos_tab::repos_refreshed(self);
        }
        repos_tab::poll(self);
        if let Some(c) = self.commits_job.poll() {
            self.commits = c;
        }
        if let Some(a) = self.accounts_job.poll() {
            self.account_checks = a;
        }
        if self.last_load.is_none_or(|t| t.elapsed() >= Duration::from_secs(3)) {
            self.events = read_recent(&log_path(), 1000);
            self.last_load = Some(Instant::now());
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_jobs();
        egui::TopBottomPanel::top("tabs")
            .frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(16.0, 10.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(egui::RichText::new("RilsHub").strong());
                    ui.add_space(16.0);
                    for (tab, label, hint) in [
                        (Tab::Repos, "Repo", "repo di komputer ini: commit, branch, push"),
                        (Tab::Accounts, "Akun", "akun GitHub yang terhubung"),
                        (Tab::Activity, "Aktivitas", "riwayat akses ke GitHub"),
                    ] {
                        let text = egui::RichText::new(label).size(15.0);
                        if ui.selectable_label(self.tab == tab, text).on_hover_text(hint).clicked() {
                            self.tab = tab;
                        }
                    }
                });
            });
        if !self.message.is_empty() {
            egui::TopBottomPanel::bottom("message")
                .frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(16.0, 8.0)))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(&self.message).wrap());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("✕").on_hover_text("tutup pesan").clicked() {
                                self.message.clear();
                            }
                        });
                    });
                });
        }
        if self.clone_dialog.is_some() && !clone_dialog::show(self, ctx) {
            self.clone_dialog = None;
        }
        if self.publish_dialog.is_some() && !publish_dialog::show(self, ctx) {
            self.publish_dialog = None;
        }
        let body = egui::Frame::central_panel(&ctx.style()).inner_margin(egui::Margin::same(16.0));
        egui::CentralPanel::default().frame(body).show(ctx, |ui| match self.tab {
            Tab::Activity => activity_tab::show(self, ui),
            Tab::Repos => repos_tab::show(self, ui),
            Tab::Accounts => accounts_tab::show(self, ui),
        });
        // keep polling the log and worker threads while the window is open
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

/// egui's bundled fonts lack ✓/✗; use a system font as fallback (not embedded, keeps the binary small).
fn add_symbol_font(ctx: &egui::Context) {
    const CANDIDATES: &[&str] = &[
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        r"C:\Windows\Fonts\seguisym.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
        "/usr/share/fonts/noto/NotoSansSymbols2-Regular.ttf",
    ];
    let Some(bytes) = CANDIDATES.iter().find_map(|p| std::fs::read(p).ok()) else { return };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("symbols".into(), egui::FontData::from_owned(bytes));
    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.entry(fam).or_default().push("symbols".into());
    }
    ctx.set_fonts(fonts);
}

/// Larger text, roomier controls and rounded corners: easier to read and to click.
fn apply_style(ctx: &egui::Context) {
    use egui::{FontFamily::Proportional, FontId, TextStyle};
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, FontId::new(20.0, Proportional)),
            (TextStyle::Body, FontId::new(14.0, Proportional)),
            (TextStyle::Button, FontId::new(14.0, Proportional)),
            (TextStyle::Small, FontId::new(11.0, Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, egui::FontFamily::Monospace)),
        ]
        .into();
        let s = &mut style.spacing;
        s.item_spacing = egui::vec2(8.0, 8.0);
        s.button_padding = egui::vec2(10.0, 5.0);
        s.interact_size.y = 26.0;
        s.combo_width = 180.0;
        let rounding = egui::Rounding::same(6.0);
        let v = &mut style.visuals;
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
            w.rounding = rounding;
        }
        v.window_rounding = egui::Rounding::same(10.0);
    });
}

pub fn run() -> anyhow::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 680.0]).with_min_inner_size([720.0, 480.0]).with_title("RilsHub").with_app_id("RilsHub").with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png")).unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native(
        "RilsHub",
        opts,
        Box::new(|cc| {
            add_symbol_font(&cc.egui_ctx);
            apply_style(&cc.egui_ctx);
            Ok(Box::new(App::new()))
        }),
    )
        .map_err(|e| anyhow::anyhow!("GUI gagal: {e}"))
}
