//! Local SwiftUI bridge. The host owns one session and serializes every call on one worker
//! queue (not necessarily one OS thread). Never call concurrently or close during a call.
//! Session pointers must be live pointers returned by open; input strings must be readable,
//! NUL-terminated UTF-8 for the duration of a call. Free each returned string exactly once.

use netcore::engine::{EnforcerLock, Engine};
use netcore::rules::{CapacityMode, Dir, FwAction, Priority, PrioritySettings, RuleKind, RuleSet};
use serde::Deserialize;
use serde_json::{json, Value};
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

static OPEN: AtomicBool = AtomicBool::new(false);

fn may_enforce(preview: i32, admin: i32) -> bool {
    preview == 0 && admin != 0
}

type RulesFileStamp = (Option<std::time::SystemTime>, u64, u64);

fn rules_file_stamp(dir: &Path) -> Option<RulesFileStamp> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(dir.join("rules.json")).ok()?;
    Some((m.modified().ok(), m.len(), m.ino()))
}

struct Session {
    engine: Engine,
    writable: bool,
    preview: bool,
    stopped: bool,
    services: crate::ui::doctor::NativeServices,
    notice: Option<String>,
    rules_stamp: Option<RulesFileStamp>,
    rules_checked: bool,
    // Dropped only after owner shutdown has finished.
    _lock: Option<EnforcerLock>,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    ResetTotals {
        key: Option<String>,
    },
    SetSwitch {
        which: Switch,
        on: bool,
    },
    AddRule {
        key: String,
        dir: Dir,
        kind: RuleKind,
    },
    EditRule {
        id: u64,
        key: String,
        dir: Dir,
        kind: RuleKind,
    },
    RemoveRule {
        id: u64,
    },
    EnableRule {
        id: u64,
        enabled: bool,
    },
    SetWeight {
        id: u64,
        weight: i32,
    },
    DeleteRules {
        key: String,
    },
    SetPriority {
        key: String,
        level: Option<Priority>,
    },
    SetPrioritySettings {
        settings: PrioritySettings,
    },
    SetFw {
        key: String,
        dir: Dir,
        decision: Option<FwAction>,
    },
    SetLimit {
        key: String,
        dir: Dir,
        bytes_per_sec: Option<u32>,
    },
    SetQuota {
        key: String,
        bytes: Option<u64>,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Switch {
    Blocker,
    Limiter,
    Priority,
    Quota,
}

fn validate_kind(kind: RuleKind, dir: Dir) -> Result<(), String> {
    match kind {
        RuleKind::Limit { bytes_per_sec } => {
            netcore::units::parse_limit(&bytes_per_sec.to_string(), netcore::units::ByteUnit::Byte)
                .map_err(|e| e.to_string())?;
        }
        RuleKind::Priority { .. } if dir != Dir::Both => {
            return Err("priority direction must be Both".into())
        }
        _ => {}
    }
    Ok(())
}

fn validate_rules(rules: &RuleSet) -> Result<(), String> {
    if rules.priority.mode == CapacityMode::Manual
        && (rules.priority.down == 0 || rules.priority.up == 0)
    {
        return Err("manual capacity needs nonzero download and upload speeds".into());
    }
    let mut ids = std::collections::HashSet::new();
    for r in &rules.rules {
        if r.id == 0 || r.id > rules.next_id || !ids.insert(r.id) {
            return Err("invalid or duplicate rule id".into());
        }
        if r.app_path.is_empty() || r.app_path.chars().any(char::is_control) {
            return Err("invalid app path in saved rules".into());
        }
        validate_kind(r.kind, r.dir)?;
    }
    // Core inline helpers may allocate a fresh ID.
    if rules.next_id == u64::MAX {
        return Err("rule id space exhausted".into());
    }
    if rules.quotas.values().any(|&bytes| bytes == 0) {
        return Err("quota budget must be greater than zero".into());
    }
    Ok(())
}

fn load_rules(dir: &Path) -> Result<RuleSet, String> {
    let rules = RuleSet::load(&dir.join("rules.json"))?;
    validate_rules(&rules)?;
    Ok(rules)
}

fn edit_lock(dir: &Path) -> Result<std::fs::File, String> {
    netcore::fsuser::as_user(dir, || {
        std::fs::create_dir_all(dir)?;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("rules.json.lock"))?;
        file.try_lock().map_err(std::io::Error::other)?;
        Ok(file)
    })
    .map_err(|e| format!("Cannot edit rules; retry after another editor finishes: {e}"))
}

fn rule_status_count(rules: &RuleSet, key: &str) -> usize {
    [Dir::In, Dir::Out]
        .into_iter()
        .map(|d| {
            rules.limit_rule(key, d).is_some_and(|r| r.enabled) as usize
                + rules.fw_rule(key, d).is_some_and(|r| r.enabled) as usize
        })
        .sum()
}

fn parse_ui_unit(unit: &str) -> Option<netcore::units::ByteUnit> {
    use netcore::units::ByteUnit;
    match unit {
        "B" => Some(ByteUnit::Byte),
        "KB" => Some(ByteUnit::Kilobyte),
        "MB" => Some(ByteUnit::Megabyte),
        "GB" => Some(ByteUnit::Gigabyte),
        "b" => Some(ByteUnit::Bit),
        "Kb" => Some(ByteUnit::Kbit),
        "Mb" => Some(ByteUnit::Mbit),
        "Gb" => Some(ByteUnit::Gbit),
        _ => None,
    }
}

fn beta(dir: &Path) -> bool {
    std::fs::read(dir.join("ui.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|value| value["beta"].as_bool())
        .unwrap_or(false)
}

impl Session {
    fn begin_shutdown(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        self.services.begin_shutdown();
        if self.writable && !self.preview {
            self.engine.shutdown();
        }
        self.writable = false;
    }

    fn uninstall_with(
        &mut self,
        remove: impl FnOnce(&Path, bool, &EnforcerLock) -> Result<Vec<String>, String>,
    ) -> Result<Option<String>, String> {
        if self.preview || !self.writable || self.stopped || self._lock.is_none() {
            return Err("Uninstall requires the active non-preview enforcement owner".into());
        }
        self.begin_shutdown();
        let removed = remove(
            self.engine.config_dir(),
            false,
            self._lock.as_ref().unwrap(),
        )?;
        Ok(Some(format!(
            "Removed: {}. Quit NetWarden, then delete the app.",
            if removed.is_empty() {
                "nothing to remove".into()
            } else {
                removed.join(", ")
            }
        )))
    }

    fn known_app(&self, rules: &RuleSet, key: &str) -> Result<(String, String), String> {
        if key.is_empty() || key.chars().any(char::is_control) {
            return Err("invalid app key".into());
        }
        if let Some(app) = self.engine.apps.get(key) {
            return Ok((app.path.clone(), app.name.clone()));
        }
        rules
            .rules
            .iter()
            .find(|r| r.key() == key)
            .map(|r| (r.app_path.clone(), r.app_name.clone()))
            .ok_or_else(|| "app is no longer available; refresh".into())
    }

    fn current_rule<'a>(
        &self,
        rules: &'a mut RuleSet,
        id: u64,
    ) -> Result<&'a mut netcore::rules::Rule, String> {
        let before = self
            .engine
            .rules
            .rules
            .iter()
            .find(|r| r.id == id)
            .ok_or("unknown rule; refresh")?;
        let current = rules.get_mut(id).ok_or("rule was removed; refresh")?;
        if *before != *current {
            return Err("rule changed in another editor; refresh".into());
        }
        Ok(current)
    }

    fn action(&mut self, request: &str) -> Result<Option<String>, String> {
        if self.stopped {
            return Err("Session is shutting down; quit NetWarden".into());
        }
        let value: Value =
            serde_json::from_str(request).map_err(|e| format!("Invalid command: {e}"))?;
        if let Some(action) = value["action"].as_str() {
            if action == "uninstall" {
                if value.as_object().is_none_or(|o| o.len() != 1) {
                    return Err("Invalid uninstall command".into());
                }
                return self.uninstall_with(netplatform::uninstall_locked);
            }
            if let Some(result) =
                self.services
                    .action(&self.engine, self.writable && !self.preview, action, &value)
            {
                return result.map(|()| None);
            }
        }
        if !self.writable {
            return Err(
                "watch-only mode: changes require an administrator and the enforcer lock".into(),
            );
        }
        let action: Action =
            serde_json::from_str(request).map_err(|e| format!("Invalid command: {e}"))?;
        // Same lock as the CLI; never wait here and starve policy heartbeats.
        let _edit = edit_lock(self.engine.config_dir())?;
        let mut rules = load_rules(self.engine.config_dir())?;
        if rules != self.engine.rules {
            return Err("saved rules changed in another editor; refresh".into());
        }
        match action {
            Action::ResetTotals { key } => {
                if let Some(key) = &key {
                    if !self.engine.apps.contains_key(key) {
                        return Err("unknown app".into());
                    }
                }
                self.engine.last_error = None;
                self.engine.reset_totals(key.as_deref());
                return self.engine.last_error.clone().map_or(Ok(None), Err);
            }
            Action::SetSwitch { which, on } => match which {
                Switch::Blocker => rules.blocker_on = on,
                Switch::Limiter => rules.limiter_on = on,
                Switch::Priority => rules.priority_on = on,
                Switch::Quota => rules.quota_on = on,
            },
            Action::AddRule { key, dir, kind } => {
                validate_kind(kind, dir)?;
                let (path, name) = self.known_app(&rules, &key)?;
                rules.add(&path, &name, dir, kind);
            }
            Action::EditRule { id, key, dir, kind } => {
                validate_kind(kind, dir)?;
                let (path, name) = self.known_app(&rules, &key)?;
                let r = self.current_rule(&mut rules, id)?;
                r.app_path = path;
                r.app_name = name;
                r.dir = dir;
                r.kind = kind;
            }
            Action::RemoveRule { id } => {
                self.current_rule(&mut rules, id)?;
                rules.remove(id);
            }
            Action::EnableRule { id, enabled } => {
                self.current_rule(&mut rules, id)?.enabled = enabled
            }
            Action::SetWeight { id, weight } => self.current_rule(&mut rules, id)?.weight = weight,
            Action::DeleteRules { key } => {
                self.known_app(&rules, &key)?;
                let old: Vec<_> = self
                    .engine
                    .rules
                    .rules
                    .iter()
                    .filter(|r| r.key() == key)
                    .collect();
                let current: Vec<_> = rules.rules.iter().filter(|r| r.key() == key).collect();
                if old.is_empty() || old != current {
                    return Err("app rules changed or were removed; refresh".into());
                }
                rules.rules.retain(|r| r.key() != key);
            }
            Action::SetPriority { key, level } => {
                let (path, name) = self.known_app(&rules, &key)?;
                rules.set_priority(&path, &name, level);
            }
            Action::SetPrioritySettings { settings } => rules.priority = settings,
            Action::SetFw { key, dir, decision } => {
                let (path, name) = self.known_app(&rules, &key)?;
                rules.set_fw(&path, &name, dir, decision);
            }
            Action::SetLimit {
                key,
                dir,
                bytes_per_sec,
            } => {
                let (path, name) = self.known_app(&rules, &key)?;
                match bytes_per_sec {
                    Some(bytes_per_sec) => {
                        validate_kind(RuleKind::Limit { bytes_per_sec }, dir)?;
                        rules.set_limit(&path, &name, dir, bytes_per_sec);
                    }
                    None if !rules.toggle_limit(&key, dir, false) => {
                        return Err("no configured limit for this direction".into())
                    }
                    None => {}
                }
            }
            Action::SetQuota { key, bytes } => match bytes {
                Some(0) => return Err("quota budget must be greater than zero".into()),
                Some(bytes) => {
                    self.known_app(&rules, &key)?;
                    rules.quotas.insert(key, bytes);
                }
                None => {
                    rules.quotas.remove(&key);
                }
            },
        }
        validate_rules(&rules)?;
        rules.save(&self.engine.config_dir().join("rules.json"))?;
        self.engine.accept_saved_rules(rules)?;
        self.rules_stamp = rules_file_stamp(self.engine.config_dir());
        self.rules_checked = true;
        Ok(None)
    }

    fn snapshot(&mut self, selected: Option<&str>) -> Value {
        let validation = if self.stopped {
            Ok(())
        } else {
            // Skip locking and reloading when rules.json metadata is unchanged since the last valid read.
            let stamp = rules_file_stamp(self.engine.config_dir());
            let checked = if self.rules_checked && stamp == self.rules_stamp {
                Ok(())
            } else {
                let res = (|| {
                    let _edit = if self.writable {
                        Some(edit_lock(self.engine.config_dir())?)
                    } else {
                        None
                    };
                    let loaded_stamp = rules_file_stamp(self.engine.config_dir());
                    let rules = load_rules(self.engine.config_dir())?;
                    if rules != self.engine.rules {
                        if self.writable {
                            self.engine.accept_saved_rules(rules)?;
                        } else {
                            self.engine.rules = rules;
                        }
                    }
                    Ok(loaded_stamp)
                })();
                match res {
                    Ok(loaded_stamp) => {
                        self.rules_stamp = loaded_stamp;
                        self.rules_checked = true;
                        Ok(())
                    }
                    Err(e) => {
                        self.rules_checked = false;
                        Err(e)
                    }
                }
            };
            // Invalid or busy files must not starve monitoring or the policy lease heartbeat.
            self.engine.tick_without_rule_reload();
            self.services
                .tick(&self.engine, self.writable && checked.is_ok());
            checked
        };
        let e = &self.engine;
        let feature = |s: &netcore::FeatureState| match s {
            netcore::FeatureState::Active => json!({"state":"active","reason":null}),
            netcore::FeatureState::Idle => json!({"state":"idle","reason":null}),
            netcore::FeatureState::NeedsAdmin => json!({"state":"needs_admin","reason":null}),
            netcore::FeatureState::Unavailable(reason) => {
                json!({"state":"unavailable","reason":reason})
            }
        };
        let apps: Vec<_> = e.apps.values().map(|a| {
            let caps = e.priority_caps.get(&a.key).copied().unwrap_or_default();
            json!({"key":a.key,"name":a.name,"path":a.path,"active":a.is_active(),"running":a.running,
                "down":a.rate_in,"up":a.rate_out,"total_in":a.total_in,"total_out":a.total_out,
                "connections":a.connections.len(),"priority":e.rules.effective_priority(&a.key).map(|p| p.label()),
                "limit_in":e.rules.effective_limit(&a.key,Dir::In),"limit_out":e.rules.effective_limit(&a.key,Dir::Out),
                "firewall_in":e.rules.effective_fw(&a.key,Dir::In).map(|f| f.label()),
                "firewall_out":e.rules.effective_fw(&a.key,Dir::Out).map(|f| f.label()),
                "rule_status_count":rule_status_count(&e.rules,&a.key),"cap_in":caps.0,"cap_out":caps.1})
        }).collect();
        let mut peers = std::collections::BTreeMap::new();
        for connection in e.apps.values().flat_map(|app| &app.connections) {
            if connection.state != netcore::engine::CLOSED {
                if let Some(remote) = connection.remote {
                    *peers.entry(remote.ip()).or_insert(0usize) += 1;
                }
            }
        }
        let peers: Vec<_> = peers
            .into_iter()
            .map(|(address, connections)| {
                json!({
                    "address": address.to_string(), "local": netcore::zones::is_local(address),
                    "connections": connections
                })
            })
            .collect();
        let chosen = selected.and_then(|key| e.apps.get(key));
        let connections: Vec<_> = chosen.into_iter().flat_map(|a| &a.connections).map(|c| json!({
            "pid":c.pid,"proto":c.proto.label(),"local":c.local.to_string(),"remote":c.remote.map(|a| a.to_string()),"state":c.state
        })).collect();
        let history = match selected {
            Some(_) => chosen.map(|a| a.history.rates()).unwrap_or_default(),
            None => e.total_history.rates(),
        };
        let interfaces: Vec<_> = e
            .interfaces()
            .into_iter()
            .map(|i| json!({"name":i.name,"description":i.description,"active":i.active}))
            .collect();
        json!({"version":1,"writable":self.writable,"notice":self.notice,"error":validation.err().or_else(|| e.last_error.clone()),
            "config_dir":e.config_dir().display().to_string(),"host":e.host_name(),"totals_measured":e.totals_measured,
            "total_down":e.total_rate.0,"total_up":e.total_rate.1,"internet_down":e.internet_rate.0,"internet_up":e.internet_rate.1,
            "local_down":e.local_rate.0,"local_up":e.local_rate.1,"session_in":e.session_total.0,"session_out":e.session_total.1,
            "blocker_on":e.rules.blocker_on,"limiter_on":e.rules.limiter_on,
            "priority_on":e.rules.priority_on,"quota_on":e.rules.quota_on,"quotas":e.rules.quotas,
            "priority":e.rules.priority,
            "status":{"platform":e.status().platform,"monitor":feature(&e.status().monitor),"firewall":feature(&e.status().firewall),
                "limiter":feature(&e.status().limiter),"limiter_hint":e.status().limiter_hint},
            "apps":apps,"rules":e.rules.rules,"interfaces":interfaces,"history":history,"connections":connections,
            "peers":peers,"services":self.services.snapshot(e)})
    }
}

fn response(value: Value) -> *mut c_char {
    // JSON escapes embedded NULs, so this conversion cannot fail.
    CString::new(value.to_string()).unwrap().into_raw()
}

unsafe fn input<'a>(ptr: *const c_char) -> Result<&'a str, String> {
    if ptr.is_null() {
        return Err("missing UTF-8 input".into());
    }
    CStr::from_ptr(ptr)
        .to_str()
        .map_err(|_| "input must be UTF-8".into())
}

/// Returns null if the host already has a session. Preview never registers the shim.
#[no_mangle]
pub extern "C" fn nw_native_open(
    shim: netplatform::MacShim,
    preview: i32,
    admin: i32,
) -> *mut c_void {
    if OPEN.swap(true, Ordering::AcqRel) {
        return std::ptr::null_mut();
    }
    let dir = netplatform::config_dir();
    let mut notice = if preview != 0 {
        Some("Preview: read-only".into())
    } else if admin == 0 {
        Some("Changes require an administrator account".into())
    } else {
        None
    };
    let lock = if may_enforce(preview, admin) {
        match EnforcerLock::acquire(&dir) {
            Ok(lock) => Some(lock),
            Err(e) => {
                notice = Some(e);
                None
            }
        }
    } else {
        None
    };
    let mut writable = may_enforce(preview, admin) && lock.is_some();
    let mut rules_checked = false;
    let edits = if writable {
        match edit_lock(&dir).and_then(|lock| load_rules(&dir).map(|_| lock)) {
            Ok(lock) => {
                rules_checked = true;
                Some(lock)
            }
            Err(e) => {
                writable = false;
                notice = Some(e);
                None
            }
        }
    } else {
        None
    };
    if preview == 0 {
        netplatform::set_mac_shim(shim);
    }
    let services = crate::ui::doctor::NativeServices::new(beta(&dir), preview != 0);
    if writable {
        crate::crash_reports(dir.clone());
    }
    let backend = netplatform::create_backend(netplatform::BackendOptions { passive: !writable });
    let engine = Engine::with_config_dir(backend, !writable, dir);
    let rules_stamp = rules_file_stamp(engine.config_dir());
    drop(edits);
    Box::into_raw(Box::new(Session {
        engine,
        writable,
        preview: preview != 0,
        stopped: false,
        services,
        notice,
        rules_stamp,
        rules_checked,
        _lock: if writable { lock } else { None },
    }))
    .cast()
}

/// # Safety
/// `session` must be null or a live session pointer; all session calls must be serialized.
#[no_mangle]
pub unsafe extern "C" fn nw_native_writable(session: *mut c_void) -> i32 {
    session
        .cast::<Session>()
        .as_ref()
        .is_some_and(|s| s.writable) as i32
}

/// # Safety
/// Follow the module's session and UTF-8 pointer contract; `selected_key` may be null.
#[no_mangle]
pub unsafe extern "C" fn nw_native_snapshot(
    session: *mut c_void,
    selected_key: *const c_char,
) -> *mut c_char {
    let Some(s) = session.cast::<Session>().as_mut() else {
        return response(json!({"error":"missing session"}));
    };
    let selected = if selected_key.is_null() {
        None
    } else {
        match input(selected_key) {
            Ok(key) => Some(key),
            Err(e) => return response(json!({"error":e})),
        }
    };
    response(s.snapshot(selected))
}

/// # Safety
/// Follow the module's session and UTF-8 pointer contract.
#[no_mangle]
pub unsafe extern "C" fn nw_native_action(
    session: *mut c_void,
    request: *const c_char,
) -> *mut c_char {
    let result = match session.cast::<Session>().as_mut() {
        Some(s) => input(request).and_then(|request| s.action(request)),
        None => Err("missing session".into()),
    };
    response(match result {
        Ok(message) => json!({"ok":true,"error":null,"message":message}),
        Err(e) => json!({"ok":false,"error":e,"message":null}),
    })
}

/// Stops the owner once, retaining its claim until close after the host callback/timeout.
/// # Safety
/// `session` must be null or live, and all session calls must be serialized.
#[no_mangle]
pub unsafe extern "C" fn nw_native_begin_shutdown(session: *mut c_void) {
    if let Some(s) = session.cast::<Session>().as_mut() {
        s.begin_shutdown();
    }
}

/// # Safety
/// Close a live session exactly once after draining its queue. Null is allowed.
#[no_mangle]
pub unsafe extern "C" fn nw_native_close(session: *mut c_void) {
    if session.is_null() {
        return;
    }
    let mut s = Box::from_raw(session.cast::<Session>());
    s.begin_shutdown();
    drop(s); // Keep the lock held through shutdown, then release the engine and lock.
    OPEN.store(false, Ordering::Release);
}

/// # Safety
/// `text` must be null or an unfreed string returned by this bridge, never an input string.
#[no_mangle]
pub unsafe extern "C" fn nw_native_free(text: *mut c_char) {
    if !text.is_null() {
        drop(CString::from_raw(text));
    }
}

/// Parses a limit string in one of the 8 fixed UI unit tokens into bytes/sec, or 0 if invalid.
/// # Safety
/// `text` and `unit` must be null or readable NUL-terminated UTF-8 strings.
#[no_mangle]
pub unsafe extern "C" fn nw_native_parse_limit(text: *const c_char, unit: *const c_char) -> u32 {
    let Ok(text) = input(text) else { return 0 };
    let Ok(unit) = input(unit) else { return 0 };
    let Some(unit) = parse_ui_unit(unit) else {
        return 0;
    };
    netcore::units::parse_limit(text, unit).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::{atomic::AtomicUsize, Arc};

    struct Fake {
        dir: PathBuf,
        policies: Arc<AtomicUsize>,
        stops: Arc<AtomicUsize>,
    }
    impl netcore::NetBackend for Fake {
        fn status(&self) -> netcore::BackendStatus {
            netcore::NetBackend::status(&netcore::NullBackend {
                reason: "offline test".into(),
            })
        }
        fn poll(&mut self) -> netcore::PollResult {
            netcore::PollResult {
                processes: vec![netcore::ProcInfo {
                    pid: 7,
                    name: "Fixture".into(),
                    path: Some("/fixture/app".into()),
                }],
                traffic: vec![netcore::TrafficSample {
                    pid: 7,
                    bytes_in: 100,
                    bytes_out: 50,
                }],
                ..Default::default()
            }
        }
        fn apply_policy(&mut self, _: &netcore::Policy) {
            self.policies.fetch_add(1, Ordering::SeqCst);
        }
        fn shutdown(&mut self) {
            self.stops.fetch_add(1, Ordering::SeqCst);
        }
        fn request_elevation(&mut self) -> Result<(), String> {
            Err("offline".into())
        }
        fn config_dir(&self) -> PathBuf {
            self.dir.clone()
        }
    }

    fn fixture(
        name: &str,
        writable: bool,
    ) -> (Session, PathBuf, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "nw-native-{name}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let policies = Arc::new(AtomicUsize::new(0));
        let stops = Arc::new(AtomicUsize::new(0));
        let mut engine = Engine::with_config_dir(
            Box::new(Fake {
                dir: dir.clone(),
                policies: policies.clone(),
                stops: stops.clone(),
            }),
            !writable,
            dir.clone(),
        );
        engine.tick();
        (
            Session {
                engine,
                writable,
                preview: false,
                stopped: false,
                // Offline fixtures never schedule real network services.
                services: crate::ui::doctor::NativeServices::new(false, true),
                notice: None,
                rules_stamp: rules_file_stamp(&dir),
                rules_checked: false,
                _lock: None,
            },
            dir,
            policies,
            stops,
        )
    }

    fn send(s: &mut Session, value: Value) -> Result<(), String> {
        s.action(&value.to_string()).map(|_| ())
    }

    #[test]
    fn preview_and_nonadmin_are_denied_without_files_or_shutdown() {
        assert!(!may_enforce(1, 1));
        assert!(!may_enforce(0, 0));
        assert!(may_enforce(0, 1));
        let (mut s, dir, _, stops) = fixture("denied", false);
        assert!(send(
            &mut s,
            json!({"action":"set_switch","which":"blocker","on":true})
        )
        .is_err());
        assert!(send(&mut s, json!({"action":"reset_totals"})).is_err());
        assert!(!dir.exists());
        let ptr = Box::into_raw(Box::new(s)).cast();
        unsafe {
            assert_eq!(nw_native_writable(ptr), 0);
            nw_native_close(ptr);
        }
        assert_eq!(stops.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn mutations_roundtrip_keep_ids_and_disable_limit_without_deleting_it() {
        let (mut s, dir, _, stops) = fixture("roundtrip", true);
        send(&mut s, json!({"action":"add_rule","key":"/fixture/app","dir":"Both","kind":{"Limit":{"bytes_per_sec":128}}})).unwrap();
        let id = s.engine.rules.rules[0].id;
        send(&mut s, json!({"action":"set_weight","id":id,"weight":10})).unwrap();
        send(&mut s, json!({"action":"edit_rule","id":id,"key":"/fixture/app","dir":"Both","kind":{"Limit":{"bytes_per_sec":256}}})).unwrap();
        send(
            &mut s,
            json!({"action":"set_limit","key":"/fixture/app","dir":"In","bytes_per_sec":null}),
        )
        .unwrap();
        assert_eq!(s.engine.rules.rules[0].id, id);
        assert_eq!(s.engine.rules.rules[0].weight, 10);
        assert!(!s.engine.rules.rules[0].enabled);
        send(
            &mut s,
            json!({"action":"set_fw","key":"/fixture/app","dir":"Out","decision":"Deny"}),
        )
        .unwrap();
        assert!(s.engine.rules.blocker_on);
        let disk = RuleSet::load(&dir.join("rules.json")).unwrap();
        assert_eq!(disk.policy(), s.engine.rules.policy());
        assert_eq!(s.engine.reloads, 0);
        let snapshot = s.snapshot(Some("/fixture/app"));
        assert_eq!(snapshot["version"], 1);
        assert_eq!(snapshot["apps"][0]["key"], "/fixture/app");
        assert_eq!(snapshot["history"][0], json!([50.0, 25.0]));
        send(
            &mut s,
            json!({"action":"reset_totals","key":"/fixture/app"}),
        )
        .unwrap();
        assert_eq!(s.engine.apps["/fixture/app"].total_in, 0);
        let ptr = Box::into_raw(Box::new(s)).cast();
        unsafe {
            assert_eq!(nw_native_writable(ptr), 1);
            nw_native_close(ptr);
        }
        assert_eq!(stops.load(Ordering::SeqCst), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn invalid_commands_stale_rules_and_bad_disk_never_apply_or_overwrite() {
        let (mut s, dir, policies, _) = fixture("invalid", true);
        send(
            &mut s,
            json!({"action":"set_limit","key":"/fixture/app","dir":"In","bytes_per_sec":10}),
        )
        .unwrap();
        let before = std::fs::read(dir.join("rules.json")).unwrap();
        let applied = policies.load(Ordering::SeqCst);
        for command in [
            json!({"action":"set_limit","key":"/fixture/app","dir":"In","bytes_per_sec":0}),
            json!({"action":"set_limit","key":"/arbitrary/path","dir":"In","bytes_per_sec":1}),
            json!({"action":"set_priority_settings","settings":{"mode":"Manual","down":0,"up":10}}),
            json!({"action":"remove_rule","id":999}),
            json!({"action":"set_switch","which":"other","on":true}),
        ] {
            assert!(send(&mut s, command).is_err());
        }
        assert_eq!(std::fs::read(dir.join("rules.json")).unwrap(), before);
        let mut external = s.engine.rules.clone();
        external.rules[0].weight = 8;
        external.save(&dir.join("rules.json")).unwrap();
        assert!(send(
            &mut s,
            json!({"action":"remove_rule","id":external.rules[0].id})
        )
        .is_err());
        assert_eq!(policies.load(Ordering::SeqCst), applied);
        std::fs::write(dir.join("rules.json"), "{").unwrap();
        assert!(send(
            &mut s,
            json!({"action":"set_switch","which":"limiter","on":false})
        )
        .is_err());
        assert!(s.snapshot(None)["error"].is_string());
        assert_eq!(
            std::fs::read_to_string(dir.join("rules.json")).unwrap(),
            "{"
        );
        assert_eq!(policies.load(Ordering::SeqCst), applied);
        assert!(!dir.join("rules.json.bad").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_and_busy_lock_errors_leave_engine_unchanged() {
        let (mut s, dir, policies, _) = fixture("save-fail", true);
        let applied = policies.load(Ordering::SeqCst);
        let lock = edit_lock(&dir).unwrap();
        assert!(send(
            &mut s,
            json!({"action":"set_switch","which":"blocker","on":true})
        )
        .is_err());
        drop(lock);
        // A directory at the destination makes atomic rename fail after validation.
        let mut rules = s.engine.rules.clone();
        rules.blocker_on = true;
        std::fs::create_dir(dir.join("rules.json")).unwrap();
        assert!(rules.save(&dir.join("rules.json")).is_err());
        assert!(!s.engine.rules.blocker_on);
        assert_eq!(policies.load(Ordering::SeqCst), applied);
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&dir, "not a directory").unwrap();
        assert!(send(&mut s, json!({"action":"reset_totals"})).is_err());
        std::fs::remove_file(dir).unwrap();
    }

    #[test]
    fn shutdown_is_terminal_idempotent_and_watch_only_never_stops() {
        for writable in [false, true] {
            let (s, dir, policies, stops) = fixture("shutdown", writable);
            let ptr = Box::into_raw(Box::new(s)).cast();
            unsafe {
                nw_native_begin_shutdown(ptr);
                nw_native_begin_shutdown(ptr);
                assert_eq!(nw_native_writable(ptr), 0);
                let s = &mut *ptr.cast::<Session>();
                let total = s.engine.session_total;
                let applied = policies.load(Ordering::SeqCst);
                if dir.exists() {
                    std::fs::remove_dir_all(&dir).unwrap();
                }
                assert_eq!(s.snapshot(None)["writable"], false);
                assert_eq!(s.snapshot(None)["services"]["updater"]["eligible"], false);
                for action in [
                    "doctor_run",
                    "doctor_save",
                    "update_channel",
                    "uninstall",
                    "reset_totals",
                ] {
                    assert!(send(s, json!({"action":action})).is_err());
                }
                assert_eq!(s.engine.session_total, total);
                assert_eq!(policies.load(Ordering::SeqCst), applied);
                nw_native_close(ptr);
                nw_native_close(std::ptr::null_mut());
                nw_native_begin_shutdown(std::ptr::null_mut());
            }
            assert_eq!(stops.load(Ordering::SeqCst), usize::from(writable));
            assert!(
                !dir.exists(),
                "teardown must never recreate removed settings"
            );
        }
    }

    #[test]
    fn invalid_or_busy_rules_keep_last_good_policy_and_keep_polling() {
        let (mut invalid, invalid_dir, invalid_policies, _) = fixture("bad-poll", true);
        let (mut busy, busy_dir, busy_policies, _) = fixture("busy-poll", true);
        let (mut valid, valid_dir, valid_policies, _) = fixture("valid-poll", true);
        std::fs::create_dir_all(&invalid_dir).unwrap();
        let mut bad = invalid.engine.rules.clone();
        bad.next_id = u64::MAX;
        bad.save(&invalid_dir.join("rules.json")).unwrap();
        let lock = edit_lock(&busy_dir).unwrap();
        let mut changed = busy.engine.rules.clone();
        changed.blocker_on = !changed.blocker_on;
        changed.save(&busy_dir.join("rules.json")).unwrap();
        changed.save(&valid_dir.join("rules.json")).unwrap();
        let counts = [
            invalid_policies.load(Ordering::SeqCst),
            busy_policies.load(Ordering::SeqCst),
            valid_policies.load(Ordering::SeqCst),
        ];
        std::thread::sleep(std::time::Duration::from_secs(2));
        assert!(invalid.snapshot(None)["error"].is_string());
        assert!(busy.snapshot(None)["error"].is_string());
        assert!(valid.snapshot(None)["error"].is_null());
        assert_eq!(invalid.engine.rules.next_id, 0);
        assert_ne!(busy.engine.rules.blocker_on, changed.blocker_on);
        assert_eq!(valid.engine.rules.blocker_on, changed.blocker_on);
        assert_eq!(invalid_policies.load(Ordering::SeqCst), counts[0]);
        assert_eq!(busy_policies.load(Ordering::SeqCst), counts[1]);
        assert_eq!(valid_policies.load(Ordering::SeqCst), counts[2] + 1);
        for s in [&invalid, &busy, &valid] {
            assert_eq!(s.engine.session_total, (200, 100));
        }
        assert_eq!(
            load_rules(&invalid_dir).unwrap_err(),
            "rule id space exhausted"
        );
        drop(lock);
        for dir in [invalid_dir, busy_dir, valid_dir] {
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn services_preview_and_nonowner_actions_are_routed_before_rule_parser() {
        let (mut s, dir, _, _) = fixture("services", false);
        s.preview = true;
        for action in [
            "doctor_run",
            "doctor_save",
            "update_channel",
            "update_install",
            "update_dismiss",
        ] {
            let error = s
                .action(&json!({"action":action,"beta":true}).to_string())
                .unwrap_err();
            assert_eq!(error, "Services are disabled in preview");
        }
        assert!(s
            .uninstall_with(|_, _, _| panic!("preview uninstall"))
            .is_err());
        let snapshot = s.snapshot(None);
        assert!(snapshot["services"]["doctor"]["checks"]
            .as_array()
            .unwrap()
            .is_empty());
        assert_eq!(snapshot["services"]["updater"]["eligible"], false);
        s.preview = false;
        s.services = crate::ui::doctor::NativeServices::new(false, false);
        for action in [
            "doctor_save",
            "update_channel",
            "update_install",
            "update_dismiss",
        ] {
            assert_eq!(
                s.action(&json!({"action":action}).to_string()).unwrap_err(),
                "Only the enforcement owner may change services or save reports"
            );
        }
        assert!(s
            .uninstall_with(|_, _, _| panic!("watch-only uninstall"))
            .is_err());
        // A stopped service proves routing without starting real network probes.
        s.services.begin_shutdown();
        assert_eq!(
            s.action(r#"{"action":"doctor_run"}"#).unwrap_err(),
            "Services are shutting down"
        );
        assert!(!dir.exists());
    }

    #[test]
    fn owner_uninstall_callback_stops_once_holds_claim_and_never_resumes() {
        let (mut s, dir, _, stops) = fixture("uninstall", true);
        let Ok(lock) = EnforcerLock::acquire(&dir) else {
            eprintln!("owner uninstall seam skipped: live enforcer or occupied test claim");
            return;
        };
        s._lock = Some(lock);
        assert!(s
            .uninstall_with(|dir, keep, _| {
                assert!(!keep);
                assert_eq!(stops.load(Ordering::SeqCst), 1);
                assert!(EnforcerLock::acquire(dir).is_err());
                std::fs::remove_dir_all(dir).unwrap();
                Err("fixture removal failure".into())
            })
            .is_err());
        assert!(s.stopped && !s.writable);
        assert!(EnforcerLock::acquire(&dir).is_err());
        assert!(s
            .uninstall_with(|_, _, _| panic!("must not retry"))
            .is_err());
        assert_eq!(s.snapshot(None)["writable"], false);
        s.begin_shutdown();
        assert_eq!(stops.load(Ordering::SeqCst), 1);
        assert!(!dir.exists());
        drop(s);
        let (mut s, dir, _, stops) = fixture("uninstall-success", true);
        s._lock = Some(EnforcerLock::acquire(&dir).unwrap());
        let message = s
            .uninstall_with(|_, _, _| Ok(vec!["fixture component".into()]))
            .unwrap()
            .unwrap();
        assert!(message.contains("fixture component"));
        s.begin_shutdown();
        assert_eq!(stops.load(Ordering::SeqCst), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn beta_is_best_effort_boolean_and_peers_count_only_open_remote_ips() {
        let (mut s, dir, _, _) = fixture("snapshot", false);
        assert!(!beta(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        for (text, expected) in [
            ("{", false),
            (r#"{"beta":"yes"}"#, false),
            (r#"{"beta":true,"unknown":1}"#, true),
        ] {
            std::fs::write(dir.join("ui.json"), text).unwrap();
            assert_eq!(beta(&dir), expected);
        }
        let app = s.engine.apps.get_mut("/fixture/app").unwrap();
        for (remote, state) in [
            (Some("10.0.0.1:443"), "Established"),
            (Some("10.0.0.1:80"), "Established"),
            (Some("1.1.1.1:443"), "Established"),
            (Some("8.8.8.8:443"), netcore::engine::CLOSED),
            (None, "Listening"),
        ] {
            app.connections.push(netcore::ConnInfo {
                pid: 7,
                proto: netcore::Proto::Tcp,
                local: "127.0.0.1:1234".parse().unwrap(),
                remote: remote.map(|r| r.parse().unwrap()),
                state: state.into(),
            });
        }
        assert_eq!(
            s.snapshot(None)["peers"],
            json!([
                {"address":"1.1.1.1","local":false,"connections":1},
                {"address":"10.0.0.1","local":true,"connections":2}
            ])
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn persisted_id_and_capacity_validation() {
        let mut rules = RuleSet::default();
        rules.next_id = u64::MAX;
        assert!(validate_rules(&rules).is_err());
        rules.next_id = 0;
        let id = rules.add(
            "/fixture/app",
            "Fixture",
            Dir::In,
            RuleKind::Limit { bytes_per_sec: 1 },
        );
        rules.rules.push(rules.rules[0].clone());
        assert!(validate_rules(&rules).is_err());
        rules.rules.pop();
        rules.next_id = id - 1;
        assert!(validate_rules(&rules).is_err());
        assert!(unsafe { input(std::ptr::null()) }.is_err());
        let invalid = [255u8, 0];
        assert!(unsafe { input(invalid.as_ptr().cast()) }.is_err());
        let text = response(json!({"message":"embedded\u{0}NUL"}));
        assert!(unsafe { input(text) }.is_ok());
        unsafe {
            nw_native_free(text);
        }
    }

    #[test]
    fn parse_limit_bridge_maps_all_ui_units_and_rejects_invalid() {
        let parse = |text: &str, unit: &str| {
            let t = CString::new(text).unwrap();
            let u = CString::new(unit).unwrap();
            unsafe { nw_native_parse_limit(t.as_ptr(), u.as_ptr()) }
        };
        assert_eq!(parse("500", "B"), 500);
        assert_eq!(parse("64", "KB"), 64 * 1024);
        assert_eq!(parse("1.5", "MB"), 1_572_864);
        assert_eq!(parse("1", "GB"), 1 << 30);
        assert_eq!(parse("8", "b"), 1);
        assert_eq!(parse("10", "Kb"), 1280);
        assert_eq!(parse("10", "Mb"), 1_310_720);
        assert_eq!(parse("1", "Gb"), 134_217_728);
        assert_eq!(parse("4294967295", "B"), u32::MAX);
        assert_eq!(parse("4294967296", "B"), 0);
        assert_eq!(parse("0", "KB"), 0);
        assert_eq!(parse("-1", "KB"), 0);
        assert_eq!(parse("abc", "KB"), 0);
        assert_eq!(parse("10", "kb"), 0);
        assert_eq!(parse("10", "TB"), 0);
        let ok = CString::new("10").unwrap();
        assert_eq!(unsafe { nw_native_parse_limit(std::ptr::null(), ok.as_ptr()) }, 0);
        assert_eq!(unsafe { nw_native_parse_limit(ok.as_ptr(), std::ptr::null()) }, 0);
    }

    #[test]
    fn snapshot_serializes_rule_status_count_from_selected_enabled_rules() {
        let (mut s, dir, _, _) = fixture("rule_count", false);
        // Blocker and limiter switches off should not zero rule_status_count (matches egui).
        s.engine.rules.blocker_on = false;
        s.engine.rules.limiter_on = false;
        let lim_in = s.engine.rules.add(
            "/fixture/app",
            "Fixture",
            Dir::In,
            RuleKind::Limit { bytes_per_sec: 1024 },
        );
        let fw_both = s.engine.rules.add(
            "/fixture/app",
            "Fixture",
            Dir::Both,
            RuleKind::Firewall { action: FwAction::Deny },
        );
        let _prio = s.engine.rules.add(
            "/fixture/app",
            "Fixture",
            Dir::Both,
            RuleKind::Priority {
                level: Priority::High,
            },
        );
        s.engine.rules.save(&dir.join("rules.json")).unwrap();
        let snap = s.snapshot(None);
        assert_eq!(snap["apps"][0]["rule_status_count"], json!(3));

        // Disabling the winning download limit reduces count by 1.
        s.engine.rules.get_mut(lim_in).unwrap().enabled = false;
        s.engine.rules.save(&dir.join("rules.json")).unwrap();
        let snap = s.snapshot(None);
        assert_eq!(snap["apps"][0]["rule_status_count"], json!(2));

        // Disabling Both firewall reduces count by 2 (In + Out).
        s.engine.rules.get_mut(fw_both).unwrap().enabled = false;
        s.engine.rules.save(&dir.join("rules.json")).unwrap();
        let snap = s.snapshot(None);
        assert_eq!(snap["apps"][0]["rule_status_count"], json!(0));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn priority_and_quota_switches_and_quota_mutations_roundtrip() {
        let (mut s, dir, _, _) = fixture("prio_quota", true);
        assert_eq!(s.snapshot(None)["priority_on"], json!(true));
        assert_eq!(s.snapshot(None)["quota_on"], json!(false));
        s.action(r#"{"action":"set_switch","which":"priority","on":false}"#)
            .unwrap();
        s.action(r#"{"action":"set_switch","which":"quota","on":true}"#)
            .unwrap();
        assert!(s
            .action(r#"{"action":"set_quota","key":"/fixture/app","bytes":0}"#)
            .is_err());
        s.action(r#"{"action":"set_quota","key":"/fixture/app","bytes":1048576}"#)
            .unwrap();
        let snap = s.snapshot(None);
        assert_eq!(snap["priority_on"], json!(false));
        assert_eq!(snap["quota_on"], json!(true));
        assert_eq!(snap["quotas"]["/fixture/app"], json!(1048576));
        s.action(r#"{"action":"set_quota","key":"/fixture/app","bytes":null}"#)
            .unwrap();
        assert_eq!(s.snapshot(None)["quotas"], json!({}));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unchanged_rules_skip_lock_and_external_edits_are_detected() {
        let (mut s, dir, policies, _) = fixture("stamp-skip", true);
        send(
            &mut s,
            json!({"action":"set_switch","which":"blocker","on":true}),
        )
        .unwrap();
        let applied = policies.load(Ordering::SeqCst);

        // Hold rules.json.lock externally; unchanged rules.json must skip locking and succeed.
        let lock = edit_lock(&dir).unwrap();
        let snap = s.snapshot(None);
        assert!(snap["error"].is_null());
        assert_eq!(policies.load(Ordering::SeqCst), applied);
        drop(lock);

        // External edits change file metadata/inode and must be detected on the next snapshot.
        let mut external = s.engine.rules.clone();
        external.limiter_on = !external.limiter_on;
        external.save(&dir.join("rules.json")).unwrap();
        let snap = s.snapshot(None);
        assert!(snap["error"].is_null());
        assert_eq!(s.engine.rules.limiter_on, external.limiter_on);
        assert_eq!(policies.load(Ordering::SeqCst), applied + 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
