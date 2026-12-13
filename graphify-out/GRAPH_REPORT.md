# Graph Report - netwarden  (2026-12-13)

## Corpus Check
- 197 files · ~131,169 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 52 file(s) not represented in the graph (top: .xml 28, (none) 5, .properties 3)

## Summary
- 3268 nodes · 7076 edges · 194 communities (120 shown, 74 thin omitted)
- Extraction: 96% EXTRACTED · 4% INFERRED · 0% AMBIGUOUS · INFERRED: 307 edges (avg confidence: 0.82)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `bc29250e`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- AddConditionSheet.kt
- ContextReporter.kt
- FakeNetCore
- ConditionsText.kt
- enforce.rs
- domains.rs
- icons.rs
- android/mod.rs
- MainViewModel
- Components.kt
- MainActivity.kt
- theme.rs
- OnboardingScreen.kt
- Android port plan
- ui/mod.rs
- AppDetailScreen.kt
- emu.sh
- engine.rs
- AppKey
- Extension
- conditions.rs
- StatusScreenTest.kt
- activity.rs
- vpn.rs
- Action
- ByteUnit
- macos/mod.rs
- settings_dialog.rs
- FakeDeviceInfo
- divert.rs
- state.rs
- StatusScreen.kt
- priority.rs
- NewAppWatcher.kt
- SettingsStore
- netandroid/src/lib.rs
- conns.rs
- AppsScreen.kt
- asc.py
- src/doctor.rs
- NetBackend
- HostListDownloader.kt
- RulesScreen.kt
- windows/mod.rs
- update.rs
- linux/mod.rs
- diag.rs
- netcli/src/lib.rs
- BudgetNotifier.kt
- UsageRow
- r
- Ctx
- ui/doctor.rs
- etw.rs
- AppDetailScreenTest.kt
- nl.rs
- Filter
- DeviceInfo
- UsageHistoryCard
- NetWardenVpnService
- ScreenshotTest
- Limiter
- NetCore
- CargoBuildTask
- linux/shaper.rs
- steps
- extra_views.rs
- info_view.rs
- AppsScreen
- RulesScreen
- WHAT
- procs.rs
- mutations_context_and_expiry_update_the_overlay_and_store
- Cmd
- Engine
- TokenBucket
- SortCol
- StatusScreen
- DomainsViewModel
- StatusWidget.kt
- Health
- Check
- AddCmd
- dns.rs
- Trigger
- base
- Col
- VpnPrefs
- History
- icmp.rs
- Google Play Console Declarations & Justifications
- Proto
- src/shaper.rs
- Policy
- FeatureState
- fsuser.rs
- jobs
- properties
- backup.rs
- app_key
- DailyLedger
- VpnTileService.kt
- ConditionsSection.kt
- cli.rs
- ForegroundWatcher.kt
- env
- with
- Kind
- relay
- flow_loop
- .onCreate
- NetCore
- Mode
- adapters.rs
- Rules
- NetWarden
- RulesCmd
- Handle
- NetWardenProxy
- linux-e2e.sh
- NetWardenApp
- BootReceiver.kt
- NetWardenVpnService.kt
- Feature
- Level
- super
- release
- project.yml
- Android pass 3: plan and parallel groups
- parse_packet
- macos
- version
- on
- src/lib.rs
- NetWarden Linux Icon
- NetWarden icon: turquoise shield with pulse waveform on dark background
- Provider.swift
- NEProviderClasses
- netcore
- Handle
- run.sh
- dependencies
- Cross-user policy overwrite
- android-port.md
- a-onboarding.yaml
- b-vpn-tile-notification.yaml
- c-revoked.yaml
- d-new-app-alert.yaml
- e-backup-restore.yaml
- f-conditions.yaml
- g-domains.yaml
- h-widget.yaml
- NetWarden macOS app icon
- Conntrack mark generation
- macos/build.sh
- release.sh
- icons.sh
- dummy-app/build.sh
- Backlog scratchpad
- Shared CLI architecture
- stream.sh
- Always-on relay outage
- Other traffic row
- 194848_d3db.md
- 211138_d257.md
- 225115_659e.md
- 235939_9917.md
- 013541_f4ae.md
- 035444_95e5.md
- 041335_bb86.md
- 122928_39bf.md
- ci-version.sh
- Roboto Flex SIL OFL license
- Live rule edits and single enforcer
- Enforcement policy lease
- Relay file descriptor limit
- Non-admin extension disable
- uniffi-bindgen
- Two network extension providers and nettop bridge
- 151214_12b2.md
- 151627_211b.md

## God Nodes (most connected - your core abstractions)
1. `Action` - 54 edges
2. `FakeNetCore` - 53 edges
3. `Engine` - 52 edges
4. `Shared` - 44 edges
5. `MainViewModel` - 44 edges
6. `AppKey` - 38 edges
7. `NetWardenApp` - 36 edges
8. `Dir` - 34 edges
9. `Policy` - 34 edges
10. `NetBackend` - 33 edges

## Surprising Connections (you probably didn't know these)
- `WHAT` --references--> `NetWardenVpnService`  [INFERRED]
  .memories/2026-11-30/192242_c3a7.md → android/app/src/main/kotlin/me/anisabdellatif/netwarden/vpn/NetWardenVpnService.kt
- `Android feature expansion: 11 features planned in 4 batches` --references--> `ContextReporter`  [INFERRED]
  .memories/2026-12-01/033721_e177.md → android/app/src/main/kotlin/me/anisabdellatif/netwarden/vpn/ContextReporter.kt
- `WHAT` --references--> `MainActivity`  [INFERRED]
  .memories/2026-11-30/192242_c3a7.md → android/app/src/main/kotlin/me/anisabdellatif/netwarden/ui/MainActivity.kt
- `WHAT` --references--> `NetWardenApp`  [INFERRED]
  .memories/2026-11-30/192242_c3a7.md → android/app/src/main/kotlin/me/anisabdellatif/netwarden/NetWardenApp.kt
- `WHAT` --references--> `CargoBuildTask`  [INFERRED]
  .memories/2026-11-30/192242_c3a7.md → android/app/build.gradle.kts

## Import Cycles
- 2-file cycle: `crates/netandroid/src/conditions.rs -> crates/netandroid/src/lib.rs -> crates/netandroid/src/conditions.rs`
- 2-file cycle: `crates/netandroid/src/domains.rs -> crates/netandroid/src/lib.rs -> crates/netandroid/src/domains.rs`
- 2-file cycle: `crates/netcore/src/engine.rs -> crates/netcore/src/lib.rs -> crates/netcore/src/engine.rs`
- 2-file cycle: `crates/netcore/src/lib.rs -> crates/netcore/src/rules.rs -> crates/netcore/src/lib.rs`
- 2-file cycle: `crates/netplatform/src/lib.rs -> crates/netplatform/src/macos/mod.rs -> crates/netplatform/src/lib.rs`
- 3-file cycle: `crates/netcore/src/backend.rs -> crates/netcore/src/rules.rs -> crates/netcore/src/lib.rs -> crates/netcore/src/backend.rs`
- 3-file cycle: `crates/netcore/src/engine.rs -> crates/netcore/src/rules.rs -> crates/netcore/src/lib.rs -> crates/netcore/src/engine.rs`
- 3-file cycle: `crates/netcore/src/ledger.rs -> crates/netcore/src/rules.rs -> crates/netcore/src/lib.rs -> crates/netcore/src/ledger.rs`
- 4-file cycle: `crates/netcore/src/backend.rs -> crates/netcore/src/rules.rs -> crates/netcore/src/lib.rs -> crates/netcore/src/engine.rs -> crates/netcore/src/backend.rs`
- 4-file cycle: `crates/netcore/src/engine.rs -> crates/netcore/src/ledger.rs -> crates/netcore/src/rules.rs -> crates/netcore/src/lib.rs -> crates/netcore/src/engine.rs`

## Hyperedges (group relationships)
- **Play submission declarations** — android_play_vpn_decl, android_play_qap, android_play_fgs, android_play_data_safety [INFERRED 0.85]
- **Android test stack** — android_testing_roborazzi, android_scripts_emu, android_testing_snapshot, android_flows_readme_flows [INFERRED 0.85]

## Communities (194 total, 74 thin omitted)

### Community 0 - "AddConditionSheet.kt"
Cohesion: 0.06
Nodes (8): AddConditionSheet(), ChoiceChip(), RateField(), TimeButton(), AppDomainsSection(), DomainAction(), DomainInput(), nextClockTimeUnix()

### Community 1 - "ContextReporter.kt"
Cohesion: 0.14
Nodes (5): ContextReporter, networkKind(), withNetwork(), ContextReporterTest, Android feature expansion: 11 features planned in 4 batches

### Community 2 - "FakeNetCore"
Cohesion: 0.05
Nodes (3): FakeNetCore, SetBlockedCall, SetLimitCall

### Community 3 - "ConditionsText.kt"
Cohesion: 0.08
Nodes (11): AndroidCondFormat, CondFormat, conditionSummary(), daysText(), formatMinute(), limitText(), parseBytes(), ConditionsTextTest (+3 more)

### Community 4 - "enforce.rs"
Cohesion: 0.05
Nodes (43): alive(), CTA_MARK, DENY, Enforcer, FIRST, FREE, ids_stay_stable_across_rule_changes(), LOCAL4 (+35 more)

### Community 5 - "domains.rs"
Cohesion: 0.12
Nodes (15): invalid(), atomic_write(), DnsStats, DomainRule, DomainStore, HostList, HostSeen, message() (+7 more)

### Community 6 - "icons.rs"
Cohesion: 0.05
Nodes (23): AppIcon, Apps, best(), BIN_DIRS, btop_if_installed(), data_dirs(), Entry, entry() (+15 more)

### Community 7 - "android/mod.rs"
Cohesion: 0.07
Nodes (25): android_backend_basics(), AndroidShim, dns_counters(), domain_blocked(), DummyShim, flow_bytes(), host_for_flow(), recent_hosts() (+17 more)

### Community 8 - "MainViewModel"
Cohesion: 0.07
Nodes (7): AppSort, Name, Rate, Total, MainUiState, MainViewModel, PollData

### Community 9 - "Components.kt"
Cohesion: 0.10
Nodes (15): AppIcon(), AppIconCache, AppIconKey, BadgeTone, Blocked, Limited, Paused, ComponentsPreview() (+7 more)

### Community 10 - "MainActivity.kt"
Cohesion: 0.05
Nodes (10): AppDetailRoute, AppsRoute, EmptyDetailPlaceholder(), ListDetailPlaceholderPreview(), NavDestination, OnboardingRoute, RulesRoute, StatusRoute (+2 more)

### Community 11 - "theme.rs"
Cohesion: 0.08
Nodes (33): ACCENT, app_color(), apply(), BG, CELL, CELL_HI, DENY, DIM (+25 more)

### Community 12 - "OnboardingScreen.kt"
Cohesion: 0.08
Nodes (6): OnboardingFeatureRow(), OnboardingIllustration(), OnboardingScreen(), OnboardingScreenPreview(), TrafficChart(), TrafficChartPreview()

### Community 13 - "Android port plan"
Cohesion: 0.06
Nodes (36): netplatform::android AndroidBackend, Android port plan, AndroidShim / PlatformShim, App identity mapping (uid to package), Architecture, Compose UI (Apps, AppDetail screens), Contracts, Conventions (state of the art, Nov 2026) (+28 more)

### Community 14 - "ui/mod.rs"
Cohesion: 0.07
Nodes (24): ResetTotals, SetBlocker, SetLimiter, SetPriorities, DEFAULT_LIMIT_BPS, Desktop, ICONS_PER_FRAME, NetWardenApp (+16 more)

### Community 15 - "AppDetailScreen.kt"
Cohesion: 0.13
Nodes (8): AppDetailScreen(), AppDetailScreenWidePreview(), ConnectionsSection(), LimitItem(), LiveTrafficCard(), NoticesSection(), RulesCard(), StatTile()

### Community 16 - "emu.sh"
Cohesion: 0.10
Nodes (36): adb_bridge.py HTTP bridge, Dummy Net test app, Dummy app, Flows, lib/fresh.yaml, Gotchas, Maestro flows (Android), Run (+28 more)

### Community 17 - "engine.rs"
Cohesion: 0.19
Nodes (16): broken_rules_are_kept_aside(), BUSY, clock_seconds(), CLOSED, daily_usage_survives_totals_reset_and_reload(), engine(), heartbeats_only_when_enforcing_and_every_heartbeat_period(), LINGER (+8 more)

### Community 18 - "AppKey"
Cohesion: 0.07
Nodes (33): app_keys_follow_the_platform_case_rules(), AppKey, AppPolicy, CapacityMode, Delay, Manual, Peak, Dir (+25 more)

### Community 19 - "Extension"
Cohesion: 0.09
Nodes (6): AppKit, appIcon(), Extension, isAdmin(), onMain(), SystemExtensions

### Community 20 - "conditions.rs"
Cohesion: 0.18
Nodes (24): active(), budget_usage(), budget_uses_local_day_and_monthly_reset(), BudgetPeriod, Daily, Monthly, BudgetStatus, civil_from_days() (+16 more)

### Community 22 - "activity.rs"
Cohesion: 0.16
Nodes (20): FwAction, Allow, Deny, app_icon(), bytes_or_blank(), dot(), filter_row(), fw_cell() (+12 more)

### Community 23 - "vpn.rs"
Cohesion: 0.14
Nodes (22): account_dns(), close_tcp(), dns_exchange(), dns_servers(), FALLBACK, handle_tcp(), handle_udp(), now_secs() (+14 more)

### Community 24 - "Action"
Cohesion: 0.07
Nodes (33): applications(), blocker(), Item, items(), name_cell(), Action, AddRule, DeleteRules (+25 more)

### Community 25 - "ByteUnit"
Cohesion: 0.08
Nodes (25): auto_unit(), ByteUnit, .ALL, Bit, .BITS, Byte, .BYTES, Gbit (+17 more)

### Community 26 - "macos/mod.rs"
Cohesion: 0.07
Nodes (22): bundle_name(), bundle_names(), computer_name(), EXTENSION_ID, extension_state(), health_checks(), HOST, ICON_SIZE (+14 more)

### Community 27 - "settings_dialog.rs"
Cohesion: 0.12
Nodes (23): caption(), caption_bar(), check(), CLIENT, FIELD_H, fixed_button(), fixed_combo(), fixed_field() (+15 more)

### Community 28 - "FakeDeviceInfo"
Cohesion: 0.15
Nodes (3): FakeDeviceInfo, FakeSettings, MainViewModelTest

### Community 29 - "divert.rs"
Cohesion: 0.08
Nodes (25): CloseFn, DLL_NAME, EVENT_FLOW_DELETED, EVENT_FLOW_ESTABLISHED, FLAG_RECV_ONLY, FLAG_SNIFF, INVALID, LAYER_FLOW (+17 more)

### Community 30 - "state.rs"
Cohesion: 0.08
Nodes (17): chunk_size_limits(), Counters, counters_drain_and_reset(), delay_limits(), domain_rules_respect_app_and_label_boundaries(), flow_bytes_tracks_open_flow(), FlowInfo, HostCache (+9 more)

### Community 31 - "StatusScreen.kt"
Cohesion: 0.11
Nodes (4): FeatureRow(), FeatureStatusPill(), PillStyle, StatusScreenDarkPreview()

### Community 32 - "priority.rs"
Cohesion: 0.12
Nodes (20): ACTIVE, allocate(), Caps, Controller, delay_mode_rebases_on_route_change(), differs(), differs_ignores_small_moves(), dns_rtt() (+12 more)

### Community 35 - "netandroid/src/lib.rs"
Cohesion: 0.10
Nodes (21): AppInfo, AppRow, BITS, Connection, Direction, Both, Down, Up (+13 more)

### Community 36 - "conns.rs"
Cohesion: 0.11
Nodes (7): connections(), ERROR_INSUFFICIENT_BUFFER, NO_ERROR, port(), read_table(), tcp_state(), v4()

### Community 37 - "AppsScreen.kt"
Cohesion: 0.18
Nodes (10): AppRowItem(), AppsContent(), AppsScreenVpnOffNoUsagePreview(), EmptyAppsState(), ErrorBanner(), HeroCardOff(), HeroCardOn(), SearchPill() (+2 more)

### Community 38 - "asc.py"
Cohesion: 0.13
Nodes (6): H, b64(), call(), der_to_raw(), profiles(), token()

### Community 39 - "src/doctor.rs"
Cohesion: 0.11
Nodes (26): BY_IP, BY_IP6, connect(), dns(), DNS_NAME, http(), HTTP_HOST, internet() (+18 more)

### Community 40 - "NetBackend"
Cohesion: 0.11
Nodes (4): BackendStatus, Unavailable, NetBackend, NullBackend

### Community 41 - "HostListDownloader.kt"
Cohesion: 0.07
Nodes (7): HostListDownloader, FilterInputStream, HostListDownloaderTest, Main, Runnable, Runnable, Vpn

### Community 42 - "RulesScreen.kt"
Cohesion: 0.08
Nodes (6): RuleFilter, All, Blocked, Limited, RulesBanner(), RulesScreenPreview()

### Community 43 - "windows/mod.rs"
Cohesion: 0.11
Nodes (5): BackendOptions, search_dirs(), Lease, watchdog(), WindowsBackend

### Community 44 - "update.rs"
Cohesion: 0.08
Nodes (40): apply(), asset(), brew(), cask(), CHECKS, clean(), cmd(), EVERY (+32 more)

### Community 45 - "linux/mod.rs"
Cohesion: 0.12
Nodes (14): HEARTBEAT, LEASE, NetworkInterface, PollResult, ProcInfo, TrafficSample, adapter_totals(), counts_own_download_after_baseline() (+6 more)

### Community 46 - "diag.rs"
Cohesion: 0.14
Nodes (14): comm(), exe(), find(), INET_DIAG_INFO, owners(), owners_in(), parse(), sees_own_connection_with_bytes_and_owner() (+6 more)

### Community 48 - "netcli/src/lib.rs"
Cohesion: 0.13
Nodes (5): feature_json(), feature_text(), main(), rule_json(), status_text()

### Community 49 - "BudgetNotifier.kt"
Cohesion: 0.16
Nodes (8): BudgetAlert, BudgetEvaluation, BudgetLevel, Reached, Warn, BudgetNotifier, evaluateBudgets(), BudgetNotifierTest

### Community 50 - "UsageRow"
Cohesion: 0.08
Nodes (3): UsageRow, UsageStatsReader, AndroidDeviceInfo

### Community 52 - "Ctx"
Cohesion: 0.22
Nodes (7): parse_rate(), Ctx, file_name(), resolve_app(), row(), table(), create_backend()

### Community 53 - "ui/doctor.rs"
Cohesion: 0.13
Nodes (8): network_checks(), AUTO_REPORT_EVERY, Doctor, EVERY, show(), Snapshot, snapshot(), State

### Community 54 - "etw.rs"
Cohesion: 0.11
Nodes (8): Counters, EtwMonitor, IN_EVENTS, KERNEL_NETWORK, KEYWORDS, LOCAL_PSEUDO_PID, OUT_EVENTS, SESSION_NAME

### Community 56 - "nl.rs"
Cohesion: 0.18
Nodes (9): open(), align(), attr(), attrs(), message(), messages(), round_trip(), Socket (+1 more)

### Community 59 - "UsageHistoryCard"
Cohesion: 0.16
Nodes (9): Bars(), DayLabels(), monthTotal(), rememberUsageLoader(), summarize(), Total(), UsageHistoryCard(), UsageSummary (+1 more)

### Community 62 - "Limiter"
Cohesion: 0.27
Nodes (3): Limiter, net_loop(), scheduler_loop()

### Community 63 - "NetCore"
Cohesion: 0.23
Nodes (3): ensure_blocker_on(), NetCore, test_facade()

### Community 65 - "linux/shaper.rs"
Cohesion: 0.16
Nodes (17): Limits, remove_leftover_table(), run(), default_devs(), del_class(), del_filter(), finds_default_route_devices(), handle() (+9 more)

### Community 66 - "steps"
Cohesion: 0.35
Nodes (13): steps, steps, steps, steps, id, if, name, run (+5 more)

### Community 67 - "extra_views.rs"
Cohesion: 0.13
Nodes (19): filters(), mib_bytes(), network_traffic(), networks(), priorities(), quotas(), SavedViews, Views (+11 more)

### Community 68 - "info_view.rs"
Cohesion: 0.12
Nodes (18): axis_label(), draw(), nice_max(), SPANS, time_label(), cell(), CELL_H, CELL_W (+10 more)

### Community 71 - "WHAT"
Cohesion: 0.13
Nodes (6): AndroidShim, Android build, Rust integration, Application, and VpnService, HOW, IMPACT, WHAT, WHY

### Community 72 - "procs.rs"
Cohesion: 0.08
Nodes (7): PATH_TTL, PathCache, process_path(), RPC_C_AUTHN_WINNT, WfpBlocker, wide(), win_err()

### Community 73 - "mutations_context_and_expiry_update_the_overlay_and_store"
Cohesion: 0.25
Nodes (5): CondStore, DayUsage, mutations_context_and_expiry_update_the_overlay_and_store(), NetCore, now_unix()

### Community 74 - "Cmd"
Cohesion: 0.11
Nodes (18): Cli, Cmd, Apps, Doctor, Monitor, Policy, Priority, Rules (+10 more)

### Community 76 - "TokenBucket"
Cohesion: 0.21
Nodes (3): TokenBucket, .currentRate, paced()

### Community 77 - "SortCol"
Cohesion: 0.13
Nodes (14): SortCol, Conns, FwIn, FwOut, LimitIn, LimitOut, Name, Priority (+6 more)

### Community 78 - "StatusScreen"
Cohesion: 0.32
Nodes (3): StatusScreenTest, AppSettings, StatusScreen()

### Community 79 - "DomainsViewModel"
Cohesion: 0.09
Nodes (4): ConditionsViewModel, State, DomainsViewModel, State

### Community 81 - "Health"
Cohesion: 0.13
Nodes (3): Health, Window, Provider

### Community 82 - "Check"
Cohesion: 0.35
Nodes (12): Check, crash_reports(), diagnostics(), dns_servers(), extensions(), out(), parses_system_output(), proxy() (+4 more)

### Community 83 - "AddCmd"
Cohesion: 0.15
Nodes (16): AddCmd, Allow, Block, Limit, Priority, ConnDir, Both, In (+8 more)

### Community 84 - "dns.rs"
Cohesion: 0.28
Nodes (13): ANSWER, answers(), blocked_reply(), matches_reply(), name(), parse_answers(), parse_query(), Query (+5 more)

### Community 85 - "Trigger"
Cohesion: 0.15
Nodes (13): NetKind, Cellular, Offline, Other, Wifi, Trigger, Background, Budget (+5 more)

### Community 86 - "base"
Cohesion: 0.12
Nodes (16): CODE_SIGN_ENTITLEMENTS, CODE_SIGN_STYLE, CURRENT_PROJECT_VERSION, DEVELOPMENT_TEAM, ENABLE_HARDENED_RUNTIME, ENABLE_USER_SCRIPT_SANDBOXING, LIBRARY_SEARCH_PATHS, MARKETING_VERSION (+8 more)

### Community 87 - "Col"
Cohesion: 0.08
Nodes (29): activity_and_chart_preferences_round_trip(), ChartStream, Both, Download, Upload, Col, .ALL, Conns (+21 more)

### Community 89 - "History"
Cohesion: 0.13
Nodes (11): AppStats, SavedApp, SavedTotals, History, HISTORY_BUCKET_SECONDS, HISTORY_BUCKETS, history_buckets_are_two_seconds(), meter_averages_closed_slots() (+3 more)

### Community 90 - "icmp.rs"
Cohesion: 0.38
Nodes (8): checksum(), icmpv6_checksum(), is_echo_request(), make_reply(), test_checksum_known_packet(), test_non_echo_rejected(), test_v4_reply_id_restore_and_checksum(), test_v6_checksum_verifies_with_pseudo_header()

### Community 92 - "Google Play Console Declarations & Justifications"
Cohesion: 0.14
Nodes (13): 1. VpnService Declaration, 2. QUERY_ALL_PACKAGES Justification, 3. PACKAGE_USAGE_STATS Justification, 4. Foreground Service Declaration (`specialUse`), 5. Data Safety Form Answers, 6. Pre-Submission Checklist, Architecture & Privacy, Core Purpose (+5 more)

### Community 93 - "Proto"
Cohesion: 0.22
Nodes (14): ConnInfo, Proto, Tcp, Udp, counter_drop_is_not_a_spike(), Differ, diffs_counters(), OUT (+6 more)

### Community 94 - "src/shaper.rs"
Cohesion: 0.20
Nodes (9): holds_the_rate(), MAX_BACKLOG, MAX_CREDIT, MAX_QUEUED_PACKETS, MIN_DELAY, overload_drops_instead_of_bursting(), small_lag_passes_and_credit_is_capped(), VirtualClock (+1 more)

### Community 95 - "Policy"
Cohesion: 0.10
Nodes (4): Policy, AndroidBackend, policy_changed(), LinuxBackend

### Community 96 - "FeatureState"
Cohesion: 0.16
Nodes (9): FeatureState, Active, Idle, NeedsAdmin, heading(), show(), feature_badge(), card() (+1 more)

### Community 97 - "fsuser.rs"
Cohesion: 0.16
Nodes (10): enforcer_lock_is_exclusive(), EnforcerLock, LockHandle, as_user(), Fs, invoking_user(), is_root(), is_roots() (+2 more)

### Community 98 - "jobs"
Cohesion: 0.15
Nodes (12): runs-on, env, CARGO_TERM_COLOR, jobs, android, linux, windows, needs (+4 more)

### Community 99 - "properties"
Cohesion: 0.18
Nodes (12): path, properties, info, info, CFBundleDisplayName, CFBundleIconFile, CFBundlePackageType, CFBundleShortVersionString (+4 more)

### Community 100 - "backup.rs"
Cohesion: 0.24
Nodes (5): Backup, core(), export_import_round_trip(), NetCore, VERSION

### Community 101 - "app_key"
Cohesion: 0.29
Nodes (8): format_rate(), app_rows(), AppRow, describe(), rate_text(), rows_text(), speed_text(), app_key()

### Community 102 - "DailyLedger"
Cohesion: 0.24
Nodes (4): DailyLedger, retention_counts_calendar_days_and_offset_handles_epoch(), RETENTION_DAYS, sums_by_app_and_fills_empty_days()

### Community 105 - "cli.rs"
Cohesion: 0.32
Nodes (5): add_list_and_policy(), concurrent_adds_all_survive(), edit_round_trip(), Env, errors_exit_1()

### Community 107 - "env"
Cohesion: 0.18
Nodes (11): ASC_ISSUER_ID, ASC_KEY_ID, ASC_KEY_P8, ASC_KEY_PATH, CERT_P12, CERT_PASSWORD, GH_TOKEN, TAP_TOKEN (+3 more)

### Community 108 - "with"
Cohesion: 0.29
Nodes (7): with, distribution, fetch-depth, java-version, key, name, path

### Community 109 - "Kind"
Cohesion: 0.20
Nodes (9): Kind, Background, Budget, Cellular, Roaming, Schedule, ScreenOff, Until (+1 more)

### Community 111 - "flow_loop"
Cohesion: 0.39
Nodes (3): flow_addresses_decode(), flow_loop(), WdAddress

### Community 114 - "Mode"
Cohesion: 0.25
Nodes (8): CapacityMode, Mode, Delay, Manual, Peak, PrioCmd, Mode, Show

### Community 115 - "adapters.rs"
Cohesion: 0.17
Nodes (3): IF_TYPE_SOFTWARE_LOOPBACK, interfaces(), totals()

### Community 116 - "Rules"
Cohesion: 0.42
Nodes (4): Darwin, AppRule, Rules, Pair

### Community 117 - "NetWarden"
Cohesion: 0.22
Nodes (9): platform, preBuildScripts, scheme, settings, type, basedOnDependencyAnalysis, name, script (+1 more)

### Community 119 - "RulesCmd"
Cohesion: 0.25
Nodes (8): RulesCmd, Add, Clear, Disable, Enable, List, Rm, Weight

### Community 120 - "Handle"
Cohesion: 0.29
Nodes (3): Handle, POLICY_VERSION, START_INSTANT

### Community 121 - "NetWardenProxy"
Cohesion: 0.29
Nodes (8): sources, platform, settings, sources, type, buildPhase, path, NetWardenProxy

### Community 122 - "linux-e2e.sh"
Cohesion: 0.43
Nodes (7): check(), down(), inb(), NETWARDEN_CONFIG_DIR, say(), linux-e2e.sh script, up()

### Community 126 - "Feature"
Cohesion: 0.33
Nodes (5): Feature, Active, Idle, NeedsAdmin, Unavailable

### Community 127 - "Level"
Cohesion: 0.33
Nodes (6): Level, Critical, High, Low, Normal, Priority

### Community 128 - "super"
Cohesion: 0.29
Nodes (6): is_local(), integer(), parse_sni(), record_end(), take(), vector()

### Community 129 - "release"
Cohesion: 0.29
Nodes (7): release, contents, environment, if, needs, permissions, runs-on

### Community 130 - "project.yml"
Cohesion: 0.29
Nodes (6): macOS, name, options, deploymentTarget, settings, targets

### Community 131 - "Android pass 3: plan and parallel groups"
Cohesion: 0.29
Nodes (6): Android pass 3: plan and parallel groups, Group 1 (running), Group 2 (after group 1), Group 3, Group 4, Not delegated / dropped

### Community 132 - "parse_packet"
Cohesion: 0.29
Nodes (5): FlowKey, parse_packet(), parses_ipv4_tcp(), parses_ipv6_options_and_first_fragment(), unmap()

### Community 133 - "macos"
Cohesion: 0.33
Nodes (6): SIGNED, macos, env, environment, needs, runs-on

### Community 134 - "version"
Cohesion: 0.50
Nodes (4): version, version, outputs, runs-on

### Community 135 - "on"
Cohesion: 0.33
Nodes (6): on, pull_request, push, workflow_dispatch, branches, tags

### Community 136 - "src/lib.rs"
Cohesion: 0.43
Nodes (4): crash_reports(), netwarden_cli(), netwarden_main(), run()

### Community 137 - "NetWarden Linux Icon"
Cohesion: 0.40
Nodes (5): NetWarden Linux Icon, Pulse Waveform, Pulse Waveform, Turquoise Shield, Shield and Pulse Icon

### Community 138 - "NetWarden icon: turquoise shield with pulse waveform on dark background"
Cohesion: 0.50
Nodes (5): NetWarden icon: turquoise shield with pulse waveform on dark background, Pulse trace inside shield, Activity-monitoring pulse waveform, Protective shield motif, Teal shield outline

### Community 139 - "Provider.swift"
Cohesion: 0.25
Nodes (4): Foundation, Network, NetworkExtension, os.log

### Community 140 - "NEProviderClasses"
Cohesion: 0.40
Nodes (5): com.apple.networkextension.app-proxy, com.apple.networkextension.filter-data, NEMachServiceName, NEProviderClasses, NetworkExtension

### Community 141 - "netcore"
Cohesion: 0.80
Nodes (5): netandroid, netcli, netcore, netplatform, netwarden

### Community 143 - "run.sh"
Cohesion: 0.50
Nodes (3): MAESTRO_CLI_ANALYSIS_NOTIFICATION_DISABLED, MAESTRO_CLI_NO_ANALYTICS, run.sh script

### Community 145 - "dependencies"
Cohesion: 0.50
Nodes (4): embed, framework, target, dependencies

### Community 146 - "Cross-user policy overwrite"
Cohesion: 0.67
Nodes (4): Cross-user policy overwrite, Per-user policy file design, Network extension sandbox file denial, Admin-gated macOS policy changes

### Community 147 - "android-port.md"
Cohesion: 0.50
Nodes (3): Goal, Key decisions (see android/PLAN.md), Status

### Community 156 - "NetWarden macOS app icon"
Cohesion: 0.67
Nodes (3): Activity waveform, NetWarden macOS app icon, Protective shield

## Knowledge Gaps
- **240 isolated node(s):** `Wifi`, `Cellular`, `Other`, `Offline`, `Daily` (+235 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1058 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **74 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `TokenBucket` connect `TokenBucket` to `Rules`?**
  _High betweenness centrality (0.065) - this node is a cross-community bridge._
- **Are the 11 inferred relationships involving `FakeNetCore` (e.g. with `.actionsCallCoreWithRightArgumentsAndTriggerRefresh()` and `.errorIsStampedOnceAndKeepsItsFirstTimeAndNewErrorGetsNewTime()`) actually correct?**
  _`FakeNetCore` has 11 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Wifi`, `Cellular`, `Other` to the rest of the system?**
  _240 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `AddConditionSheet.kt` be split into smaller, more focused modules?**
  _Cohesion score 0.06219426974143955 - nodes in this community are weakly interconnected._
- **Why does `ConnInfo` connect `Proto` to `conns.rs`, `parse_packet`, `linux/mod.rs`, `engine.rs`, `AppKey`, `activity.rs`, `History`, `divert.rs`, `state.rs`?**
  _High betweenness centrality (0.041) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Engine` (e.g. with `Caps` and `Controller`) actually correct?**
  _`Engine` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Should `ContextReporter.kt` be split into smaller, more focused modules?**
  _Cohesion score 0.13793103448275862 - nodes in this community are weakly interconnected._