//! Connection tables (TCP/UDP, IPv4/IPv6) with owning process ids. Works without admin.

use netcore::{ConnInfo, Proto};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, MIB_UDP6ROW_OWNER_PID,
    MIB_UDPROW_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};

const NO_ERROR: u32 = 0;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;

fn port(p: u32) -> u16 {
    u16::from_be((p & 0xffff) as u16)
}

fn v4(a: u32) -> IpAddr {
    IpAddr::V4(Ipv4Addr::from(u32::from_be(a)))
}

pub fn tcp_state(s: u32) -> &'static str {
    match s {
        1 => "Closed",
        2 => "Listening",
        3 => "SYN sent",
        4 => "SYN received",
        5 => "Established",
        6 => "FIN wait 1",
        7 => "FIN wait 2",
        8 => "Close wait",
        9 => "Closing",
        10 => "Last ACK",
        11 => "Time wait",
        12 => "Delete TCB",
        _ => "Unknown",
    }
}

/// Calls a GetExtended*Table function, growing the buffer until it fits.
fn read_table(f: impl Fn(*mut core::ffi::c_void, *mut u32) -> u32) -> Option<Vec<u8>> {
    let mut size: u32 = 64 * 1024;
    for _ in 0..5 {
        // u64 storage keeps the rows aligned.
        let mut buf = vec![0u64; (size as usize + 7) / 8];
        let r = f(buf.as_mut_ptr() as *mut _, &mut size);
        if r == NO_ERROR {
            let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, size as usize) }.to_vec();
            return Some(bytes);
        }
        if r != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
        size += 4096;
    }
    None
}

/// Rows following a u32 count. Each row type is 4-byte aligned, so the rows start at 4.
fn rows<T: Copy>(bytes: &[u8]) -> Vec<T> {
    if bytes.len() < 4 {
        return Vec::new();
    }
    let n = u32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    let sz = std::mem::size_of::<T>();
    (0..n)
        .filter_map(|i| {
            let off = 4 + i * sz;
            (off + sz <= bytes.len()).then(|| unsafe { std::ptr::read_unaligned(bytes.as_ptr().add(off) as *const T) })
        })
        .collect()
}

pub fn connections() -> Vec<ConnInfo> {
    let mut out = Vec::new();
    unsafe {
        if let Some(b) = read_table(|p, s| GetExtendedTcpTable(Some(p), s, false, AF_INET.0 as u32, TCP_TABLE_OWNER_PID_ALL, 0)) {
            for r in rows::<MIB_TCPROW_OWNER_PID>(&b) {
                let listening = r.dwState == 2;
                out.push(ConnInfo {
                    pid: r.dwOwningPid,
                    proto: Proto::Tcp,
                    local: SocketAddr::new(v4(r.dwLocalAddr), port(r.dwLocalPort)),
                    remote: (!listening).then(|| SocketAddr::new(v4(r.dwRemoteAddr), port(r.dwRemotePort))),
                    state: tcp_state(r.dwState).to_string(),
                });
            }
        }
        if let Some(b) = read_table(|p, s| GetExtendedTcpTable(Some(p), s, false, AF_INET6.0 as u32, TCP_TABLE_OWNER_PID_ALL, 0)) {
            for r in rows::<MIB_TCP6ROW_OWNER_PID>(&b) {
                let listening = r.dwState == 2;
                out.push(ConnInfo {
                    pid: r.dwOwningPid,
                    proto: Proto::Tcp,
                    local: SocketAddr::new(IpAddr::V6(Ipv6Addr::from(r.ucLocalAddr)), port(r.dwLocalPort)),
                    remote: (!listening)
                        .then(|| SocketAddr::new(IpAddr::V6(Ipv6Addr::from(r.ucRemoteAddr)), port(r.dwRemotePort))),
                    state: tcp_state(r.dwState).to_string(),
                });
            }
        }
        if let Some(b) = read_table(|p, s| GetExtendedUdpTable(Some(p), s, false, AF_INET.0 as u32, UDP_TABLE_OWNER_PID, 0)) {
            for r in rows::<MIB_UDPROW_OWNER_PID>(&b) {
                out.push(ConnInfo {
                    pid: r.dwOwningPid,
                    proto: Proto::Udp,
                    local: SocketAddr::new(v4(r.dwLocalAddr), port(r.dwLocalPort)),
                    remote: None,
                    state: String::new(),
                });
            }
        }
        if let Some(b) = read_table(|p, s| GetExtendedUdpTable(Some(p), s, false, AF_INET6.0 as u32, UDP_TABLE_OWNER_PID, 0)) {
            for r in rows::<MIB_UDP6ROW_OWNER_PID>(&b) {
                out.push(ConnInfo {
                    pid: r.dwOwningPid,
                    proto: Proto::Udp,
                    local: SocketAddr::new(IpAddr::V6(Ipv6Addr::from(r.ucLocalAddr)), port(r.dwLocalPort)),
                    remote: None,
                    state: String::new(),
                });
            }
        }
    }
    out
}
