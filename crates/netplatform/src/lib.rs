//! OS-specific backends. Everything that touches the operating system lives here, behind
//! [`netcore::NetBackend`]. Add a module per OS and pick it in [`create_backend`].

#[cfg(any(target_os = "android", test))]
mod android;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "android")]
pub use android::{
    dns_counters, domain_blocked, flow_bytes, host_for_flow, recent_hosts, set_domain_policy,
    set_upstream_dns,
};
#[cfg(target_os = "android")]
pub use android::{set_android_shim, start_vpn, stop_vpn, vpn_running, AndroidShim};
#[cfg(target_os = "macos")]
pub use macos::{set_mac_shim, MacShim};

use netcore::NetBackend;
use std::path::PathBuf;

/// Where rules and settings live: `NETWARDEN_CONFIG_DIR` if set, else the per-OS location.
pub fn config_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("NETWARDEN_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return d.into();
    }
    let home = || {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
    };
    if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("NetWarden")
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support/NetWarden")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".config"))
            .join("netwarden")
    }
}

/// The backend for the running operating system.
pub fn create_backend(options: BackendOptions) -> Box<dyn NetBackend> {
    #[cfg(windows)]
    {
        Box::new(windows::WindowsBackend::new(options))
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacBackend::new(options))
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(linux::LinuxBackend::new(options))
    }
    #[cfg(target_os = "android")]
    {
        let _ = options;
        Box::new(android::AndroidBackend)
    }
    #[cfg(not(any(
        windows,
        target_os = "macos",
        target_os = "linux",
        target_os = "android"
    )))]
    {
        let _ = options;
        Box::new(netcore::NullBackend {
            reason: format!("{} isn't supported yet", std::env::consts::OS),
        })
    }
}

/// Files NetWarden keeps in its config folder.
const CONFIG_FILES: [&str; 6] = [
    "rules.json",
    "totals.json",
    "views.json",
    "window-size.json",
    "ui.json",
    "enforcer.lock",
];

/// Removes the OS-level components (see [`NetBackend::uninstall`]) and, unless `keep_data`, the
/// known files of `config_dir`. Returns what it removed.
pub fn uninstall(config_dir: &std::path::Path, keep_data: bool) -> Result<Vec<String>, String> {
    let mut removed = create_backend(BackendOptions { passive: true }).uninstall()?;
    if !keep_data {
        // Known files only: --config-dir may point at a folder that holds other things.
        for f in CONFIG_FILES {
            if std::fs::remove_file(config_dir.join(f)).is_ok() {
                removed.push(f.to_string());
            }
        }
        let _ = std::fs::remove_dir(config_dir); // only when empty
    }
    Ok(removed)
}

/// The system's interface font file, so the window looks native (Segoe UI on Windows).
pub fn system_ui_font() -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        let dir = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "C:\\Windows".into());
        std::fs::read(dir.join("Fonts").join("segoeui.ttf")).ok()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[derive(Clone, Debug, Default)]
pub struct BackendOptions {
    /// Watch only: don't install firewall filters or start the limiter (used for screenshots).
    pub passive: bool,
}
