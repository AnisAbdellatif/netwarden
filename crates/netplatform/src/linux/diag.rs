//! Sockets from the kernel's sock_diag interface (what `ss` uses): addresses, state, inode and,
//! for TCP, byte counters (tcp_info). Any user may list every socket; the owning process comes
//! from /proc/<pid>/fd, readable for all processes only as root.

use super::nl;
use netcore::Proto;
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

#[derive(Clone, Debug, PartialEq)]
pub struct Sock {
    pub proto: Proto,
    pub local: SocketAddr,
    /// None for listening TCP and unconnected UDP sockets.
    pub remote: Option<SocketAddr>,
    pub state: u8,
    /// 0 for sockets no process holds any more (TIME_WAIT, orphaned).
    pub inode: u32,
    /// TCP bytes (received, acked) over the socket's life; UDP has no counters.
    pub bytes: (u64, u64),
}

const SOCK_DIAG_BY_FAMILY: u16 = 20;
const INET_DIAG_INFO: u16 = 2;
const TCP_LISTEN: u8 = 10;

pub fn open() -> io::Result<nl::Socket> {
    nl::Socket::open(libc::NETLINK_SOCK_DIAG)
}

/// All TCP and UDP sockets, IPv4 and IPv6.
pub fn sockets(sock: &nl::Socket) -> io::Result<Vec<Sock>> {
    let mut out = sockets_of(sock, Proto::Tcp)?;
    // UDP diag can be missing from the kernel; TCP still works then.
    out.extend(sockets_of(sock, Proto::Udp).unwrap_or_default());
    Ok(out)
}

pub fn sockets_of(sock: &nl::Socket, proto: Proto) -> io::Result<Vec<Sock>> {
    let mut out = Vec::new();
    for family in [libc::AF_INET, libc::AF_INET6] {
        let (ipproto, ext) = match proto {
            Proto::Tcp => (libc::IPPROTO_TCP, 1u8 << (INET_DIAG_INFO - 1)),
            Proto::Udp => (libc::IPPROTO_UDP, 0),
        };
        // inet_diag_req_v2: family, protocol, extensions, pad, states (all), sockid (any).
        let mut req = vec![family as u8, ipproto as u8, ext, 0];
        req.extend(u32::MAX.to_ne_bytes());
        req.extend([0u8; 48]);
        let msg = nl::message(SOCK_DIAG_BY_FAMILY, libc::NLM_F_DUMP as u16, &req);
        sock.request(&msg, |p| out.extend(parse(proto, p)))?;
    }
    Ok(out)
}

/// One inet_diag_msg.
fn parse(proto: Proto, m: &[u8]) -> Option<Sock> {
    if m.len() < 72 {
        return None;
    }
    let addr = |at: usize, port: usize| {
        let p = u16::from_be_bytes([m[port], m[port + 1]]);
        let ip = if m[0] as i32 == libc::AF_INET {
            IpAddr::V4(Ipv4Addr::from(<[u8; 4]>::try_from(&m[at..at + 4]).unwrap()))
        } else {
            // Dual-stack sockets carry IPv4 peers as ::ffff:a.b.c.d; packets show plain IPv4.
            IpAddr::V6(Ipv6Addr::from(<[u8; 16]>::try_from(&m[at..at + 16]).unwrap())).to_canonical()
        };
        SocketAddr::new(ip, p)
    };
    let remote = addr(24, 6);
    let mut bytes = (0, 0);
    for (ty, a) in nl::attrs(&m[72..]) {
        // struct tcp_info: tcpi_bytes_acked at 120, tcpi_bytes_received at 128.
        if ty == INET_DIAG_INFO && a.len() >= 136 {
            let u = |at: usize| u64::from_ne_bytes(a[at..at + 8].try_into().unwrap());
            bytes = (u(128), u(120));
        }
    }
    Some(Sock {
        proto,
        local: addr(8, 4),
        remote: (!remote.ip().is_unspecified() || remote.port() != 0).then_some(remote),
        state: m[1],
        inode: u32::from_ne_bytes(m[68..72].try_into().unwrap()),
        bytes,
    })
}

/// The socket a packet belongs to: the connected socket with exactly these addresses, else
/// the listening (TCP) or unconnected (UDP) socket on the local port.
pub fn find<'a>(socks: &'a [Sock], proto: Proto, local: SocketAddr, remote: SocketAddr) -> Option<&'a Sock> {
    let live = || socks.iter().filter(move |s| s.proto == proto && s.inode != 0);
    live().find(|s| s.local == local && s.remote == Some(remote)).or_else(|| {
        live().find(|s| {
            s.remote.is_none()
                && (proto == Proto::Udp || s.state == TCP_LISTEN)
                && s.local.port() == local.port()
                && (s.local.ip() == local.ip() || s.local.ip().is_unspecified())
        })
    })
}

/// Socket inode -> pid, for every process we may inspect.
pub fn owners() -> HashMap<u32, u32> {
    let pids = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    owners_in(pids.filter_map(|e| e.file_name().to_str()?.parse().ok()))
}

/// Socket inode -> pid, for these processes.
pub fn owners_in(pids: impl IntoIterator<Item = u32>) -> HashMap<u32, u32> {
    let mut map = HashMap::new();
    for pid in pids {
        let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) else { continue };
        for fd in fds.flatten() {
            let Ok(link) = std::fs::read_link(fd.path()) else { continue };
            let inode = link.to_str().and_then(|s| s.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok());
            if let Some(inode) = inode {
                map.entry(inode).or_insert(pid);
            }
        }
    }
    map
}

/// Full executable path; None for kernel threads and processes we may not inspect.
pub fn exe(pid: u32) -> Option<String> {
    let p = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    Some(p.to_string_lossy().trim_end_matches(" (deleted)").to_string())
}

/// Process name (up to 15 characters).
pub fn comm(pid: u32) -> Option<String> {
    Some(std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?.trim_end().to_string())
}

pub fn tcp_state(s: u8) -> &'static str {
    match s {
        1 => "Established",
        2 => "SYN sent",
        3 => "SYN received",
        4 => "FIN wait 1",
        5 => "FIN wait 2",
        6 => "Time wait",
        7 => "Closed",
        8 => "Close wait",
        9 => "Last ACK",
        10 => "Listening",
        11 => "Closing",
        _ => "Unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};

    #[test]
    fn sees_own_connection_with_bytes_and_owner() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        client.write_all(&[1u8; 5000]).unwrap();
        let mut buf = [0u8; 5000];
        server.read_exact(&mut buf).unwrap();
        let (l, r) = (client.local_addr().unwrap(), client.peer_addr().unwrap());
        let socks = sockets(&open().unwrap()).unwrap();
        let s = find(&socks, Proto::Tcp, l, r).expect("client socket");
        assert_eq!((s.state, s.remote), (1, Some(r)));
        assert!(s.bytes.1 >= 5000, "acked {:?}", s.bytes);
        assert_eq!(owners().get(&s.inode), Some(&std::process::id()));
        // A packet to the listener's port from an unknown peer finds the listener.
        let other = "127.0.0.1:9".parse().unwrap();
        assert_eq!(find(&socks, Proto::Tcp, r, other).map(|s| s.state), Some(TCP_LISTEN));
        assert!(exe(std::process::id()).is_some());
    }
}
