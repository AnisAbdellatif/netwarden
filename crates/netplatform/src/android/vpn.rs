//! Android VPN relay using tun, ipstack and tokio.

use super::AndroidShim;
use super::{dns, sni, state::Shared};
use netcore::Proto;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::Ordering;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::{watch, Notify};

const TUN_MTU: u16 = 1500;

static START_INSTANT: LazyLock<Instant> = LazyLock::new(Instant::now);
static POLICY_VERSION: LazyLock<watch::Sender<u64>> = LazyLock::new(|| watch::channel(0).0);

pub(super) fn policy_changed() {
    POLICY_VERSION.send_modify(|v| *v = v.wrapping_add(1));
}

fn now_secs() -> f64 {
    START_INSTANT.elapsed().as_secs_f64()
}

pub struct Handle {
    fd: i32,
    shutdown_tx: Option<watch::Sender<bool>>,
    runtime: Option<tokio::runtime::Runtime>,
    shared: &'static Shared,
}

impl Handle {
    pub fn stop(&mut self) {
        if self.runtime.is_none() && self.shutdown_tx.is_none() {
            return;
        }
        self.shared.set_running(false);
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(true);
        }
        if let Some(rt) = self.runtime.take() {
            std::thread::spawn(move || {
                rt.shutdown_timeout(Duration::from_millis(500));
            })
            .join()
            .ok();
        }
        log::info!("Android VPN relay stopped (fd {})", self.fd);
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(super) fn resolve_app(uid: u32, shared: &'static Shared, shim: &dyn AndroidShim) {
    if !shared.knows(uid) {
        let (pkg, label) = if uid == 0 {
            ("system".to_string(), "System".to_string())
        } else {
            match shim.app_for_uid(uid) {
                Some((p, l)) => (p, l),
                None => (format!("uid:{uid}"), format!("uid {uid}")),
            }
        };
        shared.remember_app(uid, pkg, label);
    }
}

pub fn start(
    fd: i32,
    shared: &'static Shared,
    shim: Arc<dyn AndroidShim>,
) -> Result<Handle, String> {
    log::info!("Android VPN relay starting on fd {fd}");
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }

    let rt = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            log::warn!("failed to build tokio runtime: {e}");
            unsafe { libc::close(fd) };
            return Err(format!("failed to build tokio runtime: {e}"));
        }
    };
    // The async tun device and ipstack register with / spawn on the current runtime.
    let _guard = rt.enter();

    let mut tun_cfg = tun::Configuration::default();
    tun_cfg.raw_fd(fd);
    let device = match tun::create_as_async(&tun_cfg) {
        Ok(d) => d,
        Err(e) => {
            log::warn!("failed to create tun async device: {e}");
            unsafe { libc::close(fd) };
            return Err(format!("failed to create tun async device: {e}"));
        }
    };

    let mut ipstack_cfg = ipstack::IpStackConfig::default();
    if let Err(e) = ipstack_cfg.mtu(TUN_MTU) {
        log::warn!("failed to configure ipstack mtu: {e}");
        return Err(format!("failed to configure ipstack mtu: {e}"));
    }
    let mut ip_stack = ipstack::IpStack::new(ipstack_cfg, device);

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    shared.set_running(true);

    let accept_shutdown = shutdown_rx.clone();
    let accept_shim = Arc::clone(&shim);
    let icmp_limit = Arc::new(tokio::sync::Semaphore::new(64));

    rt.spawn(async move {
        let mut shutdown_rx = accept_shutdown;
        let shim = accept_shim;
        loop {
            tokio::select! {
                res = shutdown_rx.changed() => {
                    if res.is_err() || *shutdown_rx.borrow() {
                        break;
                    }
                }
                stream_res = ip_stack.accept() => {
                    match stream_res {
                        Ok(ipstack::IpStackStream::Tcp(tcp)) => {
                            let shutdown_rx = shutdown_rx.clone();
                            let shim = Arc::clone(&shim);
                            tokio::spawn(async move {
                                handle_tcp(tcp, shared, shim, shutdown_rx).await;
                            });
                        }
                        Ok(ipstack::IpStackStream::Udp(udp)) => {
                            let shutdown_rx = shutdown_rx.clone();
                            let shim = Arc::clone(&shim);
                            tokio::spawn(async move {
                                handle_udp(udp, shared, shim, shutdown_rx).await;
                            });
                        }
                        Ok(ipstack::IpStackStream::UnknownTransport(u)) => {
                            let proto = u.ip_protocol().0;
                            let v6 = u.dst_addr().is_ipv6();
                            let is_icmp = (v6 && u.src_addr().is_ipv6() && proto == 58)
                                || (!v6 && !u.src_addr().is_ipv6() && proto == 1);
                            if is_icmp && super::icmp::is_echo_request(v6, u.payload()) {
                                if let Ok(permit) = icmp_limit.clone().try_acquire_owned() {
                                    let shutdown_rx = shutdown_rx.clone();
                                    let shim = Arc::clone(&shim);
                                    tokio::spawn(async move {
                                        let _permit = permit;
                                        super::icmp::relay(u, shared, shim, shutdown_rx).await;
                                    });
                                }
                            }
                        }
                        Ok(_) => {}
                        Err(e) => {
                            if *shutdown_rx.borrow() {
                                break;
                            }
                            log::warn!("ipstack accept error: {e}");
                        }
                    }
                }
            }
        }
    });

    Ok(Handle {
        fd,
        shutdown_tx: Some(shutdown_tx),
        runtime: Some(rt),
        shared,
    })
}

async fn handle_tcp(
    mut client: ipstack::IpStackTcpStream,
    shared: &'static Shared,
    shim: Arc<dyn AndroidShim>,
    shutdown_rx: watch::Receiver<bool>,
) {
    let src = client.local_addr();
    let dst = client.peer_addr();
    let owner = shim.owner_uid(6, src, dst);
    let uid = if owner < 0 { 0 } else { owner as u32 };

    resolve_app(uid, shared, &*shim);
    if shared.is_denied(uid) {
        return;
    }

    if virtual_dns(dst.ip()) && dst.port() == 853 {
        close_tcp(&mut client).await;
        return;
    }
    if dst.port() == 53 {
        relay_dns_tcp(client, shared, uid, dst).await;
        return;
    }
    let mut prefix = Vec::new();
    let mut host = None;
    if dst.port() == 443 {
        let _ = tokio::time::timeout(
            Duration::from_secs(2),
            read_tls_prefix(&mut client, &mut prefix),
        )
        .await;
        host = sni::parse_sni(&prefix);
        if let Some(name) = &host {
            shared.record_host(uid, name);
            if shared.domain_blocked(Some(&shared.app_key_for_uid(uid)), name) {
                close_tcp(&mut client).await;
                return;
            }
        }
        if shared.is_denied(uid) {
            return;
        }
    }

    let remote = match tokio::time::timeout(Duration::from_secs(10), TcpStream::connect(dst)).await
    {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => {
            log::debug!("TCP connect to {dst} failed: {e}");
            return;
        }
        Err(_) => {
            log::debug!("TCP connect to {dst} timed out");
            return;
        }
    };

    let host = host.or_else(|| shared.host_for_flow(src, dst));
    let flow_id = shared.open_named_flow(uid, Proto::Tcp, src, dst, host);

    let (client_read, mut client_write) = tokio::io::split(client);
    let mut client_read = std::io::Cursor::new(prefix).chain(client_read);
    let (mut remote_read, mut remote_write) = remote.into_split();
    let (done_tx, done_rx) = watch::channel(false);
    let done_tx = Arc::new(done_tx);

    let up_done_tx = Arc::clone(&done_tx);
    let mut up_done_rx = done_rx.clone();
    let mut up_shutdown = shutdown_rx.clone();
    let mut up_policy = POLICY_VERSION.subscribe();
    let upstream = async move {
        let mut buf = [0u8; 16384];
        loop {
            if *up_done_rx.borrow() || *up_shutdown.borrow() || shared.is_denied(uid) {
                break;
            }
            let chunk = shared.chunk_size(uid, false);
            tokio::select! {
                read_res = client_read.read(&mut buf[..chunk]) => {
                    match read_res {
                        Ok(0) => {
                            let _ = remote_write.shutdown().await;
                            break;
                        }
                        Ok(n) => {
                            shared.add_bytes(uid, false, n as u64, dst.ip());
                            shared.add_flow_bytes(flow_id, false, n as u64);
                            let delay = shared.delay(uid, false, n, now_secs());
                            if !pace(delay, shared, uid, &mut up_shutdown, &mut up_policy).await {
                                let _ = up_done_tx.send(true);
                                break;
                            }
                            if remote_write.write_all(&buf[..n]).await.is_err() {
                                let _ = up_done_tx.send(true);
                                break;
                            }
                        }
                        Err(_) => {
                            let _ = up_done_tx.send(true);
                            break;
                        }
                    }
                }
                res = up_shutdown.changed() => {
                    if res.is_err() || *up_shutdown.borrow() {
                        let _ = up_done_tx.send(true);
                        break;
                    }
                }
                res = up_policy.changed() => {
                    if res.is_ok() && shared.is_denied(uid) {
                        let _ = up_done_tx.send(true);
                        break;
                    }
                }
                res = up_done_rx.changed() => {
                    if res.is_ok() && *up_done_rx.borrow() {
                        break;
                    }
                }
            }
        }
    };

    let down_done_tx = Arc::clone(&done_tx);
    let mut down_done_rx = done_rx;
    let mut down_shutdown = shutdown_rx;
    let mut down_policy = POLICY_VERSION.subscribe();
    let downstream = async move {
        let mut buf = [0u8; 16384];
        loop {
            if *down_done_rx.borrow() || *down_shutdown.borrow() || shared.is_denied(uid) {
                break;
            }
            let chunk = shared.chunk_size(uid, true);
            tokio::select! {
                read_res = remote_read.read(&mut buf[..chunk]) => {
                    match read_res {
                        Ok(0) => {
                            // Half-close: the app may still be uploading.
                            let _ = client_write.shutdown().await;
                            break;
                        }
                        Ok(n) => {
                            shared.add_bytes(uid, true, n as u64, dst.ip());
                            shared.add_flow_bytes(flow_id, true, n as u64);
                            let delay = shared.delay(uid, true, n, now_secs());
                            if !pace(delay, shared, uid, &mut down_shutdown, &mut down_policy).await {
                                let _ = down_done_tx.send(true);
                                break;
                            }
                            if client_write.write_all(&buf[..n]).await.is_err() {
                                let _ = down_done_tx.send(true);
                                break;
                            }
                        }
                        Err(_) => {
                            let _ = down_done_tx.send(true);
                            break;
                        }
                    }
                }
                res = down_shutdown.changed() => {
                    if res.is_err() || *down_shutdown.borrow() {
                        let _ = down_done_tx.send(true);
                        break;
                    }
                }
                res = down_policy.changed() => {
                    if res.is_ok() && shared.is_denied(uid) {
                        let _ = down_done_tx.send(true);
                        break;
                    }
                }
                res = down_done_rx.changed() => {
                    if res.is_ok() && *down_done_rx.borrow() {
                        break;
                    }
                }
            }
        }
    };

    tokio::join!(upstream, downstream);
    shared.close_flow(flow_id);
}

async fn handle_udp(
    client: ipstack::IpStackUdpStream,
    shared: &'static Shared,
    shim: Arc<dyn AndroidShim>,
    shutdown_rx: watch::Receiver<bool>,
) {
    let src = client.local_addr();
    let dst = client.peer_addr();
    let owner = shim.owner_uid(17, src, dst);
    let uid = if owner < 0 { 0 } else { owner as u32 };

    resolve_app(uid, shared, &*shim);
    if shared.is_denied(uid) {
        return;
    }

    if dst.port() == 53 {
        relay_dns_udp(client, shared, uid, dst).await;
        return;
    }
    if dst.port() == 443 && shared.has_app_domain_rules(uid) {
        return;
    }

    let remote = match UdpSocket::bind(udp_bind(dst.ip())).await {
        Ok(s) => s,
        Err(e) => {
            log::debug!("UDP bind failed for {dst}: {e}");
            return;
        }
    };

    if let Err(e) = remote.connect(dst).await {
        log::debug!("UDP connect to {dst} failed: {e}");
        return;
    }

    let flow_id = shared.open_flow(uid, Proto::Udp, src, dst);

    let (mut client_read, mut client_write) = tokio::io::split(client);
    let remote = Arc::new(remote);
    let (done_tx, done_rx) = watch::channel(false);
    let done_tx = Arc::new(done_tx);
    let activity = Arc::new(Notify::new());

    let up_done_tx = Arc::clone(&done_tx);
    let mut up_done_rx = done_rx.clone();
    let mut up_shutdown = shutdown_rx.clone();
    let mut up_policy = POLICY_VERSION.subscribe();
    let up_activity = Arc::clone(&activity);
    let up_remote = Arc::clone(&remote);
    let upstream = async move {
        let mut buf = [0u8; 16384];
        loop {
            if *up_done_rx.borrow() || *up_shutdown.borrow() || shared.is_denied(uid) {
                break;
            }
            tokio::select! {
                read_res = client_read.read(&mut buf) => {
                    match read_res {
                        Ok(0) => {
                            let _ = up_done_tx.send(true);
                            break;
                        }
                        Ok(n) => {
                            up_activity.notify_one();
                            shared.add_bytes(uid, false, n as u64, dst.ip());
                            shared.add_flow_bytes(flow_id, false, n as u64);
                            let delay = shared.delay(uid, false, n, now_secs());
                            if !pace(delay, shared, uid, &mut up_shutdown, &mut up_policy).await {
                                let _ = up_done_tx.send(true);
                                break;
                            }
                            if up_remote.send(&buf[..n]).await.is_err() {
                                let _ = up_done_tx.send(true);
                                break;
                            }
                        }
                        Err(_) => {
                            let _ = up_done_tx.send(true);
                            break;
                        }
                    }
                }
                res = up_shutdown.changed() => {
                    if res.is_err() || *up_shutdown.borrow() {
                        let _ = up_done_tx.send(true);
                        break;
                    }
                }
                res = up_policy.changed() => {
                    if res.is_ok() && shared.is_denied(uid) {
                        let _ = up_done_tx.send(true);
                        break;
                    }
                }
                res = up_done_rx.changed() => {
                    if res.is_ok() && *up_done_rx.borrow() {
                        break;
                    }
                }
            }
        }
    };

    let down_done_tx = Arc::clone(&done_tx);
    let mut down_done_rx = done_rx.clone();
    let mut down_shutdown = shutdown_rx;
    let mut down_policy = POLICY_VERSION.subscribe();
    let down_activity = Arc::clone(&activity);
    let down_remote = Arc::clone(&remote);
    let downstream = async move {
        let mut buf = [0u8; 16384];
        loop {
            if *down_done_rx.borrow() || *down_shutdown.borrow() || shared.is_denied(uid) {
                break;
            }
            tokio::select! {
                recv_res = down_remote.recv(&mut buf) => {
                    match recv_res {
                        Ok(0) => {
                            let _ = down_done_tx.send(true);
                            break;
                        }
                        Ok(n) => {
                            down_activity.notify_one();
                            shared.add_bytes(uid, true, n as u64, dst.ip());
                            shared.add_flow_bytes(flow_id, true, n as u64);
                            let delay = shared.delay(uid, true, n, now_secs());
                            if !pace(delay, shared, uid, &mut down_shutdown, &mut down_policy).await {
                                let _ = down_done_tx.send(true);
                                break;
                            }
                            if client_write.write_all(&buf[..n]).await.is_err() {
                                let _ = down_done_tx.send(true);
                                break;
                            }
                        }
                        Err(_) => {
                            let _ = down_done_tx.send(true);
                            break;
                        }
                    }
                }
                res = down_shutdown.changed() => {
                    if res.is_err() || *down_shutdown.borrow() {
                        let _ = down_done_tx.send(true);
                        break;
                    }
                }
                res = down_policy.changed() => {
                    if res.is_ok() && shared.is_denied(uid) {
                        let _ = down_done_tx.send(true);
                        break;
                    }
                }
                res = down_done_rx.changed() => {
                    if res.is_ok() && *down_done_rx.borrow() {
                        break;
                    }
                }
            }
        }
    };

    let idle_done_tx = Arc::clone(&done_tx);
    let mut idle_done_rx = done_rx;
    let idle = Duration::from_secs(60);
    let idle_timer = async move {
        let sleep = tokio::time::sleep(idle);
        tokio::pin!(sleep);
        loop {
            tokio::select! {
                _ = &mut sleep => {
                    let _ = idle_done_tx.send(true);
                    break;
                }
                _ = activity.notified() => {
                    sleep.as_mut().reset(tokio::time::Instant::now() + idle);
                }
                res = idle_done_rx.changed() => {
                    if res.is_ok() && *idle_done_rx.borrow() {
                        break;
                    }
                }
            }
        }
    };

    tokio::join!(upstream, downstream, idle_timer);
    shared.close_flow(flow_id);
}

/// Waits out a pacing delay, cut short by shutdown or a policy change (the limit may be gone).
/// False when the flow must end instead: shutting down, or the app was denied meanwhile.
async fn pace(
    delay: f64,
    shared: &Shared,
    uid: u32,
    shutdown: &mut watch::Receiver<bool>,
    policy: &mut watch::Receiver<u64>,
) -> bool {
    if delay > 0.0 {
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs_f64(delay)) => {}
            _ = shutdown.changed() => {}
            _ = policy.changed() => {}
        }
    }
    !*shutdown.borrow() && !shared.is_denied(uid)
}

async fn read_tls_prefix(
    client: &mut (impl AsyncRead + Unpin),
    prefix: &mut Vec<u8>,
) -> std::io::Result<()> {
    // A whole TLS record: a ClientHello with large key shares runs past a few KiB.
    let mut buffer = vec![0; 5 + 16384];
    let mut end = 5;
    loop {
        let n = client.read(&mut buffer[..end - prefix.len()]).await?;
        prefix.extend_from_slice(&buffer[..n]);
        if n == 0 || prefix[0] != 22 || prefix.get(1).is_some_and(|&major| major != 3) {
            return Ok(());
        }
        if prefix.len() == end {
            if end != 5 {
                return Ok(());
            }
            end = sni::record_end(prefix).unwrap_or(5).min(buffer.len());
            if end == 5 {
                return Ok(());
            }
        }
    }
}

const VIRTUAL_V4: IpAddr = IpAddr::V4(Ipv4Addr::new(10, 111, 222, 2));
const VIRTUAL_V6: IpAddr = IpAddr::V6(Ipv6Addr::new(0xfd00, 0x6e77, 0, 0, 0, 0, 0, 2));
const FALLBACK: [IpAddr; 2] = [
    IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
    IpAddr::V6(Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111)),
];

fn virtual_dns(ip: IpAddr) -> bool {
    ip == VIRTUAL_V4 || ip == VIRTUAL_V6
}

fn dns_servers(shared: &Shared, dst: SocketAddr) -> Vec<SocketAddr> {
    if !virtual_dns(dst.ip()) {
        return vec![dst];
    }
    let mut servers = shared.upstream_dns.read().unwrap().clone();
    for ip in FALLBACK {
        if !servers.contains(&ip) {
            servers.push(ip);
        }
    }
    servers
        .into_iter()
        .map(|ip| SocketAddr::new(ip, 53))
        .collect()
}

fn udp_bind(ip: IpAddr) -> SocketAddr {
    SocketAddr::new(
        if ip.is_ipv4() {
            Ipv4Addr::UNSPECIFIED.into()
        } else {
            Ipv6Addr::UNSPECIFIED.into()
        },
        0,
    )
}

async fn read_dns_frame(reader: &mut (impl AsyncRead + Unpin)) -> std::io::Result<Vec<u8>> {
    let len = reader.read_u16().await?;
    let mut message = vec![0; usize::from(len)];
    reader.read_exact(&mut message).await?;
    Ok(message)
}

async fn write_dns_frame(
    writer: &mut (impl AsyncWrite + Unpin),
    message: &[u8],
) -> std::io::Result<()> {
    let len = u16::try_from(message.len()).map_err(|_| std::io::ErrorKind::InvalidData)?;
    writer.write_u16(len).await?;
    writer.write_all(message).await
}

async fn dns_exchange(server: SocketAddr, query: &[u8], tcp: bool) -> std::io::Result<Vec<u8>> {
    if tcp {
        let mut remote = TcpStream::connect(server).await?;
        write_dns_frame(&mut remote, query).await?;
        let reply = read_dns_frame(&mut remote).await?;
        return if dns::matches_reply(query, &reply) {
            Ok(reply)
        } else {
            Err(std::io::ErrorKind::InvalidData.into())
        };
    }
    let remote = UdpSocket::bind(udp_bind(server.ip())).await?;
    remote.connect(server).await?;
    remote.send(query).await?;
    let mut reply = vec![0; u16::MAX as usize];
    loop {
        let n = remote.recv(&mut reply).await?;
        if dns::matches_reply(query, &reply[..n]) {
            reply.truncate(n);
            return Ok(reply);
        }
    }
}

async fn account_dns(shared: &Shared, uid: u32, dst: SocketAddr, down: bool, bytes: usize) {
    shared.add_bytes(uid, down, bytes as u64, dst.ip());
    let delay = shared.delay(uid, down, bytes, now_secs());
    if delay > 0.0 {
        tokio::time::sleep(Duration::from_secs_f64(delay)).await;
    }
}

async fn resolve_dns(
    shared: &Shared,
    uid: u32,
    dst: SocketAddr,
    query: &[u8],
    tcp: bool,
) -> Option<Vec<u8>> {
    if shared.is_denied(uid) {
        return None;
    }
    let framing = if tcp { 2 } else { 0 };
    account_dns(shared, uid, dst, false, query.len() + framing).await;
    shared.queries.fetch_add(1, Ordering::Relaxed);
    if let Some(q) = dns::parse_query(query) {
        shared.record_host(uid, &q.name);
        // Per-app rules apply too when the query's owner is known (else the key matches none).
        if shared.domain_blocked(Some(&shared.app_key_for_uid(uid)), &q.name) {
            shared.blocked_queries.fetch_add(1, Ordering::Relaxed);
            let reply = dns::blocked_reply(query);
            account_dns(shared, uid, dst, true, reply.len() + framing).await;
            return Some(reply);
        }
    }
    let udp_max = usize::from(TUN_MTU) - if dst.is_ipv4() { 28 } else { 48 };
    for server in dns_servers(shared, dst) {
        if shared.is_denied(uid) {
            return None;
        }
        if let Ok(Ok(reply)) =
            tokio::time::timeout(Duration::from_secs(2), dns_exchange(server, query, tcp)).await
        {
            shared.remember_hosts(dns::parse_answers(&reply));
            let reply = if !tcp && reply.len() > udp_max {
                dns::truncated_reply(query)?
            } else {
                reply
            };
            account_dns(shared, uid, dst, true, reply.len() + framing).await;
            return Some(reply);
        }
    }
    None
}

async fn relay_dns_tcp(
    mut client: ipstack::IpStackTcpStream,
    shared: &Shared,
    uid: u32,
    dst: SocketAddr,
) {
    while let Ok(Ok(query)) =
        tokio::time::timeout(Duration::from_secs(10), read_dns_frame(&mut client)).await
    {
        let Some(reply) = resolve_dns(shared, uid, dst, &query, true).await else {
            break;
        };
        if shared.is_denied(uid) || write_dns_frame(&mut client, &reply).await.is_err() {
            break;
        }
    }
    close_tcp(&mut client).await;
}

async fn close_tcp(client: &mut ipstack::IpStackTcpStream) {
    // Dropping ipstack alone does not send a FIN for an established flow.
    let _ = tokio::time::timeout(Duration::from_millis(250), client.shutdown()).await;
}

async fn relay_dns_udp(
    mut client: ipstack::IpStackUdpStream,
    shared: &'static Shared,
    uid: u32,
    dst: SocketAddr,
) {
    let mut buffer = [0; TUN_MTU as usize];
    let mut pending = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            message = client.read(&mut buffer), if pending.len() < 32 => {
                let Ok(n) = message else { break };
                if n == 0 || shared.is_denied(uid) { break; }
                let query = buffer[..n].to_vec();
                pending.spawn(async move { resolve_dns(shared, uid, dst, &query, false).await });
            }
            response = pending.join_next(), if !pending.is_empty() => {
                if let Some(Ok(Some(reply))) = response {
                    if shared.is_denied(uid) || client.write(&reply).await.is_err() { break; }
                }
            }
            _ = tokio::time::sleep(Duration::from_secs(5)), if pending.is_empty() => break,
        }
    }
}
