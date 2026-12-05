//! macOS checks for the doctor: system proxy, DNS servers, other network extensions, VPNs.

use super::run_timeout;
use netcore::doctor::{Check, Level};
use std::process::Command;

fn out(cmd: &str, args: &[&str]) -> Option<String> {
    let o = run_timeout(Command::new(cmd).args(args), 5)?;
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

pub fn system_checks() -> Vec<Check> {
    let mut v = Vec::new();
    if let Some(t) = out("/usr/sbin/scutil", &["--proxy"]) {
        v.push(proxy(&t));
    }
    if let Some(t) = out("/usr/sbin/scutil", &["--dns"]) {
        v.push(dns_servers(&t));
    }
    if let Some(t) = out("/usr/bin/systemextensionsctl", &["list"]) {
        if let Some(c) = extensions(&t) {
            v.push(c);
        }
    }
    if let Some(t) = out("/usr/sbin/scutil", &["--nc", "list"]) {
        if let Some(c) = vpns(&t) {
            v.push(c);
        }
    }
    v
}

fn value<'a>(t: &'a str, key: &str) -> Option<&'a str> {
    t.lines().find_map(|l| {
        l.trim()
            .strip_prefix(key)?
            .trim_start()
            .strip_prefix(':')
            .map(str::trim)
    })
}

fn proxy(t: &str) -> Check {
    let name = "System proxy";
    let mut found = Vec::new();
    if value(t, "ProxyAutoConfigEnable") == Some("1") {
        found.push(format!(
            "auto-config {}",
            value(t, "ProxyAutoConfigURLString").unwrap_or("?")
        ));
    }
    for (on, host, port, what) in [
        ("HTTPEnable", "HTTPProxy", "HTTPPort", "HTTP"),
        ("HTTPSEnable", "HTTPSProxy", "HTTPSPort", "HTTPS"),
        ("SOCKSEnable", "SOCKSProxy", "SOCKSPort", "SOCKS"),
    ] {
        if value(t, on) == Some("1") {
            found.push(format!(
                "{what} {}:{}",
                value(t, host).unwrap_or("?"),
                value(t, port).unwrap_or("?")
            ));
        }
    }
    if found.is_empty() {
        return Check::new(name, Level::Ok, "none");
    }
    let local = found
        .iter()
        .any(|f| f.contains("localhost") || f.contains("127.0.0.1"));
    let who = if local {
        " (a local filter such as AdGuard)"
    } else {
        ""
    };
    Check::new(
        name,
        Level::Info,
        format!(
            "{}{who}. NetWarden's relay bypasses system proxies, so they can't loop.",
            found.join(", ")
        ),
    )
}

fn dns_servers(t: &str) -> Check {
    let mut servers: Vec<&str> = Vec::new();
    // The first resolver is the default one; later ones serve specific domains.
    for l in t
        .lines()
        .skip_while(|l| !l.starts_with("resolver #1"))
        .skip(1)
        .take_while(|l| !l.starts_with("resolver #"))
    {
        if let Some(s) = l
            .trim()
            .strip_prefix("nameserver[")
            .and_then(|r| r.split_once(':'))
            .map(|(_, s)| s.trim())
        {
            servers.push(s);
        }
    }
    if servers.is_empty() {
        return Check::new("DNS servers", Level::Warn, "no DNS server configured");
    }
    let local = servers.iter().any(|s| s.starts_with("127.") || *s == "::1");
    let note = if local {
        " (a local DNS filter answers)"
    } else if servers.contains(&"100.100.100.100") {
        " (Tailscale's DNS)"
    } else {
        ""
    };
    Check::new(
        "DNS servers",
        Level::Info,
        format!("{}{note}", servers.join(", ")),
    )
}

fn extensions(t: &str) -> Option<Check> {
    let names: Vec<&str> = t
        .lines()
        .filter(|l| l.ends_with("[activated enabled]") && !l.contains(super::EXTENSION_ID))
        .filter_map(|l| l.split('\t').nth(4))
        .collect();
    (!names.is_empty()).then(|| {
        Check::new(
            "Other network extensions",
            Level::Info,
            format!("{}. One that relays all traffic too (AdGuard in \"Network extension\" filtering mode) conflicts with NetWarden: use its automatic-proxy mode instead.", names.join(", ")),
        )
    })
}

fn vpns(t: &str) -> Option<Check> {
    let names: Vec<&str> = t
        .lines()
        .filter(|l| l.contains("(Connected)"))
        .filter_map(|l| l.split('"').nth(1))
        .collect();
    (!names.is_empty()).then(|| {
        Check::new(
            "VPN",
            Level::Info,
            format!("connected: {}", names.join(", ")),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_system_output() {
        let p = proxy("<dictionary> {\n  HTTPEnable : 0\n  ProxyAutoConfigEnable : 1\n  ProxyAutoConfigURLString : http://localhost:61866/proxy.pac\n}");
        assert!(
            p.detail
                .starts_with("auto-config http://localhost:61866/proxy.pac (a local filter"),
            "{}",
            p.detail
        );
        assert_eq!(
            proxy("<dictionary> {\n  HTTPEnable : 0\n}").level,
            Level::Ok
        );

        let d = dns_servers("DNS configuration\n\nresolver #1\n  nameserver[0] : 100.100.100.100\n  nameserver[1] : fd7a::53\nresolver #2\n  nameserver[0] : 192.168.1.1\n");
        assert_eq!(d.detail, "100.100.100.100, fd7a::53 (Tailscale's DNS)");

        let e = extensions("*\t*\tW5\tio.tailscale.x (1)\tTailscale Network Extension\t[activated enabled]\n*\t*\tN9\tme.anisabdellatif.netwarden.proxy (1)\tme.anisabdellatif.netwarden.proxy\t[activated enabled]\n\t\tX\ty (1)\tOld\t[terminated waiting to uninstall on reboot]").unwrap();
        assert!(
            e.detail.starts_with("Tailscale Network Extension. "),
            "{}",
            e.detail
        );

        let v = vpns("* (Connected)      0B3B VPN (io.tailscale) \"Tailscale\"   [VPN:io]\n* (Disconnected)   5949 VPN (ch.proton) \"ProtonVPN\"  [VPN:ch]").unwrap();
        assert_eq!(v.detail, "connected: Tailscale");
    }
}
