# Platform contract

What each operating system port must provide for NetWarden's full feature set, and how Windows, macOS and Linux do it. Everything OS-specific sits behind `NetBackend` (`crates/netcore/src/backend.rs`), implemented in `crates/netplatform/src/<os>/` and picked in `create_backend`. The UI (`src/`) and the engine (`crates/netcore`) stay OS-independent, except for the few UI switches listed at the end.

A new port is complete when every row below has an implementation and its acceptance check passes.

## 1. Monitoring (`poll`, called about once a second)

| Requirement | Windows | macOS |
|---|---|---|
| Per-process bytes in/out since the last poll (`TrafficSample`), every process, new processes counted from zero | ETW kernel network events (`etw.rs`), admin only | `nettop -L 1 -x -n -J state,bytes_in,bytes_out` cumulative counters, turned into deltas by `nettop::Differ` (first sample = baseline; a counter going back counts nothing, since nettop sums only open connections; same pid with another name = new process). The NetWarden extension's own relay connections are left out, or every relayed byte would count twice. No admin |
| Process list with pid, name, full path (`ProcInfo`) | Toolhelp snapshot + `QueryFullProcessImageName` (`procs.rs`, `PathCache`) | nettop process rows + `proc_pidpath` (cached per pid; full name from the path, since nettop truncates) |
| Connections: proto, local/remote address, state, pid (`ConnInfo`) | `GetExtendedTcpTable` / `GetExtendedUdpTable` (`conns.rs`) | nettop connection rows (`tcp4 a:p<->b:p`; IPv6 `.port`, `%scope` stripped, `*` = unspecified) |
| Internet vs local-network split (`PollResult.local`) | From ETW event addresses via `netcore::zones::is_local` | From nettop connection rows via `netcore::zones::is_local` |
| Bytes crossing the physical adapters (`PollResult.adapters`): computer totals when per-app counting is unavailable, and the line load for priority's measured peak | `GetIfTable2` counters (`adapters::totals`) | `getifaddrs` `if_data` counters of the hardware ports (Wi-Fi, Ethernet; no `utun`/loopback), 32-bit, wrapping differences |
| Network interfaces: index, name, description, active (`interfaces()`) | IP Helper `GetIfTable2` (`adapters.rs`) | `getifaddrs` (AF_LINK), `if_nametoindex`, `IFF_UP|IFF_RUNNING`, names from `networksetup -listallhardwareports` |

Acceptance: a download shows the app's rate within 1–2 s and matches the transfer (verified on macOS with curl, ~2 MB/s).

## 2. Blocking (`apply_policy`, `AppPolicy.deny_in` / `deny_out`)

| Requirement | Windows | macOS |
|---|---|---|
| Deny new outgoing connections of one app | WFP filters on the app ID (`wfp.rs`) | `NEFilterDataProvider` (`macos/Proxy/Filter.swift`): `.drop()` on new socket flows of the app |
| Deny incoming connections of one app | WFP accept-layer filters | Same filter, `direction == .inbound` |
| Match the app by executable path (same `app_key` as the engine: lowercased path) | WFP app ID from path | Audit token → pid (`val.5`) → `proc_pidpath` → lowercased; checks both `sourceAppAuditToken` and `sourceProcessAuditToken` (delegated sockets) |
| Don't break other apps | — | Never drop flows of `/usr/sbin/mdnsresponder`: it shares DNS lookups between apps |
| Takes effect when rules change, no restart | Yes | Rules pushed with every change and every 5 s heartbeat; the filter re-checks every flow each 1 MiB (`passBytes`), so a new deny rule cuts open connections at their next data |

Acceptance: blocked app's connections fail in the blocked direction, other apps unaffected (macOS: curl out, nc in, python unaffected).

## 3. Speed limits (`apply_policy`, `AppPolicy.limit_in` / `limit_out`, bytes/s)

| Requirement | Windows | macOS |
|---|---|---|
| Per-app download and upload limits, shared by all the app's connections | WinDivert packet capture + `netcore` scheduler (`divert.rs`, `Limiter`) | `NETransparentProxyProvider` (`macos/Proxy/Provider.swift`): relays TCP/UDP flows of limited apps through `NWConnection`, paced by per-app token buckets (`Rules.swift`, 0.25 s burst, debt model) |
| Limits apply to connections already open | Yes (packet level) | Every flow is relayed from its start (except other network extensions and mDNSResponder), unlimited until a limit applies |
| Loopback not limited | Yes | Yes (127.x, ::1, localhost skipped) |
| TCP and UDP | Yes | Yes; UDP/QUIC only paced by holding packets back |
| Limit changes apply to open flows | Yes | Bucket rates updated in place |

Acceptance: measured rate within a few % of the limit (macOS: 500 KB/s → 498 KB/s down, 200 KB/s → 200 KB/s up).

## 3a. Priority (no OS work)

OS-independent (`netcore::priority`): once a second, apps below the top active priority get temporary caps that keep the total under the line's capacity, merged into `AppPolicy.limit_in` / `limit_out` (lower of cap and the person's limit). A port gets priority for free once speed limits and `PollResult.adapters` work. Capacity: entered speeds (×0.9), measured peak of the adapters (×0.8), or delay-based (DNS round trip to 1.1.1.1 / 8.8.8.8 every 500 ms; back off ×0.85 when it rises 25 ms above the 2-minute minimum).

Acceptance: High app at 10 Mbit/s and Normal app on a 12 Mbit/s entered line: High unchanged, Normal held to the rest (macOS: 1.25 MB/s kept, other ~13–22 KB/s).

## 4. Lifecycle and status

| Requirement | Windows | macOS |
|---|---|---|
| Rules enforced only while NetWarden runs | Filters/driver handles close with the process | Extension runs from boot (on-demand) and after quit; quit sends an empty rule set (`MacShim.stop`). Off switch: `NetWarden --disable-extension` |
| Rules are a lease (all ports): the engine calls `NetBackend::heartbeat` every `HEARTBEAT` (5 s, `netcore::backend`); without one for `LEASE` (30 s: crash, kill or hang) the rules lapse, and the next heartbeat restores them | A watchdog thread drops the WFP filters and stops the limiter (a crash needs none: the handles close) | `heartbeat` resends the rules; the extension's watchdog (`Provider.startWatchdog`, checked every 5 s) drops them 30 s after the last message |
| Privileges | Admin via UAC relaunch (`request_elevation`); `NeedsAdmin` states without it | No admin. One-time approval of the system extension, proxy and filter configs. `elevated: true` always; `request_elevation` errors |
| Per-feature status (`BackendStatus`: monitor, firewall, limiter, `limiter_hint`) | ETW / WFP / WinDivert errors, `NeedsAdmin` | nettop errors; extension state per provider via `MacShim.state(which)` (installing, waiting for approval, running, stopped in System Settings) |
| Watch-only mode (`BackendOptions.passive`, screenshots) | No filters, no driver | No extension activation, no rules sent |
| Uninstall (`NetBackend::uninstall`, `netwarden-cli uninstall`) | Stops and deletes the `WinDivert` driver service; WFP filters are dynamic and already gone | Removes the proxy and filter configs, deactivates the system extension (`MacShim.uninstall`, needs an administrator) |
| Persisted rules | `rules.json` in `config_dir` (engine, shared) | Same |

## 5. App identity and presentation

| Requirement | Windows | macOS |
|---|---|---|
| `config_dir` | `%APPDATA%\NetWarden` | `~/Library/Application Support/NetWarden` |
| `host_name` | Computer name | `scutil --get ComputerName` |
| `app_icon` (straight RGBA) | Shell icon extraction (`icons.rs`) | `NSWorkspace` icon of the innermost `.app` via `MacShim.icon`, 32×32, un-premultiplied; plain executables get the default icon |
| `app_display_name` | Version-info file description | Innermost `.app` bundle name ("Google Chrome") |
| `system_ui_font` | Segoe UI | `None` (egui default) |

## 6. Packaging

| Requirement | Windows | macOS |
|---|---|---|
| Executable | `cargo build --release` → `netwarden.exe` | Rust static lib (`netwarden_app`, `staticlib`) linked into a Swift app (`macos/NetWarden/main.swift` → `netwarden_main(MacShim)`), XcodeGen + `macos/build.sh` |
| OS components | WinDivert DLL + signed driver next to the exe | System extension `me.anisabdellatif.netwarden.proxy` (proxy + filter, one process) inside the bundle; app must be in `/Applications` |
| Signing | — | Development: automatic signing, entitlements `app-proxy-provider`, `content-filter-provider`, `system-extension.install`. Distribution: `macos/release.sh` (Developer ID, `-systemextension` entitlement values, notarize, staple) |
| CLI (`netwarden-cli`, [CLI.md](CLI.md)) | Cargo bin `netwarden-cli.exe`, same backend as the app | `netwarden-cli` wrapper (in `Contents/Resources`) → bundle binary `NetWarden <command>` → `netwarden_cli(MacShim, argc, argv)`; the cargo bin monitors only (no shim) |
| Upgrades | Replace the exe | `CFBundleVersion` must change for macOS to replace the running extension (`build.sh` stamps a timestamp) |

## 7. UI switches (`src/`)

| Switch | Windows | macOS |
|---|---|---|
| Window decorations | Custom title bar (`with_decorations(false)`, titlebar panel in `ui/mod.rs`) | Native title bar |
| Display scaling | egui zoom × "System scale" setting | egui points are already logical (`settings::unit_scale`); "Windows scaling" menu item and "System scale" option hidden |
| Screenshot mode doesn't steal focus | `WindowLevel::AlwaysOnBottom` | `with_activate_ignoring_other_apps(false)` |

## Linux (`crates/netplatform/src/linux/`)

No extra components: kernel interfaces and the standard `nft`, `tc`, `ip` tools. Monitoring works for any user; blocking and limits need root (`elevated` = effective uid 0, `request_elevation` relaunches the app through polkit: `pkexec env DISPLAY=… WAYLAND_DISPLAY=… XAUTHORITY=… NETWARDEN_CONFIG_DIR=<user's> NETWARDEN_RELAUNCHED=1 <exe>`, waits until pkexec has become NetWarden (`/proc/<pid>/comm`) or failed (126 dismissed, 127 not authorized); the relaunch waits up to 10 s for the old process's enforcer lock and never asks again; root hands the config files back to the folder's owner on start and exit. Without pkexec: start with `sudo`).

| Requirement | Linux |
|---|---|
| Per-process bytes | sock_diag netlink (what `ss` uses), `tcp_info` `bytes_received` / `bytes_acked` per TCP socket, diffed per socket inode (first poll = baseline, a socket first seen later counts all its bytes). Loopback left out. UDP has no counters there: as root, the enforcer's table counts it per app (`count_in`/`count_out` chains after the filter: dynamic sets `udp_in`/`udp_out` keyed by the app id in the conntrack mark, IP bytes incl. headers; named counters `udp_local_*` for the local share), read with `nft -j list table` each poll |
| Other traffic | Pseudo-process `Other traffic` (pid `u32::MAX`), only while UDP isn't counted per app (no root, watch-only): adapter bytes minus all apps' bytes, when positive; mostly UDP and other users' programs. With root it would be mostly packet headers (TCP is counted as payload), so it's left out |
| App icons and names (`apps.rs`) | freedesktop `.desktop` entries from `XDG_DATA_HOME`/`XDG_DATA_DIRS` (the invoking user's under pkexec/sudo) plus Flatpak/Snap exports. Matched to the exe by: resolved `Exec`/`TryExec` program, same program name, entry stem or `StartupWMClass`, same app folder (not `/usr/bin`). `Name` (unlocalized); `Icon` as a PNG from hicolor sizes or `pixmaps`, scaled to 32 px; SVG-only icons give none |
| Process list, connections | Socket inode → pid from `/proc/<pid>/fd` (own processes, all as root); path from `/proc/<pid>/exe`, name from the path or `comm` |
| Local-network split | Per socket via `netcore::zones::is_local` |
| Adapters | `/sys/class/net/*/statistics/{rx,tx}_bytes` of interfaces backed by a device (no loopback, bridges, veth, tunnels) |
| Interfaces | `/sys/class/net`: `ifindex`, `flags` (`IFF_UP|IFF_RUNNING`), description Wi-Fi / Ethernet / `DEVTYPE` |
| Blocking (`enforce.rs`) | nftables table `inet netwarden` queues (NFQUEUE, `bypass`) the first packet of each TCP/UDP connection; the socket's owner is found through sock_diag + `/proc`, matched by lowercased exe path. The verdict stamps the conntrack mark `0x6e` tag, generation, app id (stable while running; 1 = owner unknown, `0xffff` = denied); denied connections are rejected (TCP reset) by nftables, so `connect` fails at once. Queue 0 = connections this computer opened (`deny_out`), queue 1 = from outside (`deny_in`). Changes to blocking bump the generation (the nft set `gen`, so counters survive): every open connection is asked once more, so new rules reach open connections. Other software's conntrack marks (VPNs) are left alone |
| Speed limits (`shaper.rs`) | Each interface with a default route (any routing table, so VPNs count) gets a `clsact` filter: `act_connmark` copies the conntrack mark to the packet, `mirred` redirects ingress to ifb `nw-in`, egress to `nw-out`. HTB class per limited app on each ifb (`fw` filter on tag + app id), burst ¼ s; unmarked traffic passes directly. Rate changes are `tc class replace`, applied to open connections |
| Lifecycle | The table exists while `run` does (root, not watch-only), with or without rules, for UDP counting; ifbs and filters only while limits exist. All are removed on exit (`run`'s Ctrl-C/SIGTERM); a start after a crash replaces leftovers |
| Lease | `heartbeat` renews the nftables set `alive` (elements time out after `LEASE`). Once it's empty the table clears our conntrack marks and accepts everything, which also ends shaping. After a crash new connections pass at once (queue `bypass`); a hung process holds the queue, so new connections stall until the lease lapses |
| Uninstall | Nothing is installed; as root, deletes what a crashed run left: nftables table, ifb devices, tc filters |
| `config_dir` | `$XDG_CONFIG_HOME/netwarden` (`~/.config/netwarden`; the polkit relaunch keeps the user's; under `sudo` it's root's, pass `--config-dir` to share the user's) |
| `host_name` | `/proc/sys/kernel/hostname` |
| CLI | Cargo bin `netwarden-cli`; `run` requires root |

Acceptance, run without root in user + network namespaces (`scripts/linux-e2e.sh`, also run as root by the CI Linux job; exits non-zero on a failed check): curl 500 KB/s down limit → 513 KB/s; 200 KB/s up → ~200 KB/s; a limit set mid-transfer slows the open connection; blocked curl out and blocked incoming connections fail in < 0.1 s, python unaffected; exit leaves no table, ifb or filter; rules hold while heartbeats come, lapse 30 s into a hang (SIGSTOP), return on resume, and new connections pass right after SIGKILL. Monitoring: curl at 2 MiB/s shows 2.1 MB/s; a UDP echo at ~500 KB/s up, ~1000 KB/s down shows python3 491 / 981 KB/s.

## Known gaps

- macOS: connections opened before the extension starts (first install, early boot) aren't covered; relay-all conflicts with other all-traffic transparent proxies (AdGuard); `release.sh` not yet run (needs a Developer ID certificate and notary credentials).
- Linux: UDP is counted per app only as root (otherwise it lands in Other traffic); after a crash (SIGKILL) the nftables table and ifb devices stay until the next start (inert once the lease lapses); traffic of containers and VMs (forwarded, not local) isn't per app; the GUI as a whole runs as root after the polkit relaunch (no separate privileged helper); IPv6 packets with extension headers pass unclassified.
- Other systems: `NullBackend` (monitoring, blocking and limits unavailable).
