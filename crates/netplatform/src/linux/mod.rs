//! Linux backend. Monitoring: sock_diag (TCP byte counters per socket, any user) and /proc
//! (socket owners: own processes, or all as root). Blocking: nftables + NFQUEUE (`enforce.rs`).
//! Speed limits: tc with ifb devices (`shaper.rs`). Blocking and limits need root. UDP per app:
//! the enforcer's nftables counters (root). Without them, what no app accounts for (UDP, other
//! users' programs, forwarded traffic) shows as one "Other traffic" row: the adapters' bytes
//! minus the apps'. App icons and names: the desktop's menu entries (`apps.rs`).

mod apps;
mod diag;
mod enforce;
mod nl;
mod shaper;

use crate::BackendOptions;
use netcore::backend::NetworkInterface;
use netcore::zones::is_local;
use netcore::{app_key, BackendStatus, ConnInfo, FeatureState, NetBackend, Policy, PollResult, ProcInfo, Proto, TrafficSample};
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Pseudo-process for traffic no app accounts for.
const OTHER_PID: u32 = u32::MAX;

pub struct LinuxBackend {
    options: BackendOptions,
    root: bool,
    diag: Option<nl::Socket>,
    monitor_error: Option<String>,
    /// Per socket inode: (in, out) at the previous poll.
    last: HashMap<u32, (u64, u64)>,
    primed: bool,
    paths: HashMap<u32, Option<String>>,
    last_adapters: Option<(u64, u64)>,
    policy: Policy,
    enforcer: Option<enforce::Enforcer>,
    shaper: shaper::Shaper,
    enforce_error: Option<String>,
    shaper_error: Option<String>,
    apps: apps::Apps,
}

impl LinuxBackend {
    pub fn new(options: BackendOptions) -> Self {
        let (diag, monitor_error) = match diag::open() {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(format!("sock_diag unavailable: {e}"))),
        };
        let b = LinuxBackend {
            options,
            root: unsafe { libc::geteuid() } == 0,
            diag,
            monitor_error,
            last: HashMap::new(),
            primed: false,
            paths: HashMap::new(),
            last_adapters: None,
            policy: Policy::default(),
            enforcer: None,
            shaper: Default::default(),
            enforce_error: None,
            shaper_error: None,
            apps: Default::default(),
        };
        b.hand_back_config();
        b
    }

    fn feature(&self, in_use: bool, error: Option<&String>) -> FeatureState {
        if self.options.passive {
            FeatureState::Unavailable("watch-only mode".into())
        } else if !self.root {
            FeatureState::NeedsAdmin
        } else if let Some(e) = error {
            FeatureState::Unavailable(e.clone())
        } else if in_use {
            FeatureState::Active
        } else {
            FeatureState::Idle
        }
    }

    /// Running as root on the user's settings (the polkit relaunch): give the files root
    /// created or replaced back to the folder's owner, so the user's own runs can write them.
    /// shortcut: on start and exit only; after a crash, root's files stay until the next run.
    /// Everything goes through one no-follow handle on the folder, so swapping the folder or an
    /// entry for a symlink can't redirect the chown; only root-owned single-link entries change.
    fn hand_back_config(&self) {
        use std::os::unix::ffi::OsStrExt;
        if !self.root {
            return;
        }
        let dir = crate::config_dir();
        let Ok(c) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else { return };
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
        if fd < 0 {
            return;
        }
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(fd, &mut st) } == 0 && st.st_uid != 0 {
            let (uid, gid) = (st.st_uid, st.st_gid);
            for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let Ok(name) = std::ffi::CString::new(e.file_name().as_bytes()) else { continue };
                let mut es: libc::stat = unsafe { std::mem::zeroed() };
                let ok = unsafe { libc::fstatat(fd, name.as_ptr(), &mut es, libc::AT_SYMLINK_NOFOLLOW) } == 0
                    && es.st_uid == 0
                    && (es.st_mode & libc::S_IFMT == libc::S_IFDIR || es.st_nlink == 1);
                if ok {
                    unsafe { libc::fchownat(fd, name.as_ptr(), uid, gid, libc::AT_SYMLINK_NOFOLLOW) };
                }
            }
        }
        unsafe { libc::close(fd) };
    }

    /// Without rules too: the enforcer's table counts UDP per app.
    fn enforce(&mut self, policy: &Policy) -> Result<(), String> {
        if self.enforcer.is_none() {
            self.enforcer = Some(enforce::Enforcer::new()?);
        }
        let limits = self.enforcer.as_mut().unwrap().set_policy(policy)?;
        self.shaper_error = self.shaper.sync(&limits).err();
        Ok(())
    }
}

/// Runs a system tool (nft, tc, ip), optionally feeding `stdin`; its stdout, or its error.
pub(crate) fn run(program: &str, args: &[&str], stdin: Option<&str>) -> Result<String, String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("couldn't run {program}: {e}"))?;
    let mut write_err = None;
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        if let Err(e) = pipe.write_all(text.as_bytes()) {
            write_err = Some(e);
        }
    }
    let out = child.wait_with_output().map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program} {}: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&out.stderr).trim()));
    }
    if let Some(e) = write_err {
        return Err(format!("{program}: {e}"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn sys(dev: &str, file: &str) -> Option<String> {
    Some(std::fs::read_to_string(format!("/sys/class/net/{dev}/{file}")).ok()?.trim().to_string())
}

fn net_devices() -> Vec<String> {
    std::fs::read_dir("/sys/class/net")
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default()
}

/// Bytes (in, out) since boot over the hardware adapters (those backed by a device): what
/// crosses the line, without loopback, bridges, containers or tunnels counting twice.
fn adapter_totals() -> Option<(u64, u64)> {
    let mut total = None;
    for dev in net_devices().iter().filter(|d| std::path::Path::new(&format!("/sys/class/net/{d}/device")).exists()) {
        let n = |f: &str| sys(dev, &format!("statistics/{f}")).and_then(|s| s.parse::<u64>().ok());
        if let (Some(i), Some(o)) = (n("rx_bytes"), n("tx_bytes")) {
            let t = total.get_or_insert((0, 0));
            t.0 += i;
            t.1 += o;
        }
    }
    total
}

fn interfaces() -> Vec<NetworkInterface> {
    let mut list: Vec<NetworkInterface> = net_devices()
        .into_iter()
        .map(|name| {
            let has = |f: &str| std::path::Path::new(&format!("/sys/class/net/{name}/{f}")).exists();
            let description = if name == "lo" {
                "Loopback".to_string()
            } else if has("wireless") {
                "Wi-Fi".to_string()
            } else if has("device") {
                "Ethernet".to_string()
            } else {
                sys(&name, "uevent")
                    .and_then(|u| u.lines().find_map(|l| l.strip_prefix("DEVTYPE=").map(String::from)))
                    .unwrap_or_else(|| "Virtual".into())
            };
            // IFF_UP | IFF_RUNNING
            let flags = sys(&name, "flags").and_then(|f| u32::from_str_radix(f.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
            NetworkInterface {
                index: sys(&name, "ifindex").and_then(|i| i.parse().ok()).unwrap_or(0),
                description,
                active: flags & 0x41 == 0x41,
                name,
            }
        })
        .collect();
    list.sort_by_key(|i| i.index);
    list
}

impl NetBackend for LinuxBackend {
    fn interfaces(&self) -> Vec<NetworkInterface> {
        interfaces()
    }

    fn status(&self) -> BackendStatus {
        let p = &self.policy;
        BackendStatus {
            platform: "Linux".into(),
            elevated: self.root,
            monitor: match &self.monitor_error {
                Some(e) => FeatureState::Unavailable(e.clone()),
                None => FeatureState::Active,
            },
            firewall: self.feature(p.apps.iter().any(|a| a.deny_in || a.deny_out), self.enforce_error.as_ref()),
            limiter: self.feature(p.has_limits(), self.enforce_error.as_ref().or(self.shaper_error.as_ref())),
            limiter_hint: Some(
                "Blocking and speed limits need root (nftables, tc) and apply only while NetWarden runs. Without root, only your own programs are counted, and UDP traffic (QUIC) shows as Other traffic."
                    .into(),
            ),
        }
    }

    fn poll(&mut self) -> PollResult {
        let socks = match self.diag.as_ref().map(diag::sockets) {
            Some(Ok(s)) => {
                self.monitor_error = None;
                s
            }
            Some(Err(e)) => {
                self.monitor_error = Some(format!("sock_diag: {e}"));
                return PollResult::default();
            }
            None => return PollResult::default(),
        };
        let owners = diag::owners();
        let mut traffic: HashMap<u32, (u64, u64)> = HashMap::new();
        let mut local = (0, 0);
        let mut last = HashMap::new();
        let mut connections = Vec::new();
        for s in socks.iter().filter(|s| s.inode != 0) {
            last.insert(s.inode, s.bytes);
            // Before the first poll every socket's whole history would show as one spike;
            // after it, a socket we haven't seen is new and all its bytes are.
            let d = match self.last.get(&s.inode) {
                Some(p) => (s.bytes.0.saturating_sub(p.0), s.bytes.1.saturating_sub(p.1)),
                None if self.primed => s.bytes,
                None => (0, 0),
            };
            let Some(&pid) = owners.get(&s.inode) else { continue };
            connections.push(ConnInfo {
                pid,
                proto: s.proto,
                local: s.local,
                remote: s.remote,
                state: if s.proto == Proto::Tcp { diag::tcp_state(s.state).into() } else { String::new() },
            });
            // Loopback isn't network traffic, and both ends would count it.
            if d == (0, 0) || s.remote.is_some_and(|r| r.ip().is_loopback()) {
                continue;
            }
            let t = traffic.entry(pid).or_default();
            t.0 += d.0;
            t.1 += d.1;
            if s.remote.is_some_and(|r| is_local(r.ip())) {
                local.0 += d.0;
                local.1 += d.1;
            }
        }
        self.last = last;
        self.primed = true;
        let mut pids: Vec<u32> = connections.iter().map(|c| c.pid).collect();
        pids.sort_unstable();
        pids.dedup();
        self.paths.retain(|pid, _| pids.binary_search(pid).is_ok());
        let mut processes: Vec<ProcInfo> = pids
            .into_iter()
            .filter_map(|pid| {
                let path = self.paths.entry(pid).or_insert_with(|| diag::exe(pid)).clone();
                let name = path.as_deref().and_then(|p| p.rsplit('/').next()).map(String::from).or_else(|| diag::comm(pid))?;
                Some(ProcInfo { pid, name, path })
            })
            .collect();
        // Adapter counters only go up; a drop means an adapter went away, so skip that poll.
        let now = adapter_totals();
        let adapters = match (self.last_adapters, now) {
            (Some(a), Some(b)) if b.0 >= a.0 && b.1 >= a.1 => Some((b.0 - a.0, b.1 - a.1)),
            (_, Some(_)) => Some((0, 0)),
            _ => None,
        };
        self.last_adapters = now;
        let udp = self.enforcer.as_mut().and_then(|e| e.udp());
        let udp_counted = udp.is_some();
        if let Some(udp) = udp {
            for (key, seen, i, o) in udp.apps {
                // The process the queue saw, else another of the app's, else the one seen if
                // it's alive (UDP-only programs have no socket in this poll's list as often).
                let is = |p: &ProcInfo| p.path.as_deref().map(app_key).as_ref() == Some(&key);
                let pid = processes.iter().find(|p| p.pid == seen && is(p)).or_else(|| processes.iter().find(|p| is(p))).map(|p| p.pid);
                let pid = pid.or_else(|| {
                    let path = diag::exe(seen).filter(|p| app_key(p) == key)?;
                    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
                    processes.push(ProcInfo { pid: seen, name, path: Some(path) });
                    Some(seen)
                });
                if let Some(pid) = pid {
                    let t = traffic.entry(pid).or_default();
                    t.0 += i;
                    t.1 += o;
                }
            }
            local.0 += udp.local.0;
            local.1 += udp.local.1;
        }
        // Only while UDP isn't counted per app (no root, watch-only): with it, the remainder
        // is mostly packet headers, noise in the app list.
        if let Some((ai, ao)) = adapters.filter(|_| !udp_counted) {
            let (si, so) = traffic.values().fold((0, 0), |s, t| (s.0 + t.0, s.1 + t.1));
            let rest = (ai.saturating_sub(si), ao.saturating_sub(so));
            if rest != (0, 0) {
                processes.push(ProcInfo { pid: OTHER_PID, name: "Other traffic".into(), path: None });
                traffic.insert(OTHER_PID, rest);
            }
        }
        let traffic = traffic.into_iter().map(|(pid, (i, o))| TrafficSample { pid, bytes_in: i, bytes_out: o }).collect();
        PollResult { processes, connections, traffic, local, adapters }
    }

    fn apply_policy(&mut self, policy: &Policy) {
        self.policy = policy.clone();
        if self.options.passive || !self.root {
            return;
        }
        self.enforce_error = self.enforce(policy).err();
    }

    fn heartbeat(&mut self) {
        let Some(e) = self.enforcer.as_mut() else {
            return;
        };
        let beat = e.heartbeat();
        if beat.is_err() || self.policy.has_limits() {
            let policy = self.policy.clone();
            self.enforce_error = self.enforce(&policy).err();
        }
    }

    /// Relaunches through polkit (`pkexec`, the desktop's password dialog), like UAC on Windows.
    fn request_elevation(&mut self) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut cmd = Command::new("pkexec");
        cmd.arg("env");
        // pkexec clears the environment: hand on the display session and the user's settings.
        let mut pass = |var: &str, v: OsString| {
            let mut a = OsString::from(format!("{var}="));
            a.push(v);
            cmd.arg(a);
        };
        for var in ["DISPLAY", "WAYLAND_DISPLAY", "XDG_RUNTIME_DIR", "XDG_SESSION_TYPE", "DBUS_SESSION_BUS_ADDRESS", "XDG_DATA_DIRS", "LANG"] {
            if let Some(v) = std::env::var_os(var) {
                pass(var, v);
            }
        }
        // X11's default cookie is in the user's home, which root's HOME isn't.
        let xauth = std::env::var_os("XAUTHORITY").or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".Xauthority").into()));
        if let Some(v) = xauth.filter(|_| std::env::var_os("DISPLAY").is_some()) {
            pass("XAUTHORITY", v);
        }
        pass("NETWARDEN_CONFIG_DIR", crate::config_dir().into());
        pass("NETWARDEN_RELAUNCHED", "1".into());
        cmd.arg(exe).args(std::env::args_os().skip(1));
        let mut child = cmd
            .stdin(Stdio::null())
            .spawn()
            .map_err(|e| format!("couldn't run pkexec ({e}); start NetWarden with sudo for blocking and speed limits"))?;
        // pkexec asks for the password, then becomes NetWarden (exec): wait for either.
        loop {
            if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
                return Err(match st.code() {
                    Some(126) => "The password prompt was dismissed".into(),
                    Some(127) => "polkit didn't authorize NetWarden (no password dialog running?); start it with sudo".into(),
                    _ => format!("NetWarden as root stopped right away ({st})"),
                });
            }
            if diag::comm(child.id()).is_some_and(|c| c != "pkexec" && c != "env") {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    fn config_dir(&self) -> PathBuf {
        crate::config_dir()
    }

    fn host_name(&self) -> String {
        std::fs::read_to_string("/proc/sys/kernel/hostname")
            .map(|s| s.trim().to_string())
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "This computer".into())
    }

    fn app_icon(&mut self, path: &str) -> Option<netcore::AppIcon> {
        self.apps.icon(path)
    }

    fn app_display_name(&mut self, path: &str) -> Option<String> {
        self.apps.display_name(path)
    }

    fn uninstall(&mut self) -> Result<Vec<String>, String> {
        if !self.root {
            return Err("removing leftover firewall rules needs root (run with sudo)".into());
        }
        // Nothing is installed: the nftables table and ifb devices exist only while a run does.
        // Clear what a crashed run left behind.
        let mut gone = shaper::remove_leftovers();
        if enforce::remove_leftover_table() {
            gone.push("nftables table inet netwarden".into());
        }
        Ok(gone)
    }

    fn shutdown(&mut self) {
        self.shaper.stop();
        self.enforcer = None;
        self.hand_back_config();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_interfaces() {
        assert!(interfaces().iter().any(|i| i.name == "lo" && i.description == "Loopback"));
    }

    #[test]
    fn counts_own_download_after_baseline() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        // A non-loopback address of this machine, so the bytes count as traffic.
        let Some(ip) = own_lan_ip() else { return };
        let mut b = LinuxBackend::new(BackendOptions { passive: true });
        let mut client = std::net::TcpStream::connect((ip, port)).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        b.poll(); // baseline
        server.write_all(&[0u8; 100_000]).unwrap();
        let mut buf = vec![0u8; 100_000];
        client.read_exact(&mut buf).unwrap();
        let r = b.poll();
        let me = std::process::id();
        let t = r.traffic.iter().find(|t| t.pid == me).expect("own traffic");
        // Both ends are ours: 100 kB down on the client, 100 kB acked up on the server.
        assert!(t.bytes_in >= 100_000 && t.bytes_out >= 100_000, "{t:?}");
        assert!(r.processes.iter().any(|p| p.pid == me && p.path.is_some()));
        assert!(r.local.0 >= 100_000);
    }

    /// First private IPv4 address of this machine, from the routing table's view.
    fn own_lan_ip() -> Option<std::net::IpAddr> {
        let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect("10.255.255.1:9").ok()?;
        Some(s.local_addr().ok()?.ip()).filter(|ip| !ip.is_loopback() && is_local(*ip))
    }
}
