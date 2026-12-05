//! Network checks ("doctor"): is the internet reachable, does DNS answer, does data flow, does
//! loopback work. Blocking (a few seconds at most): run them off the UI thread. Platform checks
//! (system proxy, other network extensions) come from `netplatform::system_checks`, and the
//! backend's own health from `NetBackend::checks`.

use serde::Serialize;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Ok,
    /// Worth knowing, not a problem by itself.
    Info,
    Warn,
    Fail,
}

#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub name: String,
    pub level: Level,
    pub detail: String,
}

impl Check {
    pub fn new(name: &str, level: Level, detail: impl Into<String>) -> Self {
        Check {
            name: name.into(),
            level,
            detail: detail.into(),
        }
    }
}

const TIMEOUT: Duration = Duration::from_secs(5);
/// Public anycast resolvers, reached by address so the check doesn't need DNS.
const BY_IP: [&str; 2] = ["1.1.1.1:443", "8.8.8.8:443"];
const BY_IP6: &str = "[2606:4700:4700::1111]:443";
const DNS_NAME: &str = "www.apple.com:443";
/// Answers plain HTTP with an empty 204: anything else means a captive portal or a proxy in the way.
const HTTP_HOST: &str = "connectivitycheck.gstatic.com";

/// Runs every network check in parallel; takes up to about 2 × [`TIMEOUT`].
pub fn network_checks() -> Vec<Check> {
    std::thread::scope(|s| {
        let lo = s.spawn(loopback);
        let ip = s.spawn(internet);
        let ip6 = s.spawn(ipv6);
        let dns = s.spawn(dns);
        let http = s.spawn(http);
        [lo, ip, ip6, dns, http]
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Check::new("check", Level::Fail, "crashed"))
            })
            .collect()
    })
}

fn loopback() -> Check {
    let name = "Loopback";
    let run = || -> std::io::Result<()> {
        let l = TcpListener::bind("127.0.0.1:0")?;
        let mut c = TcpStream::connect_timeout(&l.local_addr()?, TIMEOUT)?;
        c.write_all(b"x")?;
        let (mut a, _) = l.accept()?;
        a.set_read_timeout(Some(TIMEOUT))?;
        a.read_exact(&mut [0u8; 1])
    };
    match run() {
        Ok(()) => Check::new(name, Level::Ok, "connections to this computer (127.0.0.1) work"),
        Err(e) => Check::new(name, Level::Fail, format!("a connection to 127.0.0.1 failed: {e}. Local proxies and apps that talk to themselves will break.")),
    }
}

fn connect(addr: &str) -> Result<Duration, String> {
    let a: SocketAddr = addr.parse().map_err(|e| format!("{e}"))?;
    let t = Instant::now();
    TcpStream::connect_timeout(&a, TIMEOUT)
        .map(|_| t.elapsed())
        .map_err(|e| e.to_string())
}

fn internet() -> Check {
    let name = "Internet";
    let mut errs = Vec::new();
    for a in BY_IP {
        match connect(a) {
            Ok(t) => {
                return Check::new(
                    name,
                    if t > Duration::from_secs(2) {
                        Level::Warn
                    } else {
                        Level::Ok
                    },
                    format!("{a} answered in {} ms", t.as_millis()),
                )
            }
            Err(e) => errs.push(format!("{a}: {e}")),
        }
    }
    Check::new(
        name,
        Level::Fail,
        format!("no connection to the internet ({})", errs.join("; ")),
    )
}

fn ipv6() -> Check {
    match connect(BY_IP6) {
        Ok(t) => Check::new(
            "IPv6",
            Level::Ok,
            format!("answered in {} ms", t.as_millis()),
        ),
        // Many networks have no IPv6; apps fall back to IPv4.
        Err(e) => Check::new(
            "IPv6",
            Level::Info,
            format!("not available ({e}); apps use IPv4"),
        ),
    }
}

/// Resolves on a helper thread: the system resolver has no timeout of its own.
fn resolve(host: &'static str) -> Result<(Vec<SocketAddr>, Duration), String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let t = Instant::now();
        let _ = tx.send(host.to_socket_addrs().map(|a| (a.collect::<Vec<_>>(), t.elapsed())));
    });
    match rx.recv_timeout(TIMEOUT) {
        Ok(Ok((a, t))) if !a.is_empty() => Ok((a, t)),
        Ok(Ok(_)) => Err("no addresses".into()),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err(format!("no answer in {} s", TIMEOUT.as_secs())),
    }
}

fn dns() -> Check {
    let name = "DNS";
    let host = DNS_NAME.trim_end_matches(":443");
    match resolve(DNS_NAME) {
        Ok((_, t)) if t > Duration::from_secs(1) => Check::new(
            name,
            Level::Warn,
            format!("{host} took {} ms to resolve", t.as_millis()),
        ),
        Ok((_, t)) => Check::new(
            name,
            Level::Ok,
            format!("{host} resolved in {} ms", t.as_millis()),
        ),
        Err(e) => Check::new(
            name,
            Level::Fail,
            format!("{host} didn't resolve: {e}. Websites won't load by name."),
        ),
    }
}

/// A full request and reply: catches connections that open but carry no data.
fn http() -> Check {
    let name = "Web request";
    let addrs = match resolve("connectivitycheck.gstatic.com:80") {
        Ok((a, _)) => a,
        Err(_) => return Check::new(name, Level::Info, "skipped: DNS isn't working"),
    };
    let run = || -> std::io::Result<String> {
        let mut s = TcpStream::connect_timeout(&addrs[0], TIMEOUT)?;
        s.set_read_timeout(Some(TIMEOUT))?;
        s.set_write_timeout(Some(TIMEOUT))?;
        write!(
            s,
            "GET /generate_204 HTTP/1.1\r\nHost: {HTTP_HOST}\r\nConnection: close\r\n\r\n"
        )?;
        let mut head = [0u8; 64];
        let n = s.read(&mut head)?;
        Ok(String::from_utf8_lossy(&head[..n])
            .lines()
            .next()
            .unwrap_or("")
            .to_string())
    };
    match run() {
        Ok(l) if l.split_whitespace().nth(1) == Some("204") => Check::new(name, Level::Ok, "data flows both ways"),
        Ok(l) if l.is_empty() => Check::new(name, Level::Fail, "the server closed the connection without answering"),
        Ok(l) => Check::new(name, Level::Warn, format!("unexpected answer \"{l}\": a captive portal (hotel or café Wi-Fi sign-in) or a proxy is in the way")),
        Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
            Check::new(name, Level::Fail, "the connection opened but no data came back: something between this computer and the internet stalls traffic")
        }
        Err(e) => Check::new(name, Level::Fail, format!("failed: {e}")),
    }
}

/// The worst level in a set of checks (Ok when empty).
pub fn worst(checks: &[Check]) -> Level {
    checks.iter().map(|c| c.level).max().unwrap_or(Level::Ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_works() {
        assert_eq!(loopback().level, Level::Ok);
    }

    #[test]
    fn worst_level() {
        let c = |l| Check::new("x", l, "");
        assert_eq!(
            worst(&[c(Level::Info), c(Level::Warn), c(Level::Ok)]),
            Level::Warn
        );
        assert_eq!(worst(&[]), Level::Ok);
    }
}
