//! Network checks on the Status page, re-run in the background every minute so the status bar
//! can warn when the internet, DNS or the extension's relay breaks.

use super::{theme, NetWardenApp};
use eframe::egui::{self, RichText};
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
    stopped: bool,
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
    pub fn tick(
        &mut self,
        ctx: &egui::Context,
        now: bool,
        save: bool,
        snapshot: impl FnOnce() -> Snapshot,
    ) {
        let ctx = ctx.clone();
        self.run(now, save, true, snapshot, move |saved| {
            if let Some(p) = saved {
                super::update::open_external(&p.parent().unwrap_or(&p).to_string_lossy());
            }
            ctx.request_repaint();
        });
    }

    /// Run independently of a frontend. Only an owner may save reports; completion receives a
    /// successful manual save, leaving each frontend to decide whether to reveal it.
    fn run(
        &mut self,
        now: bool,
        save: bool,
        may_write: bool,
        snapshot: impl FnOnce() -> Snapshot,
        finished: impl FnOnce(Option<PathBuf>) + Send + 'static,
    ) {
        if !now && !save && self.started.is_some_and(|t| t.elapsed() < EVERY) {
            return;
        }
        {
            let mut st = self.state.lock().unwrap();
            if st.stopped || st.running {
                return;
            }
            st.running = true;
        }
        self.started = Some(Instant::now());
        let snap = snapshot();
        let state = self.state.clone();
        std::thread::spawn(move || {
            let mut checks = network_checks();
            checks.extend(netplatform::system_checks());
            let saved = Self::complete(
                &state,
                snap,
                checks,
                save,
                may_write,
                netplatform::diagnostics,
            );
            let st = state.lock().unwrap();
            if !st.stopped {
                finished(saved);
            }
        });
    }

    fn complete(
        state: &Mutex<State>,
        snap: Snapshot,
        checks: Vec<Check>,
        save: bool,
        may_write: bool,
        diagnostics: impl FnOnce() -> Vec<(String, String)>,
    ) -> Option<PathBuf> {
        let mut all = checks.clone();
        all.extend(snap.backend);
        let failing = worst(&all) == Level::Fail;
        let auto = {
            let st = state.lock().unwrap();
            if st.stopped {
                return None;
            }
            may_write
                && failing
                && !st.failing
                && st.last_auto.is_none_or(|t| t.elapsed() > AUTO_REPORT_EVERY)
        };
        let text =
            (may_write && (save || auto)).then(|| report(&snap.header, &all, &diagnostics()));
        // Shutdown shares this lock with the local write, never with slow diagnostics.
        let mut st = state.lock().unwrap();
        if st.stopped {
            return None;
        }
        let saved = text.map(|text| {
            save_report(
                &snap.config_dir,
                if save { "report" } else { "failure" },
                &text,
            )
            .map_err(|e| e.to_string())
        });
        let manual_path = if save {
            saved.as_ref().and_then(|s| s.as_ref().ok()).cloned()
        } else {
            None
        };
        st.result = Some((Instant::now(), checks));
        st.failing = failing;
        if auto {
            st.last_auto = Some(Instant::now());
        }
        if let Some(s) = saved {
            st.saved = Some(s);
        }
        st.running = false;
        manual_path
    }

    /// The last run's checks plus the backend's live ones.
    fn checks(&self, app_checks: Vec<Check>) -> (Option<Instant>, Vec<Check>) {
        let st = self.state.lock().unwrap();
        let (at, mut v) = st
            .result
            .as_ref()
            .map_or((None, Vec::new()), |(t, c)| (Some(*t), c.clone()));
        v.extend(app_checks);
        (at, v)
    }

    /// The first failing check, for the status bar.
    pub fn failure(&self, app_checks: Vec<Check>) -> Option<Check> {
        self.checks(app_checks)
            .1
            .into_iter()
            .find(|c| c.level == Level::Fail)
    }
}

/// What a run takes from the engine.
pub fn snapshot(engine: &netcore::Engine) -> Snapshot {
    Snapshot {
        config_dir: engine.config_dir().to_path_buf(),
        header: format!(
            "NetWarden {} on {} ({})\n{:#?}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            engine.status()
        ),
        backend: engine.backend_checks(),
    }
}

/// Shared native frontend services. Beta persistence belongs to the host's UI settings.
pub(crate) struct NativeServices {
    doctor: Doctor,
    updater: super::update::Updater,
    preview: bool,
    writable: bool,
}

impl NativeServices {
    pub(crate) fn new(beta: bool, preview: bool) -> Self {
        Self {
            doctor: Doctor::default(),
            updater: super::update::Updater::new(beta),
            preview,
            writable: false,
        }
    }

    pub(crate) fn begin_shutdown(&mut self) {
        let mut st = self.doctor.state.lock().unwrap();
        st.stopped = true;
        st.running = false;
        st.saved = None;
        self.writable = false;
    }

    pub(crate) fn tick(&mut self, engine: &netcore::Engine, writable: bool) {
        if self.doctor.state.lock().unwrap().stopped {
            return;
        }
        self.writable = writable;
        if self.preview {
            return;
        }
        self.doctor
            .run(false, false, writable, || snapshot(engine), |_| {});
        if writable {
            self.updater.tick();
        }
    }

    pub(crate) fn action(
        &mut self,
        engine: &netcore::Engine,
        writable: bool,
        action: &str,
        request: &serde_json::Value,
    ) -> Option<Result<(), String>> {
        use super::update::State;
        if !matches!(
            action,
            "doctor_run" | "doctor_save" | "update_channel" | "update_install" | "update_dismiss"
        ) {
            return None;
        }
        if self.doctor.state.lock().unwrap().stopped {
            return Some(Err("Services are shutting down".into()));
        }
        self.writable = writable;
        if self.preview {
            return Some(Err("Services are disabled in preview".into()));
        }
        if !writable && action != "doctor_run" {
            return Some(Err(
                "Only the enforcement owner may change services or save reports".into(),
            ));
        }
        Some(match action {
            "doctor_run" | "doctor_save" => {
                if self.doctor.state.lock().unwrap().running {
                    return Some(Err("Network checks are already running".into()));
                }
                self.doctor.run(
                    true,
                    action == "doctor_save",
                    writable,
                    || snapshot(engine),
                    |_| {},
                );
                Ok(())
            }
            "update_channel" => match request["beta"].as_bool() {
                Some(beta) => {
                    self.updater.set_beta(beta);
                    Ok(())
                }
                None => Err("beta must be a boolean".into()),
            },
            "update_install" => {
                if !super::update::CHECKS {
                    Err("Updates are available only in CI builds".into())
                } else if !matches!(self.updater.state, State::Available(_) | State::Ready(_)) {
                    Err("No update is ready to install".into())
                } else {
                    self.updater.install();
                    Ok(())
                }
            }
            "update_dismiss" => {
                self.updater.dismiss();
                Ok(())
            }
            _ => unreachable!(),
        })
    }

    pub(crate) fn snapshot(&self, engine: &netcore::Engine) -> serde_json::Value {
        use super::update::State;
        let backend = if self.preview {
            Vec::new()
        } else {
            engine.backend_checks()
        };
        let (at, checks) = self.doctor.checks(backend);
        let st = self.doctor.state.lock().unwrap();
        let (saved_path, error) = match &st.saved {
            Some(Ok(path)) => (Some(path.to_string_lossy().into_owned()), None),
            Some(Err(error)) => (None, Some(error)),
            None => (None, None),
        };
        let (state, version, update_error) = match &self.updater.state {
            State::Idle => ("idle", None, None),
            State::Available(v) => ("available", Some(v), None),
            State::Downloading(v) => ("downloading", Some(v), None),
            State::Installing => ("installing", None, None),
            State::Ready(v) => ("ready", Some(v), None),
            State::Failed(e) => ("failed", None, Some(e)),
        };
        serde_json::json!({
            "doctor": {
                "running": st.running, "checks": checks, "saved_path": saved_path,
                "error": error, "last_checked_seconds_ago": at.map(|t| t.elapsed().as_secs_f64()),
            },
            "updater": {
                "state": state, "version": version, "error": update_error,
                "beta": self.updater.beta(),
                "eligible": !st.stopped && !self.preview && self.writable && super::update::CHECKS,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        std::env::temp_dir().join(format!(
            "nw-native-services-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn engine(dir: &std::path::Path) -> netcore::Engine {
        netcore::Engine::with_config_dir(
            Box::new(netcore::backend::NullBackend {
                reason: "test".into(),
            }),
            true,
            dir.to_owned(),
        )
    }

    fn snap(dir: &std::path::Path) -> Snapshot {
        Snapshot {
            config_dir: dir.to_owned(),
            header: "fixture".into(),
            backend: vec![Check::new("Extension relay", Level::Fail, "fixture")],
        }
    }

    #[test]
    fn preview_never_starts_checks_or_updates_or_writes() {
        let dir = temp();
        let engine = engine(&dir);
        let mut services = NativeServices::new(false, true);
        services.tick(&engine, true);
        for action in [
            "doctor_run",
            "doctor_save",
            "update_channel",
            "update_install",
            "update_dismiss",
        ] {
            assert!(services
                .action(&engine, true, action, &serde_json::json!({"beta": true}))
                .unwrap()
                .is_err());
        }
        let snapshot = services.snapshot(&engine);
        assert_eq!(snapshot["doctor"]["running"], false);
        assert_eq!(snapshot["doctor"]["checks"], serde_json::json!([]));
        assert_eq!(snapshot["updater"]["eligible"], false);
        assert_eq!(snapshot["updater"]["state"], "idle");
        assert!(services.doctor.started.is_none());
        assert!(!services.updater.beta());
        assert!(
            !dir.exists(),
            "unexpected files in {}: {:?}",
            dir.display(),
            std::fs::read_dir(&dir)
                .map(|entries| entries.map(|e| e.unwrap().path()).collect::<Vec<_>>())
        );
    }

    #[test]
    fn shutdown_blocks_reports_finishing_diagnostics() {
        for save in [false, true] {
            let dir = temp();
            let mut services = NativeServices::new(false, false);
            let state = services.doctor.state.clone();
            state.lock().unwrap().running = true;
            let snapshot = snap(&dir);
            let (entered_tx, entered_rx) = std::sync::mpsc::channel();
            let (resume_tx, resume_rx) = std::sync::mpsc::channel();
            let worker = std::thread::spawn(move || {
                Doctor::complete(&state, snapshot, vec![], save, true, || {
                    entered_tx.send(()).unwrap();
                    resume_rx.recv_timeout(Duration::from_secs(5)).unwrap();
                    Vec::new()
                })
            });
            entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            services.begin_shutdown();
            resume_tx.send(()).unwrap();
            assert!(worker.join().unwrap().is_none());
            let st = services.doctor.state.lock().unwrap();
            assert!(st.stopped && !st.running);
            assert!(st.saved.is_none() && st.result.is_none() && st.last_auto.is_none());
            assert!(!dir.exists(), "shutdown must prevent late report writes");
        }
    }

    #[test]
    fn shutdown_is_terminal_and_leaves_confirmed_update_alone() {
        let dir = temp();
        let engine = engine(&dir);
        let mut services = NativeServices::new(false, false);
        services.writable = true;
        services.updater.state = super::super::update::State::Installing;
        services.doctor.state.lock().unwrap().saved = Some(Ok(dir.join("report.txt")));
        services.begin_shutdown();
        services.begin_shutdown();
        services.tick(&engine, true);
        for action in [
            "doctor_run",
            "doctor_save",
            "update_channel",
            "update_install",
            "update_dismiss",
        ] {
            assert!(services
                .action(&engine, true, action, &serde_json::json!({"beta": true}))
                .unwrap()
                .is_err());
        }
        services.doctor.run(
            true,
            true,
            true,
            || panic!("shutdown must prevent scheduling"),
            |_| panic!("shutdown must prevent completion"),
        );
        assert!(Doctor::complete(
            &services.doctor.state,
            snap(&dir),
            vec![],
            true,
            true,
            || panic!("shutdown must prevent diagnostics"),
        )
        .is_none());
        let snapshot = services.snapshot(&engine);
        assert_eq!(snapshot["doctor"]["running"], false);
        assert!(snapshot["doctor"]["saved_path"].is_null());
        assert_eq!(snapshot["updater"]["eligible"], false);
        assert_eq!(snapshot["updater"]["state"], "installing");
        assert!(!services.writable && !services.updater.beta());
        assert!(services.doctor.started.is_none());
        assert!(!dir.exists());
    }

    #[test]
    fn watch_only_cannot_save_even_on_failure_or_manual_request() {
        let dir = temp();
        let state = Mutex::new(State::default());
        assert!(
            Doctor::complete(&state, snap(&dir), vec![], true, false, || panic!(
                "watch-only must not collect report diagnostics"
            ))
            .is_none()
        );
        let st = state.lock().unwrap();
        assert!(st.failing && st.last_auto.is_none() && st.saved.is_none());
        drop(st);
        let engine = engine(&dir);
        let mut services = NativeServices::new(false, false);
        for action in [
            "doctor_save",
            "update_channel",
            "update_install",
            "update_dismiss",
        ] {
            assert!(services
                .action(&engine, false, action, &serde_json::json!({"beta": true}))
                .unwrap()
                .is_err());
        }
        assert!(
            !dir.exists(),
            "unexpected files in {}: {:?}",
            dir.display(),
            std::fs::read_dir(&dir)
                .map(|entries| entries.map(|e| e.unwrap().path()).collect::<Vec<_>>())
        );
    }

    #[test]
    fn reports_keep_failure_transition_throttle_and_manual_save() {
        let dir = temp();
        let state = Mutex::new(State::default());
        Doctor::complete(&state, snap(&dir), vec![], false, true, Vec::new);
        let saved = state
            .lock()
            .unwrap()
            .saved
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .clone();
        assert!(std::fs::read_to_string(saved)
            .unwrap()
            .contains("Extension relay"));
        Doctor::complete(&state, snap(&dir), vec![], false, true, || {
            panic!("a continuing failure must not save again")
        });
        let mut healthy = snap(&dir);
        healthy.backend.clear();
        Doctor::complete(&state, healthy, vec![], false, true, Vec::new);
        Doctor::complete(&state, snap(&dir), vec![], false, true, || {
            panic!("a flapping failure must respect the ten-minute throttle")
        });
        state.lock().unwrap().last_auto =
            Some(Instant::now() - AUTO_REPORT_EVERY - Duration::from_secs(1));
        let mut healthy = snap(&dir);
        healthy.backend.clear();
        Doctor::complete(&state, healthy, vec![], false, true, Vec::new);
        Doctor::complete(&state, snap(&dir), vec![], false, true, Vec::new);
        assert!(state.lock().unwrap().last_auto.unwrap().elapsed() < Duration::from_secs(1));
        assert!(
            Doctor::complete(&state, snap(&dir), vec![], true, true, Vec::new)
                .unwrap()
                .exists()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn checks_wait_a_minute_and_report_errors_reach_snapshot() {
        let dir = temp();
        let engine = engine(&dir);
        let mut services = NativeServices::new(false, false);
        services.doctor.started = Some(Instant::now());
        services.doctor.run(
            false,
            false,
            false,
            || panic!("checks must wait a minute"),
            |_| {},
        );
        services.doctor.state.lock().unwrap().running = true;
        services.doctor.run(
            true,
            true,
            true,
            || panic!("a run must not overlap"),
            |_| {},
        );
        std::fs::write(&dir, "not a directory").unwrap();
        Doctor::complete(
            &services.doctor.state,
            snap(&dir),
            vec![],
            true,
            true,
            Vec::new,
        );
        let snapshot = services.snapshot(&engine);
        assert!(snapshot["doctor"]["error"].is_string());
        assert!(snapshot["doctor"]["saved_path"].is_null());
        assert_eq!(snapshot["doctor"]["running"], false);
        assert!(snapshot["doctor"]["last_checked_seconds_ago"].is_number());
        std::fs::remove_file(dir).unwrap();
    }

    #[test]
    fn channel_requires_boolean_and_install_requires_eligible_ready_update() {
        let dir = temp();
        let engine = engine(&dir);
        let mut services = NativeServices::new(false, false);
        assert!(services
            .action(
                &engine,
                true,
                "update_channel",
                &serde_json::json!({"beta": "yes"})
            )
            .unwrap()
            .is_err());
        assert!(services
            .action(
                &engine,
                true,
                "update_channel",
                &serde_json::json!({"beta": true})
            )
            .unwrap()
            .is_ok());
        assert!(services.updater.beta());
        assert!(services
            .action(&engine, true, "update_install", &serde_json::json!({}))
            .unwrap()
            .is_err());
        assert!(services
            .action(&engine, true, "unrelated", &serde_json::Value::Null)
            .is_none());
        services.doctor.started = Some(Instant::now());
        services.tick(&engine, false);
        assert_eq!(services.snapshot(&engine)["updater"]["eligible"], false);
        assert!(!services.doctor.state.lock().unwrap().running);
        assert!(
            !dir.exists(),
            "unexpected files in {}: {:?}",
            dir.display(),
            std::fs::read_dir(&dir)
                .map(|entries| entries.map(|e| e.unwrap().path()).collect::<Vec<_>>())
        );
    }
}

pub fn show(app: &mut NetWardenApp, ui: &mut egui::Ui) {
    let (at, checks) = app.doctor.checks(app.engine.backend_checks());
    let (running, saved) = {
        let st = app.doctor.state.lock().unwrap();
        (st.running, st.saved.clone())
    };
    let (mut now, mut save) = (false, false);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Network checks").size(15.0).strong());
        let when = match (running, at) {
            (true, _) => "checking…".to_string(),
            (false, Some(t)) => format!("checked {} s ago", t.elapsed().as_secs()),
            (false, None) => String::new(),
        };
        ui.label(RichText::new(when).color(theme::DIM));
        now = ui.add_enabled(!running, egui::Button::new("Check now")).clicked();
        save = ui
            .add_enabled(!running, egui::Button::new("Save report"))
            .on_hover_text("Runs the checks and saves them with the network setup and NetWarden's recent logs, to send to a developer")
            .clicked();
    });
    if now || save {
        let engine = &app.engine;
        app.doctor.tick(ui.ctx(), now, save, || snapshot(engine));
    }
    ui.add_space(4.0);
    for c in &checks {
        let color = match c.level {
            Level::Ok => theme::IN,
            Level::Info => theme::ACCENT,
            Level::Warn => theme::WARN,
            Level::Fail => theme::DENY,
        };
        ui.horizontal_wrapped(|ui| {
            ui.set_max_width(ui.available_width().min(720.0));
            ui.label(RichText::new("•").color(color).size(16.0));
            ui.label(RichText::new(&c.name).strong());
            ui.label(RichText::new(&c.detail).color(if c.level >= Level::Warn {
                color
            } else {
                theme::DIM
            }));
        });
    }
    if !checks.is_empty() && worst(&checks) <= Level::Info {
        ui.label(RichText::new("Everything looks fine.").color(theme::DIM));
    }
    match saved {
        Some(Ok(p)) => {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("Report saved: {}", p.display())).color(theme::DIM));
                if ui.link("Open folder").clicked() {
                    super::update::open_external(&p.parent().unwrap_or(&p).to_string_lossy());
                }
            });
            ui.label(RichText::new("Reports are saved when a check starts failing, and when NetWarden crashes. They list your apps and the addresses they connect to: read one before sharing it.").color(theme::DIM));
        }
        Some(Err(e)) => {
            ui.colored_label(theme::DENY, format!("Couldn't save the report: {e}"));
        }
        None => {}
    }
    // Keeps "checked … ago" current while the page is open.
    ui.ctx().request_repaint_after(Duration::from_secs(1));
}
