uniffi::setup_scaffolding!();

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
    engine: Arc<Mutex<netcore::Engine>>,
}

impl NetCore {
    fn with_engine(engine: netcore::Engine) -> Arc<Self> {
        let engine = Arc::new(Mutex::new(engine));
        let weak = Arc::downgrade(&engine);
        std::thread::spawn(move || {
            while let Some(engine) = weak.upgrade() {
                engine.lock().unwrap_or_else(|e| e.into_inner()).tick();
                drop(engine);
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        });
        Arc::new(Self { engine })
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
        }
    }

    pub fn set_blocked(&self, key: String, blocked: bool) {
        let mut engine = self.lock();
        if blocked {
            engine.set_fw(&key, netcore::Dir::Both, Some(netcore::FwAction::Deny));
            if !engine.rules.blocker_on {
                engine.rules.blocker_on = true;
                engine.rules_changed();
            }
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

    pub fn save(&self) {
        let mut engine = self.lock();
        engine.save();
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

#[uniffi::export]
pub fn format_rate(bytes_per_sec: f64) -> String {
    netcore::units::format_rate(bytes_per_sec, false)
}

#[uniffi::export]
pub fn format_bytes(bytes: f64) -> String {
    netcore::units::format_bytes(bytes, false)
}

#[uniffi::export]
pub fn parse_rate(text: String) -> Option<u32> {
    netcore::units::parse_rate(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_facade() {
        let temp_dir = std::env::temp_dir().join(format!("nw-test-facade-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let backend = Box::new(netcore::NullBackend {
            reason: "test".into(),
        });
        let engine = netcore::Engine::with_config_dir(backend, false, temp_dir.clone());
        let core = NetCore::with_engine(engine);

        let key = "com.example.app";
        core.set_limit(key.into(), Direction::Down, Some(1000));
        core.set_blocked(key.into(), true);

        {
            let engine = core.lock();
            assert_eq!(
                engine.rules.effective_limit(key, netcore::Dir::In),
                Some(1000)
            );
            assert_eq!(
                engine.rules.effective_fw(key, netcore::Dir::Out),
                Some(netcore::FwAction::Deny)
            );
            assert!(engine.rules.blocker_on);
        }

        assert!(parse_rate("500KB".into()).is_some());
        assert!(!format_rate(1000.0).is_empty());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
