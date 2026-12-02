use crate::{CoreError, NetCore};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct DomainRule {
    pub pattern: String,
    #[serde(default)]
    pub key: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, uniffi::Record)]
pub struct HostList {
    pub url: String,
    pub name: String,
    pub enabled: bool,
    pub count: u32,
    pub updated_unix: u64,
}

#[derive(uniffi::Record)]
pub struct HostSeen {
    pub host: String,
    pub last_seen_unix: u64,
    pub count: u32,
    pub blocked: bool,
}

#[derive(uniffi::Record)]
pub struct DnsStats {
    pub queries: u64,
    pub blocked: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct DomainStore {
    pub(crate) rules: Vec<DomainRule>,
    pub(crate) lists: Vec<HostList>,
    #[serde(skip)]
    pub(crate) dir: PathBuf,
}

pub(crate) fn normalize(pattern: &str) -> Option<String> {
    let host = pattern.trim();
    let host = host
        .strip_prefix("*.")
        .or_else(|| host.strip_prefix('.'))
        .unwrap_or(host);
    let host = host.strip_suffix('.').unwrap_or(host);
    if host.len() > 253 || host.parse::<std::net::IpAddr>().is_ok() {
        return None;
    }
    host.split('.')
        .all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        .then(|| host.to_ascii_lowercase())
}

fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
}

fn message(error: impl std::fmt::Display) -> CoreError {
    CoreError::Message(error.to_string())
}

impl DomainStore {
    /// A missing file is an empty store; an unreadable one is an error (not silently emptied).
    pub(crate) fn load(dir: &Path) -> std::io::Result<Self> {
        let mut store: Self = match fs::read(dir.join("domains.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e),
        };
        store.dir = dir.to_owned();
        store.apply();
        Ok(store)
    }

    fn list_file(&self, url: &str) -> PathBuf {
        let hash = url.bytes().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        self.dir.join("hostlists").join(format!("{hash:016x}.txt"))
    }

    pub(crate) fn apply(&self) {
        #[cfg(target_os = "android")]
        {
            use std::collections::{HashMap, HashSet};
            let mut global = HashSet::new();
            let mut per_app = HashMap::<_, HashSet<_>>::new();
            for rule in &self.rules {
                if let Some(pattern) = normalize(&rule.pattern) {
                    match &rule.key {
                        Some(key) => {
                            per_app
                                .entry(netcore::app_key(key))
                                .or_default()
                                .insert(pattern);
                        }
                        None => {
                            global.insert(pattern);
                        }
                    }
                }
            }
            for list in self.lists.iter().filter(|list| list.enabled) {
                if let Ok(text) = fs::read_to_string(self.list_file(&list.url)) {
                    global.extend(text.lines().filter_map(normalize));
                }
            }
            netplatform::set_domain_policy(global, per_app);
        }
    }

    pub(crate) fn save_into(self, current: &mut Self) -> Result<(), CoreError> {
        let bytes = serde_json::to_vec_pretty(&self).map_err(message)?;
        atomic_write(&self.dir.join("domains.json"), &bytes).map_err(message)?;
        self.apply();
        *current = self;
        Ok(())
    }
}

impl NetCore {
    pub(crate) fn domains(&self) -> std::sync::MutexGuard<'_, DomainStore> {
        self.domains.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[uniffi::export]
impl NetCore {
    pub fn domain_rules(&self) -> Vec<DomainRule> {
        self.domains().rules.clone()
    }

    pub fn add_domain_rule(&self, pattern: String, key: Option<String>) -> Result<(), CoreError> {
        let pattern = normalize(&pattern).ok_or_else(|| message("Invalid hostname"))?;
        let rule = DomainRule {
            pattern,
            key: key.as_deref().map(netcore::app_key),
        };
        let mut current = self.domains();
        if current.rules.contains(&rule) {
            return Ok(());
        }
        let mut next = current.clone();
        next.rules.push(rule);
        next.save_into(&mut current)
    }

    pub fn remove_domain_rule(
        &self,
        pattern: String,
        key: Option<String>,
    ) -> Result<(), CoreError> {
        let pattern = normalize(&pattern).ok_or_else(|| message("Invalid hostname"))?;
        let key = key.as_deref().map(netcore::app_key);
        let mut current = self.domains();
        let mut next = current.clone();
        next.rules
            .retain(|rule| rule.pattern != pattern || rule.key != key);
        next.save_into(&mut current)
    }

    pub fn host_lists(&self) -> Vec<HostList> {
        self.domains().lists.clone()
    }

    pub fn set_host_list(
        &self,
        url: String,
        name: String,
        domains: Vec<String>,
    ) -> Result<(), CoreError> {
        let domains: BTreeSet<_> = domains.iter().filter_map(|host| normalize(host)).collect();
        if domains.is_empty() {
            return Err(message("No valid domains"));
        }
        let mut current = self.domains();
        let mut next = current.clone();
        let index = next.lists.iter().position(|list| list.url == url);
        let entry = HostList {
            url,
            name,
            enabled: index.is_none_or(|i| next.lists[i].enabled),
            count: domains.len() as u32,
            updated_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        };
        let file = next.list_file(&entry.url);
        let text = domains.into_iter().collect::<Vec<_>>().join("\n") + "\n";
        atomic_write(&file, text.as_bytes()).map_err(message)?;
        if let Some(i) = index {
            next.lists[i] = entry;
        } else {
            next.lists.push(entry);
        }
        next.save_into(&mut current)
    }

    pub fn set_host_list_enabled(&self, url: String, enabled: bool) -> Result<(), CoreError> {
        let mut current = self.domains();
        let mut next = current.clone();
        if let Some(list) = next.lists.iter_mut().find(|list| list.url == url) {
            list.enabled = enabled;
            next.save_into(&mut current)?;
        }
        Ok(())
    }

    pub fn remove_host_list(&self, url: String) -> Result<(), CoreError> {
        let mut current = self.domains();
        let mut next = current.clone();
        next.lists.retain(|list| list.url != url);
        next.save_into(&mut current)?;
        match fs::remove_file(current.list_file(&url)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(message(e)),
            _ => Ok(()),
        }
    }

    pub fn recent_hosts(&self, key: String) -> Vec<HostSeen> {
        #[cfg(target_os = "android")]
        return netplatform::recent_hosts(&key)
            .into_iter()
            .map(|(host, last_seen_unix, count)| HostSeen {
                blocked: netplatform::domain_blocked(&key, &host),
                host,
                last_seen_unix,
                count,
            })
            .collect();
        #[cfg(not(target_os = "android"))]
        {
            let _ = key;
            Vec::new()
        }
    }

    pub fn set_upstream_dns(&self, servers: Vec<String>) {
        #[cfg(target_os = "android")]
        netplatform::set_upstream_dns(servers.iter().filter_map(|s| s.parse().ok()).collect());
        #[cfg(not(target_os = "android"))]
        let _ = servers;
    }

    pub fn dns_stats(&self) -> DnsStats {
        #[cfg(target_os = "android")]
        let (queries, blocked) = netplatform::dns_counters();
        #[cfg(not(target_os = "android"))]
        let (queries, blocked) = (0, 0);
        DnsStats { queries, blocked }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_are_normalized_and_validated() {
        assert_eq!(
            normalize(" *.Example.COM. ").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            normalize(".xn--bcher-kva.example").as_deref(),
            Some("xn--bcher-kva.example")
        );
        for invalid in [
            "",
            "*",
            "a..b",
            "a.-b",
            "https://a.com",
            "a.com:80",
            "127.0.0.1",
        ] {
            assert!(normalize(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn store_round_trips_rule_and_list() {
        let dir = std::env::temp_dir().join(format!("nw-domains-{}", std::process::id()));
        let backend = Box::new(netcore::NullBackend {
            reason: "test".into(),
        });
        let core =
            NetCore::with_engine(netcore::Engine::with_config_dir(backend, true, dir.clone()));
        core.add_domain_rule(" *.Example.org ".into(), None)
            .unwrap();
        let url = "https://example.org/hosts";
        core.set_host_list(
            url.into(),
            "Test".into(),
            vec!["ABC.org".into(), "abc.org".into()],
        )
        .unwrap();
        core.set_host_list_enabled(url.into(), false).unwrap();
        core.set_host_list(url.into(), "Test".into(), vec!["abc.org".into()])
            .unwrap();
        let store = DomainStore::load(&dir).unwrap();
        assert_eq!(store.rules[0].pattern, "example.org");
        assert_eq!(store.lists[0].count, 1);
        assert!(!store.lists[0].enabled);
        assert_eq!(
            fs::read_to_string(store.list_file(url)).unwrap(),
            "abc.org\n"
        );
        core.remove_host_list(url.into()).unwrap();
        assert!(!store.list_file(url).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unreadable_store_is_reported_and_kept() {
        let dir = std::env::temp_dir().join(format!("nw-domains-bad-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("domains.json"), "{\"rules\":[").unwrap();
        let backend = Box::new(netcore::NullBackend { reason: "test".into() });
        let core = NetCore::with_engine(netcore::Engine::with_config_dir(backend, true, dir.clone()));
        assert!(core.lock().last_error.as_deref().is_some_and(|e| e.contains("domain rules")));
        core.add_domain_rule("example.org".into(), None).unwrap();
        assert_eq!(fs::read_to_string(dir.join("domains.json.bad")).unwrap(), "{\"rules\":[");
        fs::remove_dir_all(dir).unwrap();
    }
}
