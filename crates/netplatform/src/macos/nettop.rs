//! Per-app traffic and connections from `nettop`, which any user can run and which covers every
//! process. shortcut: one process spawn per poll (~20 ms); replaced by the content filter later.

use netcore::zones::is_local;
use netcore::{ConnInfo, Proto};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::process::Command;

/// One `nettop` sample: cumulative bytes per process and per connection.
#[derive(Debug, Default, PartialEq)]
pub struct Sample {
    /// pid -> (short name, bytes in, bytes out), cumulative over the process's life.
    pub procs: HashMap<u32, (String, u64, u64)>,
    /// Connections with their cumulative (in, out).
    pub conns: Vec<(ConnInfo, u64, u64)>,
}

pub fn sample() -> Result<Sample, String> {
    let out = super::run_timeout(
        Command::new("/usr/bin/nettop").args([
            "-L",
            "1",
            "-x",
            "-n",
            "-J",
            "state,bytes_in,bytes_out",
        ]),
        5,
    )
    .ok_or("nettop didn't answer in 5 s")?;
    if !out.status.success() {
        return Err(format!(
            "nettop failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(parse(&String::from_utf8_lossy(&out.stdout)))
}

/// Parses `nettop -L 1 -x -n` CSV: a header row, then each process row ("name.pid,...")
/// followed by its connection rows ("tcp4 a:p<->b:p,...").
pub fn parse(text: &str) -> Sample {
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().unwrap_or("").split(',').collect();
    let col = |name: &str| header.iter().position(|h| *h == name);
    let (c_state, c_in, c_out) = (col("state"), col("bytes_in"), col("bytes_out"));
    let mut s = Sample::default();
    let mut pid = None;
    for line in lines {
        let f: Vec<&str> = line.split(',').collect();
        let num = |c: Option<usize>| {
            c.and_then(|c| f.get(c))
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0)
        };
        let (bin, bout) = (num(c_in), num(c_out));
        // Process names can hold spaces ("Brave Browser H.18116"); connection rows start with
        // the protocol.
        let conn = f[0]
            .split_once(' ')
            .filter(|(p, _)| matches!(*p, "tcp4" | "tcp6" | "udp4" | "udp6"));
        if let Some((proto, addrs)) = conn {
            let (Some(pid), Some(conn)) = (pid, parse_conn(proto, addrs)) else {
                continue;
            };
            let state = c_state.and_then(|c| f.get(c)).unwrap_or(&"").to_string();
            s.conns.push((ConnInfo { pid, state, ..conn }, bin, bout));
        } else if let Some((name, p)) = f[0].rsplit_once('.') {
            pid = p.parse().ok();
            if let Some(p) = pid {
                s.procs.insert(p, (name.to_string(), bin, bout));
            }
        }
    }
    s
}

fn parse_conn(proto: &str, addrs: &str) -> Option<ConnInfo> {
    let (v6, proto) = match proto {
        "tcp4" => (false, Proto::Tcp),
        "tcp6" => (true, Proto::Tcp),
        "udp4" => (false, Proto::Udp),
        "udp6" => (true, Proto::Udp),
        _ => return None,
    };
    let (l, r) = addrs.split_once("<->")?;
    let local = parse_addr(l, v6)?;
    let remote = parse_addr(r, v6).filter(|a| !a.ip().is_unspecified() || a.port() != 0);
    Some(ConnInfo {
        pid: 0,
        proto,
        local,
        remote,
        state: String::new(),
    })
}

/// "1.2.3.4:80", "*:80", "::1.80", "fe80::1%en0.5353", "*.*" (IPv6 uses '.' before the port).
fn parse_addr(s: &str, v6: bool) -> Option<SocketAddr> {
    let (host, port) = s.rsplit_once(if v6 { '.' } else { ':' })?;
    let port = if port == "*" { 0 } else { port.parse().ok()? };
    let host = host.split('%').next()?;
    let ip: IpAddr = match (host, v6) {
        ("*", false) => Ipv4Addr::UNSPECIFIED.into(),
        ("*", true) => Ipv6Addr::UNSPECIFIED.into(),
        _ => host.parse().ok()?,
    };
    Some(SocketAddr::new(ip, port))
}

/// Turns cumulative samples into per-poll deltas.
#[derive(Default)]
pub struct Differ {
    procs: HashMap<u32, (u64, u64, String)>,
    conns: HashMap<(u32, Proto, SocketAddr, Option<SocketAddr>), (u64, u64)>,
    primed: bool,
}

impl Differ {
    /// Per-pid (in, out) since the previous sample, and the local-network part (in, out).
    pub fn step(&mut self, s: &Sample) -> (HashMap<u32, (u64, u64)>, (u64, u64)) {
        // Before the first sample, everything a process ever moved would show as one spike.
        let fresh = |cur: u64, prev: Option<u64>, primed: bool| match prev {
            Some(p) if cur >= p => cur - p,
            // A process's counter drops when some of its connections close (nettop sums the
            // open ones); counting `cur` here would count the rest again as a spike.
            Some(_) => 0,
            None if primed => cur,
            None => 0,
        };
        let mut traffic = HashMap::new();
        let mut procs = HashMap::new();
        for (&pid, (name, i, o)) in &s.procs {
            // Same pid, other name: the pid was reused, the new process starts from zero.
            let prev = self.procs.get(&pid).filter(|p| p.2 == *name);
            let primed = self.primed || self.procs.contains_key(&pid);
            let d = (
                fresh(*i, prev.map(|p| p.0), primed),
                fresh(*o, prev.map(|p| p.1), primed),
            );
            if d != (0, 0) {
                traffic.insert(pid, d);
            }
            procs.insert(pid, (*i, *o, name.clone()));
        }
        let mut local = (0, 0);
        let mut conns = HashMap::new();
        for (c, i, o) in &s.conns {
            let key = (c.pid, c.proto, c.local, c.remote);
            let prev = self.conns.get(&key);
            // nettop's per-process totals include loopback (a proxy and its player in one app
            // count every byte twice); it never reaches a network, so take it out.
            if c.remote.is_some_and(|r| r.ip().is_loopback()) {
                if let Some(t) = traffic.get_mut(&c.pid) {
                    t.0 =
                        t.0.saturating_sub(fresh(*i, prev.map(|p| p.0), self.primed));
                    t.1 =
                        t.1.saturating_sub(fresh(*o, prev.map(|p| p.1), self.primed));
                }
            }
            if c.remote.is_some_and(|r| is_local(r.ip())) {
                local.0 += fresh(*i, prev.map(|p| p.0), self.primed);
                local.1 += fresh(*o, prev.map(|p| p.1), self.primed);
            }
            conns.insert(key, (*i, *o));
        }
        traffic.retain(|_, d| *d != (0, 0));
        self.procs = procs;
        self.conns = conns;
        self.primed = true;
        (traffic, local)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUT: &str = ",state,bytes_in,bytes_out,
launchd.1,,0,0,
tcp4 127.0.0.1:8021<->*:*,Listen,,,
tcp6 ::1.8021<->*.*,Listen,,,
apsd.382,,100,200,
tcp4 192.168.1.5:60178<->17.57.146.22:5223,Established,60,150,
udp6 fe80::1%en0.5353<->*.*,,40,50,
nesessionmanage.389,,0,0,
udp4 *:*<->*:*,,,,
Brave Browser H.18116,,500,600,
tcp4 10.0.0.2:5000<->1.1.1.1:443,Established,500,600,
";

    #[test]
    fn parses_processes_and_connections() {
        let s = parse(OUT);
        assert_eq!(s.procs[&382], ("apsd".into(), 100, 200));
        assert_eq!(s.procs.len(), 4);
        assert_eq!(s.procs[&18116], ("Brave Browser H".into(), 500, 600));
        assert_eq!(s.conns[5].0.pid, 18116);
        let (c, i, o) = &s.conns[2];
        assert_eq!(
            (c.pid, c.proto, c.state.as_str(), *i, *o),
            (382, Proto::Tcp, "Established", 60, 150)
        );
        assert_eq!(c.remote, Some("17.57.146.22:5223".parse().unwrap()));
        assert_eq!(s.conns[1].0.local, "[::1]:8021".parse().unwrap());
        assert_eq!(s.conns[1].0.remote, None);
        assert_eq!(s.conns[3].0.local, "[fe80::1]:5353".parse().unwrap());
        assert_eq!(s.conns[4].0.local, "0.0.0.0:0".parse().unwrap());
    }

    #[test]
    fn diffs_counters() {
        let mut d = Differ::default();
        let mut s = parse(OUT);
        assert_eq!(d.step(&s).0.len(), 0); // first sample is the baseline
        s.procs.get_mut(&382).unwrap().1 += 10;
        s.procs.insert(7, ("new".into(), 5, 0));
        s.conns[2].1 += 10;
        let (t, local) = d.step(&s);
        assert_eq!(t[&382], (10, 0));
        assert_eq!(t[&7], (5, 0)); // started after the baseline: counted from zero
        assert_eq!(local, (0, 0)); // 17.57.146.22 is on the Internet
    }

    #[test]
    fn loopback_is_not_network_traffic() {
        let mut d = Differ::default();
        let mut s = parse(OUT);
        s.conns.push((
            ConnInfo {
                pid: 382,
                proto: Proto::Tcp,
                local: "127.0.0.1:9000".parse().unwrap(),
                remote: Some("127.0.0.1:50000".parse().unwrap()),
                state: "Established".into(),
            },
            0,
            0,
        ));
        d.step(&s);
        s.procs.get_mut(&382).unwrap().2 += 1000 + 10;
        s.conns[2].2 += 10; // real traffic
        s.conns.last_mut().unwrap().2 += 1000; // loopback
        assert_eq!(d.step(&s).0[&382], (0, 10));
    }

    #[test]
    fn counter_drop_is_not_a_spike() {
        let mut d = Differ::default();
        let mut s = parse(OUT);
        s.procs.insert(9, ("browser".into(), 1000, 0));
        d.step(&s);
        s.procs.insert(9, ("browser".into(), 400, 0)); // a connection closed
        assert!(!d.step(&s).0.contains_key(&9));
        s.procs.insert(9, ("browser".into(), 450, 0));
        assert_eq!(d.step(&s).0[&9], (50, 0));
        s.procs.insert(9, ("other".into(), 30, 0)); // pid reused
        assert_eq!(d.step(&s).0[&9], (30, 0));
    }
}
