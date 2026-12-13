//! Windows backend: ETW for per-app bytes, the IP helper tables for connections, WFP for
//! blocking and WinDivert for speed limits.

mod adapters;
mod conns;
pub(crate) mod update_acl;
mod divert;
mod etw;
mod icons;
mod procs;
mod wfp;

use crate::BackendOptions;
use netcore::{app_key, BackendStatus, FeatureState, NetBackend, Policy, PollResult, ProcInfo, TrafficSample};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub struct WindowsBackend {
    options: BackendOptions,
    elevated: bool,
    etw: Option<etw::EtwMonitor>,
    wfp: Arc<Mutex<Option<wfp::WfpBlocker>>>,
    wd_api: Option<Arc<divert::WdApi>>,
    wd_error: Option<String>,
    limiter: Arc<Mutex<Option<divert::Limiter>>>,
    limiter_error: Option<String>,
    fw_errors: Vec<String>,
    policy: Policy,
    paths: procs::PathCache,
    config_dir: PathBuf,
    last_adapters: Option<(u64, u64)>,
    lease: Arc<Lease>,
}

/// The rules' lease (`netcore::backend::LEASE`): a watchdog thread drops the firewall filters
/// and the limiter when heartbeats stop (the engine hangs); the next heartbeat restores them.
/// A crash needs no watchdog: the dynamic WFP session and the WinDivert handles close with the
/// process.
struct Lease {
    /// Last heartbeat, and whether the rules lapsed since.
    state: Mutex<(Instant, bool)>,
    stop: AtomicBool,
}

fn watchdog(lease: Arc<Lease>, wfp: Arc<Mutex<Option<wfp::WfpBlocker>>>, limiter: Arc<Mutex<Option<divert::Limiter>>>) {
    while !lease.stop.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_secs(1));
        let mut st = lease.state.lock().unwrap();
        if st.1 || st.0.elapsed() < netcore::backend::LEASE {
            continue;
        }
        st.1 = true;
        if let Some(w) = wfp.lock().unwrap().as_mut() {
            w.sync(&[]);
        }
        if let Some(l) = limiter.lock().unwrap().take() {
            l.stop();
        }
    }
}

impl WindowsBackend {
    pub fn new(options: BackendOptions) -> Self {
        let elevated = unsafe { IsUserAnAdmin().as_bool() };
        let config_dir = crate::config_dir();
        let enforcing = elevated && !options.passive;
        let etw = elevated.then(|| etw::EtwMonitor::start(enforcing));
        let wfp = Arc::new(Mutex::new(enforcing.then(wfp::WfpBlocker::open)));
        let limiter = Arc::new(Mutex::new(None));
        let lease = Arc::new(Lease { state: Mutex::new((Instant::now(), false)), stop: AtomicBool::new(false) });
        if enforcing {
            let (l, w, d) = (lease.clone(), wfp.clone(), limiter.clone());
            std::thread::spawn(move || watchdog(l, w, d));
        }
        WindowsBackend {
            options,
            elevated,
            etw,
            wfp,
            wd_api: None,
            wd_error: None,
            limiter,
            limiter_error: None,
            fw_errors: Vec::new(),
            policy: Policy::default(),
            paths: procs::PathCache::default(),
            config_dir,
            last_adapters: None,
            lease,
        }
    }

    fn ensure_limiter(&mut self) {
        if self.limiter.lock().unwrap().is_some() {
            return;
        }
        if self.wd_api.is_none() {
            match divert::WdApi::load(&divert::search_dirs()) {
                Ok(api) => {
                    self.wd_api = Some(Arc::new(api));
                    self.wd_error = None;
                }
                Err(e) => {
                    self.wd_error = Some(e);
                    return;
                }
            }
        }
        let api = self.wd_api.clone().unwrap();
        match divert::Limiter::start(api) {
            Ok(l) => {
                *self.limiter.lock().unwrap() = Some(l);
                self.limiter_error = None;
            }
            Err(e) => self.limiter_error = Some(e),
        }
    }
}

impl NetBackend for WindowsBackend {
    fn interfaces(&self) -> Vec<netcore::backend::NetworkInterface> {
        adapters::interfaces()
    }

    fn status(&self) -> BackendStatus {
        let monitor = match &self.etw {
            Some(m) if m.running() => FeatureState::Active,
            Some(m) => FeatureState::Unavailable(format!(
                "couldn't start the traffic trace: {}",
                m.error.clone().unwrap_or_default()
            )),
            None => FeatureState::NeedsAdmin,
        };
        let wfp = self.wfp.lock().unwrap();
        let firewall = match &*wfp {
            Some(w) if w.is_open() => {
                if !self.fw_errors.is_empty() {
                    FeatureState::Unavailable(self.fw_errors.join("; "))
                } else if w.blocked_count() > 0 {
                    FeatureState::Active
                } else {
                    FeatureState::Idle
                }
            }
            Some(w) => FeatureState::Unavailable(w.error.clone().unwrap_or_default()),
            None if !self.elevated => FeatureState::NeedsAdmin,
            None => FeatureState::Unavailable("watch-only mode".into()),
        };
        let current = self.limiter.lock().unwrap();
        let limiter = if current.is_some() {
            FeatureState::Active
        } else if let Some(e) = &self.wd_error {
            FeatureState::Unavailable(e.clone())
        } else if let Some(e) = &self.limiter_error {
            FeatureState::Unavailable(e.clone())
        } else if !self.elevated {
            FeatureState::NeedsAdmin
        } else if self.options.passive {
            FeatureState::Unavailable("watch-only mode".into())
        } else {
            FeatureState::Idle
        };
        let hint = match &self.wd_api {
            Some(api) => Some(match &*current {
                Some(l) => {
                    let (delayed, dropped) = l.stats();
                    format!("Using {} — {} packets slowed, {} dropped", api.path.display(), delayed, dropped)
                }
                None => format!("Using {}", api.path.display()),
            }),
            None => Some(format!(
                "Speed limits use the free WinDivert 2.2 driver. Put {} and {} next to netwarden.exe (or in a WinDivert folder beside it).",
                divert::DLL_NAME,
                divert::SYS_NAME
            )),
        };
        BackendStatus {
            platform: "Windows".into(),
            elevated: self.elevated,
            monitor,
            firewall,
            limiter,
            limiter_hint: hint,
        }
    }

    fn poll(&mut self) -> PollResult {
        let names = procs::snapshot_names();
        let connections = conns::connections();
        let mut traffic_map = self.etw.as_ref().map(|e| e.take()).unwrap_or_default();
        let local = traffic_map.remove(&etw::LOCAL_PSEUDO_PID).unwrap_or((0, 0));

        let mut pids: HashSet<u32> = connections.iter().map(|c| c.pid).collect();
        pids.extend(traffic_map.keys().copied());
        pids.remove(&0);

        let mut processes = Vec::new();
        let mut pid_app = HashMap::new();
        for pid in pids {
            let name = match names.get(&pid) {
                Some(n) => n.clone(),
                None if pid == 4 => "System".to_string(),
                None => continue, // exited
            };
            let path = self.paths.path(pid, &name);
            let key = app_key(path.as_deref().unwrap_or(&name));
            pid_app.insert(pid, key);
            processes.push(ProcInfo { pid, name, path });
        }
        self.paths.retain(&names);
        if let Some(l) = &*self.limiter.lock().unwrap() {
            l.update(pid_app, &connections);
        }
        let traffic = traffic_map
            .into_iter()
            .map(|(pid, (i, o))| TrafficSample { pid, bytes_in: i, bytes_out: o })
            .collect();
        // Adapter counters only go up; a drop means an adapter went away, so skip that poll.
        let now = adapters::totals();
        let adapters = match (self.last_adapters, now) {
            (Some(a), Some(b)) if b.0 >= a.0 && b.1 >= a.1 => Some((b.0 - a.0, b.1 - a.1)),
            (_, Some(_)) => Some((0, 0)),
            _ => None,
        };
        self.last_adapters = now;
        PollResult { processes, connections, traffic, local, adapters }
    }

    fn apply_policy(&mut self, policy: &Policy) {
        self.policy = policy.clone();
        if self.options.passive || !self.elevated {
            return;
        }
        if let Some(w) = self.wfp.lock().unwrap().as_mut() {
            let mut wanted = Vec::new();
            for a in &policy.apps {
                if a.deny_in {
                    wanted.push((a.key.clone(), a.path.clone(), false));
                }
                if a.deny_out {
                    wanted.push((a.key.clone(), a.path.clone(), true));
                }
            }
            self.fw_errors = w.sync(&wanted);
        }
        if policy.has_limits() {
            self.ensure_limiter();
            if let Some(l) = &*self.limiter.lock().unwrap() {
                l.set_policy(policy);
            }
        } else if let Some(l) = self.limiter.lock().unwrap().take() {
            l.stop();
        }
    }

    fn heartbeat(&mut self) {
        let lapsed = {
            let mut st = self.lease.state.lock().unwrap();
            st.0 = Instant::now();
            std::mem::take(&mut st.1)
        };
        if lapsed {
            let p = self.policy.clone();
            self.apply_policy(&p);
        }
    }

    fn request_elevation(&mut self) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let args: Vec<String> = std::env::args().skip(1).filter(|a| a != "--screenshot").collect();
        let wexe: Vec<u16> = exe.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
        let wargs: Vec<u16> = quote_windows_args(&args).encode_utf16().chain([0]).collect();
        let verb: Vec<u16> = "runas".encode_utf16().chain([0]).collect();
        let r = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(wexe.as_ptr()),
                PCWSTR(wargs.as_ptr()),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if r.0 as isize > 32 {
            Ok(())
        } else {
            Err("Windows didn't start the program as administrator".into())
        }
    }

    fn config_dir(&self) -> PathBuf {
        self.config_dir.clone()
    }

    fn host_name(&self) -> String {
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "This computer".into())
    }

    fn app_icon(&mut self, path: &str) -> Option<netcore::AppIcon> {
        icons::app_icon(path)
    }

    fn app_display_name(&mut self, path: &str) -> Option<String> {
        icons::file_description(path)
    }

    fn uninstall(&mut self) -> Result<Vec<String>, String> {
        // WinDivert.dll registers the driver as service "WinDivert" on first use and leaves it
        // registered; the WFP filters live in a dynamic session and are already gone.
        let sc = |arg: &str| std::process::Command::new("sc").args([arg, "WinDivert"]).output().map_err(|e| format!("couldn't run sc: {e}"));
        let q = sc("query")?;
        if q.status.code() == Some(1060) {
            return Ok(Vec::new());
        }
        if !q.status.success() {
            return Err(format!("sc query WinDivert: {}", String::from_utf8_lossy(&q.stdout).trim()));
        }
        if !self.elevated {
            return Err("removing the WinDivert driver service needs administrator rights".into());
        }
        let stopped = sc("stop")?;
        if !stopped.status.success() && stopped.status.code() != Some(1062) { // ERROR_SERVICE_NOT_ACTIVE
            return Err(format!("sc stop WinDivert: {}", String::from_utf8_lossy(&stopped.stdout).trim()));
        }
        let d = sc("delete")?;
        if !d.status.success() {
            return Err(format!("sc delete WinDivert: {}", String::from_utf8_lossy(&d.stdout).trim()));
        }
        Ok(vec!["WinDivert driver service".into()])
    }

    fn shutdown(&mut self) {
        self.lease.stop.store(true, Ordering::Release);
        if let Some(l) = self.limiter.lock().unwrap().take() {
            l.stop();
        }
        if let Some(mut e) = self.etw.take() {
            e.stop();
        }
        *self.wfp.lock().unwrap() = None;
    }
}

/// Quotes arguments according to Windows `CommandLineToArgvW` rules.
fn quote_windows_args(args: &[String]) -> String {
    let mut out = String::new();
    for (idx, arg) in args.iter().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
            out.push_str(arg);
            continue;
        }
        out.push('"');
        let mut backslashes = 0usize;
        for ch in arg.chars() {
            match ch {
                '\\' => backslashes += 1,
                '"' => {
                    for _ in 0..(backslashes * 2 + 1) {
                        out.push('\\');
                    }
                    out.push('"');
                    backslashes = 0;
                }
                _ => {
                    for _ in 0..backslashes {
                        out.push('\\');
                    }
                    backslashes = 0;
                    out.push(ch);
                }
            }
        }
        for _ in 0..(backslashes * 2) {
            out.push('\\');
        }
        out.push('"');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::quote_windows_args;

    #[test]
    fn quotes_windows_args_for_command_line_to_argv_w() {
        let s = |v: &[&str]| v.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
        assert_eq!(quote_windows_args(&s(&["--flag", "value"])), "--flag value");
        assert_eq!(quote_windows_args(&s(&[""])), "\"\"");
        assert_eq!(
            quote_windows_args(&s(&[r"C:\My Dir\"])),
            "\"C:\\My Dir\\\\\""
        );
        assert_eq!(
            quote_windows_args(&s(&[r#"say "hi""#, r#"a\"b"#])),
            r#""say \"hi\"" "a\\\"b""#
        );
    }
}
