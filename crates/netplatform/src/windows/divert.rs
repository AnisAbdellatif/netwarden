//! Speed limits with the WinDivert 2.x packet driver (WinDivert.dll + WinDivert64.sys, loaded
//! at run time). Each limited app/direction runs the original driver's virtual-clock rule
//! (netcore::shaper): a packet is held until its release time and
//! re-injected by a release thread, like the driver's release queue. Packets are
//! tied to processes through WinDivert's flow layer, seeded from the connection table for
//! flows that were open before the limiter started. The driver queue is raised to its
//! maximum, as OpenNetLimit does, so fast traffic isn't dropped before we read it.

use libloading::Library;
use netcore::shaper::{VirtualClock, MAX_QUEUED_PACKETS};
use netcore::{ConnInfo, Policy, Proto};
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const DLL_NAME: &str = "WinDivert.dll";
pub const SYS_NAME: &str = "WinDivert64.sys";

const LAYER_NETWORK: i32 = 0;
const LAYER_FLOW: i32 = 2;
const FLAG_SNIFF: u64 = 0x1;
const FLAG_RECV_ONLY: u64 = 0x4;
const SHUTDOWN_RECV: i32 = 0x1;
const SHUTDOWN_BOTH: i32 = 0x3;
const EVENT_FLOW_ESTABLISHED: u32 = 1;
const EVENT_FLOW_DELETED: u32 = 2;
const NET_FILTER: &str = "!loopback and (tcp or udp)\0";
const MAX_PACKET: usize = 0xFFFF;
/// WinDivertSetParam ids and the largest values WinDivert 2.2 accepts.
const PARAM_QUEUE_LENGTH: i32 = 0;
const PARAM_QUEUE_SIZE: i32 = 2;
const QUEUE_LENGTH_MAX: u64 = 16384;
const QUEUE_SIZE_MAX: u64 = 33_554_432;

type Handle = *mut c_void;
const INVALID: isize = -1;

#[repr(C)]
#[derive(Clone, Copy)]
struct WdAddress {
    timestamp: i64,
    /// Layer:8, Event:8, Sniffed:1, Outbound:1, Loopback:1, Impostor:1, IPv6:1, checksums:3
    bits: u32,
    reserved2: u32,
    data: [u8; 64],
}

impl WdAddress {
    fn zeroed() -> Self {
        WdAddress { timestamp: 0, bits: 0, reserved2: 0, data: [0; 64] }
    }
    fn event(&self) -> u32 {
        (self.bits >> 8) & 0xff
    }
    fn outbound(&self) -> bool {
        self.bits & (1 << 17) != 0
    }
    fn ipv6(&self) -> bool {
        self.bits & (1 << 20) != 0
    }
    fn u32_at(&self, off: usize) -> u32 {
        u32::from_ne_bytes(self.data[off..off + 4].try_into().unwrap())
    }
    fn u16_at(&self, off: usize) -> u16 {
        u16::from_ne_bytes(self.data[off..off + 2].try_into().unwrap())
    }
    /// Flow layer addresses: UINT32[4] in host order, most significant word last.
    fn flow_addr(&self, off: usize) -> IpAddr {
        let w: [u32; 4] = [self.u32_at(off), self.u32_at(off + 4), self.u32_at(off + 8), self.u32_at(off + 12)];
        if !self.ipv6() {
            IpAddr::V4(Ipv4Addr::from(w[0]))
        } else {
            let mut b = [0u8; 16];
            for i in 0..4 {
                b[i * 4..i * 4 + 4].copy_from_slice(&w[3 - i].to_be_bytes());
            }
            IpAddr::V6(Ipv6Addr::from(b))
        }
    }
}

type OpenFn = unsafe extern "C" fn(*const u8, i32, i16, u64) -> Handle;
type RecvFn = unsafe extern "C" fn(Handle, *mut c_void, u32, *mut u32, *mut WdAddress) -> i32;
type SendFn = unsafe extern "C" fn(Handle, *const c_void, u32, *mut u32, *const WdAddress) -> i32;
type CloseFn = unsafe extern "C" fn(Handle) -> i32;
type ShutdownFn = unsafe extern "C" fn(Handle, i32) -> i32;
type SetParamFn = unsafe extern "C" fn(Handle, i32, u64) -> i32;

pub struct WdApi {
    _lib: Library,
    open: OpenFn,
    recv: RecvFn,
    send: SendFn,
    close: CloseFn,
    shutdown: ShutdownFn,
    set_param: Option<SetParamFn>,
    pub path: PathBuf,
}

/// Folders searched for WinDivert.dll, in order.
pub fn search_dirs() -> Vec<PathBuf> {
    // Only look beside the executable, not in the launcher's working directory or AppData.
    let mut v = Vec::new();
    if let Some(d) = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())) {
        v.push(d.join("WinDivert"));
        v.push(d);
    }
    v
}

impl WdApi {
    pub fn load(dirs: &[PathBuf]) -> Result<WdApi, String> {
        let Some(dir) = dirs.iter().find(|d| d.join(DLL_NAME).is_file()) else {
            return Err(format!("{DLL_NAME} not found"));
        };
        if !dir.join(SYS_NAME).is_file() {
            return Err(format!("{SYS_NAME} missing next to {}", dir.join(DLL_NAME).display()));
        }
        let path = dir.join(DLL_NAME);
        unsafe {
            let lib = Library::new(&path).map_err(|e| format!("couldn't load {}: {e}", path.display()))?;
            let open = *lib.get::<OpenFn>(b"WinDivertOpen\0").map_err(|e| e.to_string())?;
            let recv = *lib.get::<RecvFn>(b"WinDivertRecv\0").map_err(|e| e.to_string())?;
            let send = *lib.get::<SendFn>(b"WinDivertSend\0").map_err(|e| e.to_string())?;
            let close = *lib.get::<CloseFn>(b"WinDivertClose\0").map_err(|e| e.to_string())?;
            let shutdown = *lib.get::<ShutdownFn>(b"WinDivertShutdown\0").map_err(|e| e.to_string())?;
            let set_param = lib.get::<SetParamFn>(b"WinDivertSetParam\0").ok().map(|f| *f);
            Ok(WdApi { _lib: lib, open, recv, send, close, shutdown, set_param, path })
        }
    }

    fn open_handle(&self, filter: &str, layer: i32, flags: u64) -> Result<Handle, String> {
        let h = unsafe { (self.open)(filter.as_ptr(), layer, 0, flags) };
        if h as isize == INVALID || h.is_null() {
            let code = std::io::Error::last_os_error();
            return Err(describe_open_error(code.raw_os_error().unwrap_or(0)));
        }
        Ok(h)
    }
}

/// Plain causes for WinDivertOpen errors (the list OpenNetLimit keeps for WinDivert 2.2).
fn describe_open_error(code: i32) -> String {
    match code {
        2 | 3 => format!("Windows couldn't find {SYS_NAME} (antivirus may have quarantined it)"),
        5 => "access denied (run as administrator)".into(),
        87 => "WinDivert rejected the settings".into(),
        433 => "the WinDivert driver is unloading while another program uses it; close that program or restart Windows".into(),
        577 => "Windows rejected the WinDivert driver's signature (Secure Boot or Memory Integrity)".into(),
        654 => "a different WinDivert version is already loaded; restart Windows".into(),
        1060 => "the WinDivert driver service couldn't be registered".into(),
        1275 => "security software or Memory Integrity blocked the WinDivert driver".into(),
        1753 => "the Base Filtering Engine service is stopped".into(),
        c => format!("WinDivert couldn't start (error {c})"),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FlowKey {
    proto: u8,
    local_port: u16,
    remote: IpAddr,
    remote_port: u16,
}

/// One limit (app + direction): its virtual clock and the packets it holds, each with the
/// time (seconds since start) it may go.
struct Bucket {
    clock: VirtualClock,
    queue: VecDeque<(f64, Vec<u8>, WdAddress)>,
}

struct Shared {
    api: Arc<WdApi>,
    flows: RwLock<HashMap<FlowKey, u32>>,
    ports: RwLock<HashMap<(u8, u16), u32>>,
    pid_app: RwLock<HashMap<u32, String>>,
    /// app key -> (limit in, limit out) in bytes per second
    limits: RwLock<HashMap<String, (Option<u32>, Option<u32>)>>,
    buckets: Mutex<HashMap<(String, bool), Bucket>>,
    running: AtomicBool,
    net: AtomicUsize,
    epoch: Instant,
    pub dropped: AtomicU64,
    pub delayed: AtomicU64,
}

impl Shared {
    fn now(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }
    fn send(&self, pkt: &[u8], addr: &WdAddress) {
        let h = self.net.load(Ordering::Acquire) as Handle;
        if h.is_null() {
            return;
        }
        unsafe {
            (self.api.send)(h, pkt.as_ptr() as *const c_void, pkt.len() as u32, std::ptr::null_mut(), addr);
        }
    }
}

/// (proto, src, sport, dst, dport) of an IP packet.
fn parse_packet(p: &[u8]) -> Option<(u8, IpAddr, u16, IpAddr, u16)> {
    if p.is_empty() {
        return None;
    }
    let (proto, src, dst, off) = match p[0] >> 4 {
        4 if p.len() >= 20 => {
            let ihl = ((p[0] & 0x0f) as usize) * 4;
            let frag = (((p[6] & 0x1f) as u16) << 8) | p[7] as u16;
            if frag != 0 || ihl < 20 {
                return None;
            }
            let s: [u8; 4] = p[12..16].try_into().ok()?;
            let d: [u8; 4] = p[16..20].try_into().ok()?;
            (p[9], IpAddr::V4(s.into()), IpAddr::V4(d.into()), ihl)
        }
        6 if p.len() >= 40 => {
            let s: [u8; 16] = p[8..24].try_into().ok()?;
            let d: [u8; 16] = p[24..40].try_into().ok()?;
            let (mut next, mut at) = (p[6], 40);
            loop {
                let size = match next {
                    0 | 43 | 60 => (*p.get(at + 1)? as usize + 1) * 8,
                    51 => (*p.get(at + 1)? as usize + 2) * 4,
                    44 if u16::from_be_bytes([*p.get(at + 2)?, *p.get(at + 3)?]) & 0xfff8 == 0 => 8,
                    44 => return None,
                    _ => break,
                };
                next = *p.get(at)?;
                at += size;
            }
            (next, IpAddr::V6(s.into()), IpAddr::V6(d.into()), at)
        }
        _ => return None,
    };
    if (proto != 6 && proto != 17) || p.len() < off + 4 {
        return None;
    }
    let sport = u16::from_be_bytes([p[off], p[off + 1]]);
    let dport = u16::from_be_bytes([p[off + 2], p[off + 3]]);
    Some((proto, src, sport, dst, dport))
}

fn unmap(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(ip),
        v4 => v4,
    }
}

pub struct Limiter {
    shared: Arc<Shared>,
    flow_handle: Handle,
    threads: Vec<JoinHandle<()>>,
}

unsafe impl Send for Limiter {}

impl Limiter {
    pub fn start(api: Arc<WdApi>) -> Result<Limiter, String> {
        let flow = api.open_handle("true\0", LAYER_FLOW, FLAG_SNIFF | FLAG_RECV_ONLY)?;
        let net = match api.open_handle(NET_FILTER, LAYER_NETWORK, 0) {
            Ok(h) => h,
            Err(e) => {
                unsafe { (api.close)(flow) };
                return Err(e);
            }
        };
        if let Some(set) = api.set_param {
            unsafe {
                set(net, PARAM_QUEUE_LENGTH, QUEUE_LENGTH_MAX);
                set(net, PARAM_QUEUE_SIZE, QUEUE_SIZE_MAX);
            }
        }
        let shared = Arc::new(Shared {
            api,
            flows: RwLock::default(),
            ports: RwLock::default(),
            pid_app: RwLock::default(),
            limits: RwLock::default(),
            buckets: Mutex::default(),
            running: AtomicBool::new(true),
            net: AtomicUsize::new(net as usize),
            epoch: Instant::now(),
            dropped: AtomicU64::new(0),
            delayed: AtomicU64::new(0),
        });
        let mut threads = Vec::new();
        let s = shared.clone();
        let flow_usize = flow as usize;
        threads.push(std::thread::spawn(move || flow_loop(s, flow_usize as Handle)));
        let s = shared.clone();
        threads.push(std::thread::spawn(move || net_loop(s)));
        let s = shared.clone();
        threads.push(std::thread::spawn(move || scheduler_loop(s)));
        Ok(Limiter { shared, flow_handle: flow, threads })
    }

    pub fn set_policy(&self, policy: &Policy) {
        let mut l = self.shared.limits.write().unwrap();
        l.clear();
        for a in &policy.apps {
            if a.limit_in.is_some() || a.limit_out.is_some() {
                l.insert(a.key.clone(), (a.limit_in, a.limit_out));
            }
        }
        drop(l);
        // Update rates; release queues of directions no longer limited.
        let limits = self.shared.limits.read().unwrap().clone();
        let freed = sync_buckets(&limits, &mut self.shared.buckets.lock().unwrap());
        for (_, pkt, addr) in freed {
            self.shared.send(&pkt, &addr);
        }
    }

    /// Feeds process names and the connection table (for flows opened before we started).
    pub fn update(&self, pid_app: HashMap<u32, String>, conns: &[ConnInfo]) {
        let live_pids: std::collections::HashSet<u32> = pid_app.keys().copied().collect();
        *self.shared.pid_app.write().unwrap() = pid_app;
        let mut ports = HashMap::new();
        let mut seeds = Vec::new();
        for c in conns {
            let proto = if c.proto == Proto::Tcp { 6 } else { 17 };
            ports.insert((proto, c.local.port()), c.pid);
            if let Some(r) = c.remote {
                seeds.push((FlowKey { proto, local_port: c.local.port(), remote: unmap(r.ip()), remote_port: r.port() }, c.pid));
            }
        }
        *self.shared.ports.write().unwrap() = ports;
        let mut f = self.shared.flows.write().unwrap();
        for (k, pid) in seeds {
            f.entry(k).or_insert(pid);
        }
        f.retain(|_, pid| live_pids.contains(pid));
    }

    pub fn stats(&self) -> (u64, u64) {
        (self.shared.delayed.load(Ordering::Relaxed), self.shared.dropped.load(Ordering::Relaxed))
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        let s = &self.shared;
        if !s.running.swap(false, Ordering::AcqRel) {
            return;
        }
        let net = s.net.load(Ordering::Acquire) as Handle;
        unsafe {
            (s.api.shutdown)(self.flow_handle, SHUTDOWN_BOTH);
            (s.api.shutdown)(net, SHUTDOWN_RECV);
        }
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
        // Let held packets go before closing.
        let queued: Vec<(f64, Vec<u8>, WdAddress)> =
            s.buckets.lock().unwrap().values_mut().flat_map(|b| b.queue.drain(..).collect::<Vec<_>>()).collect();
        for (_, pkt, addr) in queued {
            s.send(&pkt, &addr);
        }
        s.net.store(0, Ordering::Release);
        unsafe {
            (s.api.close)(self.flow_handle);
            (s.api.close)(net);
        }
    }
}

impl Drop for Limiter {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn sync_buckets(
    limits: &HashMap<String, (Option<u32>, Option<u32>)>,
    buckets: &mut HashMap<(String, bool), Bucket>,
) -> Vec<(f64, Vec<u8>, WdAddress)> {
    let mut freed = Vec::new();
    buckets.retain(|(key, out), bucket| {
        let lim = limits.get(key).and_then(|(i, o)| if *out { *o } else { *i });
        match lim {
            Some(rate) => {
                bucket.clock.set_rate(rate);
                true
            }
            None => {
                freed.extend(bucket.queue.drain(..));
                false
            }
        }
    });
    freed
}

fn flow_loop(s: Arc<Shared>, h: Handle) {
    let mut addr = WdAddress::zeroed();
    while s.running.load(Ordering::Acquire) {
        let mut len = 0u32;
        let ok = unsafe { (s.api.recv)(h, std::ptr::null_mut(), 0, &mut len, &mut addr) };
        if ok == 0 {
            if !s.running.load(Ordering::Acquire) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        // Flow data: EndpointId u64, ParentEndpointId u64, ProcessId u32 (16),
        // LocalAddr (20), RemoteAddr (36), LocalPort (52), RemotePort (54), Protocol (56)
        let pid = addr.u32_at(16);
        let key = FlowKey {
            proto: addr.data[56],
            local_port: addr.u16_at(52),
            remote: unmap(addr.flow_addr(36)),
            remote_port: addr.u16_at(54),
        };
        match addr.event() {
            EVENT_FLOW_ESTABLISHED => {
                s.flows.write().unwrap().insert(key, pid);
                s.ports.write().unwrap().insert((key.proto, key.local_port), pid);
            }
            EVENT_FLOW_DELETED => {
                s.flows.write().unwrap().remove(&key);
            }
            _ => {}
        }
    }
}

fn net_loop(s: Arc<Shared>) {
    let mut buf = vec![0u8; MAX_PACKET];
    let mut addr = WdAddress::zeroed();
    loop {
        let h = s.net.load(Ordering::Acquire) as Handle;
        if h.is_null() || !s.running.load(Ordering::Acquire) {
            break;
        }
        let mut len = 0u32;
        let ok = unsafe { (s.api.recv)(h, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut len, &mut addr) };
        if ok == 0 {
            if !s.running.load(Ordering::Acquire) {
                break;
            }
            continue;
        }
        let pkt = &buf[..len as usize];
        let outbound = addr.outbound();
        let app = parse_packet(pkt).and_then(|(proto, src, sport, dst, dport)| {
            let (lport, rip, rport) = if outbound { (sport, dst, dport) } else { (dport, src, sport) };
            let key = FlowKey { proto, local_port: lport, remote: unmap(rip), remote_port: rport };
            let pid = s.flows.read().unwrap().get(&key).copied().or_else(|| s.ports.read().unwrap().get(&(proto, lport)).copied())?;
            s.pid_app.read().unwrap().get(&pid).cloned()
        });
        let limit = app.as_ref().and_then(|a| {
            s.limits.read().unwrap().get(a).and_then(|(i, o)| if outbound { *o } else { *i })
        });
        let (Some(app), Some(rate)) = (app, limit) else {
            s.send(pkt, &addr);
            continue;
        };
        let now = s.now();
        let mut buckets = s.buckets.lock().unwrap();
        let b = buckets
            .entry((app, outbound))
            .or_insert_with(|| Bucket { clock: VirtualClock::new(rate), queue: VecDeque::new() });
        // Over the backlog or the queue cap: drop without charging the limit.
        let delay = if b.queue.len() < MAX_QUEUED_PACKETS { b.clock.schedule(pkt.len(), now) } else { None };
        let delay = match delay {
            Some(d) => d,
            None => {
                s.dropped.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        };
        if delay == 0.0 && b.queue.is_empty() {
            drop(buckets);
            s.send(pkt, &addr);
        } else {
            // Keep order: a packet never leaves before the ones held ahead of it.
            let due = b.queue.back().map_or(now + delay, |(t, _, _)| t.max(now + delay));
            b.queue.push_back((due, pkt.to_vec(), addr));
            s.delayed.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn scheduler_loop(s: Arc<Shared>) {
    while s.running.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(1));
        let now = s.now();
        let mut ready = Vec::new();
        {
            let mut buckets = s.buckets.lock().unwrap();
            for b in buckets.values_mut() {
                while b.queue.front().is_some_and(|(due, _, _)| *due <= now) {
                    let (_, pkt, addr) = b.queue.pop_front().unwrap();
                    ready.push((pkt, addr));
                }
            }
        }
        for (pkt, addr) in ready {
            s.send(&pkt, &addr);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_layout_matches_windivert() {
        assert_eq!(std::mem::size_of::<WdAddress>(), 80);
    }

    #[test]
    fn parses_ipv4_tcp() {
        let mut p = vec![0u8; 40];
        p[0] = 0x45;
        p[9] = 6;
        p[12..16].copy_from_slice(&[192, 168, 1, 10]);
        p[16..20].copy_from_slice(&[93, 184, 216, 34]);
        p[20..22].copy_from_slice(&50000u16.to_be_bytes());
        p[22..24].copy_from_slice(&443u16.to_be_bytes());
        let (proto, src, sport, dst, dport) = parse_packet(&p).unwrap();
        assert_eq!((proto, sport, dport), (6, 50000, 443));
        assert_eq!(src, "192.168.1.10".parse::<IpAddr>().unwrap());
        assert_eq!(dst, "93.184.216.34".parse::<IpAddr>().unwrap());
    }

    #[test]
    fn parses_ipv6_options_and_first_fragment() {
        let mut p = vec![0; 40];
        p[0] = 0x60; p[6] = 60;
        p.extend([44, 0, 0, 0, 0, 0, 0, 0, 17, 0, 0, 1, 0, 0, 0, 0, 0, 53, 1, 187]);
        assert_eq!(parse_packet(&p).map(|(p, _, s, _, d)| (p, s, d)), Some((17, 53, 443)));
        assert!(parse_packet(&p[..50]).is_none());
        p[51] = 8;
        assert!(parse_packet(&p).is_none());
    }

    #[test]
    fn flow_addresses_decode() {
        let mut a = WdAddress::zeroed();
        // IPv4-mapped: word 0 holds the address in host order
        a.data[20..24].copy_from_slice(&u32::from(Ipv4Addr::new(10, 0, 0, 5)).to_ne_bytes());
        a.data[24..28].copy_from_slice(&0xffffu32.to_ne_bytes());
        assert_eq!(a.flow_addr(20), IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5)));
        a.bits |= 1 << 20; // IPv6
        let v6: Ipv6Addr = "2001:db8::1".parse().unwrap();
        let o = v6.octets();
        for i in 0..4 {
            let w = u32::from_be_bytes(o[i * 4..i * 4 + 4].try_into().unwrap());
            a.data[20 + (3 - i) * 4..24 + (3 - i) * 4].copy_from_slice(&w.to_ne_bytes());
        }
        assert_eq!(a.flow_addr(20), IpAddr::V6(v6));
    }

    #[test]
    fn sync_buckets_updates_rates_and_drains_removed_limits() {
        let mut buckets = HashMap::new();
        let mut keep_q = VecDeque::new();
        keep_q.push_back((1.0, vec![1, 2], WdAddress::zeroed()));
        buckets.insert(
            ("app1".to_string(), false),
            Bucket { clock: VirtualClock::new(1000), queue: keep_q },
        );
        let mut drop_q = VecDeque::new();
        drop_q.push_back((2.0, vec![3, 4], WdAddress::zeroed()));
        drop_q.push_back((3.0, vec![5], WdAddress::zeroed()));
        buckets.insert(
            ("app1".to_string(), true),
            Bucket { clock: VirtualClock::new(2000), queue: drop_q },
        );

        let mut limits = HashMap::new();
        limits.insert("app1".to_string(), (Some(5000), None));

        let freed = sync_buckets(&limits, &mut buckets);
        assert_eq!(freed.len(), 2);
        assert_eq!(freed[0].1, vec![3, 4]);
        assert_eq!(freed[1].1, vec![5]);
        assert!(!buckets.contains_key(&("app1".to_string(), true)));
        let kept = buckets.get(&("app1".to_string(), false)).unwrap();
        assert_eq!(kept.clock.rate(), 5000.0);
        assert_eq!(kept.queue.len(), 1);
    }
}
