uniffi::setup_scaffolding!();

mod backup;
mod conditions;

use conditions::CondStore;
pub use conditions::{
    BudgetPeriod, BudgetStatus, CondAction, CondRule, DayUsage, DeviceContext, NetKind, Trigger,
};
mod domains;
pub use domains::{DnsStats, DomainRule, HostList, HostSeen};

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Down,
    Up,
    Both,
}

#[derive(uniffi::Enum, Clone, Debug, PartialEq, Eq)]
pub enum Feature {
    Active,
    Idle,
    NeedsAdmin,
    Unavailable { reason: String },
}

impl From<&netcore::FeatureState> for Feature {
    fn from(s: &netcore::FeatureState) -> Self {
        match s {
            netcore::FeatureState::Active => Feature::Active,
            netcore::FeatureState::Idle => Feature::Idle,
            netcore::FeatureState::NeedsAdmin => Feature::NeedsAdmin,
            netcore::FeatureState::Unavailable(reason) => Feature::Unavailable {
                reason: reason.clone(),
            },
        }
    }
}

#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct AppInfo {
    pub package_name: String,
    pub label: String,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct AppRow {
    pub key: String,
    pub name: String,
    pub package_name: String,
    pub rate_down: f64,
    pub rate_up: f64,
    pub total_down: u64,
    pub total_up: u64,
    pub connections: u32,
    pub running: bool,
    pub blocked: bool,
    pub limit_down: Option<u32>,
    pub limit_up: Option<u32>,
    #[uniffi(default = 0)]
    pub cond_rules: u32,
    #[uniffi(default = false)]
    pub cond_blocking: bool,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct RuleRow {
    pub key: String,
    pub name: String,
    pub package_name: String,
    pub blocked: bool,
    pub limit_down: Option<u32>,
    pub limit_up: Option<u32>,
    #[uniffi(default = 0)]
    pub cond_rules: u32,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub apps: Vec<AppRow>,
    pub rate_down: f64,
    pub rate_up: f64,
    pub vpn_running: bool,
    pub monitor: Feature,
    pub firewall: Feature,
    pub limiter: Feature,
    pub blocker_on: bool,
    pub limiter_on: bool,
    pub last_error: Option<String>,
    pub internet_down: f64,
    pub internet_up: f64,
    pub local_down: f64,
    pub local_up: f64,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct Connection {
    pub proto: String,
    /// "ip:port", or "" when not connected.
    pub remote: String,
    pub state: String,
    pub host: Option<String>,
    #[uniffi(default = 0)]
    pub bytes_down: u64,
    #[uniffi(default = 0)]
    pub bytes_up: u64,
}

/// One history bucket (`netcore::meter::HISTORY_BUCKET_SECONDS` long), bytes/s.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct RatePoint {
    pub down: f32,
    pub up: f32,
}

#[uniffi::export(with_foreign)]
pub trait PlatformShim: Send + Sync {
    fn owner_uid(
        &self,
        protocol: i32,
        local_ip: String,
        local_port: u16,
        remote_ip: String,
        remote_port: u16,
    ) -> i32;
    fn app_for_uid(&self, uid: u32) -> Option<AppInfo>;
}

#[derive(Debug, uniffi::Error)]
pub enum CoreError {
    Message(String),
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoreError::Message(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for CoreError {}

#[derive(uniffi::Object)]
pub struct NetCore {
    engine: Mutex<netcore::Engine>,
    conditions: Mutex<CondStore>,
    context: Mutex<DeviceContext>,
    domains: Mutex<domains::DomainStore>,
}

impl NetCore {
    fn with_engine(mut engine: netcore::Engine) -> Arc<Self> {
        let dir = engine.config_dir().to_owned();
        let conditions = CondStore::load(&dir).unwrap_or_else(|e| {
            let kept = set_aside(&dir.join("conditions.json"));
            engine.last_error = Some(format!("Cannot read conditions: {e}{kept}"));
            CondStore::default()
        });
        let domains = domains::DomainStore::load(&dir).unwrap_or_else(|e| {
            let kept = set_aside(&dir.join("domains.json"));
            engine.last_error = Some(format!("Cannot read domain rules: {e}{kept}"));
            domains::DomainStore { dir: dir.clone(), ..Default::default() }
        });
        let domains = Mutex::new(domains);
        let core = Arc::new(Self {
            engine: Mutex::new(engine),
            conditions: Mutex::new(conditions),
            context: Mutex::default(),
            domains,
        });
        core.reevaluate(&mut core.lock());
        let weak = Arc::downgrade(&core);
        std::thread::spawn(move || {
            while let Some(core) = weak.upgrade() {
                {
                    let mut engine = core.lock();
                    engine.tick();
                    core.reevaluate(&mut engine);
                }
                drop(core);
                std::thread::sleep(netcore::engine::TICK);
            }
        });
        core
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, netcore::Engine> {
        self.engine.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[uniffi::export]
impl NetCore {
    #[uniffi::constructor]
    pub fn new(config_dir: String, shim: Arc<dyn PlatformShim>) -> Arc<Self> {
        #[cfg(target_os = "android")]
        {
            static INIT: std::sync::Once = std::sync::Once::new();
            INIT.call_once(|| {
                android_logger::init_once(
                    android_logger::Config::default()
                        .with_max_level(log::LevelFilter::Info)
                        .with_tag("NetWarden"),
                );
                let prev_hook = std::panic::take_hook();
                std::panic::set_hook(Box::new(move |info| {
                    log::error!("panic: {info}");
                    prev_hook(info);
                }));
            });

            struct AndroidShimAdapter(Arc<dyn PlatformShim>);
            impl netplatform::AndroidShim for AndroidShimAdapter {
                fn owner_uid(
                    &self,
                    protocol: i32,
                    local: std::net::SocketAddr,
                    remote: std::net::SocketAddr,
                ) -> i32 {
                    self.0.owner_uid(
                        protocol,
                        local.ip().to_string(),
                        local.port(),
                        remote.ip().to_string(),
                        remote.port(),
                    )
                }
                fn app_for_uid(&self, uid: u32) -> Option<(String, String)> {
                    self.0
                        .app_for_uid(uid)
                        .map(|info| (info.package_name, info.label))
                }
            }
            netplatform::set_android_shim(Arc::new(AndroidShimAdapter(shim)));
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = shim;
        }
        let backend = netplatform::create_backend(netplatform::BackendOptions::default());
        let engine = netcore::Engine::with_config_dir(backend, false, config_dir.into());
        Self::with_engine(engine)
    }

    pub fn start_vpn(&self, fd: i32) -> Result<(), CoreError> {
        #[cfg(target_os = "android")]
        {
            netplatform::start_vpn(fd).map_err(CoreError::Message)
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = fd;
            Err(CoreError::Message("Android only".into()))
        }
    }

    pub fn stop_vpn(&self) {
        #[cfg(target_os = "android")]
        {
            netplatform::stop_vpn();
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let engine = self.lock();
        let conditions = self.conditions.lock().unwrap_or_else(|e| e.into_inner());
        let mut apps: Vec<AppRow> = engine
            .apps
            .values()
            .map(|a| AppRow {
                key: a.key.clone(),
                name: a.name.clone(),
                package_name: a.path.clone(),
                rate_down: a.rate_in,
                rate_up: a.rate_out,
                total_down: a.total_in,
                total_up: a.total_out,
                connections: a.connections.len() as u32,
                running: a.running,
                blocked: engine.rules.effective_fw(&a.key, netcore::Dir::Out)
                    == Some(netcore::FwAction::Deny),
                limit_down: engine.rules.effective_limit(&a.key, netcore::Dir::In),
                limit_up: engine.rules.effective_limit(&a.key, netcore::Dir::Out),
                cond_rules: conditions.rules.iter().filter(|r| r.key == a.key).count() as u32,
                // The overlay's blocks apply only with the blocker on (merge_overlay).
                cond_blocking: engine.rules.blocker_on
                    && engine.overlay.get(&a.key).is_some_and(|p| p.deny_out),
            })
            .collect();

        apps.sort_by(|a, b| {
            let rate_a = a.rate_down + a.rate_up;
            let rate_b = b.rate_down + b.rate_up;
            rate_b
                .partial_cmp(&rate_a)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| (b.total_down + b.total_up).cmp(&(a.total_down + a.total_up)))
        });

        Snapshot {
            apps,
            rate_down: engine.total_rate.0,
            rate_up: engine.total_rate.1,
            vpn_running: vpn_running(),
            monitor: Feature::from(&engine.status().monitor),
            firewall: Feature::from(&engine.status().firewall),
            limiter: Feature::from(&engine.status().limiter),
            blocker_on: engine.rules.blocker_on,
            limiter_on: engine.rules.limiter_on,
            last_error: engine.last_error.clone(),
            internet_down: engine.internet_rate.0,
            internet_up: engine.internet_rate.1,
            local_down: engine.local_rate.0,
            local_up: engine.local_rate.1,
        }
    }

    pub fn rules(&self) -> Vec<RuleRow> {
        let engine = self.lock();
        let conditions = self.conditions.lock().unwrap_or_else(|e| e.into_inner());
        let mut cond_counts = std::collections::HashMap::<&str, u32>::new();
        for rule in &conditions.rules {
            *cond_counts.entry(&rule.key).or_default() += 1;
        }
        let mut seen = std::collections::HashSet::new();
        let mut rows = Vec::new();

        for r in &engine.rules.rules {
            if !r.enabled
                || !matches!(
                    r.kind,
                    netcore::RuleKind::Limit { .. } | netcore::RuleKind::Firewall { .. }
                )
            {
                continue;
            }
            let key = r.key();
            if !seen.insert(key.clone()) {
                continue;
            }
            let package_name = r.app_path.clone();
            let rule_name = engine
                .rules
                .rules
                .iter()
                .filter(|rule| rule.key() == key)
                .find_map(|rule| {
                    if !rule.app_name.is_empty() {
                        Some(rule.app_name.clone())
                    } else {
                        None
                    }
                });
            let name = rule_name
                .or_else(|| {
                    engine
                        .apps
                        .get(&key)
                        .filter(|a| !a.name.is_empty())
                        .map(|a| a.name.clone())
                })
                .unwrap_or_else(|| package_name.clone());

            let blocked =
                engine.rules.effective_fw(&key, netcore::Dir::Out) == Some(netcore::FwAction::Deny);
            let limit_down = engine.rules.effective_limit(&key, netcore::Dir::In);
            let limit_up = engine.rules.effective_limit(&key, netcore::Dir::Out);

            if !blocked && limit_down.is_none() && limit_up.is_none() {
                continue;
            }

            rows.push(RuleRow {
                cond_rules: cond_counts.remove(key.as_str()).unwrap_or(0),
                key,
                name,
                package_name,
                blocked,
                limit_down,
                limit_up,
            });
        }

        for rule in &conditions.rules {
            if let Some(cond_rules) = cond_counts.remove(rule.key.as_str()) {
                rows.push(RuleRow {
                    key: rule.key.clone(),
                    name: rule.name.clone(),
                    package_name: rule.package_name.clone(),
                    blocked: false,
                    limit_down: None,
                    limit_up: None,
                    cond_rules,
                });
            }
        }
        rows.sort_by_cached_key(|r| (r.name.to_lowercase(), r.key.clone()));
        rows
    }

    pub fn clear_rules(&self, key: String) {
        let mut engine = self.lock();
        {
            let mut store = self.conditions.lock().unwrap_or_else(|e| e.into_inner());
            let before = store.rules.len();
            store.rules.retain(|rule| rule.key != key);
            if store.rules.len() != before {
                store.save(&mut engine);
            }
        }
        self.reevaluate(&mut engine);
        engine.delete_rules(&key);
    }

    pub fn set_blocked(&self, key: String, blocked: bool) {
        let mut engine = self.lock();
        if blocked {
            engine.set_fw(&key, netcore::Dir::Both, Some(netcore::FwAction::Deny));
            ensure_blocker_on(&mut engine);
        } else {
            engine.set_fw(&key, netcore::Dir::Both, None);
        }
    }

    pub fn set_limit(&self, key: String, dir: Direction, bytes_per_sec: Option<u32>) {
        let mut engine = self.lock();
        match (dir, bytes_per_sec) {
            (Direction::Both, Some(bps)) => {
                engine.toggle_limit(&key, netcore::Dir::Both, false);
                engine.set_limit(&key, netcore::Dir::In, bps);
                engine.set_limit(&key, netcore::Dir::Out, bps);
            }
            (Direction::Both, None) => {
                engine.toggle_limit(&key, netcore::Dir::In, false);
                engine.toggle_limit(&key, netcore::Dir::Out, false);
                engine.toggle_limit(&key, netcore::Dir::Both, false);
            }
            (Direction::Down, Some(bps)) => {
                engine.set_limit(&key, netcore::Dir::In, bps);
            }
            (Direction::Down, None) => {
                engine.toggle_limit(&key, netcore::Dir::In, false);
            }
            (Direction::Up, Some(bps)) => {
                engine.set_limit(&key, netcore::Dir::Out, bps);
            }
            (Direction::Up, None) => {
                engine.toggle_limit(&key, netcore::Dir::Out, false);
            }
        }
    }

    pub fn set_blocker_on(&self, on: bool) {
        let mut engine = self.lock();
        engine.rules.blocker_on = on;
        engine.rules_changed();
    }

    pub fn set_limiter_on(&self, on: bool) {
        let mut engine = self.lock();
        engine.rules.limiter_on = on;
        engine.rules_changed();
    }

    pub fn reset_totals(&self, key: Option<String>) {
        let mut engine = self.lock();
        engine.reset_totals(key.as_deref());
    }

    pub fn connections(&self, key: String) -> Vec<Connection> {
        let engine = self.lock();
        let Some(a) = engine.apps.get(&key) else {
            return Vec::new();
        };
        a.connections
            .iter()
            .map(|c| {
                #[cfg(target_os = "android")]
                let (bytes_down, bytes_up) = c
                    .remote
                    .and_then(|remote| netplatform::flow_bytes(c.local, remote))
                    .unwrap_or((0, 0));
                #[cfg(not(target_os = "android"))]
                let (bytes_down, bytes_up) = (0, 0);

                Connection {
                    proto: c.proto.label().to_string(),
                    remote: c.remote.map(|r| r.to_string()).unwrap_or_default(),
                    state: c.state.clone(),
                    #[cfg(target_os = "android")]
                    host: c
                        .remote
                        .and_then(|remote| netplatform::host_for_flow(c.local, remote)),
                    #[cfg(not(target_os = "android"))]
                    host: None,
                    bytes_down,
                    bytes_up,
                }
            })
            .collect()
    }

    /// Oldest first; the whole device when `key` is None.
    pub fn history(&self, key: Option<String>) -> Vec<RatePoint> {
        let engine = self.lock();
        let h = match &key {
            Some(k) => match engine.apps.get(k) {
                Some(a) => &a.history,
                None => return Vec::new(),
            },
            None => &engine.total_history,
        };
        h.rates()
            .into_iter()
            .map(|(down, up)| RatePoint { down, up })
            .collect()
    }

    pub fn save(&self) {
        let mut engine = self.lock();
        engine.save();
    }
}

/// Moves an unreadable store to `<file>.bad`, so the next save can't destroy the user's rules;
/// the note for the error message.
fn set_aside(path: &std::path::Path) -> String {
    let mut bad = path.as_os_str().to_owned();
    bad.push(".bad");
    match std::fs::rename(path, &bad) {
        Ok(()) => format!(" (kept as {})", std::path::Path::new(&bad).display()),
        Err(_) => String::new(),
    }
}

/// Blocks (manual or conditional) only apply with the blocker on; adding one turns it on.
pub(crate) fn ensure_blocker_on(engine: &mut netcore::Engine) {
    if !engine.rules.blocker_on {
        engine.rules.blocker_on = true;
        engine.rules_changed();
    }
}

#[cfg(target_os = "android")]
fn vpn_running() -> bool {
    netplatform::vpn_running()
}
#[cfg(not(target_os = "android"))]
fn vpn_running() -> bool {
    false
}

static BITS: AtomicBool = AtomicBool::new(false);
static SI: AtomicBool = AtomicBool::new(false);

#[uniffi::export]
pub fn set_units_bits(bits: bool) {
    BITS.store(bits, Ordering::Relaxed);
}

#[uniffi::export]
pub fn set_units_si(si: bool) {
    SI.store(si, Ordering::Relaxed);
}

fn format_si_bytes(bytes: f64, bits: bool) -> String {
    let (val, labels) = if bits {
        (bytes * 8.0, ["bit", "kbit", "Mbit", "Gbit"])
    } else {
        (bytes, ["B", "KB", "MB", "GB"])
    };
    let mut scaled = val;
    let mut idx = 0;
    // 999.5 and up would print as "1000" of this unit.
    while scaled.abs() >= 999.5 && idx + 1 < labels.len() {
        scaled /= 1000.0;
        idx += 1;
    }
    let num = if scaled >= 100.0 || scaled == scaled.trunc() {
        format!("{:.0}", scaled)
    } else if scaled >= 10.0 {
        format!("{:.1}", scaled)
    } else {
        format!("{:.2}", scaled)
    };
    format!("{} {}", num, labels[idx])
}

#[uniffi::export]
pub fn format_rate(bytes_per_sec: f64) -> String {
    let bits = BITS.load(Ordering::Relaxed);
    if bytes_per_sec < 0.5 {
        return if bits { "0 b/s".into() } else { "0 B/s".into() };
    }
    if SI.load(Ordering::Relaxed) {
        format!("{}/s", format_si_bytes(bytes_per_sec, bits))
    } else {
        netcore::units::format_rate(bytes_per_sec, bits)
    }
}

#[uniffi::export]
pub fn format_bytes(bytes: f64) -> String {
    let bits = BITS.load(Ordering::Relaxed);
    if SI.load(Ordering::Relaxed) {
        format_si_bytes(bytes, bits)
    } else {
        netcore::units::format_bytes(bytes, bits)
    }
}

#[uniffi::export]
pub fn parse_rate(text: String) -> Option<u32> {
    netcore::units::parse_rate(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BITS and SI are process-wide: tests that set them take turns.
    static UNITS: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn test_facade() {
        let _units = UNITS.lock().unwrap_or_else(|e| e.into_inner());
        let temp_dir = std::env::temp_dir().join(format!("nw-test-facade-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let backend = Box::new(netcore::NullBackend {
            reason: "test".into(),
        });
        let engine = netcore::Engine::with_config_dir(backend, false, temp_dir.clone());
        let core = NetCore::with_engine(engine);

        let key_b = "com.example.beta";
        let key_a = "com.example.alpha";
        core.set_limit(key_b.into(), Direction::Down, Some(1000));
        core.set_blocked(key_a.into(), true);

        {
            let engine = core.lock();
            assert_eq!(
                engine.rules.effective_limit(key_b, netcore::Dir::In),
                Some(1000)
            );
            assert_eq!(
                engine.rules.effective_fw(key_a, netcore::Dir::Out),
                Some(netcore::FwAction::Deny)
            );
            assert!(engine.rules.blocker_on);
        }

        let rules = core.rules();
        assert_eq!(rules.len(), 2);
        assert_eq!(
            rules[0],
            RuleRow {
                key: key_a.into(),
                name: key_a.into(),
                package_name: key_a.into(),
                blocked: true,
                limit_down: None,
                limit_up: None,
                cond_rules: 0,
            }
        );
        assert_eq!(
            rules[1],
            RuleRow {
                key: key_b.into(),
                name: key_b.into(),
                package_name: key_b.into(),
                blocked: false,
                limit_down: Some(1000),
                limit_up: None,
                cond_rules: 0,
            }
        );

        core.clear_rules(key_a.into());
        let rules_after = core.rules();
        assert_eq!(rules_after.len(), 1);
        assert_eq!(rules_after[0].key, key_b);

        let snap = core.snapshot();
        assert_eq!(snap.internet_down, 0.0);
        assert_eq!(snap.internet_up, 0.0);
        assert_eq!(snap.local_down, 0.0);
        assert_eq!(snap.local_up, 0.0);

        set_units_bits(true);
        let rate_bits = format_rate(1000.0);
        assert!(rate_bits.contains("bit"));
        assert_eq!(format_rate(0.0), "0 b/s");
        set_units_bits(false);
        assert_eq!(format_rate(0.0), "0 B/s");

        assert!(parse_rate("500KB".into()).is_some());
        assert!(!format_rate(1000.0).is_empty());
        assert!(core.connections("nope".into()).is_empty());
        let _ = core.history(None);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_units_si_and_bits() {
        let _units = UNITS.lock().unwrap_or_else(|e| e.into_inner());
        set_units_si(false);
        set_units_bits(false);
        assert_eq!(format_bytes(1024.0), "1 KB");
        assert_eq!(format_bytes(1000.0), "1000 B");

        set_units_si(true);
        assert_eq!(format_bytes(1000.0), "1 KB");
        assert_eq!(format_bytes(1_500_000.0), "1.50 MB");
        assert_eq!(format_bytes(999_600.0), "1.00 MB");
        assert_eq!(format_bytes(999_400.0), "999 KB");
        assert_eq!(format_rate(0.0), "0 B/s");

        set_units_bits(true);
        assert_eq!(format_bytes(125.0), "1 kbit");
        assert_eq!(format_rate(125_000.0), "1 Mbit/s");
        assert_eq!(format_rate(0.0), "0 b/s");

        set_units_si(false);
        set_units_bits(false);
    }
}
