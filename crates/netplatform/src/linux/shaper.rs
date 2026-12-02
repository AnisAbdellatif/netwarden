//! Speed limits with the kernel's traffic control. Each line interface (one with a default
//! route: Ethernet, Wi-Fi, VPN) sends its traffic through two ifb devices, `nw-in` (download)
//! and `nw-out` (upload), after copying the connection's conntrack mark onto the packet
//! (`act_connmark`). On each ifb an HTB class per limited app takes the packets with that app's
//! mark (see `enforce.rs`); everything else passes unshaped. One class per app and direction,
//! so all of the app's connections share the limit, on every line.

use super::enforce::Limits;
use super::run;
use std::collections::HashMap;

const IFB: [&str; 2] = ["nw-in", "nw-out"];
const HOOK: [&str; 2] = ["ingress", "egress"];
/// Our redirect filter on the line interfaces.
const PRIO: &str = "4919";
/// fw filter mask: our tag byte and the class, without the generation.
const MASK: u32 = 0xff00_ffff;

#[derive(Default)]
pub struct Shaper {
    ready: bool,
    /// Line interfaces we redirect, and whether we added their clsact qdisc.
    lines: HashMap<String, bool>,
    limits: Limits,
}

impl Shaper {
    pub fn sync(&mut self, limits: &Limits) -> Result<(), String> {
        if limits.is_empty() {
            self.stop();
            return Ok(());
        }
        if !self.ready {
            for dev in IFB {
                let _ = run("ip", &["link", "del", dev], None); // left over from a crash
                run("ip", &["link", "add", dev, "txqueuelen", "1000", "type", "ifb"], None)?;
                run("ip", &["link", "set", dev, "up"], None)?;
                // No default class: packets without an app's mark go out directly.
                run("tc", &["qdisc", "add", "dev", dev, "root", "handle", "1:", "htb"], None)?;
            }
            self.limits.clear();
            self.ready = true;
        }
        let lines = line_devices()?;
        let gone: Vec<String> = self.lines.keys().filter(|d| !lines.contains(d)).cloned().collect();
        for dev in gone {
            unredirect(&dev, &HOOK, self.lines.remove(&dev).unwrap_or(false));
        }
        for dev in lines {
            if !self.lines.contains_key(&dev) {
                let added = run("tc", &["qdisc", "add", "dev", &dev, "clsact"], None).is_ok();
                for (i, (hook, ifb)) in HOOK.iter().zip(IFB).enumerate() {
                    // replace: a filter a crashed run left at our prio is taken over, not an error.
                    if let Err(e) = run("tc", &["filter", "replace", "dev", &dev, hook, "prio", PRIO, "handle", "1", "matchall",
                        "action", "connmark", "pipe", "action", "mirred", "egress", "redirect", "dev", ifb], None) {
                        unredirect(&dev, &HOOK[..i], added);
                        return Err(e);
                    }
                }
                self.lines.insert(dev, added);
            }
        }
        for (&class, &(down, up)) in limits {
            let old = self.limits.get(&class).copied().unwrap_or_default();
            for (ifb, rate, was) in [(IFB[0], down, old.0), (IFB[1], up, old.1)] {
                match rate {
                    Some(r) if was != Some(r) => set_class(ifb, class, r)?,
                    None if was.is_some() => del_class(ifb, class),
                    _ => {}
                }
            }
        }
        for (&class, &(down, up)) in &self.limits {
            if !limits.contains_key(&class) {
                for (ifb, was) in [(IFB[0], down), (IFB[1], up)] {
                    if was.is_some() {
                        del_class(ifb, class);
                    }
                }
            }
        }
        self.limits = limits.clone();
        Ok(())
    }

    pub fn stop(&mut self) {
        for (dev, added) in std::mem::take(&mut self.lines) {
            unredirect(&dev, &HOOK, added);
        }
        if std::mem::take(&mut self.ready) {
            for dev in IFB {
                let _ = run("ip", &["link", "del", dev], None);
            }
        }
        self.limits.clear();
    }
}

impl Drop for Shaper {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Removes the ifb devices and redirect filters a crashed run left behind; what it found.
pub fn remove_leftovers() -> Vec<String> {
    let mut found = Vec::new();
    for dev in std::fs::read_dir("/sys/class/net").into_iter().flatten().flatten() {
        let dev = dev.file_name().to_string_lossy().into_owned();
        if IFB.contains(&dev.as_str()) {
            continue;
        }
        let hit = HOOK.iter().zip(IFB).filter(|(hook, ifb)| {
            run("tc", &["filter", "show", "dev", &dev, hook, "pref", PRIO], None).is_ok_and(|s|
                s.contains("matchall") && s.contains("handle 0x1") && s.contains(&format!("Redirect to device {ifb})")))
                && del_filter(&dev, hook)
        }).count();
        if hit > 0 {
            found.push(format!("traffic-control filters on {dev}"));
        }
    }
    for dev in IFB {
        if run("ip", &["link", "del", dev], None).is_ok() {
            found.push(format!("interface {dev}"));
        }
    }
    found
}

fn del_filter(dev: &str, hook: &str) -> bool {
    run("tc", &["filter", "del", "dev", dev, hook, "protocol", "all", "prio", PRIO, "handle", "1", "matchall"], None).is_ok()
}

fn unredirect(dev: &str, installed: &[&str], added: bool) {
    for hook in installed { del_filter(dev, hook); }
    if added && HOOK.iter().all(|hook| run("tc", &["filter", "show", "dev", dev, hook], None).is_ok_and(|s| s.trim().is_empty())) {
        let _ = run("tc", &["qdisc", "del", "dev", dev, "clsact"], None);
    }
}

fn handle(class: u16) -> String {
    format!("{:#x}/{MASK:#x}", 0x6e00_0000 | class as u32)
}

fn set_class(ifb: &str, class: u16, rate: u32) -> Result<(), String> {
    let id = format!("1:{class:x}");
    let rate_s = format!("{rate}bps"); // tc: bps = bytes per second
    let burst = format!("{}b", (rate / 4).max(1600)); // a quarter second, like the macOS buckets
    #[rustfmt::skip]
    run("tc", &["class", "replace", "dev", ifb, "parent", "1:", "classid", &id, "htb",
        "rate", &rate_s, "ceil", &rate_s, "burst", &burst, "cburst", &burst], None)?;
    #[rustfmt::skip]
    run("tc", &["filter", "replace", "dev", ifb, "parent", "1:", "protocol", "all", "prio", "1",
        "handle", &handle(class), "fw", "classid", &id], None)?;
    Ok(())
}

fn del_class(ifb: &str, class: u16) {
    #[rustfmt::skip]
    let _ = run("tc", &["filter", "del", "dev", ifb, "parent", "1:", "protocol", "all", "prio", "1",
        "handle", &handle(class), "fw"], None);
    let _ = run("tc", &["class", "del", "dev", ifb, "classid", &format!("1:{class:x}")], None);
}

/// Interfaces with a default route in any routing table (VPNs often use their own table).
/// Fails only when no family can be read, so one missing family (IPv6 off) doesn't stop limits,
/// and a failed read doesn't take the redirects off every line.
fn line_devices() -> Result<Vec<String>, String> {
    let outs = ["-4", "-6"].map(|fam| run("ip", &[fam, "-o", "route", "show", "table", "all"], None));
    if let [Err(e), Err(_)] = &outs {
        return Err(e.clone());
    }
    let mut devs: Vec<String> = outs.iter().flatten().flat_map(|out| default_devs(out)).collect();
    devs.sort();
    devs.dedup();
    Ok(devs)
}

fn default_devs(routes: &str) -> Vec<String> {
    routes
        .lines()
        .filter(|l| l.starts_with("default "))
        .filter_map(|l| l.split_whitespace().skip_while(|w| *w != "dev").nth(1))
        .filter(|d| *d != "lo" && !IFB.contains(d))
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_default_route_devices() {
        let routes = "default via 192.168.1.1 dev eth0 proto dhcp metric 100
default dev wg0 table 51820 scope link
unreachable default dev lo table 7
10.0.0.0/8 dev docker0 proto kernel
";
        assert_eq!(default_devs(routes), ["eth0", "wg0"]);
        assert_eq!(handle(2), "0x6e000002/0xff00ffff");
    }
}
