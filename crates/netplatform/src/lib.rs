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
#[cfg(windows)]
pub use windows::update_acl::protected as protected_update_path;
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

/// The OS's network setup for the doctor (system proxy, DNS servers, other network extensions,
/// VPNs): blocking, a few seconds at most. Pairs with [`netcore::doctor::network_checks`].
pub fn system_checks() -> Vec<netcore::doctor::Check> {
    #[cfg(target_os = "macos")]
    return macos::system_checks();
    #[cfg(target_os = "linux")]
    return linux_dns();
    #[allow(unreachable_code)]
    Vec::new()
}

/// Raw sections (title, text) for a doctor report: the OS's network setup and NetWarden's own
/// logs and crash reports where the OS keeps them. Blocking, up to about 20 s.
pub fn diagnostics() -> Vec<(String, String)> {
    #[cfg(target_os = "macos")]
    return macos::diagnostics();
    #[cfg(target_os = "linux")]
    return [("DNS (/etc/resolv.conf)", "cat", &["/etc/resolv.conf"][..]), ("Routes (ip route)", "ip", &["route"]), ("Addresses (ip addr)", "ip", &["addr"])]
        .into_iter()
        .map(|(t, c, a)| {
            let o = std::process::Command::new(c).args(a).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
            (t.to_string(), o.unwrap_or_else(|e| e.to_string()))
        })
        .collect();
    #[allow(unreachable_code)]
    Vec::new()
}

#[cfg(target_os = "linux")]
fn linux_dns() -> Vec<netcore::doctor::Check> {
    use netcore::doctor::{Check, Level};
    let Ok(t) = std::fs::read_to_string("/etc/resolv.conf") else { return Vec::new() };
    let servers: Vec<&str> = t.lines().filter_map(|l| l.trim().strip_prefix("nameserver")).map(str::trim).collect();
    vec![if servers.is_empty() {
        Check::new("DNS servers", Level::Warn, "none in /etc/resolv.conf")
    } else {
        Check::new("DNS servers", Level::Info, servers.join(", "))
    }]
}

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
const CONFIG_FILES: &[&str] = &[
    "rules.json", "totals.json", "daily.json", "views.json", "window-size.json", "ui.json",
];

/// Removes the OS-level components (see [`NetBackend::uninstall`]) and, unless `keep_data`, the
/// known files of `config_dir`. Refuses while another process enforces rules. Returns what it removed.
pub fn uninstall(config_dir: &std::path::Path, keep_data: bool) -> Result<Vec<String>, String> {
    let lock = netcore::engine::EnforcerLock::acquire(config_dir)?;
    uninstall_locked(config_dir, keep_data, &lock)
}

/// [`uninstall`] for a process that already holds the claim (the app, after shutting its
/// backend down).
pub fn uninstall_locked(config_dir: &std::path::Path, keep_data: bool, _lock: &netcore::engine::EnforcerLock) -> Result<Vec<String>, String> {
    let mut removed = create_backend(BackendOptions { passive: true }).uninstall()?;
    if !keep_data {
        remove_config(config_dir, &mut removed)?;
    }
    Ok(removed)
}

/// A known file, its temp copies (`<name>[.<pid>.<n>].tmp`), the copies set aside (`.bad`,
/// `.import`) and the rules' edit lock. Not `enforcer.lock`: never unlink a lock someone may hold.
fn owned(name: &str) -> bool {
    name == "rules.json.lock"
        || CONFIG_FILES.iter().any(|f| match name.strip_prefix(f) {
            Some("" | ".bad" | ".import") => true,
            Some(rest) => rest.starts_with('.') && rest.ends_with(".tmp"),
            None => false,
        })
}

fn remove_config(dir: &std::path::Path, removed: &mut Vec<String>) -> Result<(), String> {
    use std::io::ErrorKind::{DirectoryNotEmpty, NotFound};
    let fail = |p: &std::path::Path, e: std::io::Error| format!("{}: {e}", p.display());
    // Known files only: --config-dir may point at a folder that holds other things.
    let mut names: Vec<String> = match std::fs::read_dir(dir) {
        Ok(entries) => entries.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| owned(n)).collect(),
        Err(e) if e.kind() == NotFound => return Ok(()),
        Err(e) => return Err(fail(dir, e)),
    };
    names.sort();
    for name in names {
        let path = dir.join(&name);
        match std::fs::remove_file(&path) {
            Ok(()) => removed.push(name),
            Err(e) if e.kind() == NotFound => {}
            Err(e) => return Err(fail(&path, e)),
        }
    }
    let reports = dir.join("reports");
    match std::fs::read_dir(&reports) {
        Ok(entries) => {
            let mut report_names: Vec<String> = entries
                .flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.ends_with(".txt"))
                .collect();
            report_names.sort();
            for name in report_names {
                let path = reports.join(&name);
                match std::fs::remove_file(&path) {
                    Ok(()) => removed.push(format!("reports/{name}")),
                    Err(e) if e.kind() == NotFound => {}
                    Err(e) => return Err(fail(&path, e)),
                }
            }
            match std::fs::remove_dir(&reports) {
                Ok(()) => {}
                Err(e) if matches!(e.kind(), NotFound | DirectoryNotEmpty) => {}
                Err(e) => return Err(fail(&reports, e)),
            }
        }
        Err(e) if e.kind() == NotFound => {}
        Err(e) => return Err(fail(&reports, e)),
    }
    match std::fs::remove_dir(dir) {
        Ok(()) => Ok(()),
        Err(e) if matches!(e.kind(), NotFound | DirectoryNotEmpty) => Ok(()),
        Err(e) => Err(fail(dir, e)),
    }
}

#[test]
fn uninstall_removes_only_owned_data_and_reports_failures() {
    let dir = std::env::temp_dir().join(format!("nw-uninstall-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ours = ["daily.json", "daily.json.tmp", "rules.json.42.7.tmp", "totals.json.bad", "rules.json.import", "rules.json.lock"];
    for f in ours.iter().chain(&["other.tmp", "enforcer.lock", "rules.jsonx", "ui.json.bak"]) {
        std::fs::write(dir.join(f), "").unwrap();
    }
    let reports = dir.join("reports");
    std::fs::create_dir_all(&reports).unwrap();
    std::fs::write(reports.join("doctor-1.txt"), "report").unwrap();
    std::fs::write(reports.join("keep.json"), "{}").unwrap();
    let mut removed = vec![];
    remove_config(&dir, &mut removed).unwrap();
    let mut expected: Vec<String> = ours.iter().map(|s| (*s).to_string()).collect();
    expected.sort();
    expected.push("reports/doctor-1.txt".to_string());
    assert_eq!(removed, expected);
    for f in ["other.tmp", "enforcer.lock", "rules.jsonx", "ui.json.bak"] {
        assert!(dir.join(f).exists(), "{f}");
    }
    assert!(!reports.join("doctor-1.txt").exists());
    assert!(reports.join("keep.json").exists());
    std::fs::create_dir(dir.join("rules.json")).unwrap();
    assert!(remove_config(&dir, &mut removed).unwrap_err().contains("rules.json"));
    std::fs::remove_dir_all(&dir).unwrap();
    // A folder that was never made is nothing to remove.
    remove_config(&dir, &mut removed).unwrap();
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
