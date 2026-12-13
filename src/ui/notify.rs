//! Desktop notifications: a new app using the network, and quota thresholds (80% / 100%).
//! Detection is pure (`State::detect`); delivery runs on its own thread and never blocks or panics.
//! "Seen before" and fired quota levels persist in notify.json next to the rules.
//! Limit: notifications are not clickable here (no callback on macOS NSUserNotification without
//! blocking a thread per notification); on macOS the OS brings the bundled app forward on click.

use super::kit;
use super::settings::UiSettings;
use eframe::egui;
use netcore::{engine::Engine, units, AppKey};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// Individual new-app notifications per window; the rest become one summary.
const BURST: usize = 3;
const WINDOW_SECS: u64 = 60;
/// Observations (about one per second) after a first-ever run during which apps are seeded silently.
const WARMUP: u32 = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub title: String,
    pub body: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    /// Apps that have ever used the network.
    seen: BTreeSet<AppKey>,
    /// Per quota: the budget it was fired for and the highest threshold (0, 80, 100) already notified.
    quota: BTreeMap<AppKey, (u64, u8)>,
}

/// What detection needs to know about one app.
pub struct Seen<'a> {
    pub key: &'a str,
    pub name: &'a str,
    pub used: u64,
    /// Bytes counted since this program started; `used - session` is history from earlier runs.
    pub session: u64,
    pub rate: f64,
}

#[derive(Default)]
struct Detector {
    state: State,
    warmup: u32,
    recent: VecDeque<u64>,
    overflow: usize,
}

fn level(used: u64, budget: u64) -> u8 {
    let (u, b) = (u128::from(used), u128::from(budget));
    if u >= b {
        100
    } else if u * 5 >= b * 4 {
        80
    } else {
        0
    }
}

impl Detector {
    fn new(state: State, fresh: bool) -> Self {
        Detector {
            state,
            warmup: if fresh { WARMUP } else { 0 },
            ..Default::default()
        }
    }

    /// Returns the notices to show and whether `state` changed (needs saving).
    fn detect(
        &mut self,
        now: u64,
        apps: &[Seen],
        quotas: &BTreeMap<AppKey, u64>,
        (new_apps, quota_on): (bool, bool),
        fmt: &dyn Fn(u64) -> String,
    ) -> (Vec<Notice>, bool) {
        let silent = self.warmup > 0;
        self.warmup = self.warmup.saturating_sub(1);
        let (mut out, mut dirty) = (Vec::new(), false);
        self.recent.retain(|t| now.saturating_sub(*t) < WINDOW_SECS);
        for a in apps {
            if a.used == 0 && a.rate <= 0.0 || self.state.seen.contains(a.key) {
                continue;
            }
            self.state.seen.insert(a.key.to_string());
            dirty = true;
            // History from earlier runs means it was already known, just not recorded here.
            if silent || !new_apps || a.used > a.session {
                continue;
            }
            if self.recent.len() < BURST {
                self.recent.push_back(now);
                out.push(Notice {
                    title: "New app connected".into(),
                    body: format!("{} started using the network.", a.name),
                });
            } else {
                self.overflow += 1;
            }
        }
        if self.overflow > 0 && self.recent.len() < BURST {
            self.recent.push_back(now);
            let n = std::mem::take(&mut self.overflow);
            let s = if n == 1 { "" } else { "s" };
            out.push(Notice {
                title: "New apps connected".into(),
                body: format!("{n} more app{s} connected."),
            });
        }
        self.state.quota.retain(|k, _| quotas.contains_key(k));
        for (key, &budget) in quotas.iter().filter(|(_, b)| **b > 0) {
            let Some(a) = apps.iter().find(|a| a.key == key) else {
                continue;
            };
            let now_level = level(a.used, budget);
            let entry = self.state.quota.entry(key.clone()).or_insert((budget, 0));
            if entry.0 != budget {
                *entry = (budget, 0); // edited: thresholds fire again
            }
            if now_level == entry.1 {
                continue;
            }
            let rose = now_level > entry.1;
            entry.1 = now_level; // also falls back when totals were reset
            dirty = true;
            if rose && !silent && quota_on {
                let body = if now_level == 100 {
                    format!("{} reached its {} quota", a.name, fmt(budget))
                } else {
                    format!("{} has used 80% of its {} quota", a.name, fmt(budget))
                };
                out.push(Notice {
                    title: "Quota reached".into(),
                    body,
                });
            }
        }
        (out, dirty)
    }
}

pub struct Notifier {
    det: Detector,
    dir: PathBuf,
    pub new_apps: bool,
    pub quotas: bool,
    tx: Option<mpsc::Sender<Notice>>,
}

impl Notifier {
    pub fn new(dir: &Path, s: &UiSettings) -> Self {
        let text = std::fs::read_to_string(dir.join("notify.json")).ok();
        let state = text.as_deref().and_then(|t| serde_json::from_str(t).ok());
        let fresh = state.is_none();
        Notifier {
            det: Detector::new(state.unwrap_or_default(), fresh),
            dir: dir.to_path_buf(),
            new_apps: s.notify_new_apps,
            quotas: s.notify_quotas,
            tx: None,
        }
    }

    /// Call after every engine tick (not in screenshot mode).
    pub fn poll(&mut self, engine: &Engine, quotas: &BTreeMap<AppKey, u64>, bits: bool) {
        let apps: Vec<Seen> = engine
            .apps
            .values()
            .map(|a| Seen {
                key: &a.key,
                name: &a.name,
                used: a.total_in.saturating_add(a.total_out),
                session: a.session_in.saturating_add(a.session_out),
                rate: a.rate_in + a.rate_out,
            })
            .collect();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let fmt = |b: u64| units::format_bytes(b as f64, bits);
        let (notices, dirty) =
            self.det
                .detect(now, &apps, quotas, (self.new_apps, self.quotas), &fmt);
        if dirty {
            if let Ok(text) = serde_json::to_string(&self.det.state) {
                let dir = &self.dir;
                let _ = netcore::fsuser::as_user(dir, || {
                    std::fs::create_dir_all(dir)?;
                    std::fs::write(dir.join("notify.json"), &text)
                });
            }
        }
        for n in notices {
            self.deliver(n);
        }
    }

    fn deliver(&mut self, n: Notice) {
        let tx = self.tx.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel::<Notice>();
            let _ = std::thread::Builder::new()
                .name("notify".into())
                .spawn(move || {
                    let mut warned = false;
                    for n in rx {
                        let sent = std::panic::catch_unwind(|| show(&n))
                            .unwrap_or_else(|_| Err("panic".into()));
                        if let (Err(e), false) = (sent, warned) {
                            warned = true;
                            eprintln!("notifications unavailable: {e}");
                        }
                    }
                });
            tx
        });
        let _ = tx.send(n);
    }
}

fn show(n: &Notice) -> Result<(), String> {
    let mut note = notify_rust::Notification::new();
    note.summary(&n.title).body(&n.body);
    #[cfg(target_os = "macos")]
    {
        // Bundled: attribute to the app; `cargo run` keeps the library's default (Terminal).
        let bundled =
            std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains(".app/Contents/"));
        if bundled {
            let _ = notify_rust::set_application("me.anisabdellatif.netwarden");
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    note.appname("NetWarden");
    note.show().map(|_| ()).map_err(|e| e.to_string())
}

/// The "Notifications" card on Settings ▸ General.
pub(super) fn settings_card(ui: &mut egui::Ui, s: &mut UiSettings) {
    kit::card_titled(ui, "Notifications", |ui| {
        kit::setting_row(
            ui,
            "New app connects",
            Some("When an app uses the network for the first time."),
            |ui| {
                kit::switch(ui, &mut s.notify_new_apps);
            },
        );
        kit::setting_row(
            ui,
            "Quota reaches 80% / 100%",
            Some("Quotas are usage budgets; they do not block traffic."),
            |ui| {
                kit::switch(ui, &mut s.notify_quotas);
            },
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app<'a>(key: &'a str, used: u64, session: u64) -> Seen<'a> {
        Seen {
            key,
            name: key,
            used,
            session,
            rate: 0.0,
        }
    }
    fn run(d: &mut Detector, now: u64, apps: &[Seen], q: &BTreeMap<AppKey, u64>) -> Vec<String> {
        d.detect(now, apps, q, (true, true), &|b| b.to_string())
            .0
            .into_iter()
            .map(|n| n.body)
            .collect()
    }
    const NONE: BTreeMap<AppKey, u64> = BTreeMap::new();

    #[test]
    fn new_app_fires_once_and_history_is_silent() {
        let mut d = Detector::new(State::default(), false);
        assert!(run(&mut d, 0, &[app("old", 900, 0), app("idle", 0, 0)], &NONE).is_empty());
        assert_eq!(
            run(&mut d, 1, &[app("a", 5, 5), app("old", 900, 0)], &NONE),
            ["a started using the network."]
        );
        assert!(run(&mut d, 2, &[app("a", 9, 9)], &NONE).is_empty());
        let mut again = Detector::new(
            State {
                seen: d.state.seen.clone(),
                ..Default::default()
            },
            false,
        );
        assert!(run(&mut again, 0, &[app("a", 9, 9)], &NONE).is_empty());
    }

    #[test]
    fn first_run_seeds_silently() {
        let mut d = Detector::new(State::default(), true);
        for t in 0..WARMUP as u64 {
            assert!(run(&mut d, t, &[app("a", 5, 5)], &NONE).is_empty());
        }
        assert_eq!(run(&mut d, 9, &[app("b", 5, 5)], &NONE).len(), 1);
    }

    #[test]
    fn bursts_are_capped_then_summarised() {
        let mut d = Detector::new(State::default(), false);
        let names: Vec<String> = (0..6).map(|i| format!("app{i}")).collect();
        let apps: Vec<Seen> = names.iter().map(|n| app(n, 1, 1)).collect();
        assert_eq!(run(&mut d, 0, &apps, &NONE).len(), 3);
        assert!(run(&mut d, 30, &[], &NONE).is_empty());
        assert_eq!(run(&mut d, 61, &[], &NONE), ["3 more apps connected."]);
    }

    #[test]
    fn quota_thresholds_fire_once_until_reset_or_edit() {
        let mut d = Detector::new(State::default(), false);
        let mut q = BTreeMap::from([("a".to_string(), 100)]);
        let seen = |u| [app("a", u, 0)];
        assert!(run(&mut d, 0, &seen(79), &q).is_empty());
        assert_eq!(
            run(&mut d, 1, &seen(80), &q),
            ["a has used 80% of its 100 quota"]
        );
        assert!(run(&mut d, 2, &seen(90), &q).is_empty());
        assert_eq!(run(&mut d, 3, &seen(100), &q), ["a reached its 100 quota"]);
        assert!(run(&mut d, 4, &seen(150), &q).is_empty());
        assert!(run(&mut d, 5, &seen(0), &q).is_empty()); // totals reset
        assert_eq!(run(&mut d, 6, &seen(100), &q), ["a reached its 100 quota"]);
        q.insert("a".into(), 120); // edited
        assert_eq!(
            run(&mut d, 7, &seen(100), &q),
            ["a has used 80% of its 120 quota"]
        );
    }
}

#[cfg(test)]
mod delivery {
    /// Manual: `cargo test --lib send_one_test_notification -- --ignored`.
    #[test]
    #[ignore]
    fn send_one_test_notification() {
        super::show(&super::Notice { title: "NetWarden test".into(), body: "Delivery check.".into() }).unwrap();
    }
}
