//! Windows backend: ETW for per-app bytes, the IP helper tables for connections, WFP for
//! blocking and WinDivert for speed limits.

mod adapters;
mod conns;
mod divert;
mod etw;
mod icons;
mod procs;
mod wfp;

use crate::BackendOptions;
use netcore::{app_key, BackendStatus, FeatureState, NetBackend, Policy, PollResult, ProcInfo, TrafficSample};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub struct WindowsBackend {
    options: BackendOptions,
    elevated: bool,
    etw: Option<etw::EtwMonitor>,
    wfp: Option<wfp::WfpBlocker>,
    wd_api: Option<Arc<divert::WdApi>>,
    wd_error: Option<String>,
    limiter: Option<divert::Limiter>,
    limiter_error: Option<String>,
    fw_errors: Vec<String>,
    policy: Policy,
    paths: procs::PathCache,
    config_dir: PathBuf,
    last_adapters: Option<(u64, u64)>,
}

impl WindowsBackend {
    pub fn new(options: BackendOptions) -> Self {
        let elevated = unsafe { IsUserAnAdmin().as_bool() };
        let config_dir = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("NetWarden");
        let etw = elevated.then(etw::EtwMonitor::start);
        let wfp = (elevated && !options.passive).then(wfp::WfpBlocker::open);
        WindowsBackend {
            options,
            elevated,
            etw,
            wfp,
            wd_api: None,
            wd_error: None,
            limiter: None,
            limiter_error: None,
            fw_errors: Vec::new(),
            policy: Policy::default(),
            paths: procs::PathCache::default(),
            config_dir,
            last_adapters: None,
        }
    }

    fn ensure_limiter(&mut self) {
        if self.limiter.is_some() {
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
                self.limiter = Some(l);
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
        let firewall = match &self.wfp {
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
        let limiter = if self.limiter.is_some() {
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
            Some(api) => Some(match &self.limiter {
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
        if let Some(l) = &self.limiter {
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
        if let Some(w) = &mut self.wfp {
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
            if let Some(l) = &self.limiter {
                l.set_policy(policy);
            }
        } else if let Some(l) = self.limiter.take() {
            l.stop();
        }
    }

    fn request_elevation(&mut self) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let args: Vec<String> = std::env::args().skip(1).filter(|a| a != "--screenshot").collect();
        let wexe: Vec<u16> = exe.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
        let wargs: Vec<u16> = args.join(" ").encode_utf16().chain([0]).collect();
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

    fn shutdown(&mut self) {
        if let Some(l) = self.limiter.take() {
            l.stop();
        }
        if let Some(mut e) = self.etw.take() {
            e.stop();
        }
        self.wfp = None;
    }
}
