//! Small status window. All logic lives in the library; slow work runs off the UI thread.
mod accounts_tab;
mod activity_tab;
mod repos_tab;

use eframe::egui;
use ghm::activity::{Event, read_recent};
use ghm::config::{Config, config_path, log_path};
use ghm::doctor::{Check, CommitRow, RepoStatus};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

pub const RED: egui::Color32 = egui::Color32::from_rgb(220, 70, 70);
pub const GREEN: egui::Color32 = egui::Color32::from_rgb(70, 170, 90);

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
    pub selected: Option<usize>,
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
            tab: Tab::Activity,
            cfg,
            message: String::new(),
            events: Vec::new(),
            last_load: None,
            filter_account: None,
            filter_repo: None,
            repos: Vec::new(),
            repos_job: Pending::idle(),
            selected: None,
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
            self.selected = None;
            self.commits.clear();
        }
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

/// Run a ghm subcommand in a new Terminal window (for interactive steps like login).
pub fn run_in_terminal(args: &str) -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    let cmd = format!("'{}' {}", exe.display().to_string().replace('\'', "'\\''"), args);
    let script = format!(
        "tell application \"Terminal\" to do script \"{}\"\ntell application \"Terminal\" to activate",
        cmd.replace('\\', "\\\\").replace('"', "\\\"")
    );
    // spawn, never wait: the automation-permission prompt would freeze the window
    std::process::Command::new("osascript").args(["-e", &script]).spawn()?;
    Ok(())
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_jobs();
        egui::TopBottomPanel::top("tabs").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Activity, "Aktivitas");
                ui.selectable_value(&mut self.tab, Tab::Repos, "Repo");
                ui.selectable_value(&mut self.tab, Tab::Accounts, "Akun");
                if !self.message.is_empty() {
                    ui.separator();
                    ui.label(&self.message);
                }
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Activity => activity_tab::show(self, ui),
            Tab::Repos => repos_tab::show(self, ui),
            Tab::Accounts => accounts_tab::show(self, ui),
        });
        // keep polling the log and worker threads while the window is open
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

/// egui's bundled fonts lack ✓/✗; use a macOS system font as fallback (not embedded, keeps the binary small).
fn add_symbol_font(ctx: &egui::Context) {
    let Ok(bytes) = std::fs::read("/System/Library/Fonts/Supplemental/Arial Unicode.ttf") else { return };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("symbols".into(), egui::FontData::from_owned(bytes));
    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.entry(fam).or_default().push("symbols".into());
    }
    ctx.set_fonts(fonts);
}

pub fn run() -> anyhow::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 600.0]).with_title("RilsHub"),
        ..Default::default()
    };
    eframe::run_native(
        "RilsHub",
        opts,
        Box::new(|cc| {
            add_symbol_font(&cc.egui_ctx);
            Ok(Box::new(App::new()))
        }),
    )
        .map_err(|e| anyhow::anyhow!("GUI gagal: {e}"))
}
