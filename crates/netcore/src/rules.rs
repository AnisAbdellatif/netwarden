//! Rules: speed limits and firewall (allow/deny) per application and direction.
//!
//! Modelled on the original's `LimitRule` (direction + limit in bytes per second) and
//! `FwRule` (direction + action). Rules are tied to an application path.

use serde::{Deserialize, Serialize};

/// A stable key for an application: its executable path (or a pseudo name such as "system"
/// for the kernel), lower-cased where paths are case-insensitive.
pub type AppKey = String;

pub fn app_key(path: &str) -> AppKey {
    // Linux paths are case-sensitive: /opt/Tools/x and /opt/tools/x are different programs.
    // Android keeps lower-casing: package keys were stored that way.
    if cfg!(target_os = "linux") {
        path.trim().to_owned()
    } else {
        path.trim().to_lowercase()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Dir {
    /// Download / incoming.
    In,
    /// Upload / outgoing.
    Out,
    Both,
}

impl Dir {
    pub fn covers(self, d: Dir) -> bool {
        self == Dir::Both || self == d
    }
    pub fn label(self) -> &'static str {
        match self {
            Dir::In => "In",
            Dir::Out => "Out",
            Dir::Both => "Both",
        }
    }
    /// For speed limits, where the direction is the data's.
    pub fn data_label(self) -> &'static str {
        match self {
            Dir::In => "Download",
            Dir::Out => "Upload",
            Dir::Both => "Download and upload",
        }
    }
    /// For allow/block rules, where the direction is the connection's: "Out" covers every
    /// connection the app opens (downloads included), "In" those others open to it.
    pub fn connection_label(self) -> &'static str {
        match self {
            Dir::In => "incoming connections",
            Dir::Out => "internet access",
            Dir::Both => "all network access",
        }
    }
}

impl FwAction {
    /// "Block internet access", "Allow incoming connections", …
    pub fn rule_label(self, dir: Dir) -> String {
        let verb = match self {
            FwAction::Allow => "Allow",
            FwAction::Deny => "Block",
        };
        format!("{verb} {}", dir.connection_label())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FwAction {
    Allow,
    Deny,
}

impl FwAction {
    pub fn label(self) -> &'static str {
        match self {
            FwAction::Allow => "Allow",
            FwAction::Deny => "Deny",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleKind {
    /// Limit in bytes per second (1..=4294967295).
    Limit {
        bytes_per_sec: u32,
    },
    Firewall {
        action: FwAction,
    },
    /// Share of the line when it is full (see `priority`). Direction is always Both.
    Priority {
        level: Priority,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
    Critical,
}

impl Priority {
    pub const ALL: [Priority; 4] = [Priority::Critical, Priority::High, Priority::Normal, Priority::Low];
    pub fn label(self) -> &'static str {
        match self {
            Priority::Low => "Low",
            Priority::Normal => "Normal",
            Priority::High => "High",
            Priority::Critical => "Critical",
        }
    }
}

/// How priority learns the line's capacity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CapacityMode {
    /// Speeds the person enters (`PrioritySettings.down` / `up`).
    Manual,
    /// The highest total rate seen recently.
    #[default]
    Peak,
    /// Backs off when the delay to the internet rises (a queue is building at the router).
    Delay,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrioritySettings {
    pub mode: CapacityMode,
    /// Line speeds in bytes/s, for `Manual`.
    pub down: u32,
    pub up: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub id: u64,
    /// Executable path as shown to the person.
    pub app_path: String,
    pub app_name: String,
    pub dir: Dir,
    pub kind: RuleKind,
    pub enabled: bool,
    /// Higher weight wins when two rules of the same type disagree.
    pub weight: i32,
    pub created_unix: u64,
}

impl Rule {
    pub fn key(&self) -> AppKey {
        app_key(&self.app_path)
    }
    pub fn is_limit(&self) -> bool {
        matches!(self.kind, RuleKind::Limit { .. })
    }
    pub fn is_fw(&self) -> bool {
        matches!(self.kind, RuleKind::Firewall { .. })
    }
    pub fn is_priority(&self) -> bool {
        matches!(self.kind, RuleKind::Priority { .. })
    }
}

/// What the OS layer must enforce for one application.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AppPolicy {
    pub key: AppKey,
    pub path: String,
    pub limit_in: Option<u32>,
    pub limit_out: Option<u32>,
    pub deny_in: bool,
    pub deny_out: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Policy {
    pub apps: Vec<AppPolicy>,
}

impl Policy {
    pub fn has_limits(&self) -> bool {
        self.apps
            .iter()
            .any(|a| a.limit_in.is_some() || a.limit_out.is_some())
    }
    pub fn get(&self, key: &str) -> Option<&AppPolicy> {
        self.apps.iter().find(|a| a.key == key)
    }
}

pub fn merge_overlay(base: &mut Policy, overlay: &Policy, blocker_on: bool, limiter_on: bool) {
    for extra in &overlay.apps {
        let deny_in = blocker_on && extra.deny_in;
        let deny_out = blocker_on && extra.deny_out;
        let limit_in = extra.limit_in.filter(|_| limiter_on);
        let limit_out = extra.limit_out.filter(|_| limiter_on);
        if !deny_in && !deny_out && limit_in.is_none() && limit_out.is_none() {
            continue;
        }
        if let Some(app) = base.apps.iter_mut().find(|app| app.key == extra.key) {
            app.deny_in |= deny_in;
            app.deny_out |= deny_out;
            app.limit_in = app.limit_in.into_iter().chain(limit_in).min();
            app.limit_out = app.limit_out.into_iter().chain(limit_out).min();
        } else {
            base.apps.push(AppPolicy {
                deny_in,
                deny_out,
                limit_in,
                limit_out,
                ..extra.clone()
            });
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleSet {
    pub rules: Vec<Rule>,
    pub next_id: u64,
    /// Toolbar "Blocker On": firewall (Deny) rules are enforced.
    #[serde(default)]
    pub blocker_on: bool,
    /// Toolbar "Limiter On": speed limits are enforced.
    #[serde(default = "yes")]
    pub limiter_on: bool,
    /// Dynamic priority bandwidth caps are enforced.
    #[serde(default = "yes")]
    pub priority_on: bool,
    /// Usage budgets in `quotas` block apps once reached.
    #[serde(default)]
    pub quota_on: bool,
    /// Per-app usage budgets in bytes (enforced when `quota_on` is true).
    #[serde(default)]
    pub quotas: std::collections::BTreeMap<AppKey, u64>,
    #[serde(default)]
    pub priority: PrioritySettings,
}

fn yes() -> bool {
    true
}

impl Default for RuleSet {
    /// As in the original's toolbar: Limiter on, Blocker off.
    fn default() -> Self {
        RuleSet {
            rules: Vec::new(),
            next_id: 0,
            blocker_on: false,
            limiter_on: true,
            priority_on: true,
            quota_on: false,
            quotas: std::collections::BTreeMap::new(),
            priority: PrioritySettings::default(),
        }
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl RuleSet {
    /// Reads a rules file; a missing file is the default rule set.
    pub fn load(path: &std::path::Path) -> Result<RuleSet, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(RuleSet::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Writes atomically, so a reader (the GUI, `run`) never sees half a file.
    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        let err = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        let dir = path.parent().unwrap_or(std::path::Path::new("."));
        let text = serde_json::to_string_pretty(self).map_err(|e| err(&e))?;
        crate::fsuser::as_user(dir, || {
            std::fs::create_dir_all(dir)?;
            crate::fsuser::write_atomic(path, text.as_bytes())
        })
        .map_err(|e| err(&e))
    }

    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn add(&mut self, app_path: &str, app_name: &str, dir: Dir, kind: RuleKind) -> u64 {
        let id = self.new_id();
        self.rules.push(Rule {
            id,
            app_path: app_path.to_string(),
            app_name: app_name.to_string(),
            dir,
            kind,
            enabled: true,
            weight: 0,
            created_unix: now_unix(),
        });
        id
    }

    pub fn remove(&mut self, id: u64) {
        self.rules.retain(|r| r.id != id);
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Rule> {
        self.rules.iter_mut().find(|r| r.id == id)
    }

    /// Rules of one app, in order: higher weight first, then newer first.
    fn ranked<'a>(&'a self, key: &str) -> std::vec::IntoIter<&'a Rule> {
        let mut v: Vec<&Rule> = self.rules.iter().filter(|r| r.key() == key).collect();
        v.sort_by(|a, b| b.weight.cmp(&a.weight).then(b.id.cmp(&a.id)));
        v.into_iter()
    }

    /// The limit rule the activity cell edits for (app, dir): the top-ranked limit rule that
    /// covers exactly this direction, or one covering both.
    pub fn limit_rule(&self, key: &str, dir: Dir) -> Option<&Rule> {
        self.ranked(key)
            .find(|r| r.is_limit() && r.dir == dir)
            .or_else(|| self.ranked(key).find(|r| r.is_limit() && r.dir.covers(dir)))
    }

    pub fn fw_rule(&self, key: &str, dir: Dir) -> Option<&Rule> {
        self.ranked(key)
            .find(|r| r.is_fw() && r.dir == dir)
            .or_else(|| self.ranked(key).find(|r| r.is_fw() && r.dir.covers(dir)))
    }

    /// The limit in force: the top-ranked enabled limit rule covering `dir`.
    pub fn effective_limit(&self, key: &str, dir: Dir) -> Option<u32> {
        self.ranked(key)
            .filter(|r| r.enabled && r.dir.covers(dir))
            .find_map(|r| match r.kind {
                RuleKind::Limit { bytes_per_sec } => Some(bytes_per_sec),
                _ => None,
            })
    }

    /// The firewall action in force (None = no rule, traffic allowed).
    pub fn effective_fw(&self, key: &str, dir: Dir) -> Option<FwAction> {
        self.ranked(key)
            .filter(|r| r.enabled && r.dir.covers(dir))
            .find_map(|r| match r.kind {
                RuleKind::Firewall { action } => Some(action),
                _ => None,
            })
    }

    /// The priority in force; None = no rule (Normal).
    pub fn effective_priority(&self, key: &str) -> Option<Priority> {
        self.ranked(key).filter(|r| r.enabled).find_map(|r| match r.kind {
            RuleKind::Priority { level } => Some(level),
            _ => None,
        })
    }

    /// Inline choice: set the app's priority; None removes its priority rules.
    pub fn set_priority(&mut self, path: &str, name: &str, level: Option<Priority>) {
        let key = app_key(path);
        self.rules.retain(|r| !(r.key() == key && r.is_priority()));
        if let Some(level) = level {
            self.add(path, name, Dir::Both, RuleKind::Priority { level });
        }
    }

    /// Inline editor: set (or create) the limit for one direction and enable it.
    pub fn set_limit(&mut self, path: &str, name: &str, dir: Dir, bytes_per_sec: u32) {
        let key = app_key(path);
        let id = self
            .ranked(&key)
            .find(|r| r.is_limit() && r.dir == dir)
            .map(|r| r.id);
        match id.and_then(|id| self.get_mut(id)) {
            Some(r) => {
                r.kind = RuleKind::Limit { bytes_per_sec };
                r.enabled = true;
            }
            None => {
                self.add(path, name, dir, RuleKind::Limit { bytes_per_sec });
            }
        }
    }

    /// Inline checkbox: switch the limit of one direction on/off. Returns false when there
    /// is no rule yet (the caller should open the editor to ask for a value).
    pub fn toggle_limit(&mut self, key: &str, dir: Dir, on: bool) -> bool {
        let id = self.limit_rule(key, dir).map(|r| r.id);
        match id.and_then(|id| self.get_mut(id)) {
            Some(r) => {
                r.enabled = on;
                true
            }
            None => false,
        }
    }

    /// Inline firewall choice: like the original, choosing an action enables the rule and
    /// saves it at once. `None` removes the app's rule for that direction.
    pub fn set_fw(&mut self, path: &str, name: &str, dir: Dir, action: Option<FwAction>) {
        let key = app_key(path);
        match action {
            None => self
                .rules
                .retain(|r| !(r.key() == key && r.is_fw() && r.dir == dir)),
            Some(action) => {
                // Asking for Deny means the person wants blocking: switch the Blocker on.
                if action == FwAction::Deny {
                    self.blocker_on = true;
                }
                let id = self
                    .ranked(&key)
                    .find(|r| r.is_fw() && r.dir == dir)
                    .map(|r| r.id);
                match id.and_then(|id| self.get_mut(id)) {
                    Some(r) => {
                        r.kind = RuleKind::Firewall { action };
                        r.enabled = true;
                    }
                    None => {
                        self.add(path, name, dir, RuleKind::Firewall { action });
                    }
                }
            }
        }
    }

    /// Everything the OS layer must enforce.
    pub fn policy(&self) -> Policy {
        let mut keys: Vec<(AppKey, String)> = Vec::new();
        for r in &self.rules {
            if r.enabled && !keys.iter().any(|(k, _)| *k == r.key()) {
                keys.push((r.key(), r.app_path.clone()));
            }
        }
        let apps = keys
            .into_iter()
            .map(|(key, path)| AppPolicy {
                limit_in: self
                    .effective_limit(&key, Dir::In)
                    .filter(|_| self.limiter_on),
                limit_out: self
                    .effective_limit(&key, Dir::Out)
                    .filter(|_| self.limiter_on),
                deny_in: self.blocker_on
                    && self.effective_fw(&key, Dir::In) == Some(FwAction::Deny),
                deny_out: self.blocker_on
                    && self.effective_fw(&key, Dir::Out) == Some(FwAction::Deny),
                key,
                path,
            })
            .filter(|a| a.limit_in.is_some() || a.limit_out.is_some() || a.deny_in || a.deny_out)
            .collect();
        Policy { apps }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_takes_stricter_rules_and_respects_switches() {
        let app = AppPolicy {
            key: "a".into(), path: "/a".into(), deny_in: true, deny_out: false,
            limit_in: Some(10), limit_out: Some(20),
        };
        let base = Policy { apps: vec![app.clone()] };
        let overlay = Policy { apps: vec![
            AppPolicy { deny_in: false, deny_out: true, limit_in: Some(15), limit_out: Some(5), ..app.clone() },
            AppPolicy { key: "b".into(), path: "/b".into(), ..app },
        ] };
        let mut disabled = base.clone();
        merge_overlay(&mut disabled, &overlay, false, false);
        assert_eq!(disabled, base);
        let mut block = base.clone();
        merge_overlay(&mut block, &overlay, true, false);
        assert!(block.apps[0].deny_in && block.apps[0].deny_out);
        assert_eq!(block.apps[0].limit_out, Some(20));
        assert_eq!(block.apps[1].limit_in, None);
        let mut limit = base;
        merge_overlay(&mut limit, &overlay, false, true);
        assert!(!limit.apps[0].deny_out && !limit.apps[1].deny_in);
        assert_eq!(limit.apps[0].limit_in, Some(10));
        assert_eq!(limit.apps[0].limit_out, Some(5));
        assert_eq!(limit.apps[1].path, "/b");
    }

    #[test]
    fn higher_weight_changes_the_policy_for_overlapping_rules() {
        let mut rules = RuleSet::default();
        let older = rules.add(
            "app.exe",
            "App",
            Dir::Both,
            RuleKind::Limit {
                bytes_per_sec: 1000,
            },
        );
        rules.add(
            "app.exe",
            "App",
            Dir::In,
            RuleKind::Limit {
                bytes_per_sec: 2000,
            },
        );
        assert_eq!(rules.policy().apps[0].limit_in, Some(2000));
        rules.get_mut(older).unwrap().weight = 1;
        assert_eq!(rules.policy().apps[0].limit_in, Some(1000));
    }

    #[test]
    fn limits_and_firewall() {
        let mut rs = RuleSet::default();
        rs.set_limit("c:\\a.exe", "A", Dir::In, 1000);
        assert_eq!(rs.effective_limit("c:\\a.exe", Dir::In), Some(1000));
        assert_eq!(rs.effective_limit("c:\\a.exe", Dir::Out), None);
        rs.toggle_limit("c:\\a.exe", Dir::In, false);
        assert_eq!(rs.effective_limit("c:\\a.exe", Dir::In), None);
        rs.set_fw("c:\\a.exe", "A", Dir::Out, Some(FwAction::Deny));
        let p = rs.policy();
        assert!(p.apps[0].deny_out && !p.apps[0].deny_in);
        rs.add(
            "c:\\a.exe",
            "A",
            Dir::Both,
            RuleKind::Limit { bytes_per_sec: 5 },
        );
        assert_eq!(rs.effective_limit("c:\\a.exe", Dir::Out), Some(5));
    }

    #[test]
    fn app_keys_follow_the_platform_case_rules() {
        assert_eq!(app_key(" /opt/Tools/Sync "), app_key("/opt/Tools/Sync"));
        let same = app_key("/opt/Tools/Sync") == app_key("/opt/tools/sync");
        assert_eq!(same, !cfg!(target_os = "linux"));
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = std::env::temp_dir().join(format!("nw-rules-{}", std::process::id()));
        let path = dir.join("rules.json");
        assert_eq!(RuleSet::load(&path).unwrap().rules.len(), 0);
        let mut rs = RuleSet::default();
        rs.set_limit("/bin/a", "a", Dir::In, 1000);
        rs.set_fw("/bin/a", "a", Dir::Out, Some(FwAction::Deny));
        rs.save(&path).unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no temp file left");
        let back = RuleSet::load(&path).unwrap();
        assert_eq!(back.policy(), rs.policy());
        assert!(back.blocker_on);
        std::fs::write(&path, "{").unwrap();
        assert!(RuleSet::load(&path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_limit_edits_top_ranked_rule() {
        let mut rs = RuleSet::default();
        let older = rs.add("/bin/a", "a", Dir::In, RuleKind::Limit { bytes_per_sec: 100 });
        rs.add("/bin/a", "a", Dir::In, RuleKind::Limit { bytes_per_sec: 200 });
        assert_eq!(rs.effective_limit("/bin/a", Dir::In), Some(200));

        // Newer rule wins on equal weight.
        rs.set_limit("/bin/a", "a", Dir::In, 300);
        assert_eq!(rs.effective_limit("/bin/a", Dir::In), Some(300));

        // Higher-weight older rule wins over newer rule.
        rs.get_mut(older).unwrap().weight = 10;
        assert_eq!(rs.effective_limit("/bin/a", Dir::In), Some(100));
        rs.set_limit("/bin/a", "a", Dir::In, 500);
        assert_eq!(rs.effective_limit("/bin/a", Dir::In), Some(500));
    }

    #[test]
    fn set_fw_edits_top_ranked_rule() {
        let mut rs = RuleSet::default();
        let older = rs.add("/bin/a", "a", Dir::In, RuleKind::Firewall { action: FwAction::Allow });
        rs.add("/bin/a", "a", Dir::In, RuleKind::Firewall { action: FwAction::Deny });
        assert_eq!(rs.effective_fw("/bin/a", Dir::In), Some(FwAction::Deny));

        // Newer rule wins on equal weight.
        rs.set_fw("/bin/a", "a", Dir::In, Some(FwAction::Allow));
        assert_eq!(rs.effective_fw("/bin/a", Dir::In), Some(FwAction::Allow));

        // Higher-weight older rule wins over newer rule.
        rs.get_mut(older).unwrap().weight = 10;
        rs.set_fw("/bin/a", "a", Dir::In, Some(FwAction::Deny));
        assert_eq!(rs.effective_fw("/bin/a", Dir::In), Some(FwAction::Deny));
    }
}
