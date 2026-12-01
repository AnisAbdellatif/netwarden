# NetWarden Android: feature plan (11 features, 4 batches)

Temporary planning doc; delete when every batch has been merged.

## Features

| # | Feature | Batch |
|---|---------|-------|
| 1 | Network rules: block or limit on Wi‑Fi, on mobile data, or while roaming | F (core), A (UI) |
| 2 | Timed blocks: for 15 min, 1 h or 8 h, or until a time | F, A |
| 3 | Alert when a new app first goes online (Block / Allow actions) | C |
| 4 | Export and import of the rules as JSON | C |
| 5 | Home-screen widget: on/off and live rate | C |
| 6 | Daily or monthly data budget per app: warn at 80 %, block at 100 % | F, A |
| 7 | Host names for connections (DNS answers + TLS SNI) | D |
| 8 | Longer history: per-app and device totals per day, 7 and 30 days | F (ledger), C (UI) |
| 9 | Domain blocking: global (DNS), per app (TLS SNI), downloadable host lists | D |
| 10 | Schedules: block or limit on chosen days between two times | F, A |
| 11 | Block or limit while the screen is off, or while the app is in the background | F, A |

## Waves

```
Wave 1:  F (foundation: conditions + ledger + context)   ||   D (DNS, host names, domain blocking)
              | merge F and D into feat/android-implementation
Wave 2:  A (conditions UI, background detection, budget alerts)   ||   C (new-app alert, backup, widget, history UI)
              | merge, then a full emulator test pass
```

Every batch works in its own worktree and branch, cut from `feat/android-implementation`. Batches change different files wherever possible. Where two batches touch the same file, they only add code in separate places, and the orchestrator resolves the merge.

## Constraints for every batch

- `crates/netcore` is shared with the desktop apps (Linux, macOS, Windows, `src/ui`).
  - Changes there must only add to the API.
  - New serialized fields need `#[serde(default)]`.
  - `cargo test --workspace` and a host `cargo build` must still pass.
- Android-only logic goes in `crates/netandroid` (the uniffi facade) or `crates/netplatform/src/android`.
- Gradle builds the Rust code and regenerates the uniffi bindings by itself (`cargoBuild` / `uniffiBindings`). Run everything from `android/`:
  - `./gradlew :app:assembleDebug :app:testDebugUnitTest :app:compileDebugAndroidTestKotlin :app:lintDebug`
  - plus `cargo test --workspace` from the repo root.
- UI: Material 3. Follow the existing patterns:
  - components: `ui/components/Components.kt` (`SectionHeader`, `ToggleRow`, `LinkRow`, `NoticeCard`, `RuleBadge`, `TabularNumbers`);
  - strings: `res/values/strings_*.xml`, no hard-coded text, plurals where needed;
  - dynamic colour;
  - content descriptions on icon-only buttons;
  - touch targets of at least 48 dp;
  - labels that don't break mid-word at font scale 2.0.
- New non-trivial logic gets unit tests: Rust `#[cfg(test)]`, Kotlin `src/test`.
- Persistence follows `RuleSet::save`: write to a `.tmp` file and rename it.
- Commit on the batch branch. Do not merge.

---

## Batch F: foundation (wave 1)

### netcore (additive)

1. **New file `crates/netcore/src/ledger.rs`.** It holds `DailyLedger`, which is serde.
   - Field: `days: BTreeMap<i32, BTreeMap<AppKey, (u64, u64)>>`. The day index is `(unix_secs + utc_offset_secs).div_euclid(86400)`.
   - Methods:
     - `add(day, key, din, dout)`
     - `prune(keep_days: i32)` (keeps 93 days)
     - `sum(key: Option<&str>, from_day, to_day) -> (u64, u64)`, where `None` means all apps
     - `series(key: Option<&str>, from_day, to_day) -> Vec<(i32, u64, u64)>`, with zero-filled days
   - Export it from `lib.rs`.
2. **`Engine` changes:**
   - New fields `pub ledger: DailyLedger` and `pub utc_offset_secs: i64` (default 0).
   - In `tick()`, add each app's `(din, dout)` to the ledger when it is non-zero.
   - Persist the ledger to `daily.json` in the config dir, alongside the totals in `save()` / `load()`.
   - `reset_totals` does not touch the ledger.
3. **Overlay.**
   - New field `pub overlay: Policy` on `Engine` (empty by default).
   - In `Engine::apply_policy`, merge it after `self.rules.policy()` with a new `rules::merge_overlay(&mut Policy, &Policy, blocker_on, limiter_on)`:
     - deny flags are OR-ed, but only if `blocker_on`;
     - limits are the min of the two, but only if `limiter_on`;
     - apps missing from the base policy are added.
   - Unit test the merge.

### netandroid: `crates/netandroid/src/conditions.rs` (new)

uniffi + serde types:

```rust
enum NetKind { Wifi, Cellular, Other, Offline }
struct DeviceContext { network: NetKind, roaming: bool, screen_on: bool,
                       foreground_package: Option<String>, utc_offset_minutes: i32 }
enum BudgetPeriod { Daily, Monthly { reset_day: u8 } }          // reset_day 1..=28
enum Trigger {
    Network { kind: NetKind },
    Roaming,
    Until { unix_secs: u64 },                                    // timed block, expires
    Schedule { days_mask: u8, start_minute: u16, end_minute: u16 }, // bit0 = Monday; end < start wraps past midnight
    ScreenOff,
    Background,
    Budget { period: BudgetPeriod, bytes: u64 },
}
enum CondAction { Block, Limit { down: Option<u32>, up: Option<u32> } }
struct CondRule { id: u64, key: String, name: String, package_name: String,
                  action: CondAction, trigger: Trigger, enabled: bool }
```

**Storage**
- `CondStore { rules: Vec<CondRule>, next_id: u64 }`, saved as `conditions.json` in the config dir with an atomic save.

**When a rule is active**
- Pure function: `fn is_active(rule, ctx, now_unix, ledger) -> bool`.
- `Until`: active while `now < unix_secs`. Expired rules are deleted during evaluation.
- `Schedule`: uses local time (`now + utc_offset_minutes*60`), the weekday from the day index (1970-01-01 was a Thursday), and handles the wrap past midnight.
- `ScreenOff`: active when `!screen_on`.
- `Background`: active when the screen is off, OR when `foreground_package` is `Some(p)` and `p != package_name`. If it is `None` (foreground unknown), the rule is inactive (fail open).
- `Budget`: active when the ledger total for the period is at least `bytes`.
  - Daily = today.
  - Monthly = from the most recent local date with `day == reset_day`.
  - Write a small days-from-civil helper; add no date dependency.

**Evaluation**
- `NetCore` holds `Mutex<CondStore>` and `Mutex<DeviceContext>`.
- `reevaluate()` builds the overlay `Policy` from the active, enabled rules:
  - Block sets `deny_in` and `deny_out`.
  - Limit maps down to `limit_in` and up to `limit_out`.
  - `path` comes from `engine.path_name(key)`.
- When the overlay differs from `engine.overlay`, assign it and call `engine.apply_policy()`.
- `reevaluate()` runs:
  - in the existing tick thread after `engine.tick()`;
  - right after `set_context`, and after any add, remove or enable.
- `set_context` also sets `engine.utc_offset_secs`.

**New uniffi exports on `NetCore`**
- `set_context(ctx: DeviceContext)`
- `cond_rules(key: Option<String>) -> Vec<CondRule>`
- `add_cond_rule(key: String, action: CondAction, trigger: Trigger) -> u64`
- `set_cond_rule_enabled(id: u64, enabled: bool)`
- `remove_cond_rule(id: u64)`
- `active_cond_rule_ids() -> Vec<u64>`
- `daily_usage(key: Option<String>, days: u32) -> Vec<DayUsage>`, where `DayUsage { day_start_unix: i64 /* local midnight as UTC secs */, down: u64, up: u64 }`. Oldest first, today last.
- `budget_status() -> Vec<BudgetStatus>`, where `BudgetStatus { rule_id, key, name, used: u64, limit: u64, period_start_unix: i64 }`. One entry per enabled Budget rule.

**Changes to existing exports**
- `AppRow` gets `cond_rules: u32` and `cond_blocking: bool`. `cond_blocking` means an active Block condition right now.
- `RuleRow` gets `cond_rules: u32`.
- `rules()` also lists apps that have only conditional rules.
- `clear_rules(key)` also removes that app's conditional rules.

**Tests**
- Every trigger.
- Schedule wrap and the weekday calculation.
- Monthly window across a month boundary.
- Until expiry.
- Overlay respects `blocker_on` / `limiter_on`.
- Ledger series zero-fill.

### Kotlin (foundation)

- **`vpn/ContextReporter.kt` (new).** Owned by `NetWardenVpnService` while the VPN runs. It keeps a `DeviceContext` and calls `app.core.setContext(...)` when anything changes.
  - **Network.** Hook the service's existing underlying-network callback, where `currentDns` is set (~line 227/305):
    - `TRANSPORT_WIFI` → `Wifi`;
    - `TRANSPORT_CELLULAR` → `Cellular`;
    - anything else → `Other`;
    - no network → `Offline`;
    - `roaming = !hasCapability(NET_CAPABILITY_NOT_ROAMING)`.
  - **Screen.** A receiver for `ACTION_SCREEN_ON` / `ACTION_SCREEN_OFF`; the initial value is `PowerManager.isInteractive`.
  - **UTC offset.** `TimeZone.getDefault().getOffset(now) / 60000`. Refresh it on `ACTION_TIMEZONE_CHANGED` / `ACTION_TIME_CHANGED`, and once a minute (DST).
  - **Foreground package.** Leave it null; Batch A fills it in. Expose `fun setForeground(pkg: String?)`.
- **`NetWardenApp.kt`.** Add `NOTIFICATION_CHANNEL_ALERTS = "alerts"`, a default-importance channel named "Alerts". Batches A and C post on it.

### Acceptance

- Gradle and cargo commands pass. No UI changes in this batch, apart from the new fields compiling.

---

## Batch D: DNS, host names, domain blocking (wave 1, parallel with F)

This batch owns:
- `crates/netplatform/src/android/` (new `dns.rs`, `sni.rs`; changes to `vpn.rs` and `state.rs`);
- `crates/netandroid/src/domains.rs` (new), plus the domain exports in `crates/netandroid/src/lib.rs`;
- `vpn/NetWardenVpnService.kt`, the tun builder DNS part only;
- `ui/RulesScreen.kt` (Domains section);
- `ui/AppDetailScreen.kt` (host names in the connection list, and a "Domains" section in a new file `ui/AppDomainsSection.kt`).

### Why a virtual DNS server

Today the tun advertises the underlying network's DNS servers. With Private DNS on "automatic", Android then uses DNS-over-TLS (TCP 853), so no names are visible.

The fix: the tun advertises a virtual resolver, `10.111.222.2` (and `fd00:6e77::2` when IPv6 is on). Both addresses are inside the existing tun subnets. The relay:
- forwards UDP/TCP 53 sent to it to the real upstream resolvers;
- answers TCP 853 sent to it by closing the connection at once. Private DNS "automatic" then falls back to plain DNS.

Private DNS "strict" (a hostname set by the user) still bypasses this. The UI detects it (below) and explains that only HTTPS (SNI) blocking applies then.

### netplatform android

1. **`dns.rs`.** A dependency-free DNS message parser, with unit tests on real captured bytes:
   - `parse_query(&[u8]) -> Option<Query { id, name, qtype }>`;
   - `parse_answers(&[u8]) -> Vec<(String /* original question name */, IpAddr, u32 /* ttl */)>`, following CNAME chains and name compression;
   - `blocked_reply(query_bytes) -> Vec<u8>`: NOERROR with `0.0.0.0` for A, `::` for AAAA, no answers for other types, TTL 60.
   - Never panic on malformed input; fuzz-style tests with truncated buffers.
2. **`sni.rs`.** `parse_sni(&[u8]) -> Option<String>` from a TLS ClientHello. Tests: a real ClientHello, a fragmented hello (returns None), non-TLS input.
3. **`Shared` (`state.rs`) gets:**
   - `upstream_dns: RwLock<Vec<IpAddr>>`, with fallback `1.1.1.1` / `2606:4700:4700::1111`;
   - `hosts: Mutex<IP→(name, expires)>`, bounded to 4096 with oldest-out eviction;
   - per-flow `host: Option<String>` (from SNI, else from the hosts map at open time);
   - per-uid recent hosts (cap 200: name, last_seen, count);
   - the domain policy: `global: HashSet<String>`, `per_app: HashMap<AppKey, HashSet<String>>`. Matching is exact or by suffix on label boundaries (`example.com` matches `a.example.com`, not `badexample.com`).
4. **`vpn.rs`.**
   - **UDP to port 53**, to the virtual resolver or any server:
     - parse the query; if the name is globally blocked, answer with `blocked_reply` and don't forward;
     - for the virtual resolver, forward to the first upstream (try the next one on timeout);
     - parse every reply into the hosts map;
     - record the query name in the recent hosts of the querying uid. The querying uid is often the system resolver; record it anyway.
   - **TCP to the virtual resolver.** Port 853: close immediately. Port 53: relay to upstream:53.
   - **TCP to port 443.** Before connecting upstream, read the client's first bytes. Stop at 2 s, 4 KB, or a complete record. Then:
     - parse the SNI and record it on the flow and in that uid's recent hosts;
     - if it is blocked globally or for the uid's app key, drop the connection;
     - otherwise connect and write the buffered bytes first.
     ipstack has already completed the client handshake, so this works.
   - **UDP to port 443 (QUIC).** For an app that has any per-app domain rule, drop it, so the app falls back to TCP, where SNI can be seen.
5. **New public API in `netplatform::android`:**
   - `set_upstream_dns(Vec<IpAddr>)`
   - `set_domain_policy(global, per_app)`
   - `host_for_flow(local, remote) -> Option<String>`
   - `recent_hosts(app_key) -> Vec<(String, u64 /* last_seen unix */, u32)>`
   - `dns_counters() -> (u64 queries, u64 blocked)`

### netandroid: `domains.rs` (new) and exports

**Storage**
- `DomainStore { rules: Vec<DomainRule { pattern: String, key: Option<String> }>, lists: Vec<HostList { url, name, enabled, count: u32, updated_unix: u64 }> }`, saved as `domains.json`.
- The domains of each downloaded list go in `hostlists/<fnv-hash-of-url>.txt`, one per line.
- On load and on every change, build the global set (global rules + enabled lists) and the per-app sets, then call `set_domain_policy`.
- Normalise patterns: lowercase, trim, strip a leading `*.` or `.`. Validate them as hostnames.

**`Connection` record**
- Gets `host: Option<String>`. `connections(key)` fills it from `host_for_flow`, falling back to the hosts map for the remote IP.

**New exports**
- `domain_rules() -> Vec<DomainRule>`
- `add_domain_rule(pattern, key: Option<String>) -> Result<(), CoreError>`
- `remove_domain_rule(pattern, key: Option<String>)`
- `host_lists() -> Vec<HostList>`
- `set_host_list(url, name, domains: Vec<String>)`
- `set_host_list_enabled(url, enabled)`
- `remove_host_list(url)`
- `recent_hosts(key) -> Vec<HostSeen { host, last_seen_unix, count, blocked: bool }>`
- `set_upstream_dns(servers: Vec<String>)`
- `dns_stats() -> DnsStats { queries, blocked }`

### Kotlin

- **Tun builder** (`NetWardenVpnService`, ~lines 253–281).
  - `addDnsServer("10.111.222.2")`, plus `fd00:6e77::2` when IPv6 is configured, instead of the underlying servers.
  - Call `app.core.setUpstreamDns(underlying servers)` at start and on every network change.
  - A DNS change no longer needs the tun rebuilt. Remove that rebuild trigger only if DNS was its only reason; check `dnsChanged` usages.
- **`ui/AppDetailScreen.kt`, connection list.** Show `host ?: remote` as the main text, with the IP:port as secondary text when a host is known.
- **`ui/AppDomainsSection.kt` (new), used in AppDetail.**
  - Lists `recentHosts(key)`, most recent first, with a per-row Block/Unblock (the per-app rule), and "Block a domain for this app" with a text field.
  - Shows the note "Per-app blocking works for HTTPS. Plain DNS blocking applies to all apps."
- **`ui/RulesScreen.kt`.** Add an Apps | Domains segmented switch at the top. Domains shows:
  - the global blocked domains, with an add field and swipe or icon to remove;
  - host lists: add by URL, with a preset button for "StevenBlack unified hosts" (`https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts`), plus enable switch, entry count, "Updated <date>", Refresh and Remove;
  - DNS stats ("N queries, M blocked today/since start");
  - a `NoticeCard` when Private DNS strict is on: `ConnectivityManager.getLinkProperties(activeNetwork)?.privateDnsServerName != null`.
- **Host list download.** New file `rules/HostListDownloader.kt`.
  - `HttpURLConnection` on `Dispatchers.IO`; our own app is excluded from the VPN.
  - Size cap 20 MB.
  - Parse hosts format (`0.0.0.0 name` / `127.0.0.1 name`) and plain-domain lines. Skip comments, `localhost` entries and invalid names.
  - Unit test the parser.
  - Refresh enabled lists when the app opens if they are older than 7 days.
- **ViewModel.** Add what the screens need to `MainViewModel` / `MainUiState`, or use a small `DomainsViewModel` to avoid conflicts with Batch A. Prefer `DomainsViewModel`.

### Acceptance

- Gradle and cargo commands pass.
- Batch D has the emulator in wave 1; Batch F doesn't use it. Verify on the emulator:
  - Browsing still works with Private DNS automatic (the default). Check with `adb shell settings get global private_dns_mode`.
  - The connection list shows host names.
  - Blocking `wikipedia.org` globally makes `https://www.wikipedia.org` fail in Chrome, and unblocking restores it.
  - A per-app block on Chrome for `wikipedia.org` blocks it in Chrome only.
  - A host list downloads and its count shows.
- Report screenshots in `/tmp/nwD/`.

---

## Batch A: conditions UI, background detection, budget alerts (wave 2)

This batch owns:
- `ui/ConditionsSection.kt` (new);
- `ui/AddConditionSheet.kt` (new);
- `vpn/ForegroundWatcher.kt` (new);
- `vpn/BudgetNotifier.kt` (new);
- small additions to `AppDetailScreen.kt`, `AppsScreen.kt` (badge), `RulesScreen.kt` (Apps list rows), `MainViewModel.kt`, `NetWardenVpnService.kt` (wiring).

1. **AppDetail "Conditions" section (`ConditionsSection.kt`).**
   - Lists `condRules(key)`, each with a one-line summary:
     - "Block on mobile data"
     - "Limit to 1 Mbit/s 22:00–07:00, Mon–Fri"
     - "Block for 58 more min"
     - "Block after 500 MB a month (312 MB used)"
   - Each row has an "Active now" badge (from `activeCondRuleIds`), an enable switch and delete.
   - A quick chip row: "Block for 15 min / 1 h / 8 h" adds an `Until` Block.
2. **`AddConditionSheet.kt`** (ModalBottomSheet).
   - Action: Block | Limit, with down/up rate fields using the existing `parseRate`.
   - Trigger list:
     - On mobile data; On Wi‑Fi; While roaming;
     - For a duration / until a time (M3 `TimePicker`);
     - Schedule: day chips Mon–Sun plus start and end `TimePicker`s;
     - While the screen is off;
     - While in the background. Needs usage access; when it's missing, show `NoticeCard` + the existing "open usage access" action;
     - Data budget: daily/monthly, with the reset day for monthly and an amount field in MB/GB. Add a Kotlin `parseBytes` with a unit test, unless netcore `units.rs` already exposes one through uniffi.
3. **Badges.**
   - Apps list row: show `RuleBadge` "Blocked now" when `condBlocking`.
   - Rules list row: show "N conditions".
4. **`ForegroundWatcher.kt`.**
   - Runs only while all of these hold: the VPN is running, the screen is on, at least one enabled `Background` rule exists, and usage access is granted.
   - Every 2 s, polls `UsageStatsManager.queryEvents` for `ACTIVITY_RESUMED` / `MOVE_TO_FOREGROUND` and calls `ContextReporter.setForeground(pkg)`.
   - Stops when the conditions no longer hold.
5. **`BudgetNotifier.kt`.**
   - Called from the service's periodic update loop, at most every 30 s.
   - Reads `core.budgetStatus()`.
   - At 80 % or more: post "<App> has used 80 % of its <daily|monthly> budget".
   - At 100 % or more: post "<App> reached its budget and is blocked".
   - Post each once per (rule id, period start), remembered in SharedPreferences. Use the alerts channel.
6. **Tests.** Unit tests for the summary text builder, `parseBytes`, and the notifier's once-per-period logic (pure function).

---

## Batch C: new-app alert, backup, widget, history UI (wave 2)

This batch owns:
- `alerts/NewAppWatcher.kt` (new), `alerts/AlertActionReceiver.kt` (new);
- `widget/StatusWidget.kt` (new), `res/layout/widget_status.xml`, `res/xml/widget_status_info.xml`;
- `ui/UsageHistoryCard.kt` (new);
- backup exports in `crates/netandroid/src/lib.rs`;
- additions to `StatusScreen.kt`, `AppDetailScreen.kt` (one call), `MainActivity.kt` (open-app intent), `AndroidManifest.xml`, `NetWardenVpnService.kt` (wiring).

1. **New-app alert (#3).**
   - `NewAppWatcher`, run from the service periodic loop. It keeps the known package names in SharedPreferences.
   - On the first ever run, seed it with every installed package that has `INTERNET`, so nothing floods.
   - When a `snapshot.apps` row has traffic and a package not in the set (skip `system` and `uid:` keys): post on the alerts channel "<App> went online for the first time", with actions Block and Allow.
     - Block: `AlertActionReceiver` → `core.setBlocked(key, true)`.
     - Allow: dismiss.
     - Tap opens `MainActivity` with extra `open_app=<key>`, which navigates to that app's detail.
     - Mark the package known either way.
   - New setting in `Settings.kt` / StatusScreen: "Alert when a new app goes online", default on.
2. **Backup (#4).**
   - Rust:
     - `export_config() -> String`: JSON `{ "version": 1, "rules": RuleSet, "conditions": CondStore, "domains": DomainStore }`. Host list contents are excluded; only their URLs.
     - `import_config(json) -> Result<(), CoreError>`: validates the version and the parse, replaces all three stores, saves, applies and rebuilds the domain policy.
     - Round-trip unit test.
   - StatusScreen: "Back up rules" (`CreateDocument("application/json")`, default name `netwarden-rules-YYYY-MM-DD.json`) and "Restore rules" (`OpenDocument`).
   - Restore shows a confirmation dialog first: "Replaces all current rules". After restore, re-download the enabled host lists via `HostListDownloader`.
3. **Widget (#5).**
   - `AppWidgetProvider` with RemoteViews, 2x1, resizable, with a preview layout.
   - Shows the shield, "On · ↓ 1.2 MB/s" / "Off", and a toggle. The toggle uses the same logic as `VpnTileService.onClick`; it opens `MainActivity` when consent is needed.
   - Uses system dynamic colours on API 31+ (`@android:color/system_accent1_*`), with the teal fallback below that.
   - Updated by the service loop (throttle 5 s; skip when no widget ids) and on VPN start/stop.
4. **History UI (#8).**
   - `UsageHistoryCard(key: String?)`: a 7d | 30d segmented control and a Canvas bar chart of `dailyUsage(key, n)`.
   - Today's bar highlighted; day labels; the total for the range and "This month" total; tabular numbers.
   - Content description: "Last 7 days: 1.2 GB total, most on Tuesday (400 MB)".
   - Used in AppDetail (below the live chart) and StatusScreen (`key = null`, device total).

---

## Orchestrator merge notes

- Wave 1: F and D both add exports to `crates/netandroid/src/lib.rs` and edit `NetWardenVpnService.kt`, in separate places. Merge F first, then D.
- Wave 2: A and C both touch `AppDetailScreen.kt` (one call line each), `NetWardenVpnService.kt` (loop wiring) and the strings files. Merge A first, then C.
- After wave 2: Sonnet emulator test pass across all 11 features.
