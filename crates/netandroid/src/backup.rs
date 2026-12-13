use crate::conditions::CondStore;
use crate::domains::{normalize, DomainStore};
use crate::{CoreError, NetCore};
use serde::{Deserialize, Serialize};

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Backup {
    version: u32,
    rules: netcore::RuleSet,
    conditions: CondStore,
    domains: DomainStore,
}

fn invalid(msg: impl std::fmt::Display) -> CoreError {
    CoreError::Message(format!("Invalid backup: {msg}"))
}

#[uniffi::export]
impl NetCore {
    /// JSON of all rules; host lists carry their URLs only, never their contents.
    pub fn export_config(&self) -> String {
        let engine = self.lock();
        let conditions = self.conditions.lock().unwrap_or_else(|e| e.into_inner());
        let domains = self.domains();
        serde_json::json!({
            "version": VERSION,
            "rules": &engine.rules,
            "conditions": &*conditions,
            "domains": &*domains,
        })
        .to_string()
    }

    /// Replaces every store, or none: all three files are staged before any replaces the old.
    pub fn import_config(&self, json: String) -> Result<(), CoreError> {
        let mut backup: Backup = serde_json::from_str(&json).map_err(invalid)?;
        if backup.version != VERSION {
            return Err(invalid(format!("unsupported version {}", backup.version)));
        }
        // Stored as the app stores its own entries, so they match on removal and enforcement.
        for rule in &mut backup.domains.rules {
            rule.pattern = normalize(&rule.pattern).ok_or_else(|| invalid("bad domain pattern"))?;
            rule.key = rule.key.as_deref().map(netcore::app_key);
        }
        if backup.domains.lists.iter().any(|l| !l.url.starts_with("https://")) {
            return Err(invalid("host list URL must be https"));
        }
        for list in &mut backup.domains.lists {
            list.count = 0;
            list.updated_unix = 0;
        }
        for rule in &mut backup.conditions.rules {
            rule.key = netcore::app_key(&rule.key);
        }
        let max_id = backup.conditions.rules.iter().map(|r| r.id).max().unwrap_or(0);
        backup.conditions.next_id = backup.conditions.next_id.max(max_id);
        let max_rule_id = backup.rules.rules.iter().map(|r| r.id).max().unwrap_or(0);
        backup.rules.next_id = backup.rules.next_id.max(max_rule_id);

        let mut engine = self.lock();
        let dir = engine.config_dir().to_owned();
        let json = |r: serde_json::Result<Vec<u8>>| r.map_err(|e| CoreError::Message(e.to_string()));
        let files = [
            ("rules.json", json(serde_json::to_vec_pretty(&backup.rules))?),
            ("conditions.json", json(serde_json::to_vec_pretty(&backup.conditions))?),
            ("domains.json", json(serde_json::to_vec_pretty(&backup.domains))?),
        ];
        let staged = |name: &str| dir.join(format!("{name}.import"));
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(&dir)?;
            for (name, bytes) in &files {
                std::fs::write(staged(name), bytes)?;
            }
            for (name, _) in &files {
                std::fs::rename(staged(name), dir.join(name))?;
            }
            Ok(())
        };
        if let Err(e) = write() {
            for (name, _) in &files {
                let _ = std::fs::remove_file(staged(name));
            }
            return Err(CoreError::Message(format!("Cannot import: {e}")));
        }

        engine.rules = backup.rules;
        engine.rules_changed();
        *self.conditions.lock().unwrap_or_else(|e| e.into_inner()) = backup.conditions;
        self.reevaluate(&mut engine);
        let mut domains = backup.domains;
        domains.dir = dir;
        domains.apply();
        *self.domains() = domains;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core(name: &str) -> (std::sync::Arc<NetCore>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("nw-{name}-{}", std::process::id()));
        let backend = Box::new(netcore::NullBackend { reason: "test".into() });
        (
            NetCore::with_engine(netcore::Engine::with_config_dir(backend, true, dir.clone())),
            dir,
        )
    }

    #[test]
    fn export_import_round_trip() {
        let (a, dir_a) = core("bk-a");
        a.set_blocked("com.example.a".into(), true);
        a.add_domain_rule("ads.example.org".into(), None).unwrap();
        a.set_host_list("https://h.example/x".into(), "L".into(), vec!["x.org".into()])
            .unwrap();
        let json = a.export_config();
        assert!(!json.contains("x.org"), "list contents must not be exported");

        let (b, dir_b) = core("bk-b");
        b.add_domain_rule("old.example.org".into(), None).unwrap();
        b.import_config(json.clone()).unwrap();
        assert_eq!(b.rules().len(), 1);
        assert_eq!(b.domain_rules().len(), 1);
        assert_eq!(b.domain_rules()[0].pattern, "ads.example.org");
        assert_eq!(b.host_lists()[0].url, "https://h.example/x");
        let again = b.export_config();
        assert!(again.contains("\"count\":0,\"enabled\":true"));
        assert_eq!(again.replace("\"updated_unix\":0", ""), json.replace("\"count\":1", "\"count\":0").replace(&format!("\"updated_unix\":{}", a.host_lists()[0].updated_unix), ""));

        assert!(b.import_config("{".into()).is_err());
        assert!(b.import_config(json.replace("\"version\":1", "\"version\":9")).is_err());
        assert_eq!(b.domain_rules().len(), 1, "failed import changes nothing");

        // A store that can't be written fails the import before any store is replaced.
        std::fs::create_dir_all(dir_b.join("domains.json.import")).unwrap();
        assert!(b.import_config(a.export_config().replace("ads.example.org", "new.example.org")).is_err());
        assert_eq!(b.domain_rules()[0].pattern, "ads.example.org");
        assert!(!dir_b.join("rules.json.import").exists());
        std::fs::remove_dir(dir_b.join("domains.json.import")).unwrap();

        // Imported patterns and keys are stored normalized, so they can be removed.
        let messy = json.replace("\"key\":null,\"pattern\":\"ads.example.org\"", "\"key\":\"Com.App\",\"pattern\":\"*.Ads.Example.ORG.\"");
        assert_ne!(messy, json);
        b.import_config(messy).unwrap();
        assert_eq!(b.domain_rules()[0].pattern, "ads.example.org");
        b.remove_domain_rule("ads.example.org".into(), Some("Com.App".into())).unwrap();
        assert!(b.domain_rules().is_empty());

        // Importing a backup with stale rules.next_id = 0 still avoids duplicate rule IDs.
        let mut stale: serde_json::Value = serde_json::from_str(&json).unwrap();
        stale["rules"]["next_id"] = serde_json::json!(0);
        b.import_config(stale.to_string()).unwrap();
        b.set_blocked("com.example.b".into(), true);
        let ids: Vec<u64> = b.lock().rules.rules.iter().map(|r| r.id).collect();
        assert_eq!(ids.len(), 2);
        assert_eq!(ids[0], 1);
        assert!(ids[1] >= 2, "expected next rule id >= 2, got {}", ids[1]);
        let _ = std::fs::remove_dir_all(dir_a);
        let _ = std::fs::remove_dir_all(dir_b);
    }
}
