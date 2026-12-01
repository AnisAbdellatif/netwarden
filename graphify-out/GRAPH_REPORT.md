# Graph Report - graphify-update  (2026-12-01)

## Corpus Check
- 190 files · ~121,864 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 53 file(s) not represented in the graph (top: .xml 28, (none) 6, .properties 3)

## Summary
- 3068 nodes · 6564 edges · 187 communities (112 shown, 75 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 218 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `17e4d97d`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- divert.rs
- Dir
- update.rs
- procs.rs
- enforce.rs
- theme.rs
- Extension
- ByteUnit
- apps.rs
- priority.rs
- Action
- netcli/src/lib.rs
- activity.rs
- conns.rs
- ui/mod.rs
- linux/mod.rs
- Engine
- windows/mod.rs
- icons.rs
- diag.rs
- settings_dialog.rs
- NetBackend
- etw.rs
- Ctx
- engine.rs
- nl.rs
- Filter
- info_view.rs
- rules_view.rs
- extra_views.rs
- macos/mod.rs
- state.rs
- DomainsViewModel
- Cmd
- FakeNetCore
- Policy
- nettop.rs
- TCPRelay
- Provider
- android/mod.rs
- UDPRelay
- with
- base
- asc.py
- lists.rs
- AddConditionSheet.kt
- ConditionsText.kt
- properties
- meter.rs
- jobs
- env
- domains.rs
- Mode
- MainViewModel
- adapters.rs
- TokenBucket
- NetWarden
- SortCol
- vpn.rs
- NetWardenProxy
- OnboardingScreen.kt
- linux-e2e.sh
- Level
- egui
- release
- project.yml
- macos
- on
- StatusScreen.kt
- NetWarden Linux Icon
- NetWarden icon: turquoise shield with pulse waveform on dark background
- paced
- NEProviderClasses
- settings.rs
- steps
- dependencies
- Cross-user policy overwrite
- netcore
- NetWarden macOS app icon
- Conntrack mark generation
- macos/build.sh
- release.sh
- icons.sh
- Backlog scratchpad
- Shared CLI architecture
- stream.sh
- Always-on relay outage
- Other traffic row
- Android port plan
- ci-version.sh
- Live rule edits and single enforcer
- Enforcement policy lease
- Relay file descriptor limit
- Non-admin extension disable
- Two network extension providers and nettop bridge
- Beta release channel
- HostListDownloader.kt
- MainActivity.kt
- ScreenshotTest.kt
- Components.kt
- conditions.rs
- FakeDeviceInfo
- AppDetailScreen.kt
- ContextReporter.kt
- StatusScreen
- AppsScreen.kt
- netandroid/src/lib.rs
- AppsScreen
- BudgetNotifier.kt
- RulesScreen
- UsageHistoryCard
- UsageRow
- NetWardenVpnService.kt
- mutations_context_and_expiry_update_the_overlay_and_store
- ConditionsSection.kt
- AndroidDeviceInfo
- NetWardenVpnService
- NetCore
- CargoBuildTask
- WHAT
- linux/shaper.rs
- AppDetailScreenTest.kt
- emu.sh
- dns.rs
- hashmap
- StatusWidget.kt
- icmp.rs
- NewAppWatcher.kt
- VpnPrefs
- Google Play Console Declarations & Justifications
- NetWardenApp
- super
- DailyLedger
- cli.rs
- VpnTileService.kt
- Kind
- NetCore
- AndroidBackend
- OnboardingScreenTest.kt
- .onCreate
- ForegroundWatcher.kt
- FeatureRow
- Emulator: `scripts/emu.sh`
- AndroidShim
- BootReceiver.kt
- Maestro flows (Android)
- Feature
- Priority
- sni.rs
- Android pass 3: plan and parallel groups
- RuleFilter
- run.sh
- AppIcon
- android-port.md
- a-onboarding.yaml
- b-vpn-tile-notification.yaml
- c-revoked.yaml
- d-new-app-alert.yaml
- e-backup-restore.yaml
- f-conditions.yaml
- g-domains.yaml
- h-widget.yaml
- VPN
- dummy-app/build.sh
- 194848_d3db.md
- 211138_d257.md
- 225115_659e.md
- 235939_9917.md
- 013541_f4ae.md
- 035444_95e5.md
- 041335_bb86.md
- 122928_39bf.md
- uniffi-bindgen

## God Nodes (most connected - your core abstractions)
1. `FakeNetCore` - 53 edges
2. `Engine` - 50 edges
3. `Action` - 49 edges
4. `Shared` - 44 edges
5. `MainViewModel` - 43 edges
6. `AppKey` - 38 edges
7. `Policy` - 34 edges
8. `Dir` - 33 edges
9. `NetWardenApp` - 33 edges
10. `NetWardenVpnService` - 32 edges

## Surprising Connections (you probably didn't know these)
- `WHAT` --references--> `CargoBuildTask`  [INFERRED]
  .memories/2026-11-30/192242_c3a7.md → android/app/build.gradle.kts
- `WHAT` --references--> `UniffiBindingsTask`  [INFERRED]
  .memories/2026-11-30/192242_c3a7.md → android/app/build.gradle.kts
- `WHAT` --references--> `NetWardenApp`  [INFERRED]
  .memories/2026-11-30/192242_c3a7.md → android/app/src/main/kotlin/me/anisabdellatif/netwarden/NetWardenApp.kt
- `WHAT` --references--> `MainActivity`  [INFERRED]
  .memories/2026-11-30/192242_c3a7.md → android/app/src/main/kotlin/me/anisabdellatif/netwarden/ui/MainActivity.kt
- `Android UI: Redesign Fix Round 1` --references--> `EmptyDetailPlaceholder()`  [INFERRED]
  .memories/2026-12-01/013333_cd86.md → android/app/src/main/kotlin/me/anisabdellatif/netwarden/ui/MainActivity.kt

## Import Cycles
- 2-file cycle: `crates/netplatform/src/lib.rs -> crates/netplatform/src/macos/mod.rs -> crates/netplatform/src/lib.rs`
- 2-file cycle: `crates/netandroid/src/domains.rs -> crates/netandroid/src/lib.rs -> crates/netandroid/src/domains.rs`

## Communities (187 total, 75 thin omitted)

### Community 0 - "divert.rs"
Cohesion: 0.06
Nodes (38): Bucket, CloseFn, describe_open_error(), DLL_NAME, EVENT_FLOW_DELETED, EVENT_FLOW_ESTABLISHED, FLAG_RECV_ONLY, FLAG_SNIFF (+30 more)

### Community 1 - "Dir"
Cohesion: 0.12
Nodes (13): app_key(), Dir, Both, In, Out, higher_weight_changes_the_policy_for_overlapping_rules(), limits_and_firewall(), merge_overlay() (+5 more)

### Community 2 - "update.rs"
Cohesion: 0.06
Nodes (39): as_user(), Fs, invoking_user(), is_roots(), passwd(), apply(), asset(), brew() (+31 more)

### Community 3 - "procs.rs"
Cohesion: 0.12
Nodes (3): PATH_TTL, PathCache, process_path()

### Community 4 - "enforce.rs"
Cohesion: 0.05
Nodes (40): alive(), CTA_MARK, Decisions, DENY, Enforcer, FIRST, FREE, ids_stay_stable_across_rule_changes() (+32 more)

### Community 5 - "theme.rs"
Cohesion: 0.08
Nodes (34): ACCENT, app_color(), apply(), BG, CELL, CELL_HI, DENY, DIM (+26 more)

### Community 6 - "Extension"
Cohesion: 0.09
Nodes (6): AppKit, appIcon(), Extension, isAdmin(), onMain(), SystemExtensions

### Community 7 - "ByteUnit"
Cohesion: 0.08
Nodes (24): auto_unit(), ByteUnit, .ALL, Bit, .BITS, Byte, .BYTES, Gbit (+16 more)

### Community 8 - "apps.rs"
Cohesion: 0.21
Nodes (17): Apps, best(), BIN_DIRS, btop_if_installed(), data_dirs(), Entry, entry(), exec_program() (+9 more)

### Community 9 - "priority.rs"
Cohesion: 0.12
Nodes (18): ACTIVE, allocate(), Caps, Controller, differs(), differs_ignores_small_moves(), dns_rtt(), FLOOR (+10 more)

### Community 10 - "Action"
Cohesion: 0.09
Nodes (21): Action, AddRule, DeleteRules, EditLimit, EditRule, Elevate, EnableRule, NewRuleFor (+13 more)

### Community 11 - "netcli/src/lib.rs"
Cohesion: 0.06
Nodes (31): AddCmd, Allow, Block, Limit, Priority, AppRow, ConnDir, Both (+23 more)

### Community 12 - "activity.rs"
Cohesion: 0.23
Nodes (14): app_icon(), bytes_or_blank(), dot(), filter_row(), header(), INDENT, Row, ROW_H (+6 more)

### Community 13 - "conns.rs"
Cohesion: 0.10
Nodes (9): parse_ip(), connections(), ERROR_INSUFFICIENT_BUFFER, NO_ERROR, port(), read_table(), rows(), tcp_state() (+1 more)

### Community 14 - "ui/mod.rs"
Cohesion: 0.08
Nodes (20): DEFAULT_LIMIT_BPS, ICONS_PER_FRAME, LimitEditor, NetWardenApp, priority_tip(), resize_window_at_edge(), Screenshot, SCREENSHOT_FRAMES (+12 more)

### Community 15 - "linux/mod.rs"
Cohesion: 0.13
Nodes (9): NetworkInterface, is_local(), adapter_totals(), counts_own_download_after_baseline(), interfaces(), net_devices(), OTHER_PID, own_lan_ip() (+1 more)

### Community 16 - "Engine"
Cohesion: 0.17
Nodes (8): clock_seconds(), daily_usage_survives_totals_reset_and_reload(), Engine, engine(), heartbeats_only_when_enforcing_and_every_heartbeat_period(), periodic_save_keeps_outside_edits(), reloads_rules_edited_outside(), temp()

### Community 17 - "windows/mod.rs"
Cohesion: 0.11
Nodes (4): BackendOptions, Lease, watchdog(), WindowsBackend

### Community 18 - "icons.rs"
Cohesion: 0.09
Nodes (3): app_icon(), file_description(), is_remote()

### Community 19 - "diag.rs"
Cohesion: 0.13
Nodes (14): Proto, Tcp, Udp, find(), INET_DIAG_INFO, owners(), owners_in(), parse() (+6 more)

### Community 20 - "settings_dialog.rs"
Cohesion: 0.13
Nodes (23): caption(), caption_bar(), check(), CLIENT, FIELD_H, fixed_button(), fixed_combo(), fixed_field() (+15 more)

### Community 21 - "NetBackend"
Cohesion: 0.07
Nodes (22): feature_json(), feature_text(), status_text(), BackendStatus, ConnInfo, FeatureState, Active, Idle (+14 more)

### Community 22 - "etw.rs"
Cohesion: 0.11
Nodes (8): Counters, EtwMonitor, IN_EVENTS, KERNEL_NETWORK, KEYWORDS, LOCAL_PSEUDO_PID, OUT_EVENTS, SESSION_NAME

### Community 23 - "Ctx"
Cohesion: 0.24
Nodes (3): app_rows(), Ctx, create_backend()

### Community 24 - "engine.rs"
Cohesion: 0.14
Nodes (12): AppStats, CLOSED, enforcer_lock_is_exclusive(), EnforcerLock, LINGER, SAVE_EVERY, SavedApp, SavedTotals (+4 more)

### Community 25 - "nl.rs"
Cohesion: 0.18
Nodes (9): open(), align(), attr(), attrs(), message(), messages(), round_trip(), Socket (+1 more)

### Community 27 - "info_view.rs"
Cohesion: 0.25
Nodes (13): cell(), CELL_H, CELL_W, CellMark, Shape, Text, info(), LABEL_W (+5 more)

### Community 28 - "rules_view.rs"
Cohesion: 0.15
Nodes (10): next_priority(), add_form(), NewKind, Allow, Deny, Limit, Priority, NewRuleForm (+2 more)

### Community 29 - "extra_views.rs"
Cohesion: 0.13
Nodes (19): filters(), mib_bytes(), network_traffic(), networks(), priorities(), quotas(), SavedViews, Views (+11 more)

### Community 30 - "macos/mod.rs"
Cohesion: 0.09
Nodes (15): bundle_name(), bundle_names(), EXTENSION_ID, extension_state(), ICON_SIZE, interfaces(), is_admin(), line_counters() (+7 more)

### Community 31 - "state.rs"
Cohesion: 0.08
Nodes (18): chunk_size_limits(), Counters, counters_drain_and_reset(), delay_limits(), domain_rules_respect_app_and_label_boundaries(), DomainPolicy, flow_bytes_tracks_open_flow(), FlowInfo (+10 more)

### Community 32 - "DomainsViewModel"
Cohesion: 0.05
Nodes (6): ConditionsViewModel, State, DomainsViewModel, State, SettingsRepository, SettingsStore

### Community 33 - "Cmd"
Cohesion: 0.08
Nodes (25): Cli, Cmd, Apps, Monitor, Policy, Priority, Rules, Run (+17 more)

### Community 34 - "FakeNetCore"
Cohesion: 0.05
Nodes (3): FakeNetCore, SetBlockedCall, SetLimitCall

### Community 35 - "Policy"
Cohesion: 0.14
Nodes (3): AppPolicy, Policy, LinuxBackend

### Community 36 - "nettop.rs"
Cohesion: 0.26
Nodes (10): counter_drop_is_not_a_spike(), Differ, diffs_counters(), OUT, parse(), parse_addr(), parse_conn(), parses_processes_and_connections() (+2 more)

### Community 38 - "TCPRelay"
Cohesion: 0.19
Nodes (5): flowError(), Interfaces, TCPRelay, Network, os.log

### Community 40 - "android/mod.rs"
Cohesion: 0.15
Nodes (13): dns_counters(), domain_blocked(), flow_bytes(), host_for_flow(), recent_hosts(), set_domain_policy(), set_upstream_dns(), SHARED (+5 more)

### Community 42 - "with"
Cohesion: 0.22
Nodes (18): steps, steps, steps, steps, if, name, run, shell (+10 more)

### Community 43 - "base"
Cohesion: 0.12
Nodes (16): CODE_SIGN_ENTITLEMENTS, CODE_SIGN_STYLE, CURRENT_PROJECT_VERSION, DEVELOPMENT_TEAM, ENABLE_HARDENED_RUNTIME, ENABLE_USER_SCRIPT_SANDBOXING, LIBRARY_SEARCH_PATHS, MARKETING_VERSION (+8 more)

### Community 44 - "asc.py"
Cohesion: 0.13
Nodes (6): H, b64(), call(), der_to_raw(), profiles(), token()

### Community 45 - "lists.rs"
Cohesion: 0.15
Nodes (10): axis_label(), draw(), nice_max(), SPANS, time_label(), applications(), blocker(), Item (+2 more)

### Community 46 - "AddConditionSheet.kt"
Cohesion: 0.06
Nodes (8): AddConditionSheet(), ChoiceChip(), RateField(), TimeButton(), AppDomainsSection(), DomainAction(), DomainInput(), nextClockTimeUnix()

### Community 47 - "ConditionsText.kt"
Cohesion: 0.08
Nodes (11): AndroidCondFormat, CondFormat, conditionSummary(), daysText(), formatMinute(), limitText(), parseBytes(), ConditionsTextTest (+3 more)

### Community 48 - "properties"
Cohesion: 0.17
Nodes (13): path, properties, info, info, CFBundleDisplayName, CFBundleIconFile, CFBundlePackageType, CFBundleShortVersionString (+5 more)

### Community 49 - "meter.rs"
Cohesion: 0.25
Nodes (6): HISTORY_BUCKET_SECONDS, HISTORY_BUCKETS, history_buckets_are_two_seconds(), meter_averages_closed_slots(), METER_SLOT_SECONDS, METER_SLOTS

### Community 50 - "jobs"
Cohesion: 0.15
Nodes (12): runs-on, env, CARGO_TERM_COLOR, jobs, android, linux, windows, needs (+4 more)

### Community 51 - "env"
Cohesion: 0.18
Nodes (11): ASC_ISSUER_ID, ASC_KEY_ID, ASC_KEY_P8, ASC_KEY_PATH, CERT_P12, CERT_PASSWORD, GH_TOKEN, TAP_TOKEN (+3 more)

### Community 52 - "domains.rs"
Cohesion: 0.09
Nodes (18): Backup, core(), export_import_round_trip(), invalid(), NetCore, VERSION, atomic_write(), DnsStats (+10 more)

### Community 53 - "Mode"
Cohesion: 0.25
Nodes (8): CapacityMode, Mode, Delay, Manual, Peak, PrioCmd, Mode, Show

### Community 54 - "MainViewModel"
Cohesion: 0.06
Nodes (7): AppSort, Name, Rate, Total, MainUiState, MainViewModel, PollData

### Community 56 - "TokenBucket"
Cohesion: 0.35
Nodes (5): Darwin, AppRule, Rules, TokenBucket, .currentRate

### Community 57 - "NetWarden"
Cohesion: 0.22
Nodes (9): platform, preBuildScripts, scheme, settings, type, basedOnDependencyAnalysis, name, script (+1 more)

### Community 58 - "SortCol"
Cohesion: 0.22
Nodes (9): SortCol, Conns, Name, RateIn, RateOut, RuleStatus, Status, TotalIn (+1 more)

### Community 59 - "vpn.rs"
Cohesion: 0.11
Nodes (24): account_dns(), close_tcp(), dns_exchange(), dns_servers(), FALLBACK, Handle, handle_tcp(), handle_udp() (+16 more)

### Community 60 - "NetWardenProxy"
Cohesion: 0.29
Nodes (8): sources, platform, settings, sources, type, buildPhase, path, NetWardenProxy

### Community 61 - "OnboardingScreen.kt"
Cohesion: 0.08
Nodes (6): OnboardingFeatureRow(), OnboardingIllustration(), OnboardingScreen(), OnboardingScreenPreview(), TrafficChart(), TrafficChartPreview()

### Community 62 - "linux-e2e.sh"
Cohesion: 0.43
Nodes (7): check(), down(), inb(), NETWARDEN_CONFIG_DIR, say(), linux-e2e.sh script, up()

### Community 63 - "Level"
Cohesion: 0.33
Nodes (6): Level, Critical, High, Low, Normal, Priority

### Community 64 - "egui"
Cohesion: 0.19
Nodes (6): netwarden_cli(), netwarden_main(), run(), feature_badge(), card(), show()

### Community 65 - "release"
Cohesion: 0.29
Nodes (7): release, contents, environment, if, needs, permissions, runs-on

### Community 66 - "project.yml"
Cohesion: 0.29
Nodes (6): macOS, name, options, deploymentTarget, settings, targets

### Community 67 - "macos"
Cohesion: 0.33
Nodes (6): SIGNED, macos, env, environment, needs, runs-on

### Community 68 - "on"
Cohesion: 0.33
Nodes (6): on, pull_request, push, workflow_dispatch, branches, tags

### Community 70 - "NetWarden Linux Icon"
Cohesion: 0.40
Nodes (5): NetWarden Linux Icon, Pulse Waveform, Pulse Waveform, Turquoise Shield, Shield and Pulse Icon

### Community 71 - "NetWarden icon: turquoise shield with pulse waveform on dark background"
Cohesion: 0.50
Nodes (5): NetWarden icon: turquoise shield with pulse waveform on dark background, Pulse trace inside shield, Activity-monitoring pulse waveform, Protective shield motif, Teal shield outline

### Community 72 - "paced"
Cohesion: 0.22
Nodes (3): Foundation, paced(), NetworkExtension

### Community 73 - "NEProviderClasses"
Cohesion: 0.40
Nodes (5): com.apple.networkextension.app-proxy, com.apple.networkextension.filter-data, NEMachServiceName, NEProviderClasses, NetworkExtension

### Community 74 - "settings.rs"
Cohesion: 0.14
Nodes (11): activity_and_chart_preferences_round_trip(), ChartStream, Both, Download, Upload, file(), load_window_size(), save_window_size() (+3 more)

### Community 75 - "steps"
Cohesion: 0.33
Nodes (6): version, version, id, outputs, runs-on, steps

### Community 76 - "dependencies"
Cohesion: 0.50
Nodes (4): embed, framework, target, dependencies

### Community 77 - "Cross-user policy overwrite"
Cohesion: 0.67
Nodes (4): Cross-user policy overwrite, Per-user policy file design, Network extension sandbox file denial, Admin-gated macOS policy changes

### Community 78 - "netcore"
Cohesion: 0.80
Nodes (5): netandroid, netcli, netcore, netplatform, netwarden

### Community 79 - "NetWarden macOS app icon"
Cohesion: 0.67
Nodes (3): Activity waveform, NetWarden macOS app icon, Protective shield

### Community 93 - "Android port plan"
Cohesion: 0.17
Nodes (11): Android port plan, Architecture, Contracts, Conventions (state of the art, Nov 2026), How Android differs, netandroid (Rust → Kotlin via UniFFI, package `uniffi.netandroid`), netplatform (Rust, `crates/netplatform/src/android/`), Tasks (+3 more)

### Community 102 - "HostListDownloader.kt"
Cohesion: 0.07
Nodes (7): HostListDownloader, FilterInputStream, HostListDownloaderTest, Main, Runnable, Runnable, Vpn

### Community 103 - "MainActivity.kt"
Cohesion: 0.06
Nodes (8): AppDetailRoute, AppsRoute, EmptyDetailPlaceholder(), ListDetailPlaceholderPreview(), NavDestination, OnboardingRoute, RulesRoute, StatusRoute

### Community 105 - "Components.kt"
Cohesion: 0.10
Nodes (15): AppIcon(), AppIconCache, AppIconKey, BadgeTone, Blocked, Limited, Paused, ComponentsPreview() (+7 more)

### Community 106 - "conditions.rs"
Cohesion: 0.10
Nodes (34): active(), budget_usage(), budget_uses_local_day_and_monthly_reset(), BudgetPeriod, Daily, Monthly, civil_from_days(), CondAction (+26 more)

### Community 107 - "FakeDeviceInfo"
Cohesion: 0.15
Nodes (3): FakeDeviceInfo, FakeSettings, MainViewModelTest

### Community 108 - "AppDetailScreen.kt"
Cohesion: 0.13
Nodes (8): AppDetailScreen(), AppDetailScreenWidePreview(), ConnectionsSection(), LimitItem(), LiveTrafficCard(), NoticesSection(), RulesCard(), StatTile()

### Community 109 - "ContextReporter.kt"
Cohesion: 0.14
Nodes (5): ContextReporter, networkKind(), withNetwork(), ContextReporterTest, Android feature expansion: 11 features planned in 4 batches

### Community 110 - "StatusScreen"
Cohesion: 0.17
Nodes (3): StatusScreenTest, AppSettings, StatusScreen()

### Community 111 - "AppsScreen.kt"
Cohesion: 0.18
Nodes (10): AppRowItem(), AppsContent(), AppsScreenVpnOffNoUsagePreview(), EmptyAppsState(), ErrorBanner(), HeroCardOff(), HeroCardOn(), SearchPill() (+2 more)

### Community 113 - "netandroid/src/lib.rs"
Cohesion: 0.10
Nodes (20): AppInfo, AppRow, BITS, Connection, Direction, Both, Down, Up (+12 more)

### Community 115 - "BudgetNotifier.kt"
Cohesion: 0.17
Nodes (8): BudgetAlert, BudgetEvaluation, BudgetLevel, Reached, Warn, BudgetNotifier, evaluateBudgets(), BudgetNotifierTest

### Community 116 - "RulesScreen"
Cohesion: 0.14
Nodes (6): RulesScreenTest, RulesBanner(), RulesScreen(), RulesScreenPreview(), Android UI: Redesign Fix Round 1, Verification

### Community 117 - "UsageHistoryCard"
Cohesion: 0.16
Nodes (9): Bars(), DayLabels(), monthTotal(), rememberUsageLoader(), summarize(), Total(), UsageHistoryCard(), UsageSummary (+1 more)

### Community 120 - "mutations_context_and_expiry_update_the_overlay_and_store"
Cohesion: 0.20
Nodes (9): BudgetStatus, CondStore, DayUsage, midnight(), mutations_context_and_expiry_update_the_overlay_and_store(), NetCore, now_unix(), signed_unix() (+1 more)

### Community 126 - "WHAT"
Cohesion: 0.14
Nodes (6): AndroidShim, Android build, Rust integration, Application, and VpnService, HOW, IMPACT, WHAT, WHY

### Community 127 - "linux/shaper.rs"
Cohesion: 0.19
Nodes (12): Limits, default_devs(), del_class(), handle(), HOOK, IFB, line_devices(), MASK (+4 more)

### Community 129 - "emu.sh"
Cohesion: 0.35
Nodes (16): A(), cmd_anim(), cmd_boot(), cmd_help(), cmd_logs(), cmd_mode(), cmd_reset(), cmd_shot() (+8 more)

### Community 130 - "dns.rs"
Cohesion: 0.25
Nodes (13): ANSWER, answers(), blocked_reply(), matches_reply(), name(), parse_answers(), parse_query(), Query (+5 more)

### Community 131 - "hashmap"
Cohesion: 0.17
Nodes (4): RPC_C_AUTHN_WINNT, WfpBlocker, wide(), win_err()

### Community 133 - "icmp.rs"
Cohesion: 0.18
Nodes (7): checksum(), icmpv6_checksum(), make_reply(), relay(), test_checksum_known_packet(), test_v4_reply_id_restore_and_checksum(), test_v6_checksum_verifies_with_pseudo_header()

### Community 137 - "Google Play Console Declarations & Justifications"
Cohesion: 0.14
Nodes (13): 1. VpnService Declaration, 2. QUERY_ALL_PACKAGES Justification, 3. PACKAGE_USAGE_STATS Justification, 4. Foreground Service Declaration (`specialUse`), 5. Data Safety Form Answers, 6. Pre-Submission Checklist, Architecture & Privacy, Core Purpose (+5 more)

### Community 139 - "super"
Cohesion: 0.21
Nodes (7): holds_the_rate(), MAX_BACKLOG, MAX_CREDIT, MAX_QUEUED_PACKETS, MIN_DELAY, small_lag_passes_and_credit_is_capped(), VirtualClock

### Community 140 - "DailyLedger"
Cohesion: 0.24
Nodes (4): DailyLedger, retention_counts_calendar_days_and_offset_handles_epoch(), RETENTION_DAYS, sums_by_app_and_fills_empty_days()

### Community 141 - "cli.rs"
Cohesion: 0.38
Nodes (4): add_list_and_policy(), edit_round_trip(), Env, errors_exit_1()

### Community 143 - "Kind"
Cohesion: 0.20
Nodes (9): Kind, Background, Budget, Cellular, Roaming, Schedule, ScreenOff, Until (+1 more)

### Community 145 - "AndroidBackend"
Cohesion: 0.20
Nodes (3): android_backend_basics(), AndroidBackend, set_android_shim()

### Community 149 - "FeatureRow"
Cohesion: 0.39
Nodes (3): FeatureRow(), FeatureStatusPill(), PillStyle

### Community 150 - "Emulator: `scripts/emu.sh`"
Cohesion: 0.25
Nodes (7): Animations, Emulator image (4 KB pages, slimmed with avdslim), Emulator: `scripts/emu.sh`, Maestro flows, One-time snapshot setup (fast boots), Screenshot tests (JVM, no emulator), Testing the Android app

### Community 151 - "AndroidShim"
Cohesion: 0.25
Nodes (3): AndroidShim, DummyShim, SHIM

### Community 153 - "Maestro flows (Android)"
Cohesion: 0.29
Nodes (6): Dummy app, Flows, Gotchas, Maestro flows (Android), Run, Why a bridge

### Community 154 - "Feature"
Cohesion: 0.33
Nodes (5): Feature, Active, Idle, NeedsAdmin, Unavailable

### Community 155 - "Priority"
Cohesion: 0.29
Nodes (6): Priority, .ALL, Critical, High, Low, Normal

### Community 156 - "sni.rs"
Cohesion: 0.62
Nodes (5): integer(), parse_sni(), record_end(), take(), vector()

### Community 157 - "Android pass 3: plan and parallel groups"
Cohesion: 0.29
Nodes (6): Android pass 3: plan and parallel groups, Group 1 (running), Group 2 (after group 1), Group 3, Group 4, Not delegated / dropped

### Community 159 - "RuleFilter"
Cohesion: 0.50
Nodes (4): RuleFilter, All, Blocked, Limited

### Community 160 - "run.sh"
Cohesion: 0.50
Nodes (3): MAESTRO_CLI_ANALYSIS_NOTIFICATION_DISABLED, MAESTRO_CLI_NO_ANALYTICS, run.sh script

### Community 163 - "android-port.md"
Cohesion: 0.50
Nodes (3): Goal, Key decisions (see android/PLAN.md), Status

## Knowledge Gaps
- **202 isolated node(s):** `Cellular`, `Wifi`, `Roaming`, `Until`, `Schedule` (+197 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1020 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **75 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `UsageRow` connect `UsageRow` to `FakeNetCore`, `MainViewModelTest.kt`, `ScreenshotTest.kt`, `FakeDeviceInfo`, `AppsScreen.kt`, `AppsScreen`, `MainViewModel`, `AndroidDeviceInfo`?**
  _High betweenness centrality (0.054) - this node is a cross-community bridge._
- **Are the 11 inferred relationships involving `FakeNetCore` (e.g. with `.actionsCallCoreWithRightArgumentsAndTriggerRefresh()` and `.errorIsStampedOnceAndKeepsItsFirstTimeAndNewErrorGetsNewTime()`) actually correct?**
  _`FakeNetCore` has 11 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Cellular`, `Wifi`, `Roaming` to the rest of the system?**
  _202 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `divert.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.058384547848990345 - nodes in this community are weakly interconnected._
- **Why does `TokenBucket` connect `TokenBucket` to `paced`, `UDPRelay`, `.pace`, `TCPRelay`?**
  _High betweenness centrality (0.045) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Engine` (e.g. with `Caps` and `Controller`) actually correct?**
  _`Engine` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Should `Dir` be split into smaller, more focused modules?**
  _Cohesion score 0.1184939091915836 - nodes in this community are weakly interconnected._