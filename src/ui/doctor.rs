//! Network checks on the Status page, re-run in the background every minute so the status bar
//! can warn when the internet, DNS or the extension's relay breaks.

use super::{theme, NetWardenApp};
use eframe::egui::{self, RichText};
use netcore::doctor::{network_checks, worst, Check, Level};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Doctor {
    /// The last finished run: when, and its network and system checks.
    result: Arc<Mutex<Option<(Instant, Vec<Check>)>>>,
    started: Option<Instant>,
    running: Arc<Mutex<bool>>,
}

impl Doctor {
    /// Starts a run when the last one is a minute old (or `now`), on its own thread.
    pub fn tick(&mut self, ctx: &egui::Context, now: bool) {
        if !now && self.started.is_some_and(|t| t.elapsed() < EVERY) {
            return;
        }
        let mut running = self.running.lock().unwrap();
        if *running {
            return;
        }
        *running = true;
        self.started = Some(Instant::now());
        let (result, flag, ctx) = (self.result.clone(), self.running.clone(), ctx.clone());
        std::thread::spawn(move || {
            let mut checks = network_checks();
            checks.extend(netplatform::system_checks());
            *result.lock().unwrap() = Some((Instant::now(), checks));
            *flag.lock().unwrap() = false;
            ctx.request_repaint();
        });
    }

    /// The last run's checks plus the backend's live ones.
    fn checks(&self, app_checks: Vec<Check>) -> (Option<Instant>, Vec<Check>) {
        let r = self.result.lock().unwrap();
        let (at, mut v) = r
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

pub fn show(app: &mut NetWardenApp, ui: &mut egui::Ui) {
    let (at, checks) = app.doctor.checks(app.engine.backend_checks());
    let running = *app.doctor.running.lock().unwrap();
    ui.horizontal(|ui| {
        ui.label(RichText::new("Network checks").size(15.0).strong());
        let when = match (running, at) {
            (true, _) => "checking…".to_string(),
            (false, Some(t)) => format!("checked {} s ago", t.elapsed().as_secs()),
            (false, None) => String::new(),
        };
        ui.label(RichText::new(when).color(theme::DIM));
        if ui
            .add_enabled(!running, egui::Button::new("Check now"))
            .clicked()
        {
            app.doctor.tick(ui.ctx(), true);
        }
    });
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
    // Keeps "checked … ago" current while the page is open.
    ui.ctx().request_repaint_after(Duration::from_secs(1));
}
