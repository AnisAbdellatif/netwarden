//! ICMP echo request/reply processing and relay for Android VPN.

use std::net::{IpAddr, Ipv6Addr};

/// Checks if an ICMP message is an echo request (ping).
///
/// IPv4: Type 8, Code 0, len >= 8.
/// IPv6: Type 128, Code 0, len >= 8.
pub fn is_echo_request(v6: bool, msg: &[u8]) -> bool {
    if msg.len() < 8 {
        return false;
    }
    if v6 {
        msg[0] == 128 && msg[1] == 0
    } else {
        msg[0] == 8 && msg[1] == 0
    }
}

/// Computes the RFC 1071 one's-complement internet checksum.
pub fn checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let (chunks, remainder) = data.as_chunks::<2>();
    for chunk in chunks {
        sum += u16::from_be_bytes(*chunk) as u32;
    }
    if let Some(&last) = remainder.first() {
        sum += (last as u32) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// Computes the ICMPv6 checksum with IPv6 pseudo-header (RFC 4443 Section 2.3 / RFC 8200 Section 8.1).
///
/// Pseudo-header fields:
/// - Source address (16 bytes)
/// - Destination address (16 bytes)
/// - Upper-layer packet length (u32, big-endian)
/// - 3 zero bytes + Next Header 58 (4 bytes: 0x00, 0x00, 0x00, 0x3a)
pub fn icmpv6_checksum(src: Ipv6Addr, dst: Ipv6Addr, msg: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let src_octets = src.octets();
    let (src_chunks, _) = src_octets.as_chunks::<2>();
    for chunk in src_chunks {
        sum += u16::from_be_bytes(*chunk) as u32;
    }
    let dst_octets = dst.octets();
    let (dst_chunks, _) = dst_octets.as_chunks::<2>();
    for chunk in dst_chunks {
        sum += u16::from_be_bytes(*chunk) as u32;
    }
    let len = msg.len() as u32;
    sum += len >> 16;
    sum += len & 0xffff;
    sum += 58;

    let (msg_chunks, remainder) = msg.as_chunks::<2>();
    for chunk in msg_chunks {
        sum += u16::from_be_bytes(*chunk) as u32;
    }
    if let Some(&last) = remainder.first() {
        sum += (last as u32) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// Takes the reply returned by the kernel datagram socket (type 0 for v4 / type 129 for v6),
/// restores the original identifier from `request` (bytes 4..6), zeroes and recomputes the checksum.
///
/// For IPv4: checksum over the message.
/// For IPv6: icmpv6_checksum with src = original destination, dst = original source (the reply's direction).
///
/// Returns None if kernel_reply is not an echo reply or too short.
pub fn make_reply(
    v6: bool,
    request: &[u8],
    kernel_reply: &[u8],
    src: IpAddr,
    dst: IpAddr,
) -> Option<Vec<u8>> {
    if request.len() < 8 || kernel_reply.len() < 8 {
        return None;
    }

    if v6 {
        if kernel_reply[0] != 129 || kernel_reply[1] != 0 {
            return None;
        }
        let (IpAddr::V6(src_v6), IpAddr::V6(dst_v6)) = (src, dst) else {
            return None;
        };
        let mut reply = kernel_reply.to_vec();
        reply[4..6].copy_from_slice(&request[4..6]);
        reply[2..4].fill(0);
        let csum = icmpv6_checksum(dst_v6, src_v6, &reply);
        reply[2..4].copy_from_slice(&csum.to_be_bytes());
        Some(reply)
    } else {
        if kernel_reply[0] != 0 || kernel_reply[1] != 0 {
            return None;
        }
        let mut reply = kernel_reply.to_vec();
        reply[4..6].copy_from_slice(&request[4..6]);
        reply[2..4].fill(0);
        let csum = checksum(&reply);
        reply[2..4].copy_from_slice(&csum.to_be_bytes());
        Some(reply)
    }
}

#[cfg(target_os = "android")]
pub async fn relay(
    u: ipstack::IpStackUnknownTransport,
    shared: &'static super::state::Shared,
    shim: std::sync::Arc<dyn super::AndroidShim>,
    mut shutdown_rx: tokio::sync::watch::Receiver<bool>,
) {
    // An echo's owner is unknown (getConnectionOwnerUid covers TCP/UDP only): while any app is
    // blocked, relay no pings, or a blocked app could still ping or tunnel over ICMP.
    if *shutdown_rx.borrow() || shared.policy_features().0 {
        return;
    }

    let src = u.src_addr();
    let dst = u.dst_addr();
    let v6 = dst.is_ipv6();
    let req_payload = u.payload();

    super::vpn::resolve_app(0, shared, &*shim);

    let (domain, proto, sock_addr) = if v6 {
        (
            socket2::Domain::IPV6,
            socket2::Protocol::ICMPV6,
            std::net::SocketAddr::new(dst, 0),
        )
    } else {
        (
            socket2::Domain::IPV4,
            socket2::Protocol::ICMPV4,
            std::net::SocketAddr::new(dst, 0),
        )
    };

    let sock = match socket2::Socket::new(domain, socket2::Type::DGRAM, Some(proto)) {
        Ok(s) => s,
        Err(e) => {
            log::debug!("ICMP socket creation failed for {dst}: {e}");
            return;
        }
    };

    if let Err(e) = sock.set_nonblocking(true) {
        log::debug!("ICMP set_nonblocking failed for {dst}: {e}");
        return;
    }

    let sock_addr: socket2::SockAddr = sock_addr.into();
    if let Err(e) = sock.connect(&sock_addr) {
        log::debug!("ICMP connect failed for {dst}: {e}");
        return;
    }

    let std_sock: std::net::UdpSocket = sock.into();
    let tokio_sock = match tokio::net::UdpSocket::from_std(std_sock) {
        Ok(s) => s,
        Err(e) => {
            log::debug!("ICMP tokio socket conversion failed for {dst}: {e}");
            return;
        }
    };

    if let Err(e) = tokio_sock.send(req_payload).await {
        log::debug!("ICMP send failed for {dst}: {e}");
        return;
    }

    shared.add_bytes(0, false, req_payload.len() as u64, dst);

    let mut buf = [0u8; 2048];
    tokio::select! {
        res = shutdown_rx.changed() => {
            let _ = res;
        }
        res = tokio::time::timeout(std::time::Duration::from_secs(5), tokio_sock.recv(&mut buf)) => {
            match res {
                Ok(Ok(n)) => {
                    let kernel_reply = &buf[..n];
                    if let Some(reply) = make_reply(v6, req_payload, kernel_reply, src, dst) {
                        shared.add_bytes(0, true, reply.len() as u64, dst);
                        if let Err(e) = u.send(reply) {
                            log::debug!("ICMP send reply to TUN failed for {dst}: {e}");
                        }
                    }
                }
                Ok(Err(e)) => {
                    log::debug!("ICMP recv failed for {dst}: {e}");
                }
                Err(_) => {
                    log::debug!("ICMP timeout for {dst}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_checksum_known_packet() {
        // Known ICMP echo request with zero checksum field
        let mut pkt = vec![0x08, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x61, 0x62];
        let csum = checksum(&pkt);
        assert_eq!(csum, 0x969b);
        pkt[2..4].copy_from_slice(&csum.to_be_bytes());
        assert_eq!(checksum(&pkt), 0);

        // Odd length packet
        let mut odd_pkt = vec![0x08, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x61];
        let csum_odd = checksum(&odd_pkt);
        assert_eq!(csum_odd, 0x96fd);
        odd_pkt[2..4].copy_from_slice(&csum_odd.to_be_bytes());
        assert_eq!(checksum(&odd_pkt), 0);
    }

    #[test]
    fn test_v4_reply_id_restore_and_checksum() {
        let req = vec![8, 0, 0, 0, 0x12, 0x34, 0x00, 0x05, 1, 2, 3, 4];
        let kernel_reply = vec![0, 0, 0x99, 0x99, 0x56, 0x78, 0x00, 0x05, 1, 2, 3, 4];
        let src: IpAddr = "192.168.1.50".parse().unwrap();
        let dst: IpAddr = "8.8.8.8".parse().unwrap();

        let reply = make_reply(false, &req, &kernel_reply, src, dst).expect("valid reply");
        assert_eq!(reply[0], 0);
        assert_eq!(reply[1], 0);
        assert_eq!(&reply[4..6], &[0x12, 0x34]);
        assert_eq!(checksum(&reply), 0);
    }

    #[test]
    fn test_v6_checksum_verifies_with_pseudo_header() {
        let src: Ipv6Addr = "2001:db8::1".parse().unwrap();
        let dst: Ipv6Addr = "2001:db8::2".parse().unwrap();

        let req = vec![128, 0, 0, 0, 0xab, 0xcd, 0x00, 0x01, 10, 20, 30, 40];
        let kernel_reply = vec![129, 0, 0, 0, 0x55, 0x66, 0x00, 0x01, 10, 20, 30, 40];

        let reply = make_reply(true, &req, &kernel_reply, IpAddr::V6(src), IpAddr::V6(dst))
            .expect("valid reply");
        assert_eq!(reply[0], 129);
        assert_eq!(reply[1], 0);
        assert_eq!(&reply[4..6], &[0xab, 0xcd]);
        // Verified with pseudo-header in reply direction: src = original dst, dst = original src
        assert_eq!(icmpv6_checksum(dst, src, &reply), 0);
    }

    #[test]
    fn test_non_echo_rejected() {
        // v4 requests
        assert!(!is_echo_request(false, &[0, 0, 0, 0, 0, 0, 0, 0])); // type 0 is reply
        assert!(!is_echo_request(false, &[8, 1, 0, 0, 0, 0, 0, 0])); // code 1
        assert!(!is_echo_request(false, &[8, 0, 0, 0, 0, 0, 0])); // len 7 < 8
        assert!(is_echo_request(false, &[8, 0, 0, 0, 0, 0, 0, 0])); // valid

        // v6 requests
        assert!(!is_echo_request(true, &[129, 0, 0, 0, 0, 0, 0, 0])); // type 129 is reply
        assert!(!is_echo_request(true, &[128, 1, 0, 0, 0, 0, 0, 0])); // code 1
        assert!(!is_echo_request(true, &[128, 0, 0, 0, 0, 0, 0])); // len 7 < 8
        assert!(is_echo_request(true, &[128, 0, 0, 0, 0, 0, 0, 0])); // valid

        let req = vec![8, 0, 0, 0, 0x12, 0x34, 0x00, 0x05, 1, 2, 3, 4];
        let src: IpAddr = "10.0.0.1".parse().unwrap();
        let dst: IpAddr = "10.0.0.2".parse().unwrap();

        // Non-echo replies rejected
        assert!(make_reply(false, &req, &[8, 0, 0, 0, 0, 0, 0, 0], src, dst).is_none());
        assert!(make_reply(false, &req, &[0, 1, 0, 0, 0, 0, 0, 0], src, dst).is_none());
        assert!(make_reply(false, &req, &[0, 0, 0, 0], src, dst).is_none());

        let req_v6 = vec![128, 0, 0, 0, 0x12, 0x34, 0x00, 0x05, 1, 2, 3, 4];
        let src_v6: IpAddr = "::1".parse().unwrap();
        let dst_v6: IpAddr = "::2".parse().unwrap();
        assert!(make_reply(true, &req_v6, &[128, 0, 0, 0, 0, 0, 0, 0], src_v6, dst_v6).is_none());
        assert!(make_reply(true, &req_v6, &[129, 1, 0, 0, 0, 0, 0, 0], src_v6, dst_v6).is_none());
        assert!(make_reply(true, &req_v6, &[129, 0, 0, 0], src_v6, dst_v6).is_none());
    }
}
