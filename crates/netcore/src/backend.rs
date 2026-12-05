//! The boundary between the OS-independent app and an OS-specific backend.
//!
//! A backend reports which processes use the network, their connections and how many bytes
//! each moved, and enforces a [`Policy`] (blocking and speed limits). The UI and the engine
//! only talk to this trait, so porting to another OS means writing another backend.

use crate::rules::Policy;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

/// Rules are a lease. The engine renews them with [`NetBackend::heartbeat`] every
/// [`HEARTBEAT`]; a backend that enforces rules drops them when [`LEASE`] passes without one
/// (NetWarden crashed, was killed or hangs) and restores them when heartbeats come back.
pub const HEARTBEAT: Duration = Duration::from_secs(5);
pub const LEASE: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Proto {
    Tcp,
    Udp,
}

impl Proto {
    pub fn label(self) -> &'static str {
        match self {
            Proto::Tcp => "TCP",
            Proto::Udp => "UDP",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnInfo {
    pub pid: u32,
    pub proto: Proto,
    pub local: SocketAddr,
    /// None for listening TCP sockets and unconnected UDP sockets.
    pub remote: Option<SocketAddr>,
    pub state: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcInfo {
    pub pid: u32,
    /// Executable file name, e.g. "firefox.exe".
    pub name: String,
    /// Full executable path when the OS lets us read it.
    pub path: Option<String>,
}

/// Bytes moved by one process since the previous poll.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrafficSample {
    pub pid: u32,
    pub bytes_in: u64,
    pub bytes_out: u64,
}

#[derive(Clone, Debug, Default)]
pub struct PollResult {
    pub processes: Vec<ProcInfo>,
    pub connections: Vec<ConnInfo>,
    pub traffic: Vec<TrafficSample>,
    /// Of all bytes in `traffic`, those to or from the local network: (in, out).
    pub local: (u64, u64),
    /// Whole-computer bytes since the previous poll from the network adapters, when the OS
    /// gives them; used for the computer row when per-app counting isn't available, and as the
    /// line's load for priority's measured peak.
    pub adapters: Option<(u64, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FeatureState {
    /// Working.
    Active,
    /// Ready, nothing to do right now (for example no limits set).
    Idle,
    /// Needs the app to run with administrator rights.
    NeedsAdmin,
    /// Can't work here, with the reason.
    Unavailable(String),
}

impl FeatureState {
    pub fn is_ok(&self) -> bool {
        matches!(self, FeatureState::Active | FeatureState::Idle)
    }
}

#[derive(Clone, Debug)]
pub struct BackendStatus {
    pub platform: String,
    pub elevated: bool,
    /// Per-app byte counting.
    pub monitor: FeatureState,
    /// Blocking apps (allow/deny rules).
    pub firewall: FeatureState,
    /// Speed limits.
    pub limiter: FeatureState,
    /// Extra help for the limiter, such as where its driver files go.
    pub limiter_hint: Option<String>,
}

pub struct NetworkInterface {
    pub index: u32,
    pub name: String,
    pub description: String,
    pub active: bool,
}

pub trait NetBackend: Send {
    fn interfaces(&self) -> Vec<NetworkInterface> { Vec::new() }
    fn status(&self) -> BackendStatus;
    /// Health of the backend's own machinery (cheap: cached values only), for the doctor.
    fn checks(&self) -> Vec<crate::doctor::Check> {
        Vec::new()
    }
    /// Called about once a second.
    fn poll(&mut self) -> PollResult;
    /// Make the OS enforce this policy (called whenever the rules change).
    fn apply_policy(&mut self, policy: &Policy);
    /// Renews the rules' lease (see [`LEASE`]); called every [`HEARTBEAT`] by enforcing engines.
    fn heartbeat(&mut self) {}
    /// Restart with administrator rights. On success the caller should close.
    fn request_elevation(&mut self) -> Result<(), String>;
    /// Where settings and statistics are kept.
    fn config_dir(&self) -> PathBuf;
    fn shutdown(&mut self) {}
    /// Removes what the app left in the OS outside its own folder and config (drivers, system
    /// extension, firewall leftovers), for `netwarden-cli uninstall`. Returns what it removed.
    fn uninstall(&mut self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    /// The computer's name, shown at the top of the app list.
    fn host_name(&self) -> String {
        "This computer".into()
    }
    /// The program's own icon, when the OS can give one.
    fn app_icon(&mut self, _path: &str) -> Option<AppIcon> {
        None
    }
    /// A friendly name for a program ("Brave Browser"), when the OS keeps one.
    fn app_display_name(&mut self, _path: &str) -> Option<String> {
        None
    }
}

/// An icon as straight RGBA pixels.
#[derive(Clone, Debug)]
pub struct AppIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A backend that does nothing: used on systems without a real backend yet.
pub struct NullBackend {
    pub reason: String,
}

impl NetBackend for NullBackend {
    fn status(&self) -> BackendStatus {
        BackendStatus {
            platform: std::env::consts::OS.to_string(),
            elevated: false,
            monitor: FeatureState::Unavailable(self.reason.clone()),
            firewall: FeatureState::Unavailable(self.reason.clone()),
            limiter: FeatureState::Unavailable(self.reason.clone()),
            limiter_hint: None,
        }
    }
    fn poll(&mut self) -> PollResult {
        PollResult::default()
    }
    fn apply_policy(&mut self, _policy: &Policy) {}
    fn request_elevation(&mut self) -> Result<(), String> {
        Err(self.reason.clone())
    }
    fn config_dir(&self) -> PathBuf {
        std::env::temp_dir().join("netwarden")
    }
}
