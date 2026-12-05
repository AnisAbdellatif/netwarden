# macOS port plan

Goal: per-app monitor, block (in/out) and limit (download/upload) on macOS, behind the existing `NetBackend` trait (`crates/netcore`), with a new `crates/netplatform/src/macos/` backend.

## Options considered

1. `NETransparentProxyProvider` system extension (per-app TCP/UDP, user-space token bucket). Ref: [adambenhassen/mac-bandwidth-limit](https://github.com/adambenhassen/mac-bandwidth-limit) (Swift, MIT, download-only).
2. `NEFilterDataProvider` + root helper + `pf`/dummynet (kernel shaping; commercial Snail only, no OSS reference).
3. `pf` + polling `lsof`/`nettop` (no paid account; races on new connections). Ref: moeezali2375/throttlenet (insecure FIFO root helper, don't use as is).
4. `pf` by port/host, not per app (Mhinolv/SnailReborn).
5. `pf` whole-Mac (odd-theory/throttle, Network Link Conditioner).

Options 4 and 5 are not per-app. Block per app needs an NE extension, so a paid account. `pf` cannot match by app.

## Chosen design: two NE providers + nettop bridge

| Job | Component | Notes |
|---|---|---|
| Monitor (interim) | `nettop -P` + `libproc` (`proc_pidfdinfo`) polled from Rust | No account, no extension. Replaced by the filter later. |
| Limit + block | `NETransparentProxyProvider` | Unlimited apps: `handleNewFlow` returns `false` (direct, zero cost). Blocked: close flow. Limited: relay through per-app down/up token buckets. |
| Monitor + block (final) | `NEFilterDataProvider` | Sees every flow with owning app (audit token) and byte counts, relays nothing. Makes `nettop` polling unnecessary. |

One app bundle, one paid account, no root helper, no `pf`.

Rejected: filter + pf/dummynet (root helper + second component; revisit only if proxy CPU is a measured problem). Filter-only throttling via pause/resume (unknown smoothness and QUIC behaviour; prototype before relying on it). Proxy-only (unlimited apps show no counters).

## Architecture

- Rust: `macos/` backend implements `NetBackend`; monitoring in-process; rules pushed to the extension over XPC / `sendProviderMessage`.
- Swift: extension target(s) inside the `.app` bundle.
- egui app activates the extension with `OSSystemExtensionRequest` via a small Swift or `objc2` shim.
- Distribution: Developer ID signed + notarized, outside the App Store.

## Steps

1. [x] Read `NetBackend` trait and the Windows backend; define the macOS backend surface.
   - `elevated` is always true on macOS (no admin needed; stops the UAC-style relaunch in `main.rs`); `request_elevation` errors.
   - `config_dir`: `~/Library/Application Support/NetWarden`; `host_name`: `scutil --get ComputerName`.
   - Firewall/limiter report `Unavailable` until the extension exists.
2. [x] `crates/netplatform/src/macos/` backend picked in `create_backend`; app builds and runs on macOS (fixed `winit` import in `main.rs`).
3. [x] Monitor: one `nettop -L 1 -x -n -J state,bytes_in,bytes_out` per poll (~20 ms, any user, all processes). Process rows = cumulative totals, connection rows = connection list + local-network split (`Differ` turns them into deltas); `proc_pidpath` for full path/name. Not done yet: app icons and display names (from the `.app` bundle), `interfaces()`, adapter totals, system UI font.
4. [ ] Paid account is active (Xcode set up): develop and sign the extension on the host. UTM macOS VM (SIP/AMFI off) is now optional, kept as a safety net for a buggy proxy cutting the host's network and for clean-install tests. Check whether `systemextensionsctl developer on` needs SIP off on the host; if so, install the build into /Applications instead.
5. [x] Swift transparent-proxy extension scaffold; activate from the app; confirm it loads. Verified 2026-11-28: proxy starts, logs flows per app (`log show --info --predicate 'subsystem == "me.anisabdellatif.netwarden.proxy"'`), traffic unaffected. Proxy keeps running after the app quits.
   - Proxy runs only while the app runs: app stops it on quit (`MacShim.stop` from `NetBackend::shutdown`); app pings every 5 s (`sendProviderMessage`) and the provider stops itself after 30 s without a ping (crash / force quit). `NSAppSleepDisabled` keeps App Nap from delaying pings. The heartbeat also restarts the proxy if it is disconnected. Verified: quit → disconnected; `kill -9` → stopped after 31 s.
   - `build.sh` stamps `CURRENT_PROJECT_VERSION` with a timestamp: macOS only replaces a running extension when its version changes (same version kept a stuck old process). Upgrades need no re-approval.
   - Unsigned processes report signing identifier `-`: step 6 must map flows to apps via `metaData.sourceAppAuditToken` → pid → path (same `app_key` as the Rust side), not the signing ID.
   - Bundle: `macos/project.yml` (XcodeGen) builds `NetWarden.app`. Executable = Swift `macos/NetWarden/main.swift`, which calls `netwarden_main` in the Rust static lib (`netwarden_app`, `crate-type = staticlib`) and passes a `MacShim` (`activate`, `state`) defined in `Shim.h` / `netplatform::macos`. `cargo run` has no shim and shows the extension as unavailable.
   - Extension `me.anisabdellatif.netwarden.proxy` (`macos/Proxy`): `NETransparentProxyProvider`, TCP+UDP outbound rules, logs each flow's app, returns `false` (pass through).
   - Build: `macos/build.sh` (xcodegen + xcodebuild with automatic signing, team N93HJMG7W4, then copies to /Applications; sysextd refuses apps outside /Applications). Cargo's global target dir is used, so the prebuild script copies the `.a` to `macos/build/rust`.
   - Gotchas hit: extension `Info.plist` needs `CFBundlePackageType = SYSX`; Swift `main` must link AppKit etc. for winit; `NENetworkRule.Protocol` can't be named in Swift (use `.TCP` literals).
   - Development signing uses entitlement value `app-proxy-provider`; Developer ID needs `app-proxy-provider-systemextension` (step 11).
   - Proton VPN's own transparent proxy is active on this Mac; watch for interaction.
6. [x] Proxy: per-app download limit. `Rules.swift` (shared rules + per-app token buckets, debt model, 0.25 s burst), `Provider.swift` relays TCP (`NWConnection`) and UDP (one connection per endpoint) of limited apps only; loopback skipped. Verified 2026-11-28: curl limited to 500 KB/s measured 498 KB/s.
7. [x] Upload limit, same relays. Verified: 200 KB/s limit measured 200 KB/s.
8. [x] Rule sync: Rust `apply_policy` → `MacShim.set_policy` (text lines, `policy_text`) → sent with every 5 s heartbeat over `sendProviderMessage` → `Rules.update`. Persistence is the existing `rules.json`. Watchdog clears the rules when messages stop.
9. [x] Proxy + filter coexist: both providers in one extension bundle run in one process (same pid in logs), so the filter reads the rules the proxy receives. Also coexists with Proton VPN's proxy on this Mac.
10. [x] Content filter (`Filter.swift`, `NEFilterDataProvider`, socket flows, verdict per new flow): blocks in/out by app (`sourceAppAuditToken` or `sourceProcessAuditToken`). Verified: curl outbound and nc inbound dropped. Flows of mDNSResponder are never dropped: it shares lookups between apps, so dropping a blocked app's DNS failed the same name for other apps (seen with python). Enabled by `NEFilterManager` on start, disabled on quit (`waitForStop` keeps the process alive for the save); re-enabling did not prompt again.
    - Decision: monitoring stays on `nettop`. Filter byte counts would need report/data verdicts plus app↔extension XPC for counters; `nettop` already gives per-app totals and connections at ~20 ms a poll.
    - After a crash the filter stays enabled but has no rules (allows everything) until the next launch or quit.
    - Also done: app icons (`NSWorkspace` via `MacShim.icon`, innermost `.app`), display names (bundle name), `interfaces()` (getifaddrs + `networksetup` names), HiDPI (macOS egui points are already logical; zoom no longer divides by the Retina scale).
11. [~] `macos/release.sh`: Release archive with Developer ID, `NE_ENTITLEMENT_SUFFIX=-systemextension` (entitlement values become `app-proxy-provider-systemextension` / `content-filter-provider-systemextension`), export (developer-id), notarytool, staple. Not run yet: needs a Developer ID Application certificate (none on this Mac) and `notarytool store-credentials netwarden`.
12. [x] README macOS sections (requirements, build, logs). Self-check: `macos/tests/main.swift` (TokenBucket, Rules.update).

## Incident 2026-11-28: always-on relay broke the host's internet

Tried: proxy relays every flow (not only limited apps), on-demand from boot, kept running after quit; filter keeps every flow under data verdicts (`passBytes: 1 MiB, peekBytes: 1`) to re-check after rule changes. On the first fast download the extension went to 87% CPU and the Mac's internet stopped; the person had to disable the extension in System Settings. Reverted to the known-good design (relay limited apps only, filter verdict at flow start, everything off on quit; the app also clears the on-demand rule that build saved).

Suspects, untested: relaying everything stacked on AdGuard, Proton VPN split tunnelling and Tailscale extensions on this Mac; relaying system daemons (mDNSResponder DNS over `UDPRelay`, VPN tunnels' own traffic); the filter's `passBytes` beyond the bytes delivered stalling flows. Any retry of "control existing connections" must happen in the UTM VM first, one change at a time (filter data verdicts alone, then relay-all), with an off switch that doesn't need the extension.

## Retry 2026-11-28 (AdGuard's proxy off): works

Same design, retried one change at a time with an automatic back-out:
- Proxy relays every flow except other network extensions (`/Library/SystemExtensions/…`: VPN tunnels and other proxies, which can chain or loop) and mDNSResponder (`Provider.passThrough`). Verified: sites load, 24–30 MB/s down (direct ~27), extension 3–14% CPU; nettop shows the extension owning the download's connection.
- Filter watches every flow with `filterDataVerdict` then `NEFilterDataVerdict(passBytes: 1 MiB, peekBytes: 1)`: ~1 look per MB (160 looks over a 100 MB download), no slowdown (30 MB/s). Passing more bytes than delivered works.
- Always on: on-demand (`NEOnDemandRuleConnect`), quitting sends an empty rule set instead of stopping; the watchdog only drops rules. Verified: a download started before quit finished after it; network fine with the app closed.
- Off switch: `NetWarden.app/Contents/MacOS/NetWarden --disable-extension` (disables both configs; next launch re-enables). Verified.
- Proxy config save can fail with "IPC failed" right after an extension upgrade: retried 3× at 3 s.
- Conclusion: the outage came from stacking with AdGuard's transparent proxy (both relaying everything). With AdGuard (or another all-traffic transparent proxy) active, relay-all is unsafe. Not yet verified: start at boot (needs a reboot), a deny/limit added in the UI cutting/slowing an open connection.

## Known limits / risks

- Connections opened before the extension starts (first install, early boot) are not covered.
- Relay-all conflicts with other all-traffic transparent proxies (AdGuard network-extension mode).
- QUIC (UDP) can only be delayed or dropped, not smoothly shaped.
- Developer ID entitlement names and the release script are unverified until the first release run.
- Extension process appears in nettop's list like any other app.

## 2026-12-05: coexistence with AdGuard (automatic proxy) and Tailscale

Launching the app cut the internet, dropped Tailscale and hung the window (hang report: main thread in `poll`; extension CPU report: path-evaluation storm). Fixes (untested against Tailscale; verify in the UTM VM): relay only apps with a limit (relay-all is opt-in via `NETWARDEN_RELAY_ALL=1`, `relay_all` line in the policy text); `startFilter` skips `saveToPreferences` when the filter is already configured (a save reloads all network extensions); `nettop`, `networksetup` and `scutil` calls time out (`run_timeout`) so a stalled network can't freeze the poller or the UI.

## 2026-12-05: audit fixes
- `relay_all` now comes from the policy (`Policy.relay_all`, set by the engine while the limiter is on and a priority rule is enabled), not from `NETWARDEN_RELAY_ALL`.
- The proxy runs only while the app runs and the policy needs it (a limit or `relay_all`): on-demand is off, `Extension.syncProxy` starts/stops it from `setPolicy` and the heartbeat; quitting stops it. The content filter stays on from boot.
- `MacBackend` samples `nettop` on a background thread (`latest`), and `networksetup`/`scutil` are warmed there, so slow subprocesses no longer freeze the window.
- Status and README text describe what a speed limit covers (connections opened after it is set; all while a priority rule is on).

## 2026-12-05: relay-all from boot restored

The "proxy only while a limit needs it" change (fix/audit-macos task 2) and relaying only limited apps (fix/mac-coexist) were reverted: relaying every connection from boot is the point, so a new limit also slows connections already open. Kept: the filter save is skipped when unchanged, subprocess timeouts, nettop sampling off the UI thread, and the netcore audit fixes.

Logs from the 15:48 outage contradict the earlier theory. The filter save only caused an "update configuration" and Tailscale stayed Running. Tailscale went down 90 s later because its own app sent a stop (`Received a stop command from Tailscale[785] with reason 1`) and restarted the tunnel 2 s after. Likely the Tailscale app's control traffic, relayed by us, stalled. Root cause still open: reproduce in the UTM VM with Tailscale and AdGuard (automatic proxy), with the proxy's relay logging on.

## 2026-12-05: AdGuard automatic proxy caused a relay loop

Relay logs from the AdGuard test (on 16:32:42–16:33:36): ~3,400 failed or slow relays, nearly all from `adguard_service`, 968 to one address; then ENOMEM (sockets exhausted) and ECONNREFUSED once AdGuard stopped. Network.framework applied AdGuard's PAC to the relay's NWConnection despite `preferNoProxies` (`[C2418 … prefer no proxy]` → `proxy:start_resolve` → `localhost:53601`), so relay → AdGuard proxy → AdGuard's outbound → relay → … looped. Fix: `TCPRelay` uses a plain non-blocking BSD socket (like `UDPRelay`), which no system proxy can redirect. Rejected: passing `adguard_service` through (other local proxies such as Proxyman, Charles or Surge would still loop). Verified 16:42 with AdGuard on (PAC active): no loop, sites load, only normal app-side closes logged.
