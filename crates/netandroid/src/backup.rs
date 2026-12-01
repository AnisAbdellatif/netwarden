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

    pub fn import_config(&self, json: String) -> Result<(), CoreError> {
        let mut backup: Backup = serde_json::from_str(&json).map_err(invalid)?;
        if backup.version != VERSION {
            return Err(invalid(format!("unsupported version {}", backup.version)));
        }
        if backup.domains.rules.iter().any(|r| normalize(&r.pattern).is_none()) {
            return Err(invalid("bad domain pattern"));
        }
        if backup.domains.lists.iter().any(|l| !l.url.starts_with("https://")) {
            return Err(invalid("host list URL must be https"));
        }
        for list in &mut backup.domains.lists {
            list.count = 0;
            list.updated_unix = 0;
        }
        let max_id = backup.conditions.rules.iter().map(|r| r.id).max().unwrap_or(0);
        backup.conditions.next_id = backup.conditions.next_id.max(max_id);

        let mut engine = self.lock();
        engine.rules = backup.rules;
        engine.rules_changed();
        backup.conditions.save(&mut engine);
        *self.conditions.lock().unwrap_or_else(|e| e.into_inner()) = backup.conditions;
        self.reevaluate(&mut engine);
        let mut domains = backup.domains;
        domains.dir = engine.config_dir().to_owned();
        let mut current = self.domains();
        domains.save_into(&mut current)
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
        let _ = std::fs::remove_dir_all(dir_a);
        let _ = std::fs::remove_dir_all(dir_b);
    }
}
