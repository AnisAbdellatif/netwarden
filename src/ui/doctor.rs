//! Network checks on the Status page, re-run in the background every minute so the status bar
//! can warn when the internet, DNS or the extension's relay breaks.

use super::kit::{self, Kind, Tone};
use super::theme::{self, icon};
use super::NetWardenApp;
use eframe::egui::{self, Align, Layout};
use netcore::doctor::{network_checks, report, save_report, worst, Check, Level};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(60);
/// At most one automatic report this often, however often the network flaps.
const AUTO_REPORT_EVERY: Duration = Duration::from_secs(600);

/// What a run needs from the app, taken on the UI thread when a run starts.
pub struct Snapshot {
    pub config_dir: PathBuf,
    /// Version and backend status, the report's first lines.
    pub header: String,
    /// The backend's own checks (`Engine::backend_checks`).
    pub backend: Vec<Check>,
}

#[derive(Default)]
struct State {
    running: bool,
    /// The last finished run: when, and its network and system checks.
    result: Option<(Instant, Vec<Check>)>,
    /// Whether the last run had a failing check: a report is saved when that turns true.
    failing: bool,
    last_auto: Option<Instant>,
    /// The last saved report, or why it couldn't be saved.
    saved: Option<Result<PathBuf, String>>,
}

#[derive(Default)]
pub struct Doctor {
    state: Arc<Mutex<State>>,
    started: Option<Instant>,
}

impl Doctor {
    /// Starts a run when the last one is a minute old, or now when `now` or `save`, on its own
    /// thread. Saves a report when `save`, or automatically when checks start failing.
    pub fn tick(&mut self, ctx: &egui::Context, now: bool, save: bool, snapshot: impl FnOnce() -> Snapshot) {
        if !now && !save && self.started.is_some_and(|t| t.elapsed() < EVERY) {
            return;
        }
        {
            let mut st = self.state.lock().unwrap();
            if st.running {
                return;
            }
            st.running = true;
        }
        self.started = Some(Instant::now());
        let snap = snapshot();
        let (state, ctx) = (self.state.clone(), ctx.clone());
        std::thread::spawn(move || {
            let mut checks = network_checks();
            checks.extend(netplatform::system_checks());
            let mut all = checks.clone();
            all.extend(snap.backend);
            let failing = worst(&all) == Level::Fail;
            let auto = {
                let st = state.lock().unwrap();
                failing && !st.failing && st.last_auto.is_none_or(|t| t.elapsed() > AUTO_REPORT_EVERY)
            };
            let saved = (save || auto).then(|| {
                let text = report(&snap.header, &all, &netplatform::diagnostics());
                save_report(&snap.config_dir, if save { "report" } else { "failure" }, &text).map_err(|e| e.to_string())
            });
            let mut st = state.lock().unwrap();
            st.result = Some((Instant::now(), checks));
            st.failing = failing;
            if auto {
                st.last_auto = Some(Instant::now());
            }
            if let Some(s) = saved {
                if save {
                    if let Ok(p) = &s {
                        super::update::open_external(&p.parent().unwrap_or(p).to_string_lossy());
                    }
                }
                st.saved = Some(s);
            }
            st.running = false;
            ctx.request_repaint();
        });
    }

    /// The last run's checks plus the backend's live ones.
    fn checks(&self, app_checks: Vec<Check>) -> (Option<Instant>, Vec<Check>) {
        let st = self.state.lock().unwrap();
        let (at, mut v) = st.result.as_ref().map_or((None, Vec::new()), |(t, c)| (Some(*t), c.clone()));
        v.extend(app_checks);
        (at, v)
    }

    /// The first failing check, for the status bar.
    pub fn failure(&self, app_checks: Vec<Check>) -> Option<Check> {
        self.checks(app_checks).1.into_iter().find(|c| c.level == Level::Fail)
    }
}

/// What a run takes from the engine.
pub fn snapshot(engine: &netcore::Engine) -> Snapshot {
    Snapshot {
        config_dir: engine.config_dir().to_path_buf(),
        header: format!("NetWarden {} on {} ({})\n{:#?}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH, engine.status()),
        backend: engine.backend_checks(),
    }
}

pub fn show(app: &mut NetWardenApp, ui: &mut egui::Ui) {
    let (at, checks) = app.doctor.checks(app.engine.backend_checks());
    let (running, saved) = {
        let st = app.doctor.state.lock().unwrap();
        (st.running, st.saved.clone())
    };
    let (mut now, mut save) = (false, false);
    kit::card(ui, |ui| {
        ui.horizontal(|ui| {
            kit::title(ui, "Network checks");
            let when = match (running, at) {
                (true, _) => "checking…".to_string(),
                (false, Some(t)) => format!("checked {} s ago", t.elapsed().as_secs()),
                (false, None) => String::new(),
            };
            kit::small(ui, &when);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                save = ui
                    .add_enabled(
                        !running,
                        kit::Button::new("Save report", Kind::Secondary).icon(icon::FLOPPY_DISK),
                    )
                    .on_hover_text("Runs the checks and saves them with the network setup and NetWarden's recent logs, to send to a developer")
                    .clicked();
                now = ui
                    .add_enabled(
                        !running,
                        kit::Button::new("Check now", Kind::Secondary).icon(icon::ARROWS_CLOCKWISE),
                    )
                    .clicked();
            });
        });
        ui.add_space(4.0);
        if checks.is_empty() && !running {
            ui.add(egui::Label::new(kit::rt::small("Not run yet. Check now tests loopback, internet reachability over IPv4 and IPv6, DNS lookups and plain HTTP access.").color(theme::TEXT_3)).selectable(false));
        }
        for c in &checks {
            let (tone, label) = match c.level {
                Level::Ok => (Tone::Success, "OK"),
                Level::Info => (Tone::Accent, "Info"),
                Level::Warn => (Tone::Warning, "Warning"),
                Level::Fail => (Tone::Danger, "Failing"),
            };
            kit::setting_row(ui, &c.name, Some(&c.detail), |ui| {
                kit::chip(ui, label, tone);
            });
        }
        if !checks.is_empty() && worst(&checks) <= Level::Info {
            ui.add_space(4.0);
            kit::small(ui, "Everything looks fine.");
        }
    });
    if now || save {
        let engine = &app.engine;
        app.doctor.tick(ui.ctx(), now, save, || snapshot(engine));
    }
    match saved {
        Some(Ok(p)) => {
            ui.horizontal_wrapped(|ui| {
                kit::small(ui, &format!("Report saved: {}", p.display()));
                if kit::button_icon(ui, icon::FOLDER_OPEN, "Open folder", Kind::Ghost)
                    .clicked()
                {
                    super::update::open_external(&p.parent().unwrap_or(&p).to_string_lossy());
                }
            });
            kit::small(ui, "Reports are saved when a check starts failing, and when NetWarden crashes. They list your apps and the addresses they connect to: read one before sharing it.");
        }
        Some(Err(e)) => {
            ui.add(egui::Label::new(kit::rt::small(format!("Couldn't save the report: {e}")).color(theme::DANGER)).selectable(false));
        }
        None => {}
    }
    // Keeps "checked … ago" current while the page is open.
    ui.ctx().request_repaint_after(Duration::from_secs(1));
}
