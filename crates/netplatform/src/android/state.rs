//! Host-testable state for Android VPN traffic accounting and policy enforcement.

use netcore::backend::{ConnInfo, PollResult, ProcInfo, Proto, TrafficSample};
use netcore::rules::{app_key, AppKey, AppPolicy, Policy};
use netcore::shaper::{MAX_CREDIT, MIN_DELAY};
use netcore::zones::is_local;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Default)]
struct Counters {
    by_uid: HashMap<u32, (u64, u64)>, // uid -> (bytes_in, bytes_out)
    local: (u64, u64),                // (local_in, local_out)
}

#[derive(Clone)]
struct FlowInfo {
    uid: u32,
    proto: Proto,
    local: SocketAddr,
    remote: SocketAddr,
    host: Option<String>,
    bytes_in: u64,
    bytes_out: u64,
}

#[derive(Default)]
struct DomainPolicy {
    global: HashSet<String>,
    per_app: HashMap<AppKey, HashSet<String>>,
}

type HostCache = HashMap<IpAddr, (String, Instant, Instant)>;
type RecentHosts = HashMap<u32, HashMap<String, (u64, u32)>>;

fn matches_domain(rules: &HashSet<String>, mut host: &str) -> bool {
    loop {
        if rules.contains(host) {
            return true;
        }
        let Some((_, suffix)) = host.split_once('.') else {
            return false;
        };
        host = suffix;
    }
}

pub struct Shared {
    running: AtomicBool,
    policy: Mutex<HashMap<AppKey, AppPolicy>>,
    clocks: Mutex<HashMap<(AppKey, bool), Pacer>>,
    uid_to_app: Mutex<HashMap<u32, (String, String)>>,
    counters: Mutex<Counters>,
    flows: Mutex<HashMap<u64, FlowInfo>>,
    next_flow_id: AtomicU64,
    pub upstream_dns: RwLock<Vec<IpAddr>>,
    hosts: Mutex<HostCache>,
    recent: Mutex<RecentHosts>,
    domains: RwLock<DomainPolicy>,
    pub queries: AtomicU64,
    pub blocked_queries: AtomicU64,
}

impl Default for Shared {
    fn default() -> Self {
        Self::new()
    }
}

impl Shared {
    pub fn new() -> Self {
        Self {
            running: AtomicBool::new(false),
            policy: Mutex::new(HashMap::new()),
            clocks: Mutex::new(HashMap::new()),
            uid_to_app: Mutex::new(HashMap::new()),
            counters: Mutex::new(Counters::default()),
            flows: Mutex::new(HashMap::new()),
            next_flow_id: AtomicU64::new(1),
            upstream_dns: RwLock::default(),
            hosts: Mutex::default(),
            recent: Mutex::default(),
            domains: RwLock::default(),
            queries: AtomicU64::new(0),
            blocked_queries: AtomicU64::new(0),
        }
    }

    pub fn set_running(&self, running: bool) {
        self.running.store(running, Ordering::SeqCst);
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn remember_app(&self, uid: u32, package: String, label: String) {
        let mut map = self.uid_to_app.lock().unwrap();
        map.insert(uid, (package, label));
    }

    pub fn app_of(&self, uid: u32) -> Option<(String, String)> {
        let map = self.uid_to_app.lock().unwrap();
        map.get(&uid).cloned()
    }

    pub fn knows(&self, uid: u32) -> bool {
        let map = self.uid_to_app.lock().unwrap();
        map.contains_key(&uid)
    }

    pub fn label_for_package(&self, package: &str) -> Option<String> {
        let map = self.uid_to_app.lock().unwrap();
        let target = package.to_lowercase();
        map.values()
            .find(|(p, _)| p.to_lowercase() == target)
            .map(|(_, l)| l.clone())
    }

    pub fn identity_for_uid(&self, uid: u32) -> (String, String) {
        if let Some(pair) = self.app_of(uid) {
            pair
        } else if uid == 0 {
            ("system".to_string(), "System".to_string())
        } else {
            (format!("uid:{uid}"), format!("uid {uid}"))
        }
    }

    pub fn app_key_for_uid(&self, uid: u32) -> AppKey {
        let (package, _) = self.identity_for_uid(uid);
        app_key(&package)
    }

    pub fn is_denied(&self, uid: u32) -> bool {
        let key = self.app_key_for_uid(uid);
        let policy = self.policy.lock().unwrap();
        policy.get(&key).is_some_and(|a| a.deny_out)
    }

    /// Read budget per loop iteration: max(512, limit/4) bytes when limited, up to 16 KiB.
    pub fn chunk_size(&self, uid: u32, down: bool) -> usize {
        let key = self.app_key_for_uid(uid);
        let policy = self.policy.lock().unwrap();
        let limit = policy
            .get(&key)
            .and_then(|a| if down { a.limit_in } else { a.limit_out });
        match limit {
            Some(l) => ((l as usize) / 4).clamp(512, 16384),
            None => 16384,
        }
    }

    pub fn policy_features(&self) -> (bool, bool) {
        let policy = self.policy.lock().unwrap();
        let has_deny = policy.values().any(|a| a.deny_out || a.deny_in);
        let has_limit = policy
            .values()
            .any(|a| a.limit_in.is_some() || a.limit_out.is_some());
        (has_deny, has_limit)
    }

    pub fn set_policy(&self, policy: &Policy) {
        let mut policy_map: HashMap<AppKey, AppPolicy> = HashMap::new();
        for app in &policy.apps {
            policy_map.insert(app.key.clone(), app.clone());
        }

        let mut clocks = self.clocks.lock().unwrap();
        for app in &policy.apps {
            if let Some(limit_in) = app.limit_in {
                clocks
                    .entry((app.key.clone(), true))
                    .and_modify(|c| c.set_rate(limit_in))
                    .or_insert_with(|| Pacer::new(limit_in));
            }
            if let Some(limit_out) = app.limit_out {
                clocks
                    .entry((app.key.clone(), false))
                    .and_modify(|c| c.set_rate(limit_out))
                    .or_insert_with(|| Pacer::new(limit_out));
            }
        }

        clocks.retain(|(key, down), _| {
            if let Some(app) = policy_map.get(key) {
                if *down {
                    app.limit_in.is_some()
                } else {
                    app.limit_out.is_some()
                }
            } else {
                false
            }
        });

        *self.policy.lock().unwrap() = policy_map;
    }

    pub fn delay(&self, uid: u32, down: bool, bytes: usize, now_secs: f64) -> f64 {
        let key = self.app_key_for_uid(uid);
        let mut clocks = self.clocks.lock().unwrap();
        if let Some(clock) = clocks.get_mut(&(key, down)) {
            clock.schedule(bytes, now_secs)
        } else {
            0.0
        }
    }

    pub fn add_bytes(&self, uid: u32, down: bool, n: u64, remote: IpAddr) {
        let mut c = self.counters.lock().unwrap();
        let entry = c.by_uid.entry(uid).or_insert((0, 0));
        if down {
            entry.0 += n;
        } else {
            entry.1 += n;
        }
        if is_local(remote) {
            if down {
                c.local.0 += n;
            } else {
                c.local.1 += n;
            }
        }
    }

    pub fn open_flow(&self, uid: u32, proto: Proto, local: SocketAddr, remote: SocketAddr) -> u64 {
        let host = self.cached_host(remote.ip());
        self.open_named_flow(uid, proto, local, remote, host)
    }

    pub fn open_named_flow(
        &self,
        uid: u32,
        proto: Proto,
        local: SocketAddr,
        remote: SocketAddr,
        host: Option<String>,
    ) -> u64 {
        let id = self.next_flow_id.fetch_add(1, Ordering::Relaxed);
        let mut flows = self.flows.lock().unwrap();
        flows.insert(
            id,
            FlowInfo {
                uid,
                proto,
                local,
                remote,
                host,
                bytes_in: 0,
                bytes_out: 0,
            },
        );
        id
    }

    pub fn set_domain_policy(
        &self,
        global: HashSet<String>,
        per_app: HashMap<AppKey, HashSet<String>>,
    ) {
        *self.domains.write().unwrap() = DomainPolicy { global, per_app };
    }

    pub fn domain_blocked(&self, key: Option<&str>, host: &str) -> bool {
        let rules = self.domains.read().unwrap();
        matches_domain(&rules.global, host)
            || key
                .and_then(|key| rules.per_app.get(key))
                .is_some_and(|rules| matches_domain(rules, host))
    }

    pub fn has_domain_rules(&self, uid: u32) -> bool {
        let key = self.app_key_for_uid(uid);
        let rules = self.domains.read().unwrap();
        !rules.global.is_empty() || rules.per_app.get(&key).is_some_and(|r| !r.is_empty())
    }

    pub fn remember_hosts(&self, answers: Vec<(String, IpAddr, u32)>) {
        let now = Instant::now();
        let mut hosts = self.hosts.lock().unwrap();
        for (host, ip, ttl) in answers {
            if ttl == 0 || ip.is_unspecified() || host.is_empty() {
                continue;
            }
            if hosts.len() >= 4096 && !hosts.contains_key(&ip) {
                if let Some(oldest) = hosts
                    .iter()
                    .min_by_key(|(_, (_, _, seen))| *seen)
                    .map(|(ip, _)| *ip)
                {
                    hosts.remove(&oldest);
                }
            }
            hosts.insert(
                ip,
                (host, now + std::time::Duration::from_secs(ttl.into()), now),
            );
        }
    }

    fn cached_host(&self, ip: IpAddr) -> Option<String> {
        self.hosts
            .lock()
            .unwrap()
            .get(&ip)
            .filter(|(_, expires, _)| *expires > Instant::now())
            .map(|(host, _, _)| host.clone())
    }

    pub fn host_for_flow(&self, local: SocketAddr, remote: SocketAddr) -> Option<String> {
        self.flows
            .lock()
            .unwrap()
            .values()
            .find_map(|flow| {
                (flow.local == local && flow.remote == remote)
                    .then(|| flow.host.clone())
                    .flatten()
            })
            .or_else(|| self.cached_host(remote.ip()))
    }

    pub fn add_flow_bytes(&self, id: u64, down: bool, n: u64) {
        if let Some(flow) = self.flows.lock().unwrap().get_mut(&id) {
            if down {
                flow.bytes_in += n;
            } else {
                flow.bytes_out += n;
            }
        }
    }

    pub fn flow_bytes(&self, local: SocketAddr, remote: SocketAddr) -> Option<(u64, u64)> {
        self.flows.lock().unwrap().values().find_map(|flow| {
            (flow.local == local && flow.remote == remote)
                .then_some((flow.bytes_in, flow.bytes_out))
        })
    }

    pub fn record_host(&self, uid: u32, host: &str) {
        if host.is_empty() {
            return;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let mut recent = self.recent.lock().unwrap();
        let hosts = recent.entry(uid).or_default();
        if hosts.len() >= 200 && !hosts.contains_key(host) {
            if let Some(oldest) = hosts
                .iter()
                .min_by_key(|(_, (seen, _))| *seen)
                .map(|(host, _)| host.clone())
            {
                hosts.remove(&oldest);
            }
        }
        let seen = hosts.entry(host.to_owned()).or_default();
        *seen = (now, seen.1.saturating_add(1));
    }

    pub fn recent_hosts(&self, key: &str) -> Vec<(String, u64, u32)> {
        let apps = self.uid_to_app.lock().unwrap();
        let recent = self.recent.lock().unwrap();
        let mut merged = HashMap::<_, (u64, u32)>::new();
        for (_, hosts) in recent
            .iter()
            .filter(|(uid, _)| apps.get(uid).is_some_and(|(pkg, _)| app_key(pkg) == key))
        {
            for (host, &(seen, count)) in hosts {
                let entry = merged.entry(host).or_default();
                *entry = (entry.0.max(seen), entry.1.saturating_add(count));
            }
        }
        let mut hosts: Vec<_> = merged.into_iter().collect();
        hosts.sort_unstable_by(|(a, (x, _)), (b, (y, _))| y.cmp(x).then_with(|| a.cmp(b)));
        hosts
            .into_iter()
            .take(200)
            .map(|(host, (seen, count))| (host.clone(), seen / 1000, count))
            .collect()
    }

    pub fn close_flow(&self, id: u64) {
        let mut flows = self.flows.lock().unwrap();
        flows.remove(&id);
    }

    pub fn take_poll(&self) -> PollResult {
        let (drained_by_uid, drained_local) = {
            let mut c = self.counters.lock().unwrap();
            (std::mem::take(&mut c.by_uid), std::mem::take(&mut c.local))
        };

        let mut traffic: Vec<TrafficSample> = drained_by_uid
            .into_iter()
            .map(|(pid, (bytes_in, bytes_out))| TrafficSample {
                pid,
                bytes_in,
                bytes_out,
            })
            .collect();
        traffic.sort_by_key(|t| t.pid);

        let flows = {
            let f = self.flows.lock().unwrap();
            f.clone()
        };

        let mut active_uids: BTreeSet<u32> = BTreeSet::new();
        for t in &traffic {
            active_uids.insert(t.pid);
        }
        for flow in flows.values() {
            active_uids.insert(flow.uid);
        }

        let processes: Vec<ProcInfo> = active_uids
            .into_iter()
            .map(|uid| {
                let (package, label) = self.identity_for_uid(uid);
                ProcInfo {
                    pid: uid,
                    name: label,
                    path: Some(package),
                }
            })
            .collect();

        let mut connections: Vec<ConnInfo> = flows
            .into_values()
            .map(|flow| ConnInfo {
                pid: flow.uid,
                proto: flow.proto,
                local: flow.local,
                remote: Some(flow.remote),
                state: "Established".to_string(),
            })
            .collect();
        connections.sort_by_key(|c| (c.pid, c.local));

        PollResult {
            processes,
            connections,
            traffic,
            local: drained_local,
            adapters: None,
        }
    }
}

/// netcore's `VirtualClock` without its 1 s backlog cap: a packet driver drops what's over
/// the cap, but relay readers wait, so forgiving it let the rate grow with the flow count.
struct Pacer {
    rate: f64,
    next: Option<f64>,
}

impl Pacer {
    fn new(rate: u32) -> Self {
        Pacer {
            rate: rate.max(1) as f64,
            next: None,
        }
    }

    /// A new rate drops the backlog: it was scheduled at the old rate.
    fn set_rate(&mut self, rate: u32) {
        let rate = rate.max(1) as f64;
        if rate != self.rate {
            self.rate = rate;
            self.next = None;
        }
    }

    /// Accounts `bytes` read at `now`; returns how long the reader must wait.
    fn schedule(&mut self, bytes: usize, now: f64) -> f64 {
        let base = self.next.map_or(now, |n| n.max(now - MAX_CREDIT));
        let next = base + bytes as f64 / self.rate;
        self.next = Some(next);
        let lag = next - now;
        if lag >= MIN_DELAY {
            lag
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use netcore::{AppPolicy, Policy, Proto};
    use std::net::SocketAddr;

    #[test]
    fn domain_rules_respect_app_and_label_boundaries() {
        let shared = Shared::new();
        shared.remember_app(1001, "com.browser".into(), "Browser".into());
        shared.set_domain_policy(
            HashSet::from(["example.org".into()]),
            HashMap::from([("com.browser".into(), HashSet::from(["example.net".into()]))]),
        );
        assert!(shared.domain_blocked(None, "www.example.org"));
        assert!(!shared.domain_blocked(None, "badexample.org"));
        assert!(!shared.domain_blocked(None, "www.example.net"));
        assert!(!shared.domain_blocked(Some("com.other"), "www.example.net"));
        assert!(shared.domain_blocked(Some("com.browser"), "www.example.net"));
        assert!(shared.has_domain_rules(1001));
        assert!(shared.has_domain_rules(1002));
        shared.set_domain_policy(
            HashSet::new(),
            HashMap::from([("com.browser".into(), HashSet::from(["example.net".into()]))]),
        );
        assert!(shared.has_domain_rules(1001));
        assert!(!shared.has_domain_rules(1002));
        shared.set_domain_policy(HashSet::new(), HashMap::new());
        assert!(!shared.has_domain_rules(1001));
        shared.record_host(1001, "www.example.net");
        shared.record_host(1001, "www.example.net");
        assert_eq!(shared.recent_hosts("com.browser")[0].2, 2);
        assert!(shared.recent_hosts("com.other").is_empty());
    }

    #[test]
    fn counters_drain_and_reset() {
        let shared = Shared::new();
        shared.remember_app(1001, "com.example.app".into(), "App".into());
        let remote: IpAddr = "8.8.8.8".parse().unwrap();
        shared.add_bytes(1001, true, 500, remote);
        shared.add_bytes(1001, false, 200, remote);

        let poll1 = shared.take_poll();
        assert_eq!(poll1.traffic.len(), 1);
        assert_eq!(poll1.traffic[0].pid, 1001);
        assert_eq!(poll1.traffic[0].bytes_in, 500);
        assert_eq!(poll1.traffic[0].bytes_out, 200);

        let poll2 = shared.take_poll();
        assert!(poll2.traffic.is_empty());
        assert_eq!(poll2.local, (0, 0));
    }

    #[test]
    fn local_split() {
        let shared = Shared::new();
        let local_ip: IpAddr = "192.168.1.100".parse().unwrap();
        let remote_ip: IpAddr = "1.1.1.1".parse().unwrap();

        shared.add_bytes(1001, true, 100, local_ip);
        shared.add_bytes(1001, false, 50, local_ip);
        shared.add_bytes(1001, true, 200, remote_ip);
        shared.add_bytes(1001, false, 300, remote_ip);

        let poll = shared.take_poll();
        assert_eq!(poll.local, (100, 50));
        assert_eq!(poll.traffic[0].bytes_in, 300);
        assert_eq!(poll.traffic[0].bytes_out, 350);
    }

    #[test]
    fn is_denied_follows_set_policy() {
        let shared = Shared::new();
        shared.remember_app(1001, "com.example.app".into(), "App".into());
        assert!(!shared.is_denied(1001));

        let policy = Policy {
            apps: vec![AppPolicy {
                key: "com.example.app".into(),
                path: "com.example.app".into(),
                limit_in: None,
                limit_out: None,
                deny_in: false,
                deny_out: true,
            }],
        };
        shared.set_policy(&policy);
        assert!(shared.is_denied(1001));

        // Unknown app remains not denied
        assert!(!shared.is_denied(9999));

        // Clearing policy
        shared.set_policy(&Policy::default());
        assert!(!shared.is_denied(1001));
    }

    #[test]
    fn delay_limits() {
        let shared = Shared::new();
        shared.remember_app(1001, "com.example.app".into(), "App".into());
        // 0 without limit
        assert_eq!(shared.delay(1001, true, 1000, 0.0), 0.0);

        let policy = Policy {
            apps: vec![AppPolicy {
                key: "com.example.app".into(),
                path: "com.example.app".into(),
                limit_in: Some(1000), // 1000 B/s down
                limit_out: None,
                deny_in: false,
                deny_out: false,
            }],
        };
        shared.set_policy(&policy);

        let d = shared.delay(1001, true, 1000, 0.0);
        assert!(d > 0.0, "expected delay > 0, got {d}");

        // Direction without limit has 0 delay
        assert_eq!(shared.delay(1001, false, 1000, 0.0), 0.0);

        // Raising the limit drops the backlog scheduled at the old rate.
        assert!(shared.delay(1001, true, 10_000, 0.0) > 10.0);
        let mut faster = policy.clone();
        faster.apps[0].limit_in = Some(1_000_000);
        shared.set_policy(&faster);
        assert!(shared.delay(1001, true, 1000, 0.0) < 0.01);
    }

    #[test]
    fn take_poll_lists_open_flow_without_bytes() {
        let shared = Shared::new();
        shared.remember_app(1001, "com.example.app".into(), "App".into());
        let local_addr: SocketAddr = "10.0.0.1:12345".parse().unwrap();
        let remote_addr: SocketAddr = "93.184.216.34:80".parse().unwrap();

        let flow_id = shared.open_flow(1001, Proto::Tcp, local_addr, remote_addr);
        let poll = shared.take_poll();
        assert!(poll.traffic.is_empty());
        assert_eq!(poll.processes.len(), 1);
        assert_eq!(poll.processes[0].pid, 1001);
        assert_eq!(poll.processes[0].name, "App");
        assert_eq!(poll.processes[0].path, Some("com.example.app".into()));
        assert_eq!(poll.connections.len(), 1);
        assert_eq!(poll.connections[0].pid, 1001);
        assert_eq!(poll.connections[0].proto, Proto::Tcp);
        assert_eq!(poll.connections[0].local, local_addr);
        assert_eq!(poll.connections[0].remote, Some(remote_addr));
        assert_eq!(poll.connections[0].state, "Established");

        shared.close_flow(flow_id);
        let poll2 = shared.take_poll();
        assert!(poll2.processes.is_empty());
        assert!(poll2.connections.is_empty());
    }

    #[test]
    fn flow_bytes_tracks_open_flow() {
        let shared = Shared::new();
        let local_addr: SocketAddr = "10.0.0.1:12345".parse().unwrap();
        let remote_addr: SocketAddr = "93.184.216.34:443".parse().unwrap();
        let flow_id = shared.open_flow(1001, Proto::Tcp, local_addr, remote_addr);

        assert_eq!(shared.flow_bytes(local_addr, remote_addr), Some((0, 0)));
        shared.add_flow_bytes(flow_id, true, 1200);
        shared.add_flow_bytes(flow_id, false, 340);
        assert_eq!(
            shared.flow_bytes(local_addr, remote_addr),
            Some((1200, 340))
        );

        shared.close_flow(flow_id);
        assert_eq!(shared.flow_bytes(local_addr, remote_addr), None);
    }

    #[test]
    fn chunk_size_limits() {
        let shared = Shared::new();
        shared.remember_app(1001, "com.example.app".into(), "App".into());

        // no limit → 16384
        assert_eq!(shared.chunk_size(1001, true), 16384);
        assert_eq!(shared.chunk_size(1001, false), 16384);

        let make_policy = |limit_in: Option<u32>, limit_out: Option<u32>| Policy {
            apps: vec![AppPolicy {
                key: "com.example.app".into(),
                path: "com.example.app".into(),
                limit_in,
                limit_out,
                deny_in: false,
                deny_out: false,
            }],
        };

        // 10_000 B/s → 2500
        shared.set_policy(&make_policy(Some(10_000), None));
        assert_eq!(shared.chunk_size(1001, true), 2500);
        assert_eq!(shared.chunk_size(1001, false), 16384);

        // 1000 B/s → 512
        shared.set_policy(&make_policy(Some(1000), None));
        assert_eq!(shared.chunk_size(1001, true), 512);

        // 1 MB/s → 16384
        shared.set_policy(&make_policy(Some(1_000_000), None));
        assert_eq!(shared.chunk_size(1001, true), 16384);
    }

    #[test]
    fn simulated_low_limit_holds_rate() {
        let shared = Shared::new();
        shared.remember_app(1001, "com.example.app".into(), "App".into());
        let policy = Policy {
            apps: vec![AppPolicy {
                key: "com.example.app".into(),
                path: "com.example.app".into(),
                limit_in: Some(10_000),
                limit_out: None,
                deny_in: false,
                deny_out: false,
            }],
        };
        shared.set_policy(&policy);

        let mut t = 0.0;
        let mut total_bytes = 0usize;
        while t < 5.0 {
            let chunk = shared.chunk_size(1001, true);
            total_bytes += chunk;
            let d = shared.delay(1001, true, chunk, t);
            t += d;
        }

        let rate = total_bytes as f64 / t;
        assert!(
            (rate - 10_000.0).abs() / 10_000.0 <= 0.10,
            "achieved rate {rate} was not within 10% of 10000"
        );
    }

    #[test]
    fn many_flows_hold_rate() {
        // 30 flows each read a chunk, then wait their delay: the total must stay at the limit.
        let shared = Shared::new();
        shared.remember_app(1001, "com.example.app".into(), "App".into());
        shared.set_policy(&Policy {
            apps: vec![AppPolicy {
                key: "com.example.app".into(),
                path: "com.example.app".into(),
                limit_in: Some(100_000),
                limit_out: None,
                deny_in: false,
                deny_out: false,
            }],
        });
        let mut ready = vec![0.0f64; 30];
        let mut total = 0usize;
        loop {
            let (i, &t) = ready
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.total_cmp(b.1))
                .unwrap();
            if t >= 10.0 {
                break;
            }
            let chunk = shared.chunk_size(1001, true);
            total += chunk;
            ready[i] = t + shared.delay(1001, true, chunk, t).max(0.001);
        }
        let rate = total as f64 / 10.0;
        assert!(
            rate < 110_000.0 + 30.0 * 16384.0 / 10.0,
            "rate {rate} far above 100000"
        );
    }
}
