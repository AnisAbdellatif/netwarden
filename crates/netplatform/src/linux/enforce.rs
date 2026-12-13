//! Blocking, per-app UDP counting and the app ids the shaper needs, decided once per connection.
//!
//! An nftables table queues (NFQUEUE) the first packet of every TCP/UDP connection to us; we
//! find the socket's process, decide, and stamp the connection's conntrack mark:
//! `TAG | generation << 16 | id`. Id [`FREE`] = owner unknown, [`DENY`] = blocked (nftables
//! rejects the connection's later packets), others = the app's id, stable while we run: the
//! shaper's class for its speed limits (see `shaper.rs`) and the key of its UDP byte counters
//! (sock_diag has none for UDP). Changing what is blocked bumps the generation, so every open
//! connection is asked about once more: new rules reach connections that are already open. Marks set by other software (VPNs) are
//! left alone. `bypass`: with nobody reading the queue, new connections pass at once. Lease
//! (`netcore::backend::LEASE`): the rules count only while the `alive` set holds an element,
//! renewed by each heartbeat; if NetWarden dies or hangs, it expires and the table clears our
//! marks and accepts everything, which also stops the speed limits (unmarked packets aren't
//! shaped). The next heartbeat brings the rules back. Resets pass too: they
//! are how a rejected connection hears about it.

use super::{diag, nl, run};
use netcore::{app_key, AppKey, Policy, Proto};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

const TAG: u32 = 0x6e00_0000;
/// The `alive` set's elements, lapsing one lease after the last heartbeat.
fn alive() -> String {
    let s = netcore::backend::LEASE.as_secs();
    format!("tcp timeout {s}s, udp timeout {s}s")
}
pub const FREE: u16 = 1;
/// Packets of a connection whose owner can't be found that are asked about before it's FREE.
const UNKNOWN_TRIES: u32 = 3;
const FIRST: u16 = 2;
pub const DENY: u16 = 0xffff;
/// Queue 0 gets connections this computer opened, queue 1 connections from outside.
const QUEUE_OUT: u16 = 0;
const QUEUE_IN: u16 = 1;

// nfnetlink_queue (linux/netfilter/nfnetlink_queue.h).
const NFNL_SUBSYS_QUEUE: u16 = 3;
const NFQNL_MSG_PACKET: u16 = 0;
const NFQNL_MSG_VERDICT: u16 = 1;
const NFQNL_MSG_CONFIG: u16 = 2;
const NFQA_PACKET_HDR: u16 = 1;
const NFQA_VERDICT_HDR: u16 = 2;
const NFQA_PAYLOAD: u16 = 10;
const NFQA_CT: u16 = 11;
const NFQA_CFG_CMD: u16 = 1;
const NFQA_CFG_PARAMS: u16 = 2;
const NFQA_CFG_MASK: u16 = 4;
const NFQA_CFG_FLAGS: u16 = 5;
const NFQA_CFG_F_FAIL_OPEN: u32 = 1;
const CTA_MARK: u16 = 8;
const NLA_F_NESTED: u16 = 0x8000;
const NF_INET_LOCAL_IN: u8 = 1;
const NF_DROP: u32 = 0;
const NF_ACCEPT: u32 = 1;
const NF_REPEAT: u32 = 4;

/// Per-app speed limits by app id: (download, upload) bytes/s.
pub type Limits = HashMap<u16, (Option<u32>, Option<u32>)>;

#[derive(Default)]
struct Decisions {
    gen: u8,
    /// Blocked directions per app: (in, out).
    deny: HashMap<AppKey, (bool, bool)>,
    ids: HashMap<AppKey, u16>,
    /// By id - FIRST: the app and the last process seen using it.
    seen: Vec<(AppKey, u32)>,
}

impl Decisions {
    /// The app's id (new apps get the next one; FREE once all are taken).
    fn id(&mut self, key: &AppKey, pid: Option<u32>) -> u16 {
        if let Some(&id) = self.ids.get(key) {
            if let Some(pid) = pid {
                self.seen[(id - FIRST) as usize].1 = pid;
            }
            return id;
        }
        if self.seen.len() >= (DENY - FIRST) as usize {
            return FREE;
        }
        let id = FIRST + self.seen.len() as u16;
        self.ids.insert(key.clone(), id);
        self.seen.push((key.clone(), pid.unwrap_or(0)));
        id
    }
}

/// UDP bytes since the last look: per app (app, last pid seen, in, out), and the part to or
/// from local addresses (in, out).
pub struct Udp {
    pub apps: Vec<(AppKey, u32, u64, u64)>,
    pub local: (u64, u64),
}

pub struct Enforcer {
    shared: Arc<Mutex<Decisions>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    installed: bool,
    /// Counter bytes at the last look, by (outgoing, id); id 0 = the local counter.
    counts: HashMap<(bool, u16), u64>,
}

impl Enforcer {
    pub fn new() -> Result<Enforcer, String> {
        // Lets verdicts set conntrack marks; usually loaded already.
        let _ = run("modprobe", &["-q", "nf_conntrack_netlink"], None);
        let sock = nl::Socket::open(libc::NETLINK_NETFILTER)
            .map_err(|e| format!("netfilter socket: {e}"))?;
        sock.set_opt(libc::SOL_SOCKET, libc::SO_RCVBUFFORCE, 4 << 20);
        sock.set_opt(libc::SOL_NETLINK, libc::NETLINK_NO_ENOBUFS, 1);
        sock.set_timeout(Duration::from_millis(300));
        for q in [QUEUE_OUT, QUEUE_IN] {
            let mut a = nl::attr(NFQA_CFG_CMD, &[1, 0, 0, 0]); // bind
            let mut params = 128u32.to_be_bytes().to_vec(); // copy the headers only
            params.push(2); // NFQNL_COPY_PACKET
            a.extend(nl::attr(NFQA_CFG_PARAMS, &params));
            // Fail closed: a full queue drops new connections (TCP retries) instead of passing them
            // unchecked, or flooding new flows would let a blocked app through.
            a.extend(nl::attr(NFQA_CFG_FLAGS, &0u32.to_be_bytes()));
            a.extend(nl::attr(NFQA_CFG_MASK, &NFQA_CFG_F_FAIL_OPEN.to_be_bytes()));
            sock.request(
                &queue_msg(NFQNL_MSG_CONFIG, libc::NLM_F_ACK as u16, q, &a),
                |_| {},
            )
            .map_err(|e| format!("couldn't bind netfilter queue {q}: {e}"))?;
        }
        // A start after a crash finds the old generation's marks; start somewhere else.
        let gen = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos() as u8);
        let shared = Arc::new(Mutex::new(Decisions {
            gen,
            ..Default::default()
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let (s, st) = (shared.clone(), stop.clone());
        let thread = std::thread::Builder::new()
            .name("netwarden-nfqueue".into())
            .spawn(move || serve(sock, s, st))
            .map_err(|e| e.to_string())?;
        Ok(Enforcer {
            shared,
            stop,
            thread: Some(thread),
            installed: false,
            counts: HashMap::new(),
        })
    }

    /// Takes the new rules; returns the speed limits for the shaper.
    pub fn set_policy(&mut self, policy: &Policy) -> Result<Limits, String> {
        let script = {
            let mut d = self.shared.lock().unwrap();
            let (mut deny, mut limits) = (HashMap::new(), Limits::new());
            for a in &policy.apps {
                if a.deny_in || a.deny_out {
                    deny.insert(a.key.clone(), (a.deny_in, a.deny_out));
                }
                if a.limit_in.is_some() || a.limit_out.is_some() {
                    let id = d.id(&a.key, None);
                    if id != FREE {
                        limits.insert(id, (a.limit_in, a.limit_out));
                    }
                }
            }
            // Ids don't change with the rules, so only blocking needs open connections re-asked.
            if self.installed && d.deny == deny {
                return Ok(limits);
            }
            d.deny = deny;
            let script = if self.installed {
                // Wraps after 256 edits; harmless, as every packet of a connection renews its
                // generation, so only one idle through all 256 could carry a stale verdict.
                d.gen = d.gen.wrapping_add(1);
                format!(
                    "flush set inet netwarden gen\nadd element inet netwarden gen {{ {:#x} }}\n",
                    (d.gen as u32) << 16
                )
            } else {
                table(d.gen)
            };
            (script, limits)
        };
        self.installed = false; // after a failure, start over with a fresh table
        run("nft", &["-f", "-"], Some(&script.0))?;
        self.installed = true;
        Ok(script.1)
    }

    /// UDP bytes per app since the last call, from the table's counters.
    pub fn udp(&mut self) -> Option<Udp> {
        if !self.installed {
            return None;
        }
        let now =
            parse_counts(&run("nft", &["-j", "list", "table", "inet", "netwarden"], None).ok()?)?;
        let mut per_id: HashMap<u16, (u64, u64)> = HashMap::new();
        for (&(out, id), &n) in &now {
            let old = self.counts.get(&(out, id)).copied().unwrap_or(0);
            let d = if n >= old { n - old } else { n }; // lower: the table was made anew
            let e = per_id.entry(id).or_default();
            *if out { &mut e.1 } else { &mut e.0 } += d;
        }
        self.counts = now;
        let local = per_id.remove(&0).unwrap_or_default();
        let d = self.shared.lock().unwrap();
        let apps = per_id
            .into_iter()
            .filter(|&(id, b)| b != (0, 0) && id >= FIRST)
            .filter_map(|(id, (i, o))| {
                d.seen
                    .get((id - FIRST) as usize)
                    .map(|(k, pid)| (k.clone(), *pid, i, o))
            })
            .collect();
        Some(Udp { apps, local })
    }

    /// Renews the `alive` set.
    pub fn heartbeat(&mut self) -> Result<(), String> {
        if !self.installed {
            return Ok(());
        }
        let script = format!(
            "flush set inet netwarden alive\nadd element inet netwarden alive {{ {} }}\n",
            alive()
        );
        if let Err(e) = run("nft", &["-f", "-"], Some(&script)) {
            self.installed = false;
            return Err(e);
        }
        Ok(())
    }
}

/// Deletes the nftables table a crashed run left behind; whether there was one.
pub fn remove_leftover_table() -> bool {
    run("nft", &["delete", "table", "inet", "netwarden"], None).is_ok()
}

impl Drop for Enforcer {
    fn drop(&mut self) {
        let _ = run("nft", &["delete", "table", "inet", "netwarden"], None);
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Local destinations (`netcore::zones`), for the UDP counters' local share.
const LOCAL4: &str =
    "10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 169.254.0.0/16, 224.0.0.0/4, 255.255.255.255";
const LOCAL6: &str = "fc00::/7, fe80::/10, ff00::/8";

/// The nftables table for generation `gen`; replaces any earlier one in one transaction.
fn table(gen: u8) -> String {
    let alive = alive();
    let ours = format!("ct mark and 0xff000000 == {TAG:#x} ct mark and 0x00ff0000 != @gen");
    let deny = format!("ct mark and 0xff00ffff == {:#x}", TAG | DENY as u32);
    let chain = |name: &str, hook: &str, dev: &str, ask: &str| {
        format!(
            "  chain {name} {{
    type filter hook {hook} priority 0; policy accept;
    {dev} \"lo\" accept
    meta l4proto != {{ tcp, udp }} accept
    meta l4proto != @alive ct mark and 0xff000000 == {TAG:#x} ct mark set 0
    meta l4proto != @alive accept
    ct state invalid,untracked accept
    ct mark 0 jump {ask}
    {ours} jump {ask}
    tcp flags & rst == rst accept
    {deny} meta l4proto tcp reject with tcp reset
    {deny} drop
  }}
"
        )
    };
    // After the filter (and the queue's verdict, so a connection's first packet counts too).
    let count = |dir: &str, hook: &str, peer: &str| {
        format!(
            "  chain count_{dir} {{
    type filter hook {hook} priority 10; policy accept;
    meta l4proto != udp return
    ct mark and 0xff000000 != {TAG:#x} return
    ct mark and 0xffff {{ {FREE:#x}, {DENY:#x} }} return
    update @udp_{dir} {{ ct mark and 0xffff }}
    ip {peer} {{ {LOCAL4} }} counter name \"udp_local_{dir}\"
    ip6 {peer} {{ {LOCAL6} }} counter name \"udp_local_{dir}\"
  }}
"
        )
    };
    format!(
        "table inet netwarden
delete table inet netwarden
table inet netwarden {{
  set alive {{ type inet_proto; flags timeout; elements = {{ {alive} }}; }}
  set gen {{ type mark; elements = {{ {:#x} }}; }}
  set udp_in {{ type mark; flags dynamic; size 65535; counter; }}
  set udp_out {{ type mark; flags dynamic; size 65535; counter; }}
  counter udp_local_in {{ }}
  counter udp_local_out {{ }}
  chain ask_out {{
    ct direction original queue num {QUEUE_OUT} bypass
    queue num {QUEUE_IN} bypass
  }}
  chain ask_in {{
    ct direction reply queue num {QUEUE_OUT} bypass
    queue num {QUEUE_IN} bypass
  }}
{}{}{}{}}}
",
        (gen as u32) << 16,
        chain("output", "output", "oif", "ask_out"),
        chain("input", "input", "iif", "ask_in"),
        count("out", "output", "daddr"),
        count("in", "input", "saddr"),
    )
}

/// Byte counters from `nft -j list table`, by (outgoing, app id); id 0 = the local counter.
fn parse_counts(json: &str) -> Option<HashMap<(bool, u16), u64>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let mut out = HashMap::new();
    for o in v["nftables"].as_array()? {
        if let Some(s) = o.get("set") {
            let dir = match s["name"].as_str() {
                Some("udp_in") => false,
                Some("udp_out") => true,
                _ => continue,
            };
            for e in s["elem"].as_array().into_iter().flatten() {
                if let (Some(id), Some(b)) = (
                    e["elem"]["val"].as_u64(),
                    e["elem"]["counter"]["bytes"].as_u64(),
                ) {
                    out.insert((dir, id as u16), b);
                }
            }
        } else if let Some(c) = o.get("counter") {
            let dir = match c["name"].as_str() {
                Some("udp_local_in") => false,
                Some("udp_local_out") => true,
                _ => continue,
            };
            out.insert((dir, 0), c["bytes"].as_u64()?);
        }
    }
    Some(out)
}

fn queue_msg(ty: u16, flags: u16, queue: u16, attrs: &[u8]) -> Vec<u8> {
    let mut p = vec![libc::AF_UNSPEC as u8, 0];
    p.extend(queue.to_be_bytes());
    p.extend(attrs);
    nl::message(NFNL_SUBSYS_QUEUE << 8 | ty, flags, &p)
}

/// A queued packet: (queue, packet id, hook, IP payload).
fn parse_queued(p: &[u8]) -> Option<(u16, u32, u8, &[u8])> {
    let queue = u16::from_be_bytes([*p.get(2)?, *p.get(3)?]);
    let (mut id, mut hook, mut packet) = (None, 0, &[][..]);
    for (ty, a) in nl::attrs(p.get(4..)?) {
        match ty {
            NFQA_PACKET_HDR if a.len() >= 7 => {
                id = Some(u32::from_be_bytes(a[0..4].try_into().unwrap()));
                hook = a[6];
            }
            NFQA_PAYLOAD => packet = a,
            _ => {}
        }
    }
    Some((queue, id?, hook, packet))
}

/// (protocol, source, destination) of a TCP or UDP packet.
fn parse_ip(b: &[u8]) -> Option<(Proto, SocketAddr, SocketAddr)> {
    let (proto, src, dst, l4) = match b.first()? >> 4 {
        4 => {
            let ihl = (b[0] & 0xf) as usize * 4;
            let ip = |at: usize| -> Option<IpAddr> {
                Some(Ipv4Addr::from(<[u8; 4]>::try_from(b.get(at..at + 4)?).ok()?).into())
            };
            (*b.get(9)?, ip(12)?, ip(16)?, ihl)
        }
        6 => {
            let ip = |at: usize| -> Option<IpAddr> {
                Some(Ipv6Addr::from(<[u8; 16]>::try_from(b.get(at..at + 16)?).ok()?).into())
            };
            // Walk the extension headers to the transport header, or a denied app could hide
            // behind e.g. a destination-options header and pass unclassified.
            let (mut next, mut at) = (*b.get(6)?, 40);
            loop {
                match next {
                    0 | 43 | 60 => {
                        (next, at) = (*b.get(at)?, at + (*b.get(at + 1)? as usize + 1) * 8)
                    }
                    51 => (next, at) = (*b.get(at)?, at + (*b.get(at + 1)? as usize + 2) * 4),
                    // Fragment: only the first one carries the ports.
                    44 if u16::from_be_bytes([*b.get(at + 2)?, *b.get(at + 3)?]) & 0xfff8 == 0 => {
                        (next, at) = (*b.get(at)?, at + 8)
                    }
                    44 => return None,
                    _ => break,
                }
            }
            (next, ip(8)?, ip(24)?, at)
        }
        _ => return None,
    };
    let proto = match proto as i32 {
        libc::IPPROTO_TCP => Proto::Tcp,
        libc::IPPROTO_UDP => Proto::Udp,
        _ => return None,
    };
    let port = |at: usize| Some(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?]));
    Some((
        proto,
        SocketAddr::new(src, port(l4)?),
        SocketAddr::new(dst, port(l4 + 2)?),
    ))
}

fn verdict_msg(queue: u16, id: u32, verdict: u32, mark: u32) -> Vec<u8> {
    let mut hdr = verdict.to_be_bytes().to_vec();
    hdr.extend(id.to_be_bytes());
    let mut a = nl::attr(NFQA_VERDICT_HDR, &hdr);
    a.extend(nl::attr(
        NFQA_CT | NLA_F_NESTED,
        &nl::attr(CTA_MARK, &mark.to_be_bytes()),
    ));
    queue_msg(NFQNL_MSG_VERDICT, 0, queue, &a)
}

/// The queue reader: one verdict per queued packet until `stop`.
fn serve(sock: nl::Socket, shared: Arc<Mutex<Decisions>>, stop: Arc<AtomicBool>) {
    let diag = diag::open().ok();
    let mut owners = HashMap::new();
    let mut repeats: HashMap<(Proto, SocketAddr, SocketAddr), u32> = HashMap::new();
    let mut unknown: HashMap<(Proto, SocketAddr, SocketAddr), u32> = HashMap::new();
    let mut buf = vec![0u8; 256 * 1024];
    while !stop.load(Ordering::SeqCst) {
        let Ok(msgs) = sock.recv(&mut buf) else {
            continue;
        }; // timeout: check `stop`
        for (ty, p) in nl::messages(msgs) {
            if ty != NFNL_SUBSYS_QUEUE << 8 | NFQNL_MSG_PACKET {
                continue;
            }
            let Some((queue, id, hook, packet)) = parse_queued(p) else {
                continue;
            };
            let tuple = parse_ip(packet);
            let key = tuple.and_then(|(proto, src, dst)| {
                let (local, remote) = if hook == NF_INET_LOCAL_IN {
                    (dst, src)
                } else {
                    (src, dst)
                };
                let socks = diag::sockets_of(diag.as_ref()?, proto).ok()?;
                let inode = diag::find(&socks, proto, local, remote)?.inode;
                if !owners.contains_key(&inode) {
                    // A socket opened since the last look: most likely by a process that has
                    // others (DNS lookups open one per query), so look at those first.
                    let mut known: Vec<u32> = owners.values().copied().collect();
                    known.sort_unstable();
                    known.dedup();
                    owners.extend(diag::owners_in(known));
                    if !owners.contains_key(&inode) {
                        owners = diag::owners();
                    }
                }
                let pid = *owners.get(&inode)?;
                Some((app_key(&diag::exe(pid)?), pid))
            });
            let (gen, class) = {
                let mut d = shared.lock().unwrap();
                let class = match key {
                    Some((k, pid)) => match d.deny.get(&k) {
                        Some(&(i, o)) if (queue == QUEUE_OUT && o) || (queue == QUEUE_IN && i) => {
                            DENY
                        }
                        _ => d.id(&k, Some(pid)),
                    },
                    // Owner not found (socket closed, /proc read failed, diag error): leave the
                    // mark unset so the next packets ask again, then give up (kernel sockets
                    // such as WireGuard's have no process, and every ask scans /proc).
                    None => {
                        if unknown.len() > 4096 {
                            unknown.clear();
                        }
                        let n = tuple.map(|t| {
                            let n = unknown.entry(t).or_default();
                            *n += 1;
                            *n
                        });
                        if n.is_some_and(|n| n <= UNKNOWN_TRIES) { 0 } else { FREE }
                    }
                };
                (d.gen, class)
            };
            let mark = if class == 0 { 0 } else { TAG | (gen as u32) << 16 | class as u32 };
            // A denied new connection's conntrack entry dies with a dropped packet, mark and
            // all; repeating the packet lets the nftables rule reject it (fast failure, RST).
            // Should the mark not stick, stop repeating after a few rounds and just drop.
            let verdict = match tuple {
                _ if class != DENY => NF_ACCEPT,
                Some(t) => {
                    if repeats.len() > 4096 {
                        repeats.clear();
                    }
                    let n = repeats.entry(t).or_default();
                    *n += 1;
                    if *n <= 3 {
                        NF_REPEAT
                    } else {
                        NF_DROP
                    }
                }
                None => NF_DROP,
            };
            let _ = sock.send(&verdict_msg(queue, id, verdict, mark));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_packets() {
        let mut v4 = vec![
            0x45, 0, 0, 40, 0, 0, 0, 0, 64, 6, 0, 0, 10, 0, 0, 1, 1, 1, 1, 1,
        ];
        v4.extend([0x30, 0x39, 0, 80]);
        assert_eq!(
            parse_ip(&v4),
            Some((
                Proto::Tcp,
                "10.0.0.1:12345".parse().unwrap(),
                "1.1.1.1:80".parse().unwrap()
            ))
        );
        let mut v6 = vec![0x60, 0, 0, 0, 0, 8, 17, 64];
        v6.extend(Ipv6Addr::LOCALHOST.octets());
        v6.extend("2001:db8::1".parse::<Ipv6Addr>().unwrap().octets());
        v6.extend([0, 53, 0x30, 0x39]);
        assert_eq!(
            parse_ip(&v6),
            Some((
                Proto::Udp,
                "[::1]:53".parse().unwrap(),
                "[2001:db8::1]:12345".parse().unwrap()
            ))
        );
        assert_eq!(parse_ip(&v4[..22]), None);
        // Destination options (60) then a first fragment (44) before UDP: still classified.
        let mut ext = v6[..40].to_vec();
        ext[6] = 60;
        ext.extend([44, 0, 1, 4, 0, 0, 0, 0]);
        ext.extend([17, 0, 0, 0, 0, 0, 0, 1]);
        ext.extend([0, 53, 0x30, 0x39]);
        assert_eq!(parse_ip(&ext), parse_ip(&v6));
        // A later fragment has no ports.
        let mut later = ext.clone();
        later[50] = 0x05;
        assert_eq!(parse_ip(&later), None);
    }

    #[test]
    fn queued_packet_round_trip() {
        let mut hdr = 7u32.to_be_bytes().to_vec();
        hdr.extend([8, 0, NF_INET_LOCAL_IN]);
        let mut a = nl::attr(NFQA_PACKET_HDR, &hdr);
        a.extend(nl::attr(NFQA_PAYLOAD, &[0x45, 1, 2]));
        let m = queue_msg(NFQNL_MSG_PACKET, 0, QUEUE_IN, &a);
        let (_, p) = nl::messages(&m).next().unwrap();
        assert_eq!(
            parse_queued(p),
            Some((QUEUE_IN, 7, NF_INET_LOCAL_IN, &[0x45, 1, 2][..]))
        );
    }

    #[test]
    fn table_marks_generation_and_counts_udp() {
        let r = table(5);
        assert!(r.contains("set gen { type mark; elements = { 0x50000 }; }"));
        assert!(r.contains("ct mark and 0x00ff0000 != @gen jump ask_out"));
        assert!(r.contains("ct mark and 0xff00ffff == 0x6e00ffff drop"));
        assert!(r.contains("meta l4proto != @alive accept"));
        assert!(r.contains("update @udp_in { ct mark and 0xffff }"));
        assert!(r.contains("ip saddr { 10.0.0.0/8"));
        assert!(r.starts_with("table inet netwarden\ndelete table inet netwarden\n"));
    }

    #[test]
    fn parses_counters() {
        let j = r#"{"nftables": [{"metainfo": {}}, {"set": {"name": "udp_out", "elem": [{"elem": {"val": 5, "counter": {"packets": 2, "bytes": 300}}}]}},
            {"set": {"name": "alive", "elem": [6]}}, {"counter": {"name": "udp_local_in", "packets": 1, "bytes": 40}}]}"#;
        assert_eq!(
            parse_counts(j),
            Some(HashMap::from([((true, 5), 300), ((false, 0), 40)]))
        );
    }

    #[test]
    fn ids_stay_stable_across_rule_changes() {
        // No queue needed for the id bookkeeping; skip binding by building the struct.
        let mut e = Enforcer {
            shared: Default::default(),
            stop: Arc::new(AtomicBool::new(true)),
            thread: None,
            installed: true,
            counts: HashMap::new(),
        };
        let seen = e.shared.lock().unwrap().id(&"/b".into(), Some(42)); // the queue saw /b first
        let app = |key: &str, limit_in| netcore::AppPolicy {
            key: key.into(),
            path: key.into(),
            limit_in,
            limit_out: None,
            deny_in: false,
            deny_out: false,
        };
        let p = |r| Policy {
            apps: vec![app("/a", Some(r)), app("/b", Some(9))],
        };
        // No blocking changed: no new generation (so no nft call), just the limits.
        let limits = e.set_policy(&p(500)).unwrap();
        assert_eq!(
            (seen, limits[&2], limits[&3]),
            (2, (Some(9), None), (Some(500), None))
        );
        assert_eq!(e.set_policy(&p(700)).unwrap()[&3], (Some(700), None));
        assert_eq!(e.shared.lock().unwrap().seen[0], ("/b".into(), 42));
        std::mem::forget(e); // Drop would run nft
    }
}
