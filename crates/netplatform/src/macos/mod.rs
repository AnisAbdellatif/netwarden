//! macOS backend: `nettop` for per-app bytes and connections; blocking (content filter) and
//! speed limits (transparent proxy) in the NetWarden network extension, which the app bundle's
//! Swift code installs and talks to through [`MacShim`]. See PLAN.md.

mod doctor;
mod nettop;

pub use doctor::{diagnostics, system_checks};

/// Runs a command, giving up (and killing it) after `secs`: a stalled network must not freeze the caller.
pub(crate) fn run_timeout(cmd: &mut std::process::Command, secs: u64) -> Option<std::process::Output> {
    use std::process::Stdio;
    let child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
    let pid = child.id() as i32;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || { let _ = tx.send(child.wait_with_output()); });
    match rx.recv_timeout(std::time::Duration::from_secs(secs)) {
        Ok(out) => out.ok(),
        Err(_) => { unsafe { libc::kill(pid, libc::SIGKILL) }; None }
    }
}

use crate::BackendOptions;
use netcore::backend::NetworkInterface;
use netcore::{
    AppIcon, BackendStatus, FeatureState, NetBackend, Policy, PollResult, ProcInfo, TrafficSample,
};
use std::collections::HashMap;
use std::ffi::{c_char, CStr, CString};
use std::path::PathBuf;
use std::sync::OnceLock;

/// Bundle id of our network extension.
const EXTENSION_ID: &str = "me.anisabdellatif.netwarden.proxy";

/// Network-extension controls from the app bundle's Swift code (`macos/NetWarden/Shim.h`).
/// Keep the field order in sync with that header.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MacShim {
    /// Install the extension and turn the proxy and filter on. Asynchronous; see `state`.
    pub activate: extern "C" fn(),
    /// `which`: 0 proxy (speed limits), 1 filter (blocking). Writes a NUL-terminated status
    /// message into `msg` and returns 0 off, 1 waiting (installing or for approval), 2 running,
    /// 3 failed.
    pub state: extern "C" fn(which: i32, msg: *mut c_char, len: usize) -> i32,
    /// Drop the rules and stop the proxy (on quit). The filter keeps running; rules apply only
    /// while the app runs.
    pub stop: extern "C" fn(),
    /// The rules for the extension, in the format of [`policy_text`].
    pub set_policy: extern "C" fn(text: *const c_char),
    /// Removes the proxy and filter configs and deactivates the system extension (asks for an
    /// administrator's approval). Blocks; call from a background thread. Writes a status message
    /// into `msg`; returns 0 on success.
    pub uninstall: extern "C" fn(msg: *mut c_char, len: usize) -> i32,
    /// Writes the app's icon as `size`×`size` straight RGBA into `rgba`; returns 1 on success.
    pub icon: extern "C" fn(path: *const c_char, size: u32, rgba: *mut u8) -> i32,
}

static SHIM: OnceLock<MacShim> = OnceLock::new();

/// Called once by the app bundle before the backend is created.
pub fn set_mac_shim(shim: MacShim) {
    let _ = SHIM.set(shim);
}

const ICON_SIZE: u32 = 32;

fn extension_state(which: i32) -> (i32, String) {
    let Some(shim) = SHIM.get() else {
        return (3, "needs the NetWarden app bundle (macos/build.sh)".into());
    };
    let mut buf = [0 as c_char; 512];
    let code = (shim.state)(which, buf.as_mut_ptr(), buf.len());
    buf[buf.len() - 1] = 0;
    (
        code,
        unsafe { CStr::from_ptr(buf.as_ptr()) }
            .to_string_lossy()
            .into_owned(),
    )
}

/// One line per app with a rule: "deny_in\tdeny_out\tlimit_in\tlimit_out\tkey", limits in
/// bytes per second (0 = none), key = lowercased executable path. Parsed by
/// `Rules.update` in macos/Proxy/Rules.swift.
fn policy_text(policy: &Policy) -> String {
    let flag = |b: bool| if b { "1" } else { "0" };
    let mut out = String::new();
    for a in policy.apps.iter().filter(|a| a.deny_in || a.deny_out || a.limit_in.is_some() || a.limit_out.is_some()) {
        if a.key.contains('\n') { continue; }
        out += &format!("{}\t{}\t{}\t{}\t{}\n", flag(a.deny_in), flag(a.deny_out),
            a.limit_in.unwrap_or(0), a.limit_out.unwrap_or(0), a.key);
    }
    out
}

/// "Google Chrome" for ".../Google Chrome.app/Contents/MacOS/Google Chrome": the innermost
/// app bundle holding the executable, so helpers keep their own names.
fn bundle_name(path: &str) -> Option<String> {
    let bundle = &path[..path.rfind(".app/Contents/MacOS/")?];
    Some(bundle.rsplit('/').next()?.to_string()).filter(|n| !n.is_empty())
}

/// Whether the current process belongs to the admin group (gid 80), the macOS "can administer this
/// computer" marker. Non-admins may monitor but not change the system-wide extension policy.
fn is_admin() -> bool {
    let n = unsafe { libc::getgroups(0, std::ptr::null_mut()) };
    if n <= 0 {
        return false;
    }
    let mut gids = vec![0 as libc::gid_t; n as usize];
    if unsafe { libc::getgroups(n, gids.as_mut_ptr()) } < 0 {
        return false;
    }
    gids.contains(&80)
}

pub struct MacBackend {
    options: BackendOptions,
    differ: nettop::Differ,
    monitor_error: Option<String>,
    paths: HashMap<u32, Option<String>>,
    policy: Policy,
    last_line: HashMap<String, (u32, u32)>,
    // The one network extension and its policy are system-wide (no per-user NE config), so a
    // non-admin pushing rules would overwrite everyone's. Only admins may change the policy.
    admin: bool,
    // Newest nettop sample, taken by a background thread so a slow nettop never blocks the UI.
    latest: std::sync::Arc<std::sync::Mutex<Option<Result<nettop::Sample, String>>>>,
    seen_first: bool,
    last_snapshot: Option<(Vec<ProcInfo>, Vec<netcore::ConnInfo>)>,
}

static HOST: OnceLock<String> = OnceLock::new();

fn computer_name() -> String {
    run_timeout(std::process::Command::new("/usr/sbin/scutil").args(["--get", "ComputerName"]), 3)
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "This computer".into())
}

impl MacBackend {
    pub fn new(options: BackendOptions) -> Self {
        let admin = is_admin();
        if let (Some(shim), false, true) = (SHIM.get(), options.passive, admin) {
            (shim.activate)();
        }
        let latest = std::sync::Arc::new(std::sync::Mutex::new(None));
        let weak = std::sync::Arc::downgrade(&latest);
        std::thread::spawn(move || {
            ports();
            let _ = HOST.set(computer_name());
            while let Some(latest) = weak.upgrade() {
                let t0 = std::time::Instant::now();
                let s = nettop::sample();
                *latest.lock().unwrap() = Some(s);
                drop(latest);
                std::thread::sleep(netcore::engine::TICK.saturating_sub(t0.elapsed()));
            }
        });
        MacBackend {
            latest,
            seen_first: false,
            last_snapshot: None,
            last_line: HashMap::new(),
            options,
            differ: Default::default(),
            monitor_error: None,
            paths: HashMap::new(),
            policy: Policy::default(),
            admin,
        }
    }

    fn feature(&self, which: i32, in_use: bool) -> FeatureState {
        if !self.options.passive && !self.admin {
            return FeatureState::Unavailable("requires an administrator account".into());
        }
        if self.options.passive {
            // The CLI bundle probes the system's extension state (code != 0); the GUI doesn't.
            return FeatureState::Unavailable(match extension_state(which) {
                (0, _) => "watch-only mode".into(),
                (_, m) => format!("watch-only mode (extension: {m})"),
            });
        }
        match extension_state(which) {
            (2, _) if in_use => FeatureState::Active,
            (2, _) => FeatureState::Idle,
            (_, m) => FeatureState::Unavailable(m),
        }
    }
}

/// Full executable path; None for processes we may not inspect.
fn pid_path(pid: u32) -> Option<String> {
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let n = unsafe { libc::proc_pidpath(pid as i32, buf.as_mut_ptr().cast(), buf.len() as u32) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

/// Network interfaces from getifaddrs, named like System Settings ("Wi-Fi") where possible.
/// Bytes (in, out) since boot of each hardware port (Wi-Fi, Ethernet) that is up: what
/// crosses the line, without tunnels (utun) or loopback counting traffic twice. The counters
/// are 32-bit and wrap; callers take wrapping differences.
fn line_counters() -> HashMap<String, (u32, u32)> {
    let ports = ports();
    let mut out = HashMap::new();
    let mut addrs: *mut libc::ifaddrs = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut addrs) } != 0 {
        return out;
    }
    let mut cur = addrs;
    let up = libc::IFF_UP as u32 | libc::IFF_RUNNING as u32;
    while let Some(ifa) = unsafe { cur.as_ref() } {
        cur = ifa.ifa_next;
        let is_link =
            unsafe { ifa.ifa_addr.as_ref() }.is_some_and(|a| a.sa_family as i32 == libc::AF_LINK);
        let name = unsafe { CStr::from_ptr(ifa.ifa_name) }
            .to_string_lossy()
            .into_owned();
        if !is_link || ifa.ifa_flags & up != up || !ports.contains_key(&name) {
            continue;
        }
        if let Some(d) = unsafe { (ifa.ifa_data as *const libc::if_data).as_ref() } {
            out.insert(name, (d.ifi_ibytes, d.ifi_obytes));
        }
    }
    unsafe { libc::freeifaddrs(addrs) };
    out
}

fn ports() -> &'static HashMap<String, String> {
    // "Hardware Port: Wi-Fi\nDevice: en0" pairs; asked once, they don't change while running.
    static PORTS: OnceLock<HashMap<String, String>> = OnceLock::new();
    PORTS.get_or_init(|| {
        let out = run_timeout(std::process::Command::new("/usr/sbin/networksetup").arg("-listallhardwareports"), 3)
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let mut map = HashMap::new();
        let mut port = None;
        for line in out.lines() {
            if let Some(p) = line.strip_prefix("Hardware Port: ") {
                port = Some(p.to_string());
            } else if let (Some(d), Some(p)) = (line.strip_prefix("Device: "), port.take()) {
                map.insert(d.to_string(), p);
            }
        }
        map
    })
}

fn interfaces() -> Vec<NetworkInterface> {
    let ports = ports();
    let mut list: Vec<NetworkInterface> = Vec::new();
    let mut addrs: *mut libc::ifaddrs = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut addrs) } != 0 {
        return list;
    }
    let mut cur = addrs;
    while let Some(ifa) = unsafe { cur.as_ref() } {
        cur = ifa.ifa_next;
        let is_link =
            unsafe { ifa.ifa_addr.as_ref() }.is_some_and(|a| a.sa_family as i32 == libc::AF_LINK);
        if !is_link {
            continue;
        }
        let name = unsafe { CStr::from_ptr(ifa.ifa_name) }
            .to_string_lossy()
            .into_owned();
        let up = libc::IFF_UP as u32 | libc::IFF_RUNNING as u32;
        list.push(NetworkInterface {
            index: unsafe { libc::if_nametoindex(ifa.ifa_name) },
            description: ports.get(&name).cloned().unwrap_or_default(),
            active: ifa.ifa_flags & up == up,
            name,
        });
    }
    unsafe { libc::freeifaddrs(addrs) };
    list.sort_by_key(|i| i.index);
    list
}

impl NetBackend for MacBackend {
    fn uninstall(&mut self) -> Result<Vec<String>, String> {
        let shim = SHIM.get().ok_or("needs the NetWarden app bundle (macos/build.sh)")?;
        let mut buf = [0 as c_char; 512];
        let code = (shim.uninstall)(buf.as_mut_ptr(), buf.len());
        buf[buf.len() - 1] = 0;
        let text = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned();
        if code == 0 { Ok(vec![text]) } else { Err(text) }
    }

    fn interfaces(&self) -> Vec<NetworkInterface> {
        interfaces()
    }

    fn checks(&self) -> Vec<netcore::doctor::Check> {
        match extension_state(2) {
            (2, report) => health_checks(&report),
            _ => Vec::new(), // no report yet, or not the app bundle
        }
    }

    fn status(&self) -> BackendStatus {
        let p = &self.policy;
        BackendStatus {
            platform: "macOS".into(),
            // macOS needs no administrator rights: nettop runs as the user and the extension is
            // approved once in System Settings. Reporting true also stops the relaunch in main.rs.
            elevated: true,
            monitor: match &self.monitor_error {
                Some(e) => FeatureState::Unavailable(e.clone()),
                None => FeatureState::Active,
            },
            firewall: self.feature(1, p.apps.iter().any(|a| a.deny_in || a.deny_out)),
            limiter: self.feature(0, p.has_limits()),
            limiter_hint: Some(
                "Blocking and speed limits use the NetWarden network extension and apply only while NetWarden is open. The extension relays every connection from boot, so they also cover connections opened before NetWarden started."
                    .into(),
            ),
        }
    }

    fn poll(&mut self) -> PollResult {
        let mut taken = self.latest.lock().unwrap().take();
        if taken.is_none() && !self.seen_first {
            for _ in 0..120 {
                std::thread::sleep(std::time::Duration::from_millis(50));
                taken = self.latest.lock().unwrap().take();
                if taken.is_some() { break; }
            }
        }
        let Some(taken) = taken else {
            if self.seen_first {
                if let Some((processes, connections)) = &self.last_snapshot {
                    return PollResult {
                        processes: processes.clone(),
                        connections: connections.clone(),
                        ..Default::default()
                    };
                }
            }
            return PollResult::default();
        };
        self.seen_first = true;
        let sample = match taken {
            Ok(s) => {
                self.monitor_error = None;
                s
            }
            Err(e) => {
                self.monitor_error = Some(e);
                return PollResult::default();
            }
        };
        let mut sample = sample;
        self.paths.retain(|pid, _| sample.procs.contains_key(pid));
        for &pid in sample.procs.keys() {
            self.paths.entry(pid).or_insert_with(|| pid_path(pid));
        }
        // Our extension relays every app's traffic on its own connections; counting those too
        // would count each byte twice (once for the app, once for the extension).
        let ours = |pid: &u32| {
            self.paths
                .get(pid)
                .and_then(|p| p.as_deref())
                .is_some_and(|p| p.contains(EXTENSION_ID))
        };
        let relay: Vec<u32> = sample
            .procs
            .keys()
            .copied()
            .filter(|pid| ours(pid))
            .collect();
        sample.procs.retain(|pid, _| !relay.contains(pid));
        sample.conns.retain(|(c, _, _)| !relay.contains(&c.pid));
        let (traffic, local) = self.differ.step(&sample);
        let line = line_counters();
        let mut adapters = (0u64, 0u64);
        for (name, &(i, o)) in &line {
            if let Some(&(li, lo)) = self.last_line.get(name) {
                adapters.0 += i.wrapping_sub(li) as u64;
                adapters.1 += o.wrapping_sub(lo) as u64;
            }
        }
        let adapters = (!self.last_line.is_empty()).then_some(adapters);
        self.last_line = line;
        let processes: Vec<ProcInfo> = sample
            .procs
            .iter()
            .filter(|(pid, _)| **pid != 0)
            .map(|(&pid, (short, _, _))| {
                let path = self
                    .paths
                    .entry(pid)
                    .or_insert_with(|| pid_path(pid))
                    .clone();
                // nettop truncates names; the path has the real one.
                let name = path
                    .as_deref()
                    .and_then(|p| p.rsplit('/').next())
                    .unwrap_or(short)
                    .to_string();
                ProcInfo { pid, name, path }
            })
            .collect();
        let traffic = traffic
            .into_iter()
            .map(|(pid, (i, o))| TrafficSample {
                pid,
                bytes_in: i,
                bytes_out: o,
            })
            .collect();
        let connections: Vec<netcore::ConnInfo> = sample.conns.into_iter().map(|(c, _, _)| c).collect();
        self.last_snapshot = Some((processes.clone(), connections.clone()));
        PollResult {
            processes,
            connections,
            traffic,
            local,
            adapters,
        }
    }

    fn shutdown(&mut self) {
        if let Some(shim) = SHIM.get() {
            (shim.stop)();
        }
    }

    fn apply_policy(&mut self, policy: &Policy) {
        self.policy = policy.clone();
        if let (Some(shim), false, true) = (SHIM.get(), self.options.passive, self.admin) {
            let text = CString::new(policy_text(policy)).unwrap_or_default();
            (shim.set_policy)(text.as_ptr());
        }
    }

    /// The extension drops the rules one lease after the last message, so resending them is
    /// the heartbeat (`Provider.startWatchdog`).
    fn heartbeat(&mut self) {
        if let (Some(shim), false, true) = (SHIM.get(), self.options.passive, self.admin) {
            let text = CString::new(policy_text(&self.policy)).unwrap_or_default();
            (shim.set_policy)(text.as_ptr());
        }
    }

    fn request_elevation(&mut self) -> Result<(), String> {
        Err(if self.admin {
            "macOS doesn't need administrator rights".into()
        } else {
            "changing rules requires an administrator account".into()
        })
    }

    fn config_dir(&self) -> PathBuf {
        crate::config_dir()
    }

    fn host_name(&self) -> String {
        HOST.get().cloned().unwrap_or_else(|| "This computer".into())
    }

    fn app_icon(&mut self, path: &str) -> Option<AppIcon> {
        let shim = SHIM.get()?;
        let cpath = CString::new(path).ok()?;
        let mut rgba = vec![0u8; (ICON_SIZE * ICON_SIZE * 4) as usize];
        ((shim.icon)(cpath.as_ptr(), ICON_SIZE, rgba.as_mut_ptr()) == 1).then_some(AppIcon {
            width: ICON_SIZE,
            height: ICON_SIZE,
            rgba,
        })
    }

    fn app_display_name(&mut self, path: &str) -> Option<String> {
        bundle_name(path)
    }
}

/// Reads the extension's relay counts (`Health.report` in macos/Proxy/Provider.swift).
fn health_checks(report: &str) -> Vec<netcore::doctor::Check> {
    use netcore::doctor::{Check, Level};
    let n = |k: &str| report.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(' ')?.parse::<u64>().ok()).unwrap_or(0);
    let (secs, relays, failed, slow, no_sockets) = (n("window"), n("relays"), n("failed"), n("slow"), n("nosockets"));
    let top = report.lines().find_map(|l| {
        let (count, dest) = l.strip_prefix("top ")?.split_once(' ')?;
        Some((count.parse::<u64>().ok()?, dest.to_string()))
    });
    let name = "Extension relay";
    let mut v = Vec::new();
    // A browser reuses its connections; hundreds to one destination in a minute or two is a loop.
    if let Some((count, dest)) = top.filter(|t| t.0 >= 300) {
        v.push(Check::new("Connection loop", Level::Fail, format!("{dest} was opened {count} times in {secs} s. Another proxy or filter is probably sending traffic back through NetWarden; turn it off or switch its mode, then report it.")));
    }
    if no_sockets > 0 {
        v.push(Check::new("Extension sockets", Level::Fail, format!("the extension ran out of sockets {no_sockets} times in {secs} s; new connections fail")));
    }
    let detail = format!("{relays} connections in the last {secs} s, {failed} failed, {slow} slow to connect");
    v.push(if failed >= 50 && failed * 2 >= relays {
        Check::new(name, Level::Warn, format!("{detail}. Many connections fail: the network or something in front of it is struggling."))
    } else {
        Check::new(name, Level::Ok, detail)
    });
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn health_report_spots_loops() {
        use netcore::doctor::Level;
        let ok = super::health_checks("window 90\nrelays 400\nfailed 3\nslow 1\nnosockets 0\ntop 40 /usr/bin/curl -> 1.1.1.1:443\n");
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0].level, Level::Ok);
        let bad = super::health_checks("window 60\nrelays 3400\nfailed 3000\nslow 300\nnosockets 548\ntop 968 /applications/adguard.app/contents/macos/adguard_service -> 44.253.115.88:443\n");
        assert_eq!(bad.iter().map(|c| c.level).collect::<Vec<_>>(), [Level::Fail, Level::Fail, Level::Warn]);
        assert!(bad[0].detail.starts_with("/applications/adguard.app/contents/macos/adguard_service -> 44.253.115.88:443 was opened 968 times"));
    }

    use super::*;
    use netcore::AppPolicy;

    #[test]
    fn run_timeout_kills_a_stalled_command() {
        let t = std::time::Instant::now();
        assert!(run_timeout(std::process::Command::new("/bin/sleep").arg("30"), 1).is_none());
        assert!(t.elapsed().as_secs() < 5);
        assert!(run_timeout(std::process::Command::new("/bin/echo").arg("x"), 3).is_some());
    }

    #[test]
    fn policy_lines() {
        let app = |key: &str, deny_out, limit_in| AppPolicy {
            key: key.into(),
            path: key.into(),
            limit_in,
            limit_out: None,
            deny_in: false,
            deny_out,
        };
        let p = Policy {
            apps: vec![
                app("/a b/x", true, None),
                app("/y", false, Some(5000)),
                app("/none", false, None),
            ],
        };
        assert_eq!(policy_text(&p), "0\t1\t0\t0\t/a b/x\n0\t0\t5000\t0\t/y\n");
    }

    #[test]
    fn bundle_names() {
        let n = |p| bundle_name(p);
        assert_eq!(
            n("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome").as_deref(),
            Some("Google Chrome")
        );
        assert_eq!(
            n("/A/X.app/Contents/Frameworks/H.app/Contents/MacOS/H").as_deref(),
            Some("H")
        );
        assert_eq!(n("/usr/bin/curl"), None);
    }

    #[test]
    fn lists_interfaces() {
        assert!(interfaces().iter().any(|i| i.name == "lo0"));
    }

    #[test]
    fn poll_preserves_snapshot_when_sample_is_pending() {
        use netcore::{ConnInfo, Proto};
        use std::net::{IpAddr, Ipv4Addr, SocketAddr};

        let mut sample = nettop::Sample::default();
        sample.procs.insert(4242, ("curl".into(), 100, 50));
        let conn = ConnInfo {
            pid: 4242,
            proto: Proto::Tcp,
            local: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 51000),
            remote: Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 443)),
            state: "Established".into(),
        };
        sample.conns.push((conn.clone(), 100, 50));

        let latest = std::sync::Arc::new(std::sync::Mutex::new(Some(Ok(sample))));
        let mut backend = MacBackend {
            options: BackendOptions::default(),
            differ: Default::default(),
            monitor_error: None,
            paths: HashMap::new(),
            policy: Policy::default(),
            last_line: HashMap::new(),
            admin: false,
            latest,
            seen_first: false,
            last_snapshot: None,
        };

        let first = backend.poll();
        assert_eq!(first.processes.len(), 1);
        assert_eq!(first.processes[0].pid, 4242);
        assert_eq!(first.connections, vec![conn.clone()]);

        let second = backend.poll();
        assert_eq!(second.processes, first.processes);
        assert_eq!(second.connections, vec![conn]);
        assert!(second.traffic.is_empty());
    }
}
