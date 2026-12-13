use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

/// A fresh config dir per test.
struct Env(PathBuf);

impl Env {
    fn new(name: &str) -> Env {
        let dir = std::env::temp_dir().join(format!("nwcli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Env(dir)
    }

    fn cmd(&self, args: &[&str]) -> (i32, String, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_netwarden-cli"))
            .arg("--config-dir")
            .arg(&self.0)
            .args(args)
            .output()
            .unwrap();
        (out.status.code().unwrap(), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
    }

    fn ok(&self, args: &[&str]) -> String {
        let (code, out, err) = self.cmd(args);
        assert_eq!(code, 0, "{args:?}: {err}");
        out
    }

    fn json(&self, args: &[&str]) -> Value {
        let mut a = vec!["--json"];
        a.extend(args);
        serde_json::from_str(&self.ok(&a)).unwrap()
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn add_list_and_policy() {
    let e = Env::new("add");
    let id = e.json(&["rules", "add", "limit", "/usr/bin/curl", "down", "500KB/s"])["id"].as_u64().unwrap();
    e.ok(&["rules", "add", "limit", "/usr/bin/curl", "up", "10Mbit"]);
    e.ok(&["rules", "add", "block", "/opt/app", "out"]);
    e.ok(&["rules", "add", "allow", "/opt/other", "in"]);
    e.ok(&["rules", "add", "priority", "/opt/app", "high"]);

    let list = e.json(&["rules", "list"]);
    assert!(list["blocker_on"].as_bool().unwrap());
    let rules = list["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 5);
    let first = rules.iter().find(|r| r["id"] == id).unwrap();
    assert_eq!((first["type"].as_str(), first["bytes_per_sec"].as_u64()), (Some("limit"), Some(512_000)));
    assert_eq!(first["applies_to"], "Download");
    assert!(rules.iter().any(|r| r["type"] == "priority" && r["priority"] == "high"));
    assert!(e.ok(&["rules", "list"]).contains("Speed limit"));

    let policy = e.json(&["policy"]);
    let apps = policy["apps"].as_array().unwrap();
    let curl = apps.iter().find(|a| a["key"] == "/usr/bin/curl").unwrap();
    assert_eq!((curl["limit_in"].as_u64(), curl["limit_out"].as_u64()), (Some(512_000), Some(1_310_720)));
    let app = apps.iter().find(|a| a["key"] == "/opt/app").unwrap();
    assert_eq!((app["deny_out"].as_bool(), app["deny_in"].as_bool()), (Some(true), Some(false)));
}

#[test]
fn edit_round_trip() {
    let e = Env::new("edit");
    let id = e.json(&["rules", "add", "limit", "/bin/a", "both", "1MB"])["id"].as_u64().unwrap().to_string();
    let pol = |e: &Env| e.json(&["policy"])["apps"][0].clone();

    e.ok(&["rules", "disable", &id]);
    assert!(pol(&e)["limit_in"].is_null());
    e.ok(&["rules", "enable", &id]);
    assert_eq!(pol(&e)["limit_in"], 1_048_576);
    e.ok(&["rules", "weight", &id, "3"]);
    assert_eq!(e.json(&["rules", "list"])["rules"][0]["weight"], 3);

    e.ok(&["switch", "blocker", "on"]);
    e.ok(&["switch", "limiter", "off"]);
    let list = e.json(&["rules", "list"]);
    assert_eq!((list["blocker_on"].as_bool(), list["limiter_on"].as_bool()), (Some(true), Some(false)));

    e.ok(&["priority", "mode", "manual", "--down", "10Mbit", "--up", "1Mbit"]);
    let p = e.json(&["priority", "show"]);
    assert_eq!((p["mode"].as_str(), p["down"].as_u64(), p["up"].as_u64()), (Some("manual"), Some(1_310_720), Some(131_072)));
    assert_eq!(e.cmd(&["priority", "mode", "peak"]).0, 0);

    e.ok(&["rules", "add", "block", "/bin/b", "both"]);
    e.ok(&["rules", "clear", "/bin/a"]);
    assert_eq!(e.json(&["rules", "list"])["rules"].as_array().unwrap().len(), 1);
    e.ok(&["rules", "rm", &e.json(&["rules", "list"])["rules"][0]["id"].to_string()]);
    assert!(e.json(&["rules", "list"])["rules"].as_array().unwrap().is_empty());
}

#[test]
fn concurrent_adds_all_survive() {
    let e = Env::new("concurrent");
    std::thread::scope(|s| {
        for i in 0..8 {
            let e = &e;
            s.spawn(move || e.ok(&["rules", "add", "block", &format!("/bin/app{i}"), "out"]));
        }
    });
    assert_eq!(e.json(&["rules", "list"])["rules"].as_array().unwrap().len(), 8);
}

#[test]
fn errors_exit_1() {
    let e = Env::new("err");
    assert_eq!(e.cmd(&["rules", "add", "limit", "/bin/a", "down", "fast"]).0, 1);
    assert_eq!(e.cmd(&["rules", "add", "limit", "/bin/a", "down", "0KB"]).0, 1);
    assert_eq!(e.cmd(&["rules", "add", "limit", "/bin/a", "down", "-5KB"]).0, 1);
    assert_eq!(e.cmd(&["rules", "rm", "99"]).0, 1);
    assert_eq!(e.cmd(&["rules", "enable", "99"]).0, 1);
    assert_eq!(e.cmd(&["priority", "mode", "manual"]).0, 1);
    assert_eq!(e.cmd(&["rules", "add", "limit", "/bin/a", "sideways", "1KB"]).0, 2);
    for bad in ["inf", "NaN", "-1", "1e300"] {
        assert_eq!(e.cmd(&["monitor", "--interval", bad]).0, 2, "{bad}");
        assert_eq!(e.cmd(&["run", "--duration", bad]).0, 2, "{bad}");
    }

    // A failed rm changes nothing.
    let id = e.json(&["rules", "add", "block", "/bin/a", "out"])["id"].to_string();
    assert_eq!(e.cmd(&["rules", "rm", &id, "99"]).0, 1);
    assert_eq!(e.json(&["rules", "list"])["rules"].as_array().unwrap().len(), 1);
}

#[test]
fn switch_priority_and_quota() {
    let e = Env::new("switch-pq");
    let init = e.json(&["rules", "list"]);
    assert_eq!((init["priority_on"].as_bool(), init["quota_on"].as_bool()), (Some(true), Some(false)));

    assert_eq!(e.ok(&["switch", "priority", "off"]).trim(), "priority off");
    assert_eq!(e.ok(&["switch", "quota", "on"]).trim(), "quota on");

    let after = e.json(&["rules", "list"]);
    assert_eq!((after["priority_on"].as_bool(), after["quota_on"].as_bool()), (Some(false), Some(true)));
}
