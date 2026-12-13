#[cfg(any(target_os = "macos", test))]
mod feed {
    use netcore::engine::CLOSED;
    use netcore::{Engine, FeatureState, FwAction, RuleKind};
    use serde_json::{json, Value};

    fn rate(value: f64) -> f64 {
        if value.is_finite() && value >= 0.0 {
            value
        } else {
            0.0
        }
    }

    pub fn snapshot(engine: &Engine) -> Value {
        let mut apps: Vec<_> = engine.apps.values().filter(|a| a.is_active()).collect();
        apps.sort_by(|a, b| {
            (rate(b.rate_in) + rate(b.rate_out))
                .total_cmp(&(rate(a.rate_in) + rate(a.rate_out)))
                .then_with(|| a.key.cmp(&b.key))
        });
        let apps: Vec<_> = apps
            .into_iter()
            .map(|a| {
                json!({
                    "key": a.key, "name": a.name, "path": a.path,
                    "down": rate(a.rate_in), "up": rate(a.rate_out),
                    "connections": a.connections.iter().filter(|c| c.state != CLOSED).count(),
                })
            })
            .collect();
        let rules: Vec<_> = engine
            .rules
            .rules
            .iter()
            .map(|r| {
                let (kind, applies_to, limit, priority) = match r.kind {
                    RuleKind::Limit { bytes_per_sec } => (
                        "limit",
                        r.dir.data_label().to_string(),
                        Some(bytes_per_sec),
                        None,
                    ),
                    RuleKind::Firewall { action } => (
                        if action == FwAction::Deny {
                            "block"
                        } else {
                            "allow"
                        },
                        action.rule_label(r.dir),
                        None,
                        None,
                    ),
                    RuleKind::Priority { level } => (
                        "priority",
                        r.dir.data_label().to_string(),
                        None,
                        Some(level.label().to_lowercase()),
                    ),
                };
                json!({
                    "id": r.id, "type": kind, "applies_to": applies_to,
                    "app_name": r.app_name, "path": r.app_path, "bytes_per_sec": limit,
                    "priority": priority, "enabled": r.enabled, "weight": r.weight,
                })
            })
            .collect();
        let monitor_error = match &engine.status().monitor {
            FeatureState::Active | FeatureState::Idle => None,
            FeatureState::NeedsAdmin => Some("needs administrator rights"),
            FeatureState::Unavailable(reason) => Some(reason.as_str()),
        };
        json!({
            "version": 1,
            "total_down": rate(engine.total_rate.0), "total_up": rate(engine.total_rate.1),
            "monitor_error": monitor_error, "rules_error": engine.last_error,
            // Saved switches, not evidence that this passive process enforces anything.
            "blocker_on": engine.rules.blocker_on, "limiter_on": engine.rules.limiter_on,
            "apps": apps, "rules": rules,
        })
    }
}

#[cfg(target_os = "macos")]
fn run() -> std::io::Result<()> {
    use netcore::{engine::TICK, Engine};
    use netplatform::{create_backend, BackendOptions};
    use std::io::Write;

    let mut engine = Engine::new(create_backend(BackendOptions { passive: true }), true);
    engine.tick(); // nettop's first poll establishes counters, not a measured interval.
    let mut stdout = std::io::stdout().lock();
    loop {
        std::thread::sleep(TICK);
        if engine.tick() {
            writeln!(stdout, "{}", feed::snapshot(&engine))?;
            stdout.flush()?;
        }
    }
}

#[cfg(target_os = "macos")]
fn main() {
    if let Err(error) = run() {
        if error.kind() != std::io::ErrorKind::BrokenPipe {
            eprintln!("netwarden-swiftui-feed: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("netwarden-swiftui-feed requires macOS");
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::feed::snapshot;
    use netcore::backend::{
        BackendStatus, ConnInfo, NetBackend, NullBackend, PollResult, ProcInfo, Proto,
    };
    use netcore::{Dir, Engine, FwAction, Priority, RuleKind};
    use serde_json::json;
    use std::path::PathBuf;

    struct FixtureBackend(PathBuf);

    impl NetBackend for FixtureBackend {
        fn status(&self) -> BackendStatus {
            NullBackend {
                reason: "fixture monitor unavailable".into(),
            }
            .status()
        }
        fn poll(&mut self) -> PollResult {
            PollResult {
                processes: ["alpha", "bravo", "charlie", "idle"]
                    .iter()
                    .enumerate()
                    .map(|(i, name)| ProcInfo {
                        pid: i as u32 + 1,
                        name: name.to_string(),
                        path: Some(format!("/{name}")),
                    })
                    .collect(),
                connections: (1..=3)
                    .map(|pid| ConnInfo {
                        pid,
                        proto: Proto::Tcp,
                        local: "127.0.0.1:1234".parse().unwrap(),
                        remote: None,
                        state: "Listen".into(),
                    })
                    .collect(),
                ..Default::default()
            }
        }
        fn apply_policy(&mut self, _: &netcore::rules::Policy) {}
        fn request_elevation(&mut self) -> Result<(), String> {
            Err("fixture".into())
        }
        fn config_dir(&self) -> PathBuf {
            self.0.clone()
        }
    }

    #[test]
    fn snapshot_contract_is_read_only() {
        let dir = std::env::temp_dir().join(format!(
            "netwarden-feed-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(!dir.exists());
        let mut engine = Engine::new(Box::new(FixtureBackend(dir.clone())), true);
        engine.tick();
        engine.total_rate = (f64::INFINITY, -1.0);
        engine.last_error = Some("bad saved rules".into());
        for (key, down, up) in [
            ("/alpha", f64::NAN, f64::NEG_INFINITY),
            ("/bravo", 100.0, 20.0),
            ("/charlie", 100.0, 20.0),
        ] {
            let a = engine.apps.get_mut(key).unwrap();
            a.rate_in = down;
            a.rate_out = up;
        }
        let a = engine.apps.get_mut("/bravo").unwrap();
        let mut closed = a.connections[0].clone();
        closed.state = netcore::engine::CLOSED.into();
        a.connections.push(closed);
        for (dir, kind) in [
            (
                Dir::In,
                RuleKind::Limit {
                    bytes_per_sec: u32::MAX,
                },
            ),
            (
                Dir::Out,
                RuleKind::Firewall {
                    action: FwAction::Deny,
                },
            ),
            (
                Dir::Both,
                RuleKind::Firewall {
                    action: FwAction::Allow,
                },
            ),
            (
                Dir::Both,
                RuleKind::Priority {
                    level: Priority::High,
                },
            ),
        ] {
            engine.rules.add("/alpha", "alpha", dir, kind);
        }
        engine.rules.rules[0].weight = -5;
        engine.rules.rules[3].id = u64::MAX;
        engine.rules.rules[3].enabled = false;
        engine.rules.blocker_on = true;
        let value = snapshot(&engine);
        let wire = serde_json::to_string(&value).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&wire).unwrap(),
            json!({
                "version": 1, "total_down": 0.0, "total_up": 0.0,
                "monitor_error": "fixture monitor unavailable", "rules_error": "bad saved rules",
                "blocker_on": true, "limiter_on": true,
                "apps": [
                    {"key":"/bravo", "name":"bravo", "path":"/bravo", "down":100.0, "up":20.0, "connections":1},
                    {"key":"/charlie", "name":"charlie", "path":"/charlie", "down":100.0, "up":20.0, "connections":1},
                    {"key":"/alpha", "name":"alpha", "path":"/alpha", "down":0.0, "up":0.0, "connections":1}
                ],
                "rules": [
                    {"id":1,"type":"limit","applies_to":"Download","app_name":"alpha","path":"/alpha","bytes_per_sec":u32::MAX,"priority":null,"enabled":true,"weight":-5},
                    {"id":2,"type":"block","applies_to":"Block internet access","app_name":"alpha","path":"/alpha","bytes_per_sec":null,"priority":null,"enabled":true,"weight":0},
                    {"id":3,"type":"allow","applies_to":"Allow all network access","app_name":"alpha","path":"/alpha","bytes_per_sec":null,"priority":null,"enabled":true,"weight":0},
                    {"id":u64::MAX,"type":"priority","applies_to":"Download and upload","app_name":"alpha","path":"/alpha","bytes_per_sec":null,"priority":"high","enabled":false,"weight":0}
                ]
            })
        );
        engine.save();
        engine.shutdown();
        assert!(
            !dir.exists(),
            "read-only engine must not create config files"
        );
    }
}
