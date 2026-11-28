//! Rules: speed limits and firewall (allow/deny) per application and direction.
//!
//! Modelled on the original's `LimitRule` (direction + limit in bytes per second) and
//! `FwRule` (direction + action). Rules are tied to an application path.

use serde::{Deserialize, Serialize};

/// A stable key for an application: its lower-cased executable path (or a pseudo name such
/// as "system" for the kernel).
pub type AppKey = String;

pub fn app_key(path: &str) -> AppKey {
    path.trim().to_lowercase()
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
    Limit { bytes_per_sec: u32 },
    Firewall { action: FwAction },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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
}

/// What the OS layer must enforce for one application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppPolicy {
    pub key: AppKey,
    pub path: String,
    pub limit_in: Option<u32>,
    pub limit_out: Option<u32>,
    pub deny_in: bool,
    pub deny_out: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    pub apps: Vec<AppPolicy>,
}

impl Policy {
    pub fn has_limits(&self) -> bool {
        self.apps.iter().any(|a| a.limit_in.is_some() || a.limit_out.is_some())
    }
    pub fn get(&self, key: &str) -> Option<&AppPolicy> {
        self.apps.iter().find(|a| a.key == key)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RuleSet {
    pub rules: Vec<Rule>,
    pub next_id: u64,
    /// Toolbar "Blocker On": firewall (Deny) rules are enforced.
    #[serde(default)]
    pub blocker_on: bool,
    /// Toolbar "Limiter On": speed limits are enforced.
    #[serde(default = "yes")]
    pub limiter_on: bool,
}

fn yes() -> bool {
    true
}

impl Default for RuleSet {
    /// As in the original's toolbar: Limiter on, Blocker off.
    fn default() -> Self {
        RuleSet { rules: Vec::new(), next_id: 0, blocker_on: false, limiter_on: true }
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl RuleSet {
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
        self.ranked(key).find(|r| r.is_limit() && r.dir == dir)
            .or_else(|| self.ranked(key).find(|r| r.is_limit() && r.dir.covers(dir)))
    }

    pub fn fw_rule(&self, key: &str, dir: Dir) -> Option<&Rule> {
        self.ranked(key).find(|r| r.is_fw() && r.dir == dir)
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

    /// Inline editor: set (or create) the limit for one direction and enable it.
    pub fn set_limit(&mut self, path: &str, name: &str, dir: Dir, bytes_per_sec: u32) {
        let key = app_key(path);
        let found = self.rules.iter().position(|r| r.key() == key && r.is_limit() && r.dir == dir);
        match found {
            Some(i) => {
                self.rules[i].kind = RuleKind::Limit { bytes_per_sec };
                self.rules[i].enabled = true;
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
            None => self.rules.retain(|r| !(r.key() == key && r.is_fw() && r.dir == dir)),
            Some(action) => {
                // Asking for Deny means the person wants blocking: switch the Blocker on.
                if action == FwAction::Deny {
                    self.blocker_on = true;
                }
                let found = self.rules.iter().position(|r| r.key() == key && r.is_fw() && r.dir == dir);
                match found {
                    Some(i) => {
                        self.rules[i].kind = RuleKind::Firewall { action };
                        self.rules[i].enabled = true;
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
                limit_in: self.effective_limit(&key, Dir::In).filter(|_| self.limiter_on),
                limit_out: self.effective_limit(&key, Dir::Out).filter(|_| self.limiter_on),
                deny_in: self.blocker_on && self.effective_fw(&key, Dir::In) == Some(FwAction::Deny),
                deny_out: self.blocker_on && self.effective_fw(&key, Dir::Out) == Some(FwAction::Deny),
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
    fn higher_weight_changes_the_policy_for_overlapping_rules() {
        let mut rules = RuleSet::default();
        let older = rules.add("app.exe", "App", Dir::Both, RuleKind::Limit { bytes_per_sec: 1000 });
        rules.add("app.exe", "App", Dir::In, RuleKind::Limit { bytes_per_sec: 2000 });
        assert_eq!(rules.policy().apps[0].limit_in, Some(2000));
        rules.get_mut(older).unwrap().weight = 1;
        assert_eq!(rules.policy().apps[0].limit_in, Some(1000));
    }

    #[test]
    fn limits_and_firewall() {
        let mut rs = RuleSet::default();
        rs.set_limit("C:\\A.exe", "A", Dir::In, 1000);
        assert_eq!(rs.effective_limit("c:\\a.exe", Dir::In), Some(1000));
        assert_eq!(rs.effective_limit("c:\\a.exe", Dir::Out), None);
        rs.toggle_limit("c:\\a.exe", Dir::In, false);
        assert_eq!(rs.effective_limit("c:\\a.exe", Dir::In), None);
        rs.set_fw("C:\\A.exe", "A", Dir::Out, Some(FwAction::Deny));
        let p = rs.policy();
        assert!(p.apps[0].deny_out && !p.apps[0].deny_in);
        rs.add("C:\\A.exe", "A", Dir::Both, RuleKind::Limit { bytes_per_sec: 5 });
        assert_eq!(rs.effective_limit("c:\\a.exe", Dir::Out), Some(5));
    }
}
