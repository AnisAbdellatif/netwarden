//! The engine: polls a backend, keeps per-app traffic numbers and history, owns the rules
//! and pushes the policy to the backend. The UI reads and edits it; it never calls the OS.

use crate::backend::{BackendStatus, ConnInfo, NetBackend};
use crate::ledger::{local_day, DailyLedger, RETENTION_DAYS};
use crate::meter::{History, RateMeter};
use crate::rules::{app_key, AppKey, Dir, FwAction, Policy, RuleSet};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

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
    /// Faster-moving rates (about 2 s) for the priority controller.
    ctl_rate: [f64; 2],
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
    /// Local day of the last traffic, or of being seen running.
    last_day: i32,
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
            ctl_rate: [0.0; 2],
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
            last_day: 0,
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
    #[serde(default)]
    last_day: i32,
}

pub struct Engine {
    backend: Box<dyn NetBackend>,
    pub rules: RuleSet,
    pub overlay: Policy,
    pub ledger: DailyLedger,
    pub utc_offset_secs: i64,
    pub apps: BTreeMap<AppKey, AppStats>,
    /// Whole-computer history.
    pub total_history: History,
    total_meter: (RateMeter, RateMeter),
    pub total_rate: (f64, f64),
    /// What crosses the network adapters, when the backend reports it (else the apps' sum).
    line_meter: (RateMeter, RateMeter),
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
    last_heartbeat: Option<Instant>,
    last_save: Instant,
    config_dir: PathBuf,
    /// Modification time of rules.json as we last wrote or read it.
    rules_mtime: Option<SystemTime>,
    /// Rules changed here and not yet written. Only then is rules.json written, so a save
    /// never overwrites an edit another process (the CLI) made since our last read.
    rules_dirty: bool,
    /// How many times rules.json was reloaded after an outside edit.
    pub reloads: u32,
    read_only: bool,
    pub last_error: Option<String>,
    priority: crate::priority::Controller,
    /// Caps priority puts on lower-priority apps right now.
    pub priority_caps: crate::priority::Caps,
    /// Apps currently blocked because their usage reached their configured quota.
    quota_blocked: std::collections::BTreeSet<AppKey>,
}

impl Engine {
    pub fn new(backend: Box<dyn NetBackend>, read_only: bool) -> Self {
        let dir = backend.config_dir();
        Self::with_config_dir(backend, read_only, dir)
    }

    pub fn with_config_dir(backend: Box<dyn NetBackend>, read_only: bool, config_dir: PathBuf) -> Self {
        let status = backend.status();
        let mut e = Engine {
            backend,
            rules: RuleSet::default(),
            overlay: Policy::default(),
            ledger: DailyLedger::default(),
            utc_offset_secs: 0,
            apps: BTreeMap::new(),
            total_history: History::default(),
            total_meter: Default::default(),
            total_rate: (0.0, 0.0),
            line_meter: Default::default(),
            zone_meters: Default::default(),
            internet_rate: (0.0, 0.0),
            local_rate: (0.0, 0.0),
            totals_measured: false,
            session_total: (0, 0),
            status,
            last_tick: None,
            last_heartbeat: None,
            last_save: Instant::now(),
            config_dir,
            rules_mtime: None,
            rules_dirty: false,
            reloads: 0,
            read_only,
            last_error: None,
            priority: Default::default(),
            priority_caps: Default::default(),
            quota_blocked: Default::default(),
        };
        e.load();
        e.apply_policy();
        e
    }

    pub fn status(&self) -> &BackendStatus {
        &self.status
    }

    /// The backend's own health checks (see [`NetBackend::checks`]).
    pub fn backend_checks(&self) -> Vec<crate::doctor::Check> {
        self.backend.checks()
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
    fn rules_file_mtime(&self) -> Option<SystemTime> {
        std::fs::metadata(self.rules_file()).and_then(|m| m.modified()).ok()
    }
    fn totals_file(&self) -> PathBuf {
        self.config_dir.join("totals.json")
    }

    fn load(&mut self) {
        let daily = self.config_dir.join("daily.json");
        match std::fs::read_to_string(&daily) {
            Ok(text) => match serde_json::from_str(&text) {
                Ok(ledger) => self.ledger = ledger,
                Err(e) => self.last_error = Some(format!("Cannot read daily usage: {e}{}", self.keep_bad(&daily))),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => self.last_error = Some(format!("Cannot read daily usage: {e}")),
        }
        self.rules_mtime = self.rules_file_mtime();
        match RuleSet::load(&self.rules_file()) {
            Ok(r) => self.rules = r,
            Err(e) => {
                // Moved aside (only when readable, i.e. a parse error) so the next edit can't overwrite it.
                let kept = if std::fs::read_to_string(self.rules_file()).is_ok() { self.keep_bad(&self.rules_file()) } else { String::new() };
                self.last_error = Some(format!("Couldn't read saved rules: {e}{kept}"))
            }
        }
        match std::fs::read_to_string(self.totals_file()).map(|t| serde_json::from_str::<SavedTotals>(&t)) {
            Ok(Ok(saved)) => {
                let today = local_day(clock_seconds() as i64, self.utc_offset_secs);
                for (k, s) in saved.apps {
                    let mut a = AppStats::new(k.clone(), s.name, s.path);
                    a.total_in = s.total_in;
                    a.total_out = s.total_out;
                    a.history = s.history;
                    // Files from older versions count as seen today.
                    a.last_day = if s.last_day == 0 { today } else { s.last_day };
                    self.apps.insert(k, a);
                }
                self.total_history = saved.history;
            }
            Ok(Err(e)) => {
                self.last_error = Some(format!("Cannot read usage totals: {e}{}", self.keep_bad(&self.totals_file())))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => self.last_error = Some(format!("Cannot read usage totals: {e}")),
        }
    }

    /// Moves an unreadable file aside to `<name>.bad` (before the next save replaces it); the
    /// note for the error message.
    fn keep_bad(&self, path: &Path) -> String {
        if self.read_only {
            return String::new();
        }
        let mut bad = path.as_os_str().to_owned();
        bad.push(".bad");
        match crate::fsuser::as_user(&self.config_dir, || std::fs::rename(path, &bad)) {
            Ok(()) => format!(" (kept as {})", Path::new(&bad).display()),
            Err(_) => String::new(),
        }
    }

    pub fn save(&mut self) {
        if self.read_only {
            return;
        }
        let _ = crate::fsuser::as_user(&self.config_dir, || std::fs::create_dir_all(&self.config_dir));
        if self.rules_dirty {
            match self.rules.save(&self.rules_file()) {
                Ok(()) => {
                    self.rules_mtime = self.rules_file_mtime();
                    self.rules_dirty = false;
                }
                Err(e) => self.last_error = Some(format!("Couldn't save rules: {e}")),
            }
        }
        let today = local_day(clock_seconds() as i64, self.utc_offset_secs);
        let rules = &self.rules;
        self.apps.retain(|k, a| a.running || today - a.last_day <= RETENTION_DAYS || rules.rules.iter().any(|r| r.key() == *k));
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
                        SavedApp { name: a.name.clone(), path: a.path.clone(), total_in: a.total_in, total_out: a.total_out, history, last_day: a.last_day },
                    )
                })
                .collect(),
            history: self.total_history.clone(),
        };
        let result = crate::fsuser::as_user(&self.config_dir, || {
            crate::fsuser::write_atomic(&self.totals_file(), &serde_json::to_vec(&saved)?)
        });
        if let Err(e) = result {
            self.last_error = Some(format!("Cannot save usage totals: {e}"));
        }
        let result = crate::fsuser::as_user(&self.config_dir, || {
            crate::fsuser::write_atomic(&self.config_dir.join("daily.json"), &serde_json::to_vec(&self.ledger)?)
        });
        if let Err(e) = result {
            self.last_error = Some(format!("Cannot save daily usage: {e}"));
        }
        self.last_save = Instant::now();
    }

    /// Pushes the current rules to the OS and saves them.
    pub fn apply_policy(&mut self) {
        let mut policy = self.rules.policy();
        crate::rules::merge_overlay(&mut policy, &self.overlay, self.rules.blocker_on, self.rules.limiter_on);
        if self.rules.priority_on {
            crate::priority::merge(&mut policy, &self.priority_caps, |k| self.path_name(k).0);
        }
        if self.rules.quota_on {
            self.quota_blocked = self.exceeded_quotas();
            for key in &self.quota_blocked {
                if let Some(app) = policy.apps.iter_mut().find(|a| a.key == *key) {
                    app.deny_in = true;
                    app.deny_out = true;
                } else {
                    policy.apps.push(crate::rules::AppPolicy {
                        key: key.clone(),
                        path: self.path_name(key).0,
                        limit_in: None,
                        limit_out: None,
                        deny_in: true,
                        deny_out: true,
                    });
                }
            }
        } else {
            self.quota_blocked.clear();
        }
        self.backend.apply_policy(&policy);
        self.status = self.backend.status();
    }

    /// Installs rules already saved by a checked file transaction, without writing them again.
    pub fn accept_saved_rules(&mut self, rules: RuleSet) -> Result<(), String> {
        if self.read_only {
            return Err("watch-only mode".into());
        }
        self.rules = rules;
        self.rules_mtime = self.rules_file_mtime();
        self.rules_dirty = false;
        self.apply_policy();
        Ok(())
    }

    /// Call after editing `rules`.
    pub fn rules_changed(&mut self) {
        self.rules_dirty = true;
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
        self.update_quotas();
        self.save();
    }

    /// Polls the backend when a tick is due. Returns true when new numbers arrived.
    pub fn tick(&mut self) -> bool {
        self.tick_inner(true)
    }

    /// Polls using the last checked rules; the caller owns external rule validation.
    pub fn tick_without_rule_reload(&mut self) -> bool {
        self.tick_inner(false)
    }

    fn tick_inner(&mut self, reload: bool) -> bool {
        let now = Instant::now();
        let dt = match self.last_tick {
            Some(t) if now.duration_since(t) < TICK => return false,
            Some(t) => now.duration_since(t).as_secs_f64(),
            None => TICK.as_secs_f64(),
        };
        self.last_tick = Some(now);
        if reload { self.reload_rules_if_edited(); }
        if !self.read_only && self.last_heartbeat.is_none_or(|t| now.duration_since(t) >= crate::backend::HEARTBEAT) {
            self.backend.heartbeat();
            self.last_heartbeat = Some(now);
        }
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
        let day = local_day(clock as i64, self.utc_offset_secs);
        self.ledger.prune_at(day, RETENTION_DAYS);
        let (mut all_in, mut all_out) = (0u64, 0u64);
        for (k, a) in self.apps.iter_mut() {
            let (din, dout) = delta.get(k).copied().unwrap_or((0, 0));
            if din != 0 || dout != 0 {
                self.ledger.add(day, k, din, dout);
            }
            all_in += din;
            all_out += dout;
            if a.running || din + dout > 0 {
                a.last_day = day;
            }
            a.total_in += din;
            a.total_out += dout;
            a.session_in += din;
            a.session_out += dout;
            a.meter_in.add(din, dt);
            a.meter_out.add(dout, dt);
            a.rate_in = a.meter_in.rate();
            a.rate_out = a.meter_out.rate();
            for (r, d) in a.ctl_rate.iter_mut().zip([din, dout]) {
                *r = 0.5 * *r + 0.5 * d as f64 / dt;
            }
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
            if !a.closed.is_empty() {
                let open = &a.connections;
                a.closed.retain(|(c, t)| now.duration_since(*t) <= LINGER && !open.iter().any(|n| same(n, c)));
            }
            a.connections.sort_by(|x, y| (x.proto, x.local.port()).cmp(&(y.proto, y.local.port())));
            a.connections.extend(a.closed.iter().map(|(c, _)| c.clone()));
        }
        // Without per-app counting, the computer's totals come from the network adapters.
        let per_app = self.status.monitor.is_ok();
        self.totals_measured = per_app || adapters.is_some();
        let line = adapters.unwrap_or((all_in, all_out));
        self.line_meter.0.add(line.0, dt);
        self.line_meter.1.add(line.1, dt);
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
        self.update_priority(dt);
        self.update_quotas();

        if self.last_save.elapsed() >= SAVE_EVERY {
            self.save();
        }
        true
    }

    /// Picks up edits made to rules.json by another process (the CLI). On a parse error the
    /// old rules stay and `last_error` says why.
    fn reload_rules_if_edited(&mut self) {
        let mtime = self.rules_file_mtime();
        if mtime.is_none() || mtime == self.rules_mtime {
            return;
        }
        self.rules_mtime = mtime;
        match RuleSet::load(&self.rules_file()) {
            Ok(r) => {
                self.rules = r;
                self.reloads += 1;
                self.apply_policy();
            }
            Err(e) => self.last_error = Some(format!("Couldn't read saved rules: {e}")),
        }
    }

    pub fn set_priority(&mut self, key: &str, level: Option<crate::rules::Priority>) {
        let (path, name) = self.path_name(key);
        self.rules.set_priority(&path, &name, level);
        self.rules_changed();
    }

    /// Recomputes the priority caps and pushes them when they moved enough.
    fn update_priority(&mut self, dt: f64) {
        use crate::priority::{allocate, differs, Caps};
        let on = self.rules.priority_on && !self.read_only && self.rules.rules.iter().any(|r| r.enabled && r.is_priority());
        let cap = self.priority.capacity(&self.rules.priority, [self.line_meter.0.rate(), self.line_meter.1.rate()], dt, on);
        let mut caps = Caps::new();
        if on {
            for d in 0..2 {
                let apps: Vec<_> = self
                    .apps
                    .values()
                    .map(|a| {
                        let level = self.rules.effective_priority(&a.key).unwrap_or_default();
                        (a.key.clone(), level, a.ctl_rate[d])
                    })
                    .collect();
                for (key, v) in allocate(&apps, cap[d]) {
                    let e = caps.entry(key).or_default();
                    if d == 0 { e.0 = Some(v) } else { e.1 = Some(v) }
                }
            }
        }
        if differs(&self.priority_caps, &caps) {
            self.priority_caps = caps;
            self.apply_policy();
        }
    }

    fn exceeded_quotas(&self) -> std::collections::BTreeSet<AppKey> {
        if !self.rules.quota_on || self.read_only {
            return Default::default();
        }
        self.rules
            .quotas
            .iter()
            .filter_map(|(key, &budget)| {
                if budget == 0 {
                    return None;
                }
                let app = self.apps.get(key)?;
                let used = app.total_in.saturating_add(app.total_out);
                (used >= budget).then(|| key.clone())
            })
            .collect()
    }

    fn update_quotas(&mut self) {
        let exceeded = self.exceeded_quotas();
        if exceeded != self.quota_blocked {
            self.quota_blocked = exceeded;
            self.apply_policy();
        }
    }

    pub fn shutdown(&mut self) {
        self.save();
        self.backend.shutdown();
    }
}

/// Exclusive claim on enforcing rules, held for the life of the process (the OS drops it on exit).
pub struct EnforcerLock(#[allow(dead_code)] LockHandle);
#[cfg(windows)]
type LockHandle = std::os::windows::io::OwnedHandle;
#[cfg(target_os = "macos")]
type LockHandle = std::net::UdpSocket;
#[cfg(not(any(windows, target_os = "macos")))]
type LockHandle = std::fs::File;

const BUSY: &str = "NetWarden is already enforcing rules (the app or another netwarden run)";

impl EnforcerLock {
    pub fn acquire(_dir: &std::path::Path) -> Result<Self, String> {
        #[cfg(windows)]
        {
            use std::os::windows::io::FromRawHandle;
            #[link(name = "kernel32")]
            extern "system" {
                fn CreateMutexW(attrs: *const std::ffi::c_void, owner: i32, name: *const u16) -> *mut std::ffi::c_void;
                fn GetLastError() -> u32;
            }
            // Exclusivity is the named object's lifetime, not thread ownership of the mutex.
            let name: Vec<_> = "Global\\NetWarden-Enforcer\0".encode_utf16().collect();
            let raw = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
            let code = unsafe { GetLastError() };
            // Access denied: an elevated process (or another user) made it, so it exists.
            if raw.is_null() && code == 5 { return Err(BUSY.into()); }
            if raw.is_null() { return Err(std::io::Error::from_raw_os_error(code as i32).to_string()); }
            let handle = unsafe { LockHandle::from_raw_handle(raw) };
            if code == 183 { return Err(BUSY.into()); } // ERROR_ALREADY_EXISTS
            Ok(Self(handle))
        }
        #[cfg(target_os = "macos")]
        {
            // The extension's controllers are unprivileged users; use a kernel-owned name
            // that cannot be unlinked by one user while another holds it. No data is exchanged.
            LockHandle::bind((std::net::Ipv4Addr::LOCALHOST, 47839)).map(Self).map_err(|e| {
                if e.kind() == std::io::ErrorKind::AddrInUse { format!("{BUSY} or port 47839 is occupied") } else { e.to_string() }
            })
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            use std::fs::{OpenOptions, TryLockError};
            let lock = |file: std::fs::File, path: &std::path::Path| match file.try_lock() {
                Ok(()) => Ok(Self(file)),
                Err(TryLockError::WouldBlock) => Err(BUSY.to_string()),
                Err(TryLockError::Error(e)) => Err(format!("{}: {e}", path.display())),
            };
            // System-wide like the nft table and ifb devices. Only root creates it in /run, so no
            // one else can unlink it while it's held. A non-root process can't enforce: it only
            // checks it (any error = nobody to ask) and then claims its config folder as before.
            #[cfg(target_os = "linux")]
            {
                let path = std::path::Path::new("/run/netwarden-enforcer.lock");
                let root = crate::fsuser::is_root();
                let file = OpenOptions::new().read(true).write(root).create(root).truncate(false).open(path);
                match file {
                    Ok(f) if root => return lock(f, path),
                    Ok(f) => drop(lock(f, path)?),
                    Err(e) if root => return Err(format!("{}: {e}", path.display())),
                    Err(_) => {}
                }
            }
            let dir = _dir;
            crate::fsuser::as_user(dir, || std::fs::create_dir_all(dir)).map_err(|e| format!("{}: {e}", dir.display()))?;
            let path = dir.join("enforcer.lock");
            let file = crate::fsuser::as_user(dir, || OpenOptions::new().create(true).write(true).truncate(false).open(&path))
                .map_err(|e| format!("{}: {e}", path.display()))?;
            lock(file, &path)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::NullBackend;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nw-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn engine(dir: &PathBuf) -> Engine {
        Engine::with_config_dir(Box::new(NullBackend { reason: "test".into() }), true, dir.clone())
    }

    #[test]
    fn daily_usage_survives_totals_reset_and_reload() {
        struct Traffic(NullBackend);
        impl NetBackend for Traffic {
            fn status(&self) -> crate::BackendStatus { self.0.status() }
            fn poll(&mut self) -> crate::PollResult {
                crate::PollResult {
                    processes: vec![crate::ProcInfo { pid: 1, name: "app".into(), path: None }],
                    traffic: vec![crate::TrafficSample { pid: 1, bytes_in: 3, bytes_out: 4 }],
                    ..Default::default()
                }
            }
            fn apply_policy(&mut self, _: &Policy) {}
            fn request_elevation(&mut self) -> Result<(), String> { Ok(()) }
            fn config_dir(&self) -> PathBuf { self.0.config_dir() }
        }
        let dir = temp("daily-usage");
        let mut e = Engine::with_config_dir(Box::new(Traffic(NullBackend { reason: "test".into() })), false, dir.clone());
        e.utc_offset_secs = 86_400;
        let before = local_day(clock_seconds() as i64, e.utc_offset_secs);
        e.tick();
        let after = local_day(clock_seconds() as i64, e.utc_offset_secs);
        assert_eq!(e.ledger.sum(Some("app"), before, after), (3, 4));
        e.reset_totals(Some("app"));
        assert_eq!(e.apps["app"].total_in, 0);
        assert_eq!(engine(&dir).ledger.sum(None, before, after), (3, 4));
        assert!(!dir.join("daily.json.tmp").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reloads_rules_edited_outside() {
        let dir = temp("reload");
        let path = dir.join("rules.json");
        let mut e = engine(&dir);
        let mut rs = RuleSet::default();
        rs.set_limit("/bin/a", "a", Dir::In, 1000);
        rs.save(&path).unwrap();
        e.tick();
        assert_eq!((e.rules.rules.len(), e.reloads), (1, 1));
        // Our own write is not an outside edit.
        e.read_only = false;
        e.set_limit("/bin/b", Dir::Out, 5);
        // Past TICK; a broken file keeps the old rules and reports the error.
        std::thread::sleep(TICK + Duration::from_millis(100));
        e.tick();
        assert_eq!((e.rules.rules.len(), e.reloads), (2, 1));
        std::fs::write(&path, "{").unwrap();
        std::thread::sleep(TICK + Duration::from_millis(100));
        e.tick();
        assert_eq!((e.rules.rules.len(), e.reloads), (2, 1));
        assert!(e.last_error.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn periodic_save_keeps_outside_edits() {
        let dir = temp("keep");
        let path = dir.join("rules.json");
        let mut e = engine(&dir);
        e.read_only = false;
        let mut rs = RuleSet::default();
        rs.set_limit("/bin/a", "a", Dir::In, 1000);
        rs.save(&path).unwrap(); // written after the engine's last read, before its save
        e.save();
        assert_eq!(RuleSet::load(&path).unwrap().rules.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unreadable_totals_are_reported_and_kept_aside() {
        let dir = temp("totals");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("totals.json"), "{\"apps\":{").unwrap();
        let mut e = Engine::with_config_dir(Box::new(NullBackend { reason: "test".into() }), false, dir.clone());
        assert!(e.last_error.as_deref().is_some_and(|m| m.contains("totals")));
        assert_eq!(std::fs::read_to_string(dir.join("totals.json.bad")).unwrap(), "{\"apps\":{");
        e.save();
        let text = std::fs::read_to_string(dir.join("totals.json")).unwrap();
        assert!(serde_json::from_str::<SavedTotals>(&text).is_ok());
        assert!(!std::fs::read_dir(&dir).unwrap().any(|f| f.unwrap().path().extension().is_some_and(|x| x == "tmp")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_rules_are_kept_aside() {
        let dir = temp("badrules");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("rules.json"), "{").unwrap();
        let mut e = Engine::with_config_dir(Box::new(NullBackend { reason: "t".into() }), false, dir.clone());
        assert!(e.last_error.as_deref().is_some_and(|m| m.contains("rules.json.bad")));
        e.set_limit("/a", Dir::In, 1000);
        assert_eq!(std::fs::read_to_string(dir.join("rules.json.bad")).unwrap(), "{");
        assert_eq!(RuleSet::load(&dir.join("rules.json")).unwrap().rules.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_idle_apps_are_dropped() {
        let dir = temp("idle");
        std::fs::create_dir_all(&dir).unwrap();
        let today = local_day(clock_seconds() as i64, 0);
        let app = |d: Option<i32>| {
            let day = d.map_or(String::new(), |d| format!(",\"last_day\":{d}"));
            format!("{{\"name\":\"n\",\"path\":\"p\",\"total_in\":5,\"total_out\":0{day}}}")
        };
        let totals = format!(
            "{{\"apps\":{{\"/old\":{},\"/fresh\":{},\"/ruled\":{},\"/legacy\":{}}}}}",
            app(Some(today - 100)), app(Some(today - 1)), app(Some(today - 100)), app(None)
        );
        std::fs::write(dir.join("totals.json"), totals).unwrap();
        let mut rs = RuleSet::default();
        rs.set_limit("/ruled", "r", Dir::In, 1000);
        rs.save(&dir.join("rules.json")).unwrap();
        let check = |e: &Engine| {
            for k in ["/fresh", "/ruled", "/legacy"] {
                assert!(e.apps.contains_key(k), "{k}");
            }
            assert!(!e.apps.contains_key("/old"));
        };
        let mut e = Engine::with_config_dir(Box::new(NullBackend { reason: "t".into() }), false, dir.clone());
        e.save();
        check(&e);
        check(&Engine::with_config_dir(Box::new(NullBackend { reason: "t".into() }), false, dir.clone()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn heartbeats_only_when_enforcing_and_every_heartbeat_period() {
        use std::sync::atomic::{AtomicU32, Ordering};
        use std::sync::Arc;
        struct Beats(Arc<AtomicU32>, NullBackend);
        impl NetBackend for Beats {
            fn status(&self) -> crate::BackendStatus { self.1.status() }
            fn poll(&mut self) -> crate::PollResult { Default::default() }
            fn apply_policy(&mut self, _: &crate::Policy) {}
            fn request_elevation(&mut self) -> Result<(), String> { Ok(()) }
            fn config_dir(&self) -> PathBuf { self.1.config_dir() }
            fn heartbeat(&mut self) { self.0.fetch_add(1, Ordering::SeqCst); }
        }
        let run = |read_only| {
            let dir = temp(&format!("beat-{read_only}"));
            let n = Arc::new(AtomicU32::new(0));
            let b = Beats(n.clone(), NullBackend { reason: "test".into() });
            let mut e = Engine::with_config_dir(Box::new(b), read_only, dir.clone());
            e.tick();
            std::thread::sleep(TICK + Duration::from_millis(100));
            e.tick(); // a tick later, still within HEARTBEAT
            let _ = std::fs::remove_dir_all(&dir);
            n.load(Ordering::SeqCst)
        };
        assert_eq!(run(true), 0);
        assert_eq!(run(false), 1);
    }

    #[test]
    fn enforcer_lock_is_exclusive() {
        let dir = temp("lock");
        #[cfg(target_os = "linux")]
        if !crate::fsuser::is_root() { return; }
        let first = EnforcerLock::acquire(&dir).unwrap();
        assert!(EnforcerLock::acquire(&dir.join("other")).is_err());
        drop(first);
        assert!(EnforcerLock::acquire(&dir).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
