//! Android VPN relay using tun, ipstack and tokio.

use super::state::Shared;
use super::AndroidShim;
use netcore::Proto;
use std::net::SocketAddr;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::{watch, Notify};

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
    if let Err(e) = ipstack_cfg.mtu(1500) {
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
    client: ipstack::IpStackTcpStream,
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

    let flow_id = shared.open_flow(uid, Proto::Tcp, src, dst);

    let (mut client_read, mut client_write) = tokio::io::split(client);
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
                            let delay = shared.delay(uid, false, n, now_secs());
                            if delay > 0.0 {
                                tokio::time::sleep(Duration::from_secs_f64(delay)).await;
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
                            let _ = client_write.shutdown().await;
                            let _ = down_done_tx.send(true);
                            break;
                        }
                        Ok(n) => {
                            shared.add_bytes(uid, true, n as u64, dst.ip());
                            let delay = shared.delay(uid, true, n, now_secs());
                            if delay > 0.0 {
                                tokio::time::sleep(Duration::from_secs_f64(delay)).await;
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

    let bind_addr: SocketAddr = if dst.is_ipv4() {
        SocketAddr::from(([0, 0, 0, 0], 0))
    } else {
        SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 0], 0))
    };

    let remote = match UdpSocket::bind(bind_addr).await {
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
                            let delay = shared.delay(uid, false, n, now_secs());
                            if delay > 0.0 {
                                tokio::time::sleep(Duration::from_secs_f64(delay)).await;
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
                            let delay = shared.delay(uid, true, n, now_secs());
                            if delay > 0.0 {
                                tokio::time::sleep(Duration::from_secs_f64(delay)).await;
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
    // DNS is one query and one answer: don't hold a flow per lookup for a minute.
    let idle = Duration::from_secs(if dst.port() == 53 { 5 } else { 60 });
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
