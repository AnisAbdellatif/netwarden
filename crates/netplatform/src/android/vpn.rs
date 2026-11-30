//! Android VPN relay using tun, ipstack and tokio.

use super::state::Shared;
use super::AndroidShim;
use netcore::Proto;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::watch;

static START_INSTANT: LazyLock<Instant> = LazyLock::new(Instant::now);

fn now_secs() -> f64 {
    START_INSTANT.elapsed().as_secs_f64()
}

pub struct Handle {
    shutdown_tx: Option<watch::Sender<bool>>,
    runtime: Option<tokio::runtime::Runtime>,
    shared: &'static Shared,
}

impl Handle {
    pub fn stop(&mut self) {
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
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn resolve_app(uid: u32, shared: &'static Shared, shim: &dyn AndroidShim) {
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
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|e| format!("failed to build tokio runtime: {e}"))?;
    // The async tun device and ipstack register with / spawn on the current runtime.
    let _guard = rt.enter();

    let mut tun_cfg = tun::Configuration::default();
    tun_cfg.raw_fd(fd);
    let device = match tun::create_as_async(&tun_cfg) {
        Ok(d) => d,
        Err(e) => {
            unsafe { libc::close(fd) };
            return Err(format!("failed to create tun async device: {e}"));
        }
    };

    let mut ipstack_cfg = ipstack::IpStackConfig::default();
    if let Err(e) = ipstack_cfg.mtu(1500) {
        return Err(format!("failed to configure ipstack mtu: {e}"));
    }
    let mut ip_stack = ipstack::IpStack::new(ipstack_cfg, device);


    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    shared.set_running(true);

    let accept_shutdown = shutdown_rx.clone();
    let accept_shim = Arc::clone(&shim);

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
                        Ok(_) => {}
                        Err(_) => {
                            if *shutdown_rx.borrow() {
                                break;
                            }
                        }
                    }
                }
            }
        }
    });

    Ok(Handle {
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
        _ => return,
    };

    let flow_id = shared.open_flow(uid, Proto::Tcp, src, dst);

    let (mut client_read, mut client_write) = tokio::io::split(client);
    let (mut remote_read, mut remote_write) = remote.into_split();
    let done = Arc::new(AtomicBool::new(false));

    let up_done = Arc::clone(&done);
    let up_shutdown = shutdown_rx.clone();
    let upstream = async move {
        let mut buf = [0u8; 16384];
        loop {
            if up_done.load(Ordering::Relaxed) || *up_shutdown.borrow() || shared.is_denied(uid) {
                up_done.store(true, Ordering::Relaxed);
                break;
            }
            match tokio::time::timeout(Duration::from_secs(1), client_read.read(&mut buf)).await {
                Ok(Ok(0)) => {
                    let _ = remote_write.shutdown().await;
                    break;
                }
                Ok(Ok(n)) => {
                    shared.add_bytes(uid, false, n as u64, dst.ip());
                    let delay = shared.delay(uid, false, n, now_secs());
                    if delay > 0.0 {
                        tokio::time::sleep(Duration::from_secs_f64(delay)).await;
                    }
                    if remote_write.write_all(&buf[..n]).await.is_err() {
                        up_done.store(true, Ordering::Relaxed);
                        break;
                    }
                }
                Ok(Err(_)) => {
                    up_done.store(true, Ordering::Relaxed);
                    break;
                }
                Err(_) => {}
            }
        }
    };

    let down_done = Arc::clone(&done);
    let down_shutdown = shutdown_rx.clone();
    let downstream = async move {
        let mut buf = [0u8; 16384];
        loop {
            if down_done.load(Ordering::Relaxed) || *down_shutdown.borrow() || shared.is_denied(uid)
            {
                down_done.store(true, Ordering::Relaxed);
                break;
            }
            match tokio::time::timeout(Duration::from_secs(1), remote_read.read(&mut buf)).await {
                Ok(Ok(0)) => {
                    let _ = client_write.shutdown().await;
                    down_done.store(true, Ordering::Relaxed);
                    break;
                }
                Ok(Ok(n)) => {
                    shared.add_bytes(uid, true, n as u64, dst.ip());
                    let delay = shared.delay(uid, true, n, now_secs());
                    if delay > 0.0 {
                        tokio::time::sleep(Duration::from_secs_f64(delay)).await;
                    }
                    if client_write.write_all(&buf[..n]).await.is_err() {
                        down_done.store(true, Ordering::Relaxed);
                        break;
                    }
                }
                Ok(Err(_)) => {
                    down_done.store(true, Ordering::Relaxed);
                    break;
                }
                Err(_) => {}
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
        Err(_) => return,
    };

    if remote.connect(dst).await.is_err() {
        return;
    }

    let flow_id = shared.open_flow(uid, Proto::Udp, src, dst);

    let (mut client_read, mut client_write) = tokio::io::split(client);
    let remote = Arc::new(remote);
    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let last_activity = Arc::new(AtomicU64::new(now_ts));
    let done = Arc::new(AtomicBool::new(false));

    let update_activity = {
        let last_activity = Arc::clone(&last_activity);
        move || {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            last_activity.store(now, Ordering::Relaxed);
        }
    };

    let is_idle = {
        let last_activity = Arc::clone(&last_activity);
        move || {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            now.saturating_sub(last_activity.load(Ordering::Relaxed)) >= 60
        }
    };

    let up_remote = Arc::clone(&remote);
    let up_done = Arc::clone(&done);
    let up_activity = update_activity.clone();
    let up_is_idle = is_idle.clone();
    let up_shutdown = shutdown_rx.clone();
    let upstream = async move {
        let mut buf = [0u8; 16384];
        loop {
            if up_done.load(Ordering::Relaxed)
                || *up_shutdown.borrow()
                || shared.is_denied(uid)
                || up_is_idle()
            {
                up_done.store(true, Ordering::Relaxed);
                break;
            }
            match tokio::time::timeout(Duration::from_secs(1), client_read.read(&mut buf)).await {
                Ok(Ok(0)) => {
                    up_done.store(true, Ordering::Relaxed);
                    break;
                }
                Ok(Ok(n)) => {
                    up_activity();
                    shared.add_bytes(uid, false, n as u64, dst.ip());
                    let delay = shared.delay(uid, false, n, now_secs());
                    if delay > 0.0 {
                        tokio::time::sleep(Duration::from_secs_f64(delay)).await;
                    }
                    if up_remote.send(&buf[..n]).await.is_err() {
                        up_done.store(true, Ordering::Relaxed);
                        break;
                    }
                }
                Ok(Err(_)) => {
                    up_done.store(true, Ordering::Relaxed);
                    break;
                }
                Err(_) => {}
            }
        }
    };

    let down_remote = Arc::clone(&remote);
    let down_done = Arc::clone(&done);
    let down_activity = update_activity.clone();
    let down_is_idle = is_idle.clone();
    let down_shutdown = shutdown_rx.clone();
    let downstream = async move {
        let mut buf = [0u8; 16384];
        loop {
            if down_done.load(Ordering::Relaxed)
                || *down_shutdown.borrow()
                || shared.is_denied(uid)
                || down_is_idle()
            {
                down_done.store(true, Ordering::Relaxed);
                break;
            }
            match tokio::time::timeout(Duration::from_secs(1), down_remote.recv(&mut buf)).await {
                Ok(Ok(0)) => {
                    down_done.store(true, Ordering::Relaxed);
                    break;
                }
                Ok(Ok(n)) => {
                    down_activity();
                    shared.add_bytes(uid, true, n as u64, dst.ip());
                    let delay = shared.delay(uid, true, n, now_secs());
                    if delay > 0.0 {
                        tokio::time::sleep(Duration::from_secs_f64(delay)).await;
                    }
                    if client_write.write_all(&buf[..n]).await.is_err() {
                        down_done.store(true, Ordering::Relaxed);
                        break;
                    }
                }
                Ok(Err(_)) => {
                    down_done.store(true, Ordering::Relaxed);
                    break;
                }
                Err(_) => {}
            }
        }
    };

    tokio::join!(upstream, downstream);
    shared.close_flow(flow_id);
}
