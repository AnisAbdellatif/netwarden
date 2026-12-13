//! `netwarden-cli`: rules, policy, monitoring and headless enforcement without the window.
//! See docs/CLI.md.

use clap::{Parser, Subcommand, ValueEnum};
use netcore::engine::{EnforcerLock, CLOSED};
use netcore::rules::{app_key, CapacityMode, Dir, FwAction, Priority, RuleKind, RuleSet};
use netcore::units::{format_rate, parse_rate};
use netcore::{BackendStatus, Engine, FeatureState};
use netplatform::{create_backend, BackendOptions};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Seconds as a non-negative, finite number.
fn secs(s: &str) -> Result<Duration, String> {
    let v: f64 = s.parse().map_err(|e| format!("{e}"))?;
    Duration::try_from_secs_f64(v).map_err(|_| "expected a non-negative number of seconds".into())
}

#[derive(Parser)]
#[command(name = "netwarden-cli", version, about = "Per-app network monitor, firewall and limiter")]
struct Cli {
    /// Where rules.json / totals.json live (default: the app's; env NETWARDEN_CONFIG_DIR)
    #[arg(long, global = true, value_name = "DIR")]
    config_dir: Option<PathBuf>,
    /// Machine output: one JSON document (monitor and run: one object per line)
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List and edit rules
    Rules {
        #[command(subcommand)]
        cmd: RulesCmd,
    },
    /// Turn the blocker, limiter, priority or quota on or off
    Switch { which: Which, state: OnOff },
    /// Priority settings
    Priority {
        #[command(subcommand)]
        cmd: PrioCmd,
    },
    /// What the OS layer would enforce (without priority caps)
    Policy,
    /// What the backend can do on this machine
    Status,
    /// Check the network: loopback, internet, DNS, a web request, system proxy, other network
    /// extensions and VPNs, and (macOS, while the app runs) the extension's relay health
    Doctor {
        /// Also save a report (checks, network setup, recent logs, crash reports) to send to a
        /// developer, in <config dir>/reports
        #[arg(long)]
        report: bool,
    },
    /// Apps with their current rates (polls twice, one second apart)
    Apps {
        /// Include apps without recent activity
        #[arg(long)]
        all: bool,
    },
    /// Print the active apps every tick (no enforcement)
    Monitor {
        /// Seconds between prints
        #[arg(long, default_value = "1", value_parser = secs)]
        interval: Duration,
        /// Stop after N prints
        #[arg(long)]
        count: Option<u32>,
        /// Only this app (name or path)
        #[arg(long)]
        app: Option<String>,
    },
    /// Remove NetWarden's system components (driver, system extension, firewall leftovers) and
    /// its settings. The program itself is left for you to delete (the path is printed).
    Uninstall {
        /// Don't ask for confirmation
        #[arg(long, short)]
        yes: bool,
        /// Keep rules and settings in the config folder
        #[arg(long)]
        keep_data: bool,
    },
    /// Enforce the rules headless until Ctrl-C
    Run {
        /// Stop after this many seconds
        #[arg(long, value_parser = secs)]
        duration: Option<Duration>,
    },
}

#[derive(Subcommand)]
enum RulesCmd {
    List,
    Add {
        #[command(subcommand)]
        what: AddCmd,
    },
    /// Remove rules by id
    Rm {
        #[arg(required = true)]
        ids: Vec<u64>,
    },
    Enable { id: u64 },
    Disable { id: u64 },
    Weight { id: u64, n: i32 },
    /// Remove all rules, or all of one app
    Clear { app: Option<String> },
}

#[derive(Subcommand)]
enum AddCmd {
    /// Speed limit, e.g. 500KB/s or 10Mbit
    Limit {
        app: String,
        dir: LimitDir,
        #[arg(allow_hyphen_values = true)]
        rate: String,
    },
    /// Block connections (out = internet access, in = incoming)
    Block { app: String, dir: ConnDir },
    Allow { app: String, dir: ConnDir },
    Priority { app: String, level: Level },
}

#[derive(Subcommand)]
enum PrioCmd {
    Show,
    Mode {
        mode: Mode,
        #[arg(long, allow_hyphen_values = true)]
        down: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        up: Option<String>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Which {
    Blocker,
    Limiter,
    Priority,
    Quota,
}
#[derive(Clone, Copy, ValueEnum)]
enum OnOff {
    On,
    Off,
}
#[derive(Clone, Copy, ValueEnum)]
enum LimitDir {
    Down,
    Up,
    Both,
}
#[derive(Clone, Copy, ValueEnum)]
enum ConnDir {
    In,
    Out,
    Both,
}
#[derive(Clone, Copy, ValueEnum)]
enum Level {
    Low,
    Normal,
    High,
    Critical,
}
#[derive(Clone, Copy, ValueEnum)]
enum Mode {
    Peak,
    Manual,
    Delay,
}

impl From<LimitDir> for Dir {
    fn from(d: LimitDir) -> Dir {
        match d {
            LimitDir::Down => Dir::In,
            LimitDir::Up => Dir::Out,
            LimitDir::Both => Dir::Both,
        }
    }
}
impl From<ConnDir> for Dir {
    fn from(d: ConnDir) -> Dir {
        match d {
            ConnDir::In => Dir::In,
            ConnDir::Out => Dir::Out,
            ConnDir::Both => Dir::Both,
        }
    }
}
impl From<Level> for Priority {
    fn from(l: Level) -> Priority {
        match l {
            Level::Low => Priority::Low,
            Level::Normal => Priority::Normal,
            Level::High => Priority::High,
            Level::Critical => Priority::Critical,
        }
    }
}
impl From<Mode> for CapacityMode {
    fn from(m: Mode) -> CapacityMode {
        match m {
            Mode::Peak => CapacityMode::Peak,
            Mode::Manual => CapacityMode::Manual,
            Mode::Delay => CapacityMode::Delay,
        }
    }
}

/// Runs the CLI with `args` (including the program name) and returns the exit code.
pub fn main(args: Vec<String>) -> i32 {
    let cli = match Cli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return e.exit_code();
        }
    };
    let ctx = Ctx { dir: cli.config_dir.unwrap_or_else(netplatform::config_dir), json: cli.json };
    match ctx.dispatch(cli.cmd) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

struct Ctx {
    dir: PathBuf,
    json: bool,
}

impl Ctx {
    fn rules_path(&self) -> PathBuf {
        self.dir.join("rules.json")
    }

    /// Loads the rules, applies `f` and saves atomically. Nothing is written when `f` fails.
    /// Holds `rules.json.lock` throughout, so concurrent CLI edits don't overwrite each other.
    fn edit<T>(&self, f: impl FnOnce(&mut RuleSet) -> Result<T, String>) -> Result<T, String> {
        let lock = self.dir.join("rules.json.lock");
        let _lock = netcore::fsuser::as_user(&self.dir, || {
            std::fs::create_dir_all(&self.dir)?;
            let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&lock)?;
            file.lock()?;
            Ok(file)
        })
        .map_err(|e| format!("{}: {e}", lock.display()))?;
        let mut rs = RuleSet::load(&self.rules_path())?;
        let v = f(&mut rs)?;
        rs.save(&self.rules_path())?;
        Ok(v)
    }

    fn say(&self, text: impl std::fmt::Display, value: Value) {
        if self.json {
            println!("{value}");
        } else {
            println!("{text}");
        }
    }

    fn done(&self, text: impl std::fmt::Display) {
        self.say(text, json!({ "ok": true }));
    }

    fn dispatch(&self, cmd: Cmd) -> Result<(), String> {
        match cmd {
            Cmd::Rules { cmd } => self.rules(cmd),
            Cmd::Switch { which, state } => {
                let on = matches!(state, OnOff::On);
                self.edit(|rs| {
                    match which {
                        Which::Blocker => rs.blocker_on = on,
                        Which::Limiter => rs.limiter_on = on,
                        Which::Priority => rs.priority_on = on,
                        Which::Quota => rs.quota_on = on,
                    }
                    Ok(())
                })?;
                let name = match which {
                    Which::Blocker => "blocker",
                    Which::Limiter => "limiter",
                    Which::Priority => "priority",
                    Which::Quota => "quota",
                };
                self.done(format!("{name} {}", if on { "on" } else { "off" }));
                Ok(())
            }
            Cmd::Priority { cmd } => self.priority(cmd),
            Cmd::Policy => self.policy(),
            Cmd::Status => self.status(),
            Cmd::Doctor { report } => self.doctor(report),
            Cmd::Apps { all } => self.apps(all),
            Cmd::Monitor { interval, count, app } => self.monitor(interval, count, app),
            Cmd::Run { duration } => self.run(duration),
            Cmd::Uninstall { yes, keep_data } => self.uninstall(yes, keep_data),
        }
    }

    fn uninstall(&self, yes: bool, keep_data: bool) -> Result<(), String> {
        if !yes {
            if self.json {
                return Err("--json needs --yes".into());
            }
            let what = if keep_data { "system components" } else { "system components and settings" };
            eprint!("Remove NetWarden's {what}? [y/N] ");
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).map_err(|e| e.to_string())?;
            if !line.trim().eq_ignore_ascii_case("y") {
                return Err("cancelled".into());
            }
        }
        let removed = netplatform::uninstall(&self.dir, keep_data)?;
        let exe = std::env::current_exe().map(|e| e.display().to_string()).unwrap_or_default();
        if self.json {
            println!("{}", json!({ "ok": true, "removed": removed, "program": exe }));
        } else {
            for r in &removed {
                println!("removed {r}");
            }
            if removed.is_empty() {
                println!("nothing to remove");
            }
            println!("Delete the program to finish: {exe}");
        }
        Ok(())
    }

    fn rules(&self, cmd: RulesCmd) -> Result<(), String> {
        match cmd {
            RulesCmd::List => {
                let rs = RuleSet::load(&self.rules_path())?;
                if self.json {
                    let rules: Vec<Value> = rs.rules.iter().map(rule_json).collect();
                    println!(
                        "{}",
                        json!({
                            "blocker_on": rs.blocker_on,
                            "limiter_on": rs.limiter_on,
                            "priority_on": rs.priority_on,
                            "quota_on": rs.quota_on,
                            "rules": rules
                        })
                    );
                } else if rs.rules.is_empty() {
                    println!("No rules.");
                } else {
                    let mut rows = vec![row(["ID", "TYPE", "APPLIES TO", "APP", "VALUE", "STATE", "WEIGHT", "PATH"])];
                    for r in &rs.rules {
                        let (ty, applies, value) = describe(&r.kind, r.dir);
                        rows.push(vec![
                            r.id.to_string(),
                            ty.into(),
                            applies,
                            r.app_name.clone(),
                            value,
                            if r.enabled { "on" } else { "off" }.into(),
                            r.weight.to_string(),
                            r.app_path.clone(),
                        ]);
                    }
                    println!("{}", table(&rows));
                }
            }
            RulesCmd::Add { what } => {
                let id = self.edit(|rs| match what {
                    AddCmd::Limit { app, dir, rate } => {
                        let bps = parse_rate(&rate).map_err(|e| format!("bad rate \"{rate}\": {e}"))?;
                        let (path, name) = resolve_app(&app, rs)?;
                        let dir = Dir::from(dir);
                        rs.set_limit(&path, &name, dir, bps);
                        Ok(find_id(rs, &path, dir, netcore::Rule::is_limit))
                    }
                    AddCmd::Block { app, dir } => fw(rs, &app, dir.into(), FwAction::Deny),
                    AddCmd::Allow { app, dir } => fw(rs, &app, dir.into(), FwAction::Allow),
                    AddCmd::Priority { app, level } => {
                        let (path, name) = resolve_app(&app, rs)?;
                        rs.set_priority(&path, &name, Some(level.into()));
                        Ok(find_id(rs, &path, Dir::Both, netcore::Rule::is_priority))
                    }
                })?;
                self.say(id, json!({ "id": id }));
            }
            RulesCmd::Rm { ids } => {
                self.edit(|rs| {
                    for id in &ids {
                        rs.get_mut(*id).ok_or(format!("no rule with id {id}"))?;
                    }
                    ids.iter().for_each(|id| rs.remove(*id));
                    Ok(())
                })?;
                self.done(format!("removed {} rule(s)", ids.len()));
            }
            RulesCmd::Enable { id } => self.set_enabled(id, true)?,
            RulesCmd::Disable { id } => self.set_enabled(id, false)?,
            RulesCmd::Weight { id, n } => {
                self.edit(|rs| {
                    rs.get_mut(id).ok_or(format!("no rule with id {id}"))?.weight = n;
                    Ok(())
                })?;
                self.done(format!("rule {id} weight {n}"));
            }
            RulesCmd::Clear { app } => {
                let n = self.edit(|rs| {
                    let before = rs.rules.len();
                    match app {
                        Some(app) => {
                            let key = app_key(&resolve_app(&app, rs)?.0);
                            rs.rules.retain(|r| r.key() != key);
                        }
                        None => rs.rules.clear(),
                    }
                    Ok(before - rs.rules.len())
                })?;
                self.say(format!("removed {n} rule(s)"), json!({ "ok": true, "removed": n }));
            }
        }
        Ok(())
    }

    fn set_enabled(&self, id: u64, on: bool) -> Result<(), String> {
        self.edit(|rs| {
            rs.get_mut(id).ok_or(format!("no rule with id {id}"))?.enabled = on;
            Ok(())
        })?;
        self.done(format!("rule {id} {}", if on { "on" } else { "off" }));
        Ok(())
    }

    fn priority(&self, cmd: PrioCmd) -> Result<(), String> {
        let p = match cmd {
            PrioCmd::Show => RuleSet::load(&self.rules_path())?.priority,
            PrioCmd::Mode { mode, down, up } => self.edit(|rs| {
                let speed = |t: &Option<String>| t.as_deref().map(|t| parse_rate(t).map_err(|e| format!("bad rate \"{t}\": {e}"))).transpose();
                let (down, up) = (speed(&down)?, speed(&up)?);
                let mut p = rs.priority;
                p.mode = mode.into();
                p.down = down.unwrap_or(p.down);
                p.up = up.unwrap_or(p.up);
                if p.mode == CapacityMode::Manual && (p.down == 0 || p.up == 0) {
                    return Err("manual mode needs --down and --up".into());
                }
                rs.priority = p;
                Ok(p)
            })?,
        };
        let mode = format!("{:?}", p.mode).to_lowercase();
        let text = format!("mode {mode}\ndown {}\nup {}", speed_text(p.down), speed_text(p.up));
        self.say(text, json!({ "mode": mode, "down": p.down, "up": p.up }));
        Ok(())
    }

    fn policy(&self) -> Result<(), String> {
        let policy = RuleSet::load(&self.rules_path())?.policy();
        if self.json {
            println!("{}", serde_json::to_string(&policy).map_err(|e| e.to_string())?);
        } else if policy.apps.is_empty() {
            println!("Nothing to enforce.");
        } else {
            let mut rows = vec![row(["APP", "LIMIT DOWN", "LIMIT UP", "BLOCK IN", "BLOCK OUT"])];
            for a in &policy.apps {
                let lim = |l: Option<u32>| l.map_or(String::new(), |l| format_rate(l as f64, false));
                let yn = |b: bool| if b { "yes" } else { "" }.to_string();
                rows.push(vec![a.path.clone(), lim(a.limit_in), lim(a.limit_out), yn(a.deny_in), yn(a.deny_out)]);
            }
            println!("{}", table(&rows));
        }
        Ok(())
    }

    fn doctor(&self, report: bool) -> Result<(), String> {
        use netcore::doctor::{network_checks, worst, Level};
        let mut checks = network_checks();
        checks.extend(netplatform::system_checks());
        let backend = create_backend(BackendOptions { passive: true });
        checks.extend(backend.checks());
        let saved = report
            .then(|| {
                let header = format!("netwarden-cli {} on {} ({})\n{:#?}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH, backend.status());
                let text = netcore::doctor::report(&header, &checks, &netplatform::diagnostics());
                netcore::doctor::save_report(&self.dir, "report", &text).map_err(|e| format!("couldn't save the report: {e}"))
            })
            .transpose()?;
        if self.json {
            println!("{}", json!(checks));
        } else {
            let rows: Vec<_> = checks.iter().map(|c| vec![format!("{:?}", c.level).to_lowercase(), c.name.clone(), c.detail.clone()]).collect();
            println!("{}", table(&rows));
        }
        if let Some(p) = saved {
            eprintln!("report saved: {} (it lists apps and the addresses they connect to; read it before sharing)", p.display());
        }
        if worst(&checks) == Level::Fail { Err("some checks failed".into()) } else { Ok(()) }
    }

    fn status(&self) -> Result<(), String> {
        let st = create_backend(BackendOptions { passive: true }).status();
        let cfg = self.dir.display().to_string();
        if self.json {
            println!(
                "{}",
                json!({
                    "platform": st.platform, "elevated": st.elevated, "config_dir": cfg,
                    "monitor": feature_json(&st.monitor), "firewall": feature_json(&st.firewall),
                    "limiter": feature_json(&st.limiter), "limiter_hint": st.limiter_hint,
                })
            );
        } else {
            println!("{}", status_text(&st));
            println!("config dir  {cfg}");
        }
        Ok(())
    }

    /// A passive engine on the chosen config dir, ticked once so the first poll is in.
    fn watch_engine(&self) -> Engine {
        let mut e = Engine::with_config_dir(create_backend(BackendOptions { passive: true }), true, self.dir.clone());
        e.tick();
        e
    }

    fn apps(&self, all: bool) -> Result<(), String> {
        let mut e = self.watch_engine();
        std::thread::sleep(netcore::engine::TICK + Duration::from_millis(100));
        e.tick();
        let rows = app_rows(&e, all, None);
        if self.json {
            println!("{}", json!({ "apps": rows.iter().map(AppRow::json).collect::<Vec<_>>() }));
        } else {
            println!("{}", rows_text(&rows));
        }
        Ok(())
    }

    fn monitor(&self, interval: Duration, count: Option<u32>, app: Option<String>) -> Result<(), String> {
        let mut e = self.watch_engine();
        let every = interval.max(Duration::from_millis(100));
        // The first print waits a full interval, so rates are measured.
        let mut next = Instant::now() + every;
        for n in 0.. {
            if count.is_some_and(|c| n >= c) {
                break;
            }
            while Instant::now() < next {
                std::thread::sleep(Duration::from_millis(50));
                e.tick();
            }
            next = Instant::now() + every;
            self.print_snapshot(&e, app.as_deref(), false);
        }
        Ok(())
    }

    fn print_snapshot(&self, e: &Engine, only: Option<&str>, caps: bool) {
        let rows = app_rows(e, false, only);
        let caps: Vec<_> = if caps { e.priority_caps.iter().collect() } else { Vec::new() };
        if self.json {
            let caps: Vec<Value> = caps.iter().map(|(k, c)| json!({ "key": k, "down": c.0, "up": c.1 })).collect();
            let v = json!({
                "total_down": e.total_rate.0, "total_up": e.total_rate.1,
                "apps": rows.iter().map(AppRow::json).collect::<Vec<_>>(), "priority_caps": caps,
            });
            println!("{v}");
            return;
        }
        println!("total  down {}  up {}", rate_text(e.total_rate.0), rate_text(e.total_rate.1));
        println!("{}", rows_text(&rows));
        for (k, c) in caps {
            let cap = |c: Option<u32>| c.map_or("-".into(), |c| format_rate(c as f64, false));
            println!("priority cap {k}: down {} up {}", cap(c.0), cap(c.1));
        }
        println!();
    }

    fn event(&self, name: &str, text: impl std::fmt::Display, mut v: Value) {
        v["event"] = name.into();
        self.say(text, v);
    }

    fn run(&self, duration: Option<Duration>) -> Result<(), String> {
        let _lock = EnforcerLock::acquire(&self.dir)?;
        let backend = create_backend(BackendOptions { passive: false });
        if cfg!(any(windows, target_os = "linux")) && !backend.status().elevated {
            return Err(if cfg!(windows) { "run from an administrator terminal" } else { "run as root (sudo)" }.into());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        ctrlc::set_handler(move || flag.store(true, Ordering::SeqCst)).map_err(|e| e.to_string())?;
        let mut e = Engine::with_config_dir(backend, false, self.dir.clone());
        let status = |e: &Engine| status_text(e.status());
        let (mut last_status, mut last_reloads, mut last_error) = (status(&e), e.reloads, e.last_error.clone());
        self.event("started", format!("enforcing rules from {}\n{last_status}", self.dir.display()), json!({ "config_dir": self.dir }));
        // A duration past what Instant can hold is no deadline.
        let deadline = duration.and_then(|d| Instant::now().checked_add(d));
        let mut next_print = Instant::now() + Duration::from_secs(10);
        while !stop.load(Ordering::SeqCst) && deadline.is_none_or(|d| Instant::now() < d) {
            e.tick();
            let mut print = Instant::now() >= next_print;
            if e.reloads != last_reloads {
                last_reloads = e.reloads;
                self.event("rules_reloaded", format!("rules reloaded ({} rules)", e.rules.rules.len()), json!({ "rules": e.rules.rules.len() }));
                print = true;
            }
            if status(&e) != last_status {
                last_status = status(&e);
                self.event("status", format!("status changed\n{last_status}"), json!({}));
            }
            if e.last_error != last_error {
                last_error = e.last_error.clone();
                if let Some(msg) = &last_error {
                    self.event("error", format!("error: {msg}"), json!({ "message": msg }));
                }
            }
            if print {
                next_print = Instant::now() + Duration::from_secs(10);
                self.print_snapshot(&e, None, true);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        e.shutdown();
        self.event("stopped", "stopped; rules dropped", json!({}));
        Ok(())
    }
}

fn fw(rs: &mut RuleSet, app: &str, dir: Dir, action: FwAction) -> Result<u64, String> {
    let (path, name) = resolve_app(app, rs)?;
    rs.set_fw(&path, &name, dir, Some(action));
    Ok(find_id(rs, &path, dir, netcore::Rule::is_fw))
}

fn find_id(rs: &RuleSet, path: &str, dir: Dir, kind: fn(&netcore::Rule) -> bool) -> u64 {
    let key = app_key(path);
    rs.rules.iter().find(|r| r.key() == key && r.dir == dir && kind(r)).map_or(0, |r| r.id)
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// An app argument to (path, name): a path as is, else a rule's app name, else a running process.
fn resolve_app(app: &str, rs: &RuleSet) -> Result<(String, String), String> {
    if app.contains(['/', '\\']) {
        return Ok((app.to_string(), file_name(app).to_string()));
    }
    let want = app.to_lowercase();
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    for r in rs.rules.iter().filter(|r| r.app_name.to_lowercase() == want) {
        found.insert(app_key(&r.app_path), r.app_path.clone());
    }
    let mut names: BTreeMap<String, String> = found.iter().map(|(k, p)| (k.clone(), file_name(p).to_string())).collect();
    if found.is_empty() {
        let procs = create_backend(BackendOptions { passive: true }).poll().processes;
        let all: Vec<(String, String)> = procs
            .iter()
            .map(|p| (p.name.trim_end_matches(".exe").trim_end_matches(".EXE").to_string(), p.path.clone().unwrap_or_else(|| p.name.clone())))
            .collect();
        for exact in [true, false] {
            for (name, path) in &all {
                let n = name.to_lowercase();
                if if exact { n == want } else { n.contains(&want) } {
                    found.insert(app_key(path), path.clone());
                    names.insert(app_key(path), name.clone());
                }
            }
            if !found.is_empty() {
                break;
            }
        }
    }
    match found.len() {
        0 => Err(format!("no app named \"{app}\" in the rules or running; give its full path")),
        1 => {
            let (k, path) = found.into_iter().next().unwrap();
            Ok((path, names.remove(&k).unwrap_or_default()))
        }
        _ => {
            let list: Vec<String> = found.iter().map(|(k, p)| format!("  {} ({p})", names[k])).collect();
            Err(format!("\"{app}\" is ambiguous, give the full path of one of:\n{}", list.join("\n")))
        }
    }
}

fn describe(kind: &RuleKind, dir: Dir) -> (&'static str, String, String) {
    match kind {
        RuleKind::Limit { bytes_per_sec } => ("Speed limit", dir.data_label().into(), format_rate(*bytes_per_sec as f64, false)),
        RuleKind::Firewall { action } => (if *action == FwAction::Deny { "Block" } else { "Allow" }, action.rule_label(dir), String::new()),
        RuleKind::Priority { level } => ("Priority", dir.data_label().into(), level.label().into()),
    }
}

fn rule_json(r: &netcore::Rule) -> Value {
    let (kind, level, limit) = match r.kind {
        RuleKind::Limit { bytes_per_sec } => ("limit", None, Some(bytes_per_sec)),
        RuleKind::Firewall { action: FwAction::Deny } => ("block", None, None),
        RuleKind::Firewall { action: FwAction::Allow } => ("allow", None, None),
        RuleKind::Priority { level } => ("priority", Some(level.label().to_lowercase()), None),
    };
    json!({
        "id": r.id, "type": kind, "dir": r.dir.label().to_lowercase(), "applies_to": describe(&r.kind, r.dir).1,
        "app_name": r.app_name, "path": r.app_path, "bytes_per_sec": limit, "priority": level,
        "enabled": r.enabled, "weight": r.weight,
    })
}

struct AppRow {
    key: String,
    name: String,
    path: String,
    down: f64,
    up: f64,
    conns: usize,
    rules: Vec<String>,
}

impl AppRow {
    fn json(&self) -> Value {
        json!({ "key": self.key, "name": self.name, "path": self.path, "down": self.down, "up": self.up, "connections": self.conns, "rules": self.rules })
    }
}

/// Apps by total rate, busiest first. `only` is a name or path.
fn app_rows(e: &Engine, all: bool, only: Option<&str>) -> Vec<AppRow> {
    let mut rows: Vec<AppRow> = e
        .apps
        .values()
        .filter(|a| (all || a.is_active()) && only.is_none_or(|o| a.key == app_key(o) || a.name.eq_ignore_ascii_case(o)))
        .map(|a| {
            let mut rules = Vec::new();
            for (dir, label) in [(Dir::In, "down"), (Dir::Out, "up")] {
                if let Some(l) = e.rules.effective_limit(&a.key, dir) {
                    rules.push(format!("limit {label} {}", format_rate(l as f64, false)));
                }
            }
            for (dir, label) in [(Dir::In, "in"), (Dir::Out, "out")] {
                if let Some(f) = e.rules.effective_fw(&a.key, dir) {
                    rules.push(format!("{} {label}", f.label().to_lowercase()));
                }
            }
            if let Some(p) = e.rules.effective_priority(&a.key) {
                rules.push(format!("priority {}", p.label().to_lowercase()));
            }
            AppRow {
                key: a.key.clone(),
                name: a.name.clone(),
                path: a.path.clone(),
                down: a.rate_in,
                up: a.rate_out,
                conns: a.connections.iter().filter(|c| c.state != CLOSED).count(),
                rules,
            }
        })
        .collect();
    rows.sort_by(|a, b| (b.down + b.up).total_cmp(&(a.down + a.up)));
    rows
}

fn rows_text(rows: &[AppRow]) -> String {
    if rows.is_empty() {
        return "No active apps.".into();
    }
    let mut t = vec![row(["APP", "DOWN", "UP", "CONNS", "RULES", "PATH"])];
    for r in rows {
        t.push(vec![r.name.clone(), rate_text(r.down), rate_text(r.up), r.conns.to_string(), r.rules.join(", "), r.path.clone()]);
    }
    table(&t)
}

fn rate_text(bps: f64) -> String {
    let t = format_rate(bps, false);
    if t.is_empty() { "0".into() } else { t }
}

fn speed_text(bps: u32) -> String {
    if bps == 0 { "not set".into() } else { format_rate(bps as f64, false) }
}

fn feature_json(f: &FeatureState) -> Value {
    match f {
        FeatureState::Active => json!({ "state": "active" }),
        FeatureState::Idle => json!({ "state": "idle" }),
        FeatureState::NeedsAdmin => json!({ "state": "needs_admin" }),
        FeatureState::Unavailable(r) => json!({ "state": "unavailable", "reason": r }),
    }
}

fn feature_text(f: &FeatureState) -> String {
    match f {
        FeatureState::Active => "active".into(),
        FeatureState::Idle => "idle".into(),
        FeatureState::NeedsAdmin => "needs administrator rights".into(),
        FeatureState::Unavailable(r) => format!("unavailable ({r})"),
    }
}

fn status_text(st: &BackendStatus) -> String {
    let mut t = format!(
        "platform    {}\nelevated    {}\nmonitor     {}\nfirewall    {}\nlimiter     {}",
        st.platform,
        st.elevated,
        feature_text(&st.monitor),
        feature_text(&st.firewall),
        feature_text(&st.limiter)
    );
    if let Some(h) = &st.limiter_hint {
        t += &format!("\nhint        {h}");
    }
    t
}

fn row<const N: usize>(cells: [&str; N]) -> Vec<String> {
    cells.iter().map(|c| c.to_string()).collect()
}

/// Left-aligned columns, two spaces apart.
fn table(rows: &[Vec<String>]) -> String {
    let cols = rows[0].len();
    let widths: Vec<usize> = (0..cols).map(|c| rows.iter().map(|r| r[c].chars().count()).max().unwrap_or(0)).collect();
    let lines: Vec<String> = rows
        .iter()
        .map(|r| r.iter().zip(&widths).map(|(c, w)| format!("{c:<w$}")).collect::<Vec<_>>().join("  ").trim_end().to_string())
        .collect();
    lines.join("\n")
}
