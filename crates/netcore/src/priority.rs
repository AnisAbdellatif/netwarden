//! Priority: when the line is full, higher-priority apps keep it and lower ones are held back.
//!
//! The queue that fills is at the router or ISP, not here, so preferring packets locally does
//! nothing. Instead, about once a second, the apps below the top active priority get temporary
//! speed caps that keep the computer's total just under the line's capacity. Those caps go out
//! through the ordinary speed-limit path (`AppPolicy.limit_in` / `limit_out`).
//!
//! Capacity per [`CapacityMode`]: entered by the person, the recent peak, or found by backing
//! off when the delay to the internet rises (a queue building, as LEDBAT does).

use crate::rules::{AppKey, AppPolicy, CapacityMode, Policy, Priority, PrioritySettings};
use std::collections::{BTreeMap, VecDeque};
use std::net::UdpSocket;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Share of the capacity we fill, leaving room for the top apps to grow into: entered speeds
/// are steady; a measured peak swings with the line, so it keeps a wider margin. The delay mode
/// finds its own margin.
pub const HEADROOM_MANUAL: f64 = 0.9;
pub const HEADROOM_PEAK: f64 = 0.8;
/// No cap goes below this (bytes/s), so held-back apps keep their connections alive.
pub const FLOOR: f64 = 4096.0;
/// Apps slower than this don't count as using the line.
const ACTIVE: f64 = 1024.0;
const PEAK_HALF_LIFE: f64 = 600.0;
/// Queueing delay above the base round trip that counts as congestion.
const TARGET_DELAY: f64 = 0.025;

/// Caps in bytes/s per app: (download, upload).
pub type Caps = BTreeMap<AppKey, (Option<u32>, Option<u32>)>;

/// One direction: caps for the apps below the top active priority. `apps`: (key, priority,
/// rate in bytes/s); `budget`: bytes/s all of them together may use.
pub fn allocate(apps: &[(AppKey, Priority, f64)], budget: f64) -> Vec<(AppKey, u32)> {
    // shortcut: idle low-priority apps aren't capped until they show up (≤ 1 s at full speed).
    let active: Vec<_> = apps.iter().filter(|a| a.2 >= ACTIVE).collect();
    let Some(top) = active.iter().map(|a| a.1).max() else {
        return Vec::new();
    };
    if active.iter().all(|a| a.1 == top) || budget <= 0.0 {
        return Vec::new();
    }
    let mut left = budget;
    let mut caps = Vec::new();
    for level in Priority::ALL {
        let group: Vec<_> = active.iter().filter(|a| a.1 == level).collect();
        if level == top {
            left -= group.iter().map(|a| a.2).sum::<f64>();
        } else if !group.is_empty() {
            let share = (left.max(0.0) / group.len() as f64).max(FLOOR);
            for a in group {
                caps.push((a.0.clone(), share as u32));
                left -= a.2.min(share);
            }
        }
    }
    caps
}

/// Adds the caps to the policy; a cap and a person's limit both apply, so the lower wins.
pub fn merge(policy: &mut Policy, caps: &Caps, path_of: impl Fn(&str) -> String) {
    let min = |a: Option<u32>, b: Option<u32>| match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    for (key, &(cin, cout)) in caps {
        let i = match policy.apps.iter().position(|a| a.key == *key) {
            Some(i) => i,
            None => {
                policy.apps.push(AppPolicy {
                    key: key.clone(),
                    path: path_of(key),
                    limit_in: None,
                    limit_out: None,
                    deny_in: false,
                    deny_out: false,
                });
                policy.apps.len() - 1
            }
        };
        let a = &mut policy.apps[i];
        a.limit_in = min(a.limit_in, cin);
        a.limit_out = min(a.limit_out, cout);
    }
}

/// True when pushing `new` instead of `old` is worth it: apps added or removed, or a cap
/// moving by more than 10%.
pub fn differs(old: &Caps, new: &Caps) -> bool {
    let far = |a: Option<u32>, b: Option<u32>| match (a, b) {
        (Some(a), Some(b)) => (a as f64 - b as f64).abs() > 0.1 * a.max(b) as f64,
        (a, b) => a.is_some() != b.is_some(),
    };
    old.len() != new.len()
        || old
            .iter()
            .any(|(k, o)| new.get(k).map_or(true, |n| far(o.0, n.0) || far(o.1, n.1)))
}

#[derive(Default)]
pub struct Controller {
    /// Recent peak total rate (download, upload), decaying.
    peak: [f64; 2],
    /// Capacity found by the delay mode.
    found: [f64; 2],
    probe: Option<Probe>,
}

impl Controller {
    /// Bytes/s per direction all apps together may use under `s`; 0 = unknown (no caps). `total`: the computer's
    /// current rates. Call once per tick, also while priority is off (`on`), to keep the peak.
    pub fn capacity(&mut self, s: &PrioritySettings, total: [f64; 2], dt: f64, on: bool) -> [f64; 2] {
        let decay = 0.5f64.powf(dt / PEAK_HALF_LIFE);
        for d in 0..2 {
            self.peak[d] = total[d].max(self.peak[d] * decay);
        }
        if s.mode != CapacityMode::Delay || !on {
            self.probe = None;
        }
        match s.mode {
            _ if !on => [0.0; 2],
            CapacityMode::Manual => [s.down as f64 * HEADROOM_MANUAL, s.up as f64 * HEADROOM_MANUAL],
            CapacityMode::Peak => self.peak.map(|p| p * HEADROOM_PEAK),
            CapacityMode::Delay => {
                let congested = self.probe.get_or_insert_with(Probe::start).congested();
                for d in 0..2 {
                    if self.found[d] <= 0.0 {
                        self.found[d] = self.peak[d];
                    }
                }
                // Delay up while we use far less than the estimate: not our queue (VPN, route change).
                if congested == Some(true) && (0..2).all(|d| total[d] < 0.5 * self.found[d]) {
                    self.probe.as_ref().unwrap().rebase();
                    return self.found;
                }
                for d in 0..2 {
                    let f = &mut self.found[d];
                    *f = match congested {
                        // Multiplicative decrease from what actually got through.
                        Some(true) => (f.min(total[d]) * 0.85).max(4.0 * FLOOR),
                        // Additive increase, bounded so an idle line can't run away.
                        Some(false) => (*f + 0.05 * self.peak[d] * dt).min(self.peak[d] * 1.5),
                        None => *f,
                    };
                }
                if congested.is_none() {
                    [0.0; 2]
                } else {
                    self.found
                }
            }
        }
    }
}

/// Measures the round trip to public DNS servers every 500 ms on a background thread. The
/// thread ends when the probe is dropped.
struct Probe {
    samples: Arc<Mutex<VecDeque<(Instant, f64)>>>,
}

impl Probe {
    fn start() -> Self {
        let samples = Arc::new(Mutex::new(VecDeque::new()));
        let weak = Arc::downgrade(&samples);
        std::thread::spawn(move || {
            let servers = ["1.1.1.1:53", "8.8.8.8:53"];
            let mut i = 0;
            let mut id: u16 = 0;
            while let Some(samples) = weak.upgrade() {
                id = id.wrapping_add(1);
                match dns_rtt(servers[i], id) {
                    Some(rtt) => {
                        let mut s = samples.lock().unwrap();
                        let now = Instant::now();
                        s.push_back((now, rtt));
                        while s
                            .front()
                            .is_some_and(|f| now.duration_since(f.0) > Duration::from_secs(120))
                        {
                            s.pop_front();
                        }
                    }
                    None => i = (i + 1) % servers.len(),
                }
                drop(samples);
                std::thread::sleep(Duration::from_millis(500));
            }
        });
        Probe { samples }
    }

    /// Forgets the old samples so the current route's delay becomes the base.
    fn rebase(&self) {
        self.samples.lock().unwrap().retain(|x| x.0.elapsed() < Duration::from_secs(3));
    }

    #[cfg(test)]
    fn with_samples(v: Vec<(Instant, f64)>) -> Probe {
        Probe { samples: Arc::new(Mutex::new(v.into())) }
    }

    /// None when there are no recent answers.
    fn congested(&self) -> Option<bool> {
        let s = self.samples.lock().unwrap();
        let recent: Vec<f64> = s
            .iter()
            .rev()
            .take_while(|x| x.0.elapsed() < Duration::from_secs(3))
            .map(|x| x.1)
            .collect();
        if recent.is_empty() {
            return None;
        }
        let base = s.iter().map(|x| x.1).fold(f64::MAX, f64::min);
        let best_recent = recent.iter().copied().fold(f64::MAX, f64::min);
        Some(best_recent - base > TARGET_DELAY)
    }
}

/// Round trip of one DNS query for "example.com" (A), in seconds.
fn dns_rtt(server: &str, id: u16) -> Option<f64> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    let mut q = id.to_be_bytes().to_vec();
    q.extend_from_slice(&[1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 7]);
    q.extend_from_slice(b"example\x03com\x00\x00\x01\x00\x01");
    let start = Instant::now();
    sock.send_to(&q, server).ok()?;
    let mut buf = [0u8; 512];
    loop {
        let (n, _) = sock.recv_from(&mut buf).ok()?;
        if n >= 2 && buf[..2] == id.to_be_bytes() {
            return Some(start.elapsed().as_secs_f64());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Priority::*;

    fn k(s: &str) -> AppKey {
        s.to_string()
    }

    #[test]
    fn delay_mode_rebases_on_route_change() {
        let run = |total: f64| {
            let mut c = Controller::default();
            let s = PrioritySettings { mode: CapacityMode::Peak, down: 0, up: 0 };
            c.capacity(&s, [1e6, 1e6], 1.0, true);
            let now = Instant::now();
            c.probe = Some(Probe::with_samples(vec![
                (now.checked_sub(Duration::from_secs(60)).unwrap(), 0.020),
                (now.checked_sub(Duration::from_secs(1)).unwrap(), 0.080),
            ]));
            let s = PrioritySettings { mode: CapacityMode::Delay, down: 0, up: 0 };
            (c.capacity(&s, [total; 2], 1.0, true), c)
        };
        let (r, c) = run(1000.0);
        assert!(r[0] > 0.9e6);
        assert_eq!(c.probe.as_ref().unwrap().congested(), Some(false));
        let (r, _) = run(0.9e6);
        assert!(r[0] < 0.9e6);
    }

    #[test]
    fn lower_priority_gets_what_the_top_leaves() {
        let apps = [
            (k("game"), High, 3e6),
            (k("backup"), Normal, 6e6),
            (k("sync"), Low, 1e6),
        ];
        let caps = allocate(&apps, 9e6);
        // Game uses 3e6 of 9e6: backup gets 6e6, sync the floor.
        assert_eq!(
            caps,
            vec![(k("backup"), 6_000_000), (k("sync"), FLOOR as u32)]
        );
    }

    #[test]
    fn no_caps_with_one_priority_or_idle_top() {
        assert!(allocate(&[(k("a"), Normal, 5e6), (k("b"), Normal, 5e6)], 10e6).is_empty());
        assert!(allocate(&[(k("a"), High, 10.0), (k("b"), Low, 5e6)], 10e6).is_empty());
    }

    #[test]
    fn merge_keeps_the_lower_limit_and_adds_apps() {
        let mut p = Policy {
            apps: vec![AppPolicy {
                key: k("a"),
                path: "A".into(),
                limit_in: Some(100),
                limit_out: None,
                deny_in: false,
                deny_out: true,
            }],
            ..Default::default()
        };
        let caps: Caps = [(k("a"), (Some(500), Some(50))), (k("b"), (Some(7), None))].into();
        merge(&mut p, &caps, |key| key.to_uppercase());
        assert_eq!(
            (p.apps[0].limit_in, p.apps[0].limit_out, p.apps[0].deny_out),
            (Some(100), Some(50), true)
        );
        assert_eq!(
            (p.apps[1].path.as_str(), p.apps[1].limit_in),
            ("B", Some(7))
        );
    }

    #[test]
    fn differs_ignores_small_moves() {
        let a: Caps = [(k("a"), (Some(1000), None))].into();
        assert!(!differs(&a, &[(k("a"), (Some(1050), None))].into()));
        assert!(differs(&a, &[(k("a"), (Some(1200), None))].into()));
        assert!(differs(&a, &Caps::new()));
    }

    #[test]
    fn peak_and_manual_capacity() {
        let mut c = Controller::default();
        let s = PrioritySettings::default();
        assert_eq!(c.capacity(&s, [10e6, 1e6], 1.0, true), [8e6, 0.8e6]);
        let low = c.capacity(&s, [1e6, 0.0], 1.0, true);
        assert!(low[0] > 7.99e6 && low[0] < 8e6);
        let m = PrioritySettings {
            mode: CapacityMode::Manual,
            down: 10,
            up: 20,
        };
        assert_eq!(c.capacity(&m, [0.0; 2], 1.0, true), [9.0, 18.0]);
    }
}
