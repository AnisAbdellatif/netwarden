//! The engine: polls a backend, keeps per-app traffic numbers and history, owns the rules
//! and pushes the policy to the backend. The UI reads and edits it; it never calls the OS.

use crate::backend::{BackendStatus, ConnInfo, NetBackend};
use crate::meter::{History, RateMeter};
use crate::rules::{app_key, AppKey, Dir, FwAction, RuleSet};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How often the backend is polled. Once a second.
pub const TICK: Duration = Duration::from_millis(1000);
/// An app (and its closed connections) stays listed this long after its last activity.
pub const LINGER: Duration = Duration::from_secs(10);
/// How often totals are written to disk (ours).
pub const SAVE_EVERY: Duration = Duration::from_secs(30);

#[derive(Clone, Debug)]
pub struct AppStats {
    pub key: AppKey,
    pub name: String,
    pub path: String,
    pub pids: Vec<u32>,
    /// Bytes per second, the original's ~8-second moving average (see meter.rs).
    pub rate_in: f64,
    pub rate_out: f64,
    meter_in: RateMeter,
    meter_out: RateMeter,
    /// Since the app was first seen (kept across runs).
    pub total_in: u64,
    pub total_out: u64,
    /// Since this program started.
    pub session_in: u64,
    pub session_out: u64,
    /// 2-second buckets, 20 minutes.
    pub history: History,
    /// Open connections, then recently closed ones (state "Closed").
    pub connections: Vec<ConnInfo>,
    closed: Vec<(ConnInfo, Instant)>,
    /// Has a running process right now.
    pub running: bool,
    last_active: Option<Instant>,
    name_checked: bool,
}

/// State shown for a connection that closed less than [`LINGER`] ago.
pub const CLOSED: &str = "Closed";

impl AppStats {
    fn new(key: AppKey, name: String, path: String) -> Self {
        AppStats {
            key,
            name,
            path,
            pids: Vec::new(),
            rate_in: 0.0,
            rate_out: 0.0,
            meter_in: RateMeter::default(),
            meter_out: RateMeter::default(),
            total_in: 0,
            total_out: 0,
            session_in: 0,
            session_out: 0,
            history: History::default(),
            connections: Vec::new(),
            closed: Vec::new(),
            running: false,
            last_active: None,
            name_checked: false,
        }
    }

    /// Online now: had connections or traffic within the last [`LINGER`].
    pub fn is_active(&self) -> bool {
        self.last_active.is_some_and(|t| t.elapsed() <= LINGER)
    }
}

fn clock_seconds() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[derive(Default, Serialize, Deserialize)]
struct SavedTotals {
    apps: BTreeMap<AppKey, SavedApp>,
    /// The computer's 20-minute history, so the chart isn't empty after a restart.
    #[serde(default)]
    history: History,
}

#[derive(Serialize, Deserialize)]
struct SavedApp {
    name: String,
    path: String,
    total_in: u64,
    total_out: u64,
    #[serde(default)]
    history: History,
}

pub struct Engine {
    backend: Box<dyn NetBackend>,
    pub rules: RuleSet,
    pub apps: BTreeMap<AppKey, AppStats>,
    /// Whole-computer history.
    pub total_history: History,
    total_meter: (RateMeter, RateMeter),
    pub total_rate: (f64, f64),
    /// Internet in/out, local network in/out.
    zone_meters: [RateMeter; 4],
    /// Traffic to and from the Internet (everything not on the local network).
    pub internet_rate: (f64, f64),
    /// Traffic within the local network.
    pub local_rate: (f64, f64),
    /// The computer's totals are measured (per-app counting or adapter counters).
    pub totals_measured: bool,
    pub session_total: (u64, u64),
    status: BackendStatus,
    last_tick: Option<Instant>,
    last_save: Instant,
    config_dir: PathBuf,
    read_only: bool,
    pub last_error: Option<String>,
}

impl Engine {
    pub fn new(backend: Box<dyn NetBackend>, read_only: bool) -> Self {
        let config_dir = backend.config_dir();
        let status = backend.status();
        let mut e = Engine {
            backend,
            rules: RuleSet::default(),
            apps: BTreeMap::new(),
            total_history: History::default(),
            total_meter: Default::default(),
            total_rate: (0.0, 0.0),
            zone_meters: Default::default(),
            internet_rate: (0.0, 0.0),
            local_rate: (0.0, 0.0),
            totals_measured: false,
            session_total: (0, 0),
            status,
            last_tick: None,
            last_save: Instant::now(),
            config_dir,
            read_only,
            last_error: None,
        };
        e.load();
        e.apply_policy();
        e
    }

    pub fn status(&self) -> &BackendStatus {
        &self.status
    }

    /// Where settings are kept (the UI keeps its own small settings file there too).
    pub fn config_dir(&self) -> &std::path::Path {
        &self.config_dir
    }

    pub fn interfaces(&self) -> Vec<crate::backend::NetworkInterface> {
        self.backend.interfaces()
    }

    pub fn host_name(&self) -> String {
        self.backend.host_name()
    }

    pub fn app_icon(&mut self, path: &str) -> Option<crate::backend::AppIcon> {
        self.backend.app_icon(path)
    }

    /// Removes every rule of one app.
    pub fn delete_rules(&mut self, key: &str) {
        self.rules.rules.retain(|r| r.key() != key);
        self.rules_changed();
    }

    fn rules_file(&self) -> PathBuf {
        self.config_dir.join("rules.json")
    }
    fn totals_file(&self) -> PathBuf {
        self.config_dir.join("totals.json")
    }

    fn load(&mut self) {
        if let Ok(text) = std::fs::read_to_string(self.rules_file()) {
            match serde_json::from_str::<RuleSet>(&text) {
                Ok(r) => self.rules = r,
                Err(e) => self.last_error = Some(format!("Couldn't read saved rules: {e}")),
            }
        }
        if let Ok(text) = std::fs::read_to_string(self.totals_file()) {
            if let Ok(saved) = serde_json::from_str::<SavedTotals>(&text) {
                for (k, s) in saved.apps {
                    let mut a = AppStats::new(k.clone(), s.name, s.path);
                    a.total_in = s.total_in;
                    a.total_out = s.total_out;
                    a.history = s.history;
                    self.apps.insert(k, a);
                }
                self.total_history = saved.history;
            }
        }
    }

    pub fn save(&mut self) {
        if self.read_only {
            return;
        }
        let _ = std::fs::create_dir_all(&self.config_dir);
        if let Ok(text) = serde_json::to_string_pretty(&self.rules) {
            if let Err(e) = std::fs::write(self.rules_file(), text) {
                self.last_error = Some(format!("Couldn't save rules: {e}"));
            }
        }
        let saved = SavedTotals {
            apps: self
                .apps
                .iter()
                .filter(|(_, a)| a.total_in + a.total_out > 0)
                .map(|(k, a)| {
                    // Only histories with traffic in them are worth keeping.
                    let history = if a.history.is_empty() { History::default() } else { a.history.clone() };
                    (
                        k.clone(),
                        SavedApp { name: a.name.clone(), path: a.path.clone(), total_in: a.total_in, total_out: a.total_out, history },
                    )
                })
                .collect(),
            history: self.total_history.clone(),
        };
        if let Ok(text) = serde_json::to_string(&saved) {
            let _ = std::fs::write(self.totals_file(), text);
        }
        self.last_save = Instant::now();
    }

    /// Pushes the current rules to the OS and saves them.
    pub fn apply_policy(&mut self) {
        let policy = self.rules.policy();
        self.backend.apply_policy(&policy);
        self.status = self.backend.status();
    }

    /// Call after editing `rules`.
    pub fn rules_changed(&mut self) {
        self.apply_policy();
        self.save();
    }

    pub fn set_limit(&mut self, key: &str, dir: Dir, bytes_per_sec: u32) {
        let (path, name) = self.path_name(key);
        self.rules.set_limit(&path, &name, dir, bytes_per_sec);
        self.rules_changed();
    }

    pub fn toggle_limit(&mut self, key: &str, dir: Dir, on: bool) -> bool {
        let ok = self.rules.toggle_limit(key, dir, on);
        if ok {
            self.rules_changed();
        }
        ok
    }

    pub fn set_fw(&mut self, key: &str, dir: Dir, action: Option<FwAction>) {
        let (path, name) = self.path_name(key);
        self.rules.set_fw(&path, &name, dir, action);
        self.rules_changed();
    }

    pub fn path_name(&self, key: &str) -> (String, String) {
        match self.apps.get(key) {
            Some(a) => (a.path.clone(), a.name.clone()),
            None => {
                let r = self.rules.rules.iter().find(|r| r.key() == key);
                r.map(|r| (r.app_path.clone(), r.app_name.clone())).unwrap_or((key.to_string(), key.to_string()))
            }
        }
    }

    pub fn request_elevation(&mut self) -> Result<(), String> {
        self.save();
        self.backend.request_elevation()
    }

    pub fn reset_totals(&mut self, key: Option<&str>) {
        for (k, a) in self.apps.iter_mut() {
            if key.map_or(true, |key| key == k) {
                a.total_in = 0;
                a.total_out = 0;
            }
        }
        self.save();
    }

    /// Polls the backend when a tick is due. Returns true when new numbers arrived.
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let dt = match self.last_tick {
            Some(t) if now.duration_since(t) < TICK => return false,
            Some(t) => now.duration_since(t).as_secs_f64(),
            None => TICK.as_secs_f64(),
        };
        self.last_tick = Some(now);
        let poll = self.backend.poll();
        let local = poll.local;
        let adapters = poll.adapters;
        self.status = self.backend.status();

        // pid -> app
        let mut pid_app: HashMap<u32, AppKey> = HashMap::new();
        let mut previous: HashMap<AppKey, Vec<ConnInfo>> = HashMap::new();
        for a in self.apps.values_mut() {
            a.pids.clear();
            previous.insert(a.key.clone(), std::mem::take(&mut a.connections));
            a.running = false;
        }
        for p in &poll.processes {
            let (key, path) = match &p.path {
                Some(path) => (app_key(path), path.clone()),
                None => (app_key(&p.name), p.name.clone()),
            };
            // Friendly name ("Brave Browser") once per app, also for apps loaded from saved totals.
            let needs_name = self.apps.get(&key).map_or(true, |a| !a.name_checked);
            if needs_name {
                let friendly = p.path.as_deref().and_then(|pp| self.backend.app_display_name(pp));
                let fallback = p.name.trim_end_matches(".exe").trim_end_matches(".EXE").to_string();
                let a = self
                    .apps
                    .entry(key.clone())
                    .or_insert_with(|| AppStats::new(key.clone(), fallback.clone(), path.clone()));
                a.name = friendly.unwrap_or(fallback);
                a.name_checked = true;
            }
            let a = self.apps.get_mut(&key).unwrap();
            if a.path != path && p.path.is_some() {
                a.path = path;
            }
            a.running = true;
            if !a.pids.contains(&p.pid) {
                a.pids.push(p.pid);
            }
            pid_app.insert(p.pid, key);
        }
        for c in poll.connections {
            if let Some(a) = pid_app.get(&c.pid).and_then(|k| self.apps.get_mut(k)) {
                a.connections.push(c);
            }
        }
        let mut delta: HashMap<AppKey, (u64, u64)> = HashMap::new();
        for s in &poll.traffic {
            if let Some(k) = pid_app.get(&s.pid) {
                let d = delta.entry(k.clone()).or_default();
                d.0 += s.bytes_in;
                d.1 += s.bytes_out;
            }
        }
        let clock = clock_seconds();
        let (mut all_in, mut all_out) = (0u64, 0u64);
        for (k, a) in self.apps.iter_mut() {
            let (din, dout) = delta.get(k).copied().unwrap_or((0, 0));
            all_in += din;
            all_out += dout;
            a.total_in += din;
            a.total_out += dout;
            a.session_in += din;
            a.session_out += dout;
            a.meter_in.add(din, dt);
            a.meter_out.add(dout, dt);
            a.rate_in = a.meter_in.rate();
            a.rate_out = a.meter_out.rate();
            if a.running || !a.history.buckets.is_empty() {
                a.history.add(clock, din, dout);
            }
            if !a.connections.is_empty() || din + dout > 0 {
                a.last_active = Some(now);
            }
            // A connection that disappears stays listed as "Closed" for LINGER, like the
            // driver's connection table.
            let same = |x: &ConnInfo, y: &ConnInfo| x.proto == y.proto && x.local == y.local && x.remote == y.remote;
            if let Some(old) = previous.remove(k) {
                for mut c in old.into_iter().filter(|c| c.state != CLOSED) {
                    if !a.connections.iter().any(|n| same(n, &c)) {
                        c.state = CLOSED.into();
                        a.closed.push((c, now));
                    }
                }
            }
            let open = a.connections.clone();
            a.closed.retain(|(c, t)| now.duration_since(*t) <= LINGER && !open.iter().any(|n| same(n, c)));
            a.connections.sort_by(|x, y| (x.proto, x.local.port()).cmp(&(y.proto, y.local.port())));
            a.connections.extend(a.closed.iter().map(|(c, _)| c.clone()));
        }
        // Without per-app counting, the computer's totals come from the network adapters.
        let per_app = self.status.monitor.is_ok();
        self.totals_measured = per_app || adapters.is_some();
        let (comp_in, comp_out) = match adapters {
            Some(a) if !per_app => a,
            _ => (all_in, all_out),
        };
        self.session_total.0 += comp_in;
        self.session_total.1 += comp_out;
        self.total_meter.0.add(comp_in, dt);
        self.total_meter.1.add(comp_out, dt);
        self.total_rate = (self.total_meter.0.rate(), self.total_meter.1.rate());
        self.zone_meters[0].add(all_in.saturating_sub(local.0), dt);
        self.zone_meters[1].add(all_out.saturating_sub(local.1), dt);
        self.zone_meters[2].add(local.0, dt);
        self.zone_meters[3].add(local.1, dt);
        self.internet_rate = (self.zone_meters[0].rate(), self.zone_meters[1].rate());
        self.local_rate = (self.zone_meters[2].rate(), self.zone_meters[3].rate());
        self.total_history.add(clock, comp_in, comp_out);

        if self.last_save.elapsed() >= SAVE_EVERY {
            self.save();
        }
        true
    }

    pub fn shutdown(&mut self) {
        self.save();
        self.backend.shutdown();
    }
}
