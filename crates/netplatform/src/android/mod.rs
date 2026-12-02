#![cfg_attr(test, allow(dead_code))]

mod dns;
#[cfg(any(target_os = "android", test))]
mod icmp;
mod sni;
mod state;
#[cfg(target_os = "android")]
mod vpn;

use netcore::{BackendStatus, FeatureState, NetBackend, Policy, PollResult};
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
#[cfg(target_os = "android")]
use std::sync::Mutex;
use std::sync::{Arc, LazyLock, OnceLock};

pub trait AndroidShim: Send + Sync {
    /// ConnectivityManager.getConnectionOwnerUid; protocol 6 = TCP, 17 = UDP; -1 if unknown.
    fn owner_uid(&self, protocol: i32, local: SocketAddr, remote: SocketAddr) -> i32;
    /// (package, label) for a uid, None if no package.
    fn app_for_uid(&self, uid: u32) -> Option<(String, String)>;
}

static SHIM: OnceLock<Arc<dyn AndroidShim>> = OnceLock::new();

pub fn set_android_shim(shim: Arc<dyn AndroidShim>) {
    let _ = SHIM.set(shim);
}

pub(crate) static SHARED: LazyLock<state::Shared> = LazyLock::new(state::Shared::new);

#[cfg(target_os = "android")]
static VPN: Mutex<Option<vpn::Handle>> = Mutex::new(None);

#[cfg(target_os = "android")]
pub fn start_vpn(fd: i32) -> Result<(), String> {
    // We own the detached fd: close it when we can't use it, or the device stays offline.
    let fail = |e: String| {
        unsafe { libc::close(fd) };
        e
    };
    let mut lock = VPN.lock().map_err(|e| fail(e.to_string()))?;
    if lock.is_some() {
        return Err(fail("VPN is already running".to_string()));
    }
    let shim = SHIM
        .get()
        .cloned()
        .ok_or_else(|| fail("Android shim not set".to_string()))?;
    let handle = vpn::start(fd, &SHARED, shim)?;
    *lock = Some(handle);
    Ok(())
}

#[cfg(target_os = "android")]
pub fn stop_vpn() {
    if let Ok(mut lock) = VPN.lock() {
        if let Some(mut handle) = lock.take() {
            handle.stop();
        }
    }
}

/// Live tunnel state (the engine's status lags up to a tick).
#[cfg(target_os = "android")]
pub fn vpn_running() -> bool {
    SHARED.is_running()
}

pub fn set_upstream_dns(servers: Vec<IpAddr>) {
    *SHARED.upstream_dns.write().unwrap() = servers;
}

pub fn set_domain_policy(
    global: HashSet<String>,
    per_app: HashMap<netcore::AppKey, HashSet<String>>,
) {
    SHARED.set_domain_policy(global, per_app);
}

pub fn host_for_flow(local: SocketAddr, remote: SocketAddr) -> Option<String> {
    SHARED.host_for_flow(local, remote)
}

pub fn flow_bytes(local: SocketAddr, remote: SocketAddr) -> Option<(u64, u64)> {
    SHARED.flow_bytes(local, remote)
}

pub fn recent_hosts(key: &str) -> Vec<(String, u64, u32)> {
    SHARED.recent_hosts(key)
}

pub fn domain_blocked(key: &str, host: &str) -> bool {
    SHARED.domain_blocked(Some(key), host)
}

pub fn dns_counters() -> (u64, u64) {
    let blocked = SHARED.blocked_queries.load(Ordering::Relaxed);
    (SHARED.queries.load(Ordering::Relaxed), blocked)
}

pub struct AndroidBackend;

impl NetBackend for AndroidBackend {
    fn status(&self) -> BackendStatus {
        let running = SHARED.is_running();
        let (monitor, firewall, limiter) = if running {
            let (has_deny, has_limit) = SHARED.policy_features();
            (
                FeatureState::Active,
                if has_deny {
                    FeatureState::Active
                } else {
                    FeatureState::Idle
                },
                if has_limit {
                    FeatureState::Active
                } else {
                    FeatureState::Idle
                },
            )
        } else {
            (
                FeatureState::Unavailable("Start the VPN to see traffic".into()),
                FeatureState::Unavailable("Start the VPN".into()),
                FeatureState::Unavailable("Start the VPN".into()),
            )
        };
        BackendStatus {
            platform: "android".into(),
            elevated: true,
            monitor,
            firewall,
            limiter,
            limiter_hint: None,
        }
    }

    fn poll(&mut self) -> PollResult {
        SHARED.take_poll()
    }

    fn apply_policy(&mut self, policy: &Policy) {
        SHARED.set_policy(policy);
        #[cfg(target_os = "android")]
        vpn::policy_changed();
    }

    fn request_elevation(&mut self) -> Result<(), String> {
        Err("Not needed on Android".into())
    }

    fn config_dir(&self) -> PathBuf {
        crate::config_dir()
    }

    fn host_name(&self) -> String {
        "This device".into()
    }

    fn app_display_name(&mut self, path: &str) -> Option<String> {
        SHARED.label_for_package(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyShim;
    impl AndroidShim for DummyShim {
        fn owner_uid(&self, _protocol: i32, _local: SocketAddr, _remote: SocketAddr) -> i32 {
            -1
        }
        fn app_for_uid(&self, _uid: u32) -> Option<(String, String)> {
            None
        }
    }

    #[test]
    fn android_backend_basics() {
        set_android_shim(Arc::new(DummyShim));
        let mut backend = AndroidBackend;
        assert_eq!(backend.host_name(), "This device");
        assert!(backend.request_elevation().is_err());
        assert_eq!(backend.config_dir(), crate::config_dir());

        let st = backend.status();
        assert_eq!(st.platform, "android");
        assert!(st.elevated);
        assert_eq!(
            st.monitor,
            FeatureState::Unavailable("Start the VPN to see traffic".into())
        );
        assert_eq!(
            st.firewall,
            FeatureState::Unavailable("Start the VPN".into())
        );
        assert_eq!(
            st.limiter,
            FeatureState::Unavailable("Start the VPN".into())
        );

        SHARED.set_running(true);
        let st_running = backend.status();
        assert_eq!(st_running.monitor, FeatureState::Active);
        assert_eq!(st_running.firewall, FeatureState::Idle);
        assert_eq!(st_running.limiter, FeatureState::Idle);
        SHARED.set_running(false);
    }
}
