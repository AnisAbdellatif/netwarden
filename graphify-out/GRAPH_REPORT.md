# Graph Report - graphify-update  (2026-12-01)

## Corpus Check
- 241 files · ~121,864 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 3122 nodes · 6612 edges · 191 communities (117 shown, 74 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 215 edges (avg confidence: 0.81)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Rules Screen Sections
- Budget Notifier
- UI Test Fakes
- Conditions Text Formatting
- Enforcer Decisions
- Backup Export/Import
- Windows App Icons
- Android Backend
- Main ViewModel
- App Domains UI
- Main Activity Routes
- Desktop Theme
- Onboarding Screen
- Android Port Plan
- Desktop UI Frame
- AppDetail Screen Tests
- Maestro Flows
- Controller Engine Caps
- Connection Labels
- macOS AppKit Extension
- Budget Conditions
- Snapshot UI Tests
- Desktop History Chart
- Android VPN Packets
- Rule Actions
- Byte Units
- macOS Backend
- Settings Dialog
- Fake Device Info
- WinDivert Backend
- Community 30
- Community 31
- Community 32
- Community 33
- Community 34
- Community 35
- Community 36
- Community 37
- Community 38
- Community 39
- Community 40
- Community 41
- Community 43
- Community 44
- Community 45
- Community 46
- Community 48
- Community 49
- Community 50
- Community 51
- Community 52
- Community 53
- Community 54
- Community 55
- Community 56
- Community 57
- Community 58
- Community 59
- Community 60
- Community 61
- Community 62
- Community 63
- Community 64
- Community 65
- Community 66
- Community 67
- Community 68
- Community 69
- Community 70
- Community 71
- Community 72
- Community 73
- Community 74
- Community 75
- Community 76
- Community 77
- Community 78
- Community 79
- Community 80
- Community 81
- Community 82
- Community 83
- Community 84
- Community 85
- Community 86
- Community 87
- Community 88
- Community 89
- Community 90
- Community 92
- Community 93
- Community 94
- Community 95
- Community 96
- Community 97
- Community 98
- Community 99
- Community 100
- Community 101
- Community 102
- Community 103
- Community 104
- Community 105
- Community 106
- Community 107
- Community 108
- Community 109
- Community 110
- Community 111
- Community 112
- Community 113
- Community 114
- Community 115
- Community 116
- Community 117
- Community 118
- Community 119
- Community 120
- Community 121
- Community 122
- Community 123
- Community 124
- Community 125
- Community 126
- Community 127
- Community 128
- Community 129
- Community 130
- Community 131
- Community 132
- Community 133
- Community 134
- Community 135
- Community 136
- Community 137
- Community 138
- Community 139
- Community 140
- Community 141
- Community 142
- Community 143
- Community 145
- Community 146
- Community 147
- Community 148
- Community 149
- Community 150
- Community 151
- Community 152
- Community 153
- Community 154
- Community 155
- Community 156
- Community 157
- Community 158
- Community 159
- Community 160
- Community 161
- Community 162
- Community 166
- Community 168
- Community 169
- Community 170
- Community 171
- Community 172
- Community 173
- Community 174
- Community 175
- Community 176
- Community 177
- Community 178
- Community 179
- Community 184
- Community 185
- Community 186
- Community 187
- Community 188
- Community 189
- Community 190

## God Nodes (most connected - your core abstractions)
1. `Shared` - 56 edges
2. `FakeNetCore` - 53 edges
3. `Engine` - 50 edges
4. `Action` - 49 edges
5. `MainViewModel` - 43 edges
6. `AppKey` - 38 edges
7. `Policy` - 34 edges
8. `NetWardenApp` - 33 edges
9. `Dir` - 33 edges
10. `NetWardenVpnService` - 32 edges

## Surprising Connections (you probably didn't know these)
- `Android feature expansion: 11 features planned in 4 batches` --references--> `ContextReporter`  [INFERRED]
  .memories/2026-12-01/033721_e177.md → android/app/src/main/kotlin/me/anisabdellatif/netwarden/vpn/ContextReporter.kt
- `Android UI: Redesign Fix Round 1` --references--> `RulesBanner()`  [INFERRED]
  .memories/2026-12-01/013333_cd86.md → android/app/src/main/kotlin/me/anisabdellatif/netwarden/ui/RulesScreen.kt
- `WHAT` --references--> `CargoBuildTask`  [INFERRED]
  .memories/2026-11-30/192242_c3a7.md → android/app/build.gradle.kts
- `WHAT` --references--> `UniffiBindingsTask`  [INFERRED]
  .memories/2026-11-30/192242_c3a7.md → android/app/build.gradle.kts
- `WHAT` --references--> `NetWardenApp`  [INFERRED]
  .memories/2026-11-30/192242_c3a7.md → android/app/src/main/kotlin/me/anisabdellatif/netwarden/NetWardenApp.kt

## Import Cycles
- 2-file cycle: `crates/netandroid/src/domains.rs -> crates/netandroid/src/lib.rs -> crates/netandroid/src/domains.rs`

## Hyperedges (group relationships)
- **Android test stack** — android_testing_roborazzi, android_scripts_emu, android_testing_snapshot, android_flows_readme_flows [INFERRED 0.85]
- **Play submission declarations** — android_play_vpn_decl, android_play_qap, android_play_fgs, android_play_data_safety [INFERRED 0.85]

## Communities (191 total, 74 thin omitted)

### Community 0 - "Rules Screen Sections"
Cohesion: 0.06
Nodes (3): RulesBanner(), RulesScreen(), RulesScreenPreview()

### Community 1 - "Budget Notifier"
Cohesion: 0.06
Nodes (14): BudgetAlert, BudgetEvaluation, BudgetLevel, Reached, Warn, BudgetNotifier, evaluateBudgets(), ContextReporter (+6 more)

### Community 2 - "UI Test Fakes"
Cohesion: 0.05
Nodes (4): State, FakeNetCore, SetBlockedCall, SetLimitCall

### Community 3 - "Conditions Text Formatting"
Cohesion: 0.07
Nodes (11): AndroidCondFormat, CondFormat, conditionSummary(), daysText(), formatMinute(), limitText(), parseBytes(), ConditionsTextTest (+3 more)

### Community 4 - "Enforcer Decisions"
Cohesion: 0.05
Nodes (40): alive(), CTA_MARK, Decisions, DENY, Enforcer, FIRST, FREE, ids_stay_stable_across_rule_changes() (+32 more)

### Community 5 - "Backup Export/Import"
Cohesion: 0.09
Nodes (18): Backup, core(), export_import_round_trip(), invalid(), NetCore, VERSION, atomic_write(), DnsStats (+10 more)

### Community 6 - "Windows App Icons"
Cohesion: 0.07
Nodes (21): AppIcon, Apps, best(), BIN_DIRS, btop_if_installed(), data_dirs(), Entry, entry() (+13 more)

### Community 7 - "Android Backend"
Cohesion: 0.07
Nodes (21): android_backend_basics(), AndroidBackend, AndroidShim, dns_counters(), domain_blocked(), DummyShim, flow_bytes(), host_for_flow() (+13 more)

### Community 8 - "Main ViewModel"
Cohesion: 0.06
Nodes (7): AppSort, Name, Rate, Total, MainUiState, MainViewModel, PollData

### Community 9 - "App Domains UI"
Cohesion: 0.09
Nodes (18): AppDomainsSection(), DomainAction(), DomainInput(), AppIcon(), AppIconCache, AppIconKey, BadgeTone, Blocked (+10 more)

### Community 10 - "Main Activity Routes"
Cohesion: 0.05
Nodes (10): AppDetailRoute, AppsRoute, EmptyDetailPlaceholder(), ListDetailPlaceholderPreview(), NavDestination, OnboardingRoute, RulesRoute, StatusRoute (+2 more)

### Community 11 - "Desktop Theme"
Cohesion: 0.08
Nodes (34): ACCENT, app_color(), apply(), BG, CELL, CELL_HI, DENY, DIM (+26 more)

### Community 12 - "Onboarding Screen"
Cohesion: 0.08
Nodes (6): OnboardingFeatureRow(), OnboardingIllustration(), OnboardingScreen(), OnboardingScreenPreview(), TrafficChart(), TrafficChartPreview()

### Community 13 - "Android Port Plan"
Cohesion: 0.06
Nodes (36): netplatform::android AndroidBackend, Android port plan, AndroidShim / PlatformShim, App identity mapping (uid to package), Architecture, Compose UI (Apps, AppDetail screens), Contracts, Conventions (state of the art, Nov 2026) (+28 more)

### Community 14 - "Desktop UI Frame"
Cohesion: 0.10
Nodes (19): ResetTotals, SetBlocker, SetLimiter, DEFAULT_LIMIT_BPS, ICONS_PER_FRAME, LimitEditor, NetWardenApp, priority_tip() (+11 more)

### Community 15 - "AppDetail Screen Tests"
Cohesion: 0.11
Nodes (9): AppDetailScreenTest, AppDetailScreen(), AppDetailScreenWidePreview(), ConnectionsSection(), LimitItem(), LiveTrafficCard(), NoticesSection(), RulesCard() (+1 more)

### Community 16 - "Maestro Flows"
Cohesion: 0.10
Nodes (36): adb_bridge.py HTTP bridge, Dummy Net test app, Dummy app, Flows, lib/fresh.yaml, Gotchas, Maestro flows (Android), Run (+28 more)

### Community 17 - "Controller Engine Caps"
Cohesion: 0.12
Nodes (8): clock_seconds(), daily_usage_survives_totals_reset_and_reload(), Engine, engine(), heartbeats_only_when_enforcing_and_every_heartbeat_period(), periodic_save_keeps_outside_edits(), reloads_rules_edited_outside(), temp()

### Community 18 - "Connection Labels"
Cohesion: 0.13
Nodes (10): app_key(), Dir, Both, In, Out, higher_weight_changes_the_policy_for_overlapping_rules(), limits_and_firewall(), Rule (+2 more)

### Community 19 - "macOS AppKit Extension"
Cohesion: 0.09
Nodes (6): AppKit, appIcon(), Extension, isAdmin(), onMain(), SystemExtensions

### Community 20 - "Budget Conditions"
Cohesion: 0.10
Nodes (35): active(), budget_usage(), budget_uses_local_day_and_monthly_reset(), BudgetPeriod, Daily, Monthly, civil_from_days(), CondAction (+27 more)

### Community 22 - "Desktop History Chart"
Cohesion: 0.11
Nodes (19): app_icon(), bytes_or_blank(), dot(), filter_row(), header(), INDENT, Row, ROW_H (+11 more)

### Community 23 - "Android VPN Packets"
Cohesion: 0.13
Nodes (21): account_dns(), close_tcp(), dns_exchange(), dns_servers(), FALLBACK, handle_tcp(), handle_udp(), now_secs() (+13 more)

### Community 24 - "Rule Actions"
Cohesion: 0.07
Nodes (30): Action, AddRule, DeleteRules, EditLimit, EditRule, Elevate, EnableRule, NewRuleFor (+22 more)

### Community 25 - "Byte Units"
Cohesion: 0.08
Nodes (24): auto_unit(), ByteUnit, .ALL, Bit, .BITS, Byte, .BYTES, Gbit (+16 more)

### Community 26 - "macOS Backend"
Cohesion: 0.09
Nodes (15): BackendOptions, bundle_name(), bundle_names(), EXTENSION_ID, extension_state(), ICON_SIZE, is_admin(), line_counters() (+7 more)

### Community 27 - "Settings Dialog"
Cohesion: 0.13
Nodes (23): caption(), caption_bar(), check(), CLIENT, FIELD_H, fixed_button(), fixed_combo(), fixed_field() (+15 more)

### Community 28 - "Fake Device Info"
Cohesion: 0.15
Nodes (3): FakeDeviceInfo, FakeSettings, MainViewModelTest

### Community 29 - "WinDivert Backend"
Cohesion: 0.08
Nodes (26): CloseFn, describe_open_error(), DLL_NAME, EVENT_FLOW_DELETED, EVENT_FLOW_ESTABLISHED, FLAG_RECV_ONLY, FLAG_SNIFF, Handle (+18 more)

### Community 30 - "Community 30"
Cohesion: 0.11
Nodes (9): AppKey, AppPolicy, Counters, domain_rules_respect_app_and_label_boundaries(), DomainPolicy, HostCache, matches_domain(), RecentHosts (+1 more)

### Community 31 - "Community 31"
Cohesion: 0.09
Nodes (4): FeatureRow(), FeatureStatusPill(), PillStyle, StatusScreenDarkPreview()

### Community 32 - "Community 32"
Cohesion: 0.10
Nodes (23): ACTIVE, allocate(), Caps, Controller, differs(), differs_ignores_small_moves(), dns_rtt(), FLOOR (+15 more)

### Community 34 - "Community 34"
Cohesion: 0.09
Nodes (3): NetWardenApp, SettingsRepository, SettingsStore

### Community 35 - "Community 35"
Cohesion: 0.09
Nodes (22): BudgetStatus, DayUsage, AppInfo, AppRow, BITS, Connection, Direction, Both (+14 more)

### Community 36 - "Community 36"
Cohesion: 0.09
Nodes (9): parse_ip(), connections(), ERROR_INSUFFICIENT_BUFFER, NO_ERROR, port(), read_table(), rows(), tcp_state() (+1 more)

### Community 37 - "Community 37"
Cohesion: 0.18
Nodes (10): AppRowItem(), AppsContent(), AppsScreenVpnOffNoUsagePreview(), EmptyAppsState(), ErrorBanner(), HeroCardOff(), HeroCardOn(), SearchPill() (+2 more)

### Community 38 - "Community 38"
Cohesion: 0.13
Nodes (6): H, b64(), call(), der_to_raw(), profiles(), token()

### Community 39 - "Community 39"
Cohesion: 0.08
Nodes (13): FwAction, Allow, Deny, Priority, .ALL, Critical, High, Low (+5 more)

### Community 40 - "Community 40"
Cohesion: 0.09
Nodes (7): HEARTBEAT, LEASE, NetBackend, NullBackend, PollResult, ProcInfo, TrafficSample

### Community 41 - "Community 41"
Cohesion: 0.12
Nodes (4): Main, Runnable, Runnable, Vpn

### Community 43 - "Community 43"
Cohesion: 0.11
Nodes (3): Lease, watchdog(), WindowsBackend

### Community 44 - "Community 44"
Cohesion: 0.14
Nodes (20): apply(), asset(), brew(), cask(), clean(), cmd(), EVERY, fetch() (+12 more)

### Community 45 - "Community 45"
Cohesion: 0.12
Nodes (10): NetworkInterface, is_local(), adapter_totals(), counts_own_download_after_baseline(), interfaces(), net_devices(), OTHER_PID, own_lan_ip() (+2 more)

### Community 46 - "Community 46"
Cohesion: 0.13
Nodes (14): Proto, Tcp, Udp, find(), INET_DIAG_INFO, owners(), owners_in(), parse() (+6 more)

### Community 48 - "Community 48"
Cohesion: 0.11
Nodes (9): AppRow, file_name(), find_id(), fw(), main(), resolve_app(), rows_text(), rule_json() (+1 more)

### Community 49 - "Community 49"
Cohesion: 0.19
Nodes (8): applications(), blocker(), Item, items(), name_cell(), add_form(), show(), start_edit()

### Community 51 - "Community 51"
Cohesion: 0.09
Nodes (5): RuleFilter, All, Blocked, Limited, NetWardenTheme()

### Community 53 - "Community 53"
Cohesion: 0.18
Nodes (9): chunk_size_limits(), counters_drain_and_reset(), delay_limits(), is_denied_follows_set_policy(), local_split(), many_flows_hold_rate(), Pacer, simulated_low_limit_holds_rate() (+1 more)

### Community 54 - "Community 54"
Cohesion: 0.11
Nodes (8): Counters, EtwMonitor, IN_EVENTS, KERNEL_NETWORK, KEYWORDS, LOCAL_PSEUDO_PID, OUT_EVENTS, SESSION_NAME

### Community 55 - "Community 55"
Cohesion: 0.13
Nodes (14): Msg, Installed, Latest, Staged, newer(), open_release_page(), State, Available (+6 more)

### Community 56 - "Community 56"
Cohesion: 0.18
Nodes (9): open(), align(), attr(), attrs(), message(), messages(), round_trip(), Socket (+1 more)

### Community 59 - "Community 59"
Cohesion: 0.20
Nodes (9): Bars(), DayLabels(), monthTotal(), rememberUsageLoader(), summarize(), Total(), UsageHistoryCard(), UsageSummary (+1 more)

### Community 62 - "Community 62"
Cohesion: 0.20
Nodes (4): Limiter, net_loop(), scheduler_loop(), Shared

### Community 65 - "Community 65"
Cohesion: 0.19
Nodes (12): Limits, default_devs(), del_class(), handle(), HOOK, IFB, line_devices(), MASK (+4 more)

### Community 66 - "Community 66"
Cohesion: 0.22
Nodes (18): steps, steps, steps, steps, if, name, run, shell (+10 more)

### Community 67 - "Community 67"
Cohesion: 0.20
Nodes (12): filters(), mib_bytes(), network_traffic(), networks(), priorities(), quotas(), SavedViews, Views (+4 more)

### Community 68 - "Community 68"
Cohesion: 0.25
Nodes (13): cell(), CELL_H, CELL_W, CellMark, Shape, Text, info(), LABEL_W (+5 more)

### Community 71 - "Community 71"
Cohesion: 0.15
Nodes (6): AndroidShim, Android build, Rust integration, Application, and VpnService, HOW, IMPACT, WHAT, WHY

### Community 72 - "Community 72"
Cohesion: 0.12
Nodes (3): PATH_TTL, PathCache, process_path()

### Community 73 - "Community 73"
Cohesion: 0.27
Nodes (6): CondStore, mutations_context_and_expiry_update_the_overlay_and_store(), NetCore, now_unix(), signed_unix(), local_day()

### Community 74 - "Community 74"
Cohesion: 0.12
Nodes (17): Cli, Cmd, Apps, Monitor, Policy, Priority, Rules, Run (+9 more)

### Community 75 - "Community 75"
Cohesion: 0.17
Nodes (4): RPC_C_AUTHN_WINNT, WfpBlocker, wide(), win_err()

### Community 76 - "Community 76"
Cohesion: 0.20
Nodes (3): TokenBucket, .currentRate, paced()

### Community 77 - "Community 77"
Cohesion: 0.19
Nodes (5): flowError(), Interfaces, TCPRelay, Network, os.log

### Community 78 - "Community 78"
Cohesion: 0.43
Nodes (3): StatusScreenTest, AppSettings, StatusScreen()

### Community 82 - "Community 82"
Cohesion: 0.18
Nodes (9): AppStats, CLOSED, enforcer_lock_is_exclusive(), EnforcerLock, LINGER, SAVE_EVERY, SavedApp, SavedTotals (+1 more)

### Community 83 - "Community 83"
Cohesion: 0.15
Nodes (15): AddCmd, Allow, Block, Limit, Priority, ConnDir, Both, In (+7 more)

### Community 84 - "Community 84"
Cohesion: 0.28
Nodes (13): ANSWER, answers(), blocked_reply(), matches_reply(), name(), parse_answers(), parse_query(), Query (+5 more)

### Community 86 - "Community 86"
Cohesion: 0.12
Nodes (16): CODE_SIGN_ENTITLEMENTS, CODE_SIGN_STYLE, CURRENT_PROJECT_VERSION, DEVELOPMENT_TEAM, ENABLE_HARDENED_RUNTIME, ENABLE_USER_SCRIPT_SANDBOXING, LIBRARY_SEARCH_PATHS, MARKETING_VERSION (+8 more)

### Community 87 - "Community 87"
Cohesion: 0.17
Nodes (7): activity_and_chart_preferences_round_trip(), file(), load_window_size(), save_window_size(), UiSettings, valid_size(), ZOOMS

### Community 89 - "Community 89"
Cohesion: 0.15
Nodes (8): History, HISTORY_BUCKET_SECONDS, HISTORY_BUCKETS, history_buckets_are_two_seconds(), meter_averages_closed_slots(), METER_SLOT_SECONDS, METER_SLOTS, RateMeter

### Community 90 - "Community 90"
Cohesion: 0.20
Nodes (7): checksum(), icmpv6_checksum(), make_reply(), relay(), test_checksum_known_packet(), test_v4_reply_id_restore_and_checksum(), test_v6_checksum_verifies_with_pseudo_header()

### Community 92 - "Community 92"
Cohesion: 0.14
Nodes (13): 1. VpnService Declaration, 2. QUERY_ALL_PACKAGES Justification, 3. PACKAGE_USAGE_STATS Justification, 4. Foreground Service Declaration (`specialUse`), 5. Data Safety Form Answers, 6. Pre-Submission Checklist, Architecture & Privacy, Core Purpose (+5 more)

### Community 93 - "Community 93"
Cohesion: 0.31
Nodes (11): ConnInfo, counter_drop_is_not_a_spike(), Differ, diffs_counters(), OUT, parse(), parse_addr(), parse_conn() (+3 more)

### Community 94 - "Community 94"
Cohesion: 0.19
Nodes (8): holds_the_rate(), MAX_BACKLOG, MAX_CREDIT, MAX_QUEUED_PACKETS, MIN_DELAY, small_lag_passes_and_credit_is_capped(), VirtualClock, Bucket

### Community 96 - "Community 96"
Cohesion: 0.17
Nodes (9): feature_json(), feature_text(), status_text(), BackendStatus, FeatureState, Active, Idle, NeedsAdmin (+1 more)

### Community 97 - "Community 97"
Cohesion: 0.22
Nodes (5): as_user(), Fs, invoking_user(), is_roots(), passwd()

### Community 98 - "Community 98"
Cohesion: 0.15
Nodes (12): runs-on, env, CARGO_TERM_COLOR, jobs, android, linux, windows, needs (+4 more)

### Community 99 - "Community 99"
Cohesion: 0.17
Nodes (13): path, properties, info, info, CFBundleDisplayName, CFBundleIconFile, CFBundlePackageType, CFBundleShortVersionString (+5 more)

### Community 100 - "Community 100"
Cohesion: 0.23
Nodes (3): HostListDownloader, FilterInputStream, HostListDownloaderTest

### Community 102 - "Community 102"
Cohesion: 0.24
Nodes (4): DailyLedger, retention_counts_calendar_days_and_offset_handles_epoch(), RETENTION_DAYS, sums_by_app_and_fills_empty_days()

### Community 104 - "Community 104"
Cohesion: 0.25
Nodes (6): AddConditionSheet(), ChoiceChip(), RateField(), TimeButton(), ConditionsSection(), nextClockTimeUnix()

### Community 105 - "Community 105"
Cohesion: 0.38
Nodes (4): add_list_and_policy(), edit_round_trip(), Env, errors_exit_1()

### Community 107 - "Community 107"
Cohesion: 0.18
Nodes (11): ASC_ISSUER_ID, ASC_KEY_ID, ASC_KEY_P8, ASC_KEY_PATH, CERT_P12, CERT_PASSWORD, GH_TOKEN, TAP_TOKEN (+3 more)

### Community 108 - "Community 108"
Cohesion: 0.18
Nodes (11): Tab, Activity, Apps, Blocker, Filters, Networks, Priorities, Quotas (+3 more)

### Community 109 - "Community 109"
Cohesion: 0.20
Nodes (9): Kind, Background, Budget, Cellular, Roaming, Schedule, ScreenOff, Until (+1 more)

### Community 110 - "Community 110"
Cohesion: 0.27
Nodes (4): merge_overlay(), now_unix(), overlay_takes_stricter_rules_and_respects_switches(), Policy

### Community 111 - "Community 111"
Cohesion: 0.33
Nodes (3): flow_addresses_decode(), flow_loop(), WdAddress

### Community 114 - "Community 114"
Cohesion: 0.25
Nodes (8): CapacityMode, Mode, Delay, Manual, Peak, PrioCmd, Mode, Show

### Community 116 - "Community 116"
Cohesion: 0.44
Nodes (3): Darwin, AppRule, Rules

### Community 117 - "Community 117"
Cohesion: 0.22
Nodes (9): platform, preBuildScripts, scheme, settings, type, basedOnDependencyAnalysis, name, script (+1 more)

### Community 118 - "Community 118"
Cohesion: 0.22
Nodes (7): next_priority(), NewKind, Allow, Deny, Limit, Priority, NewRuleForm

### Community 119 - "Community 119"
Cohesion: 0.25
Nodes (8): RulesCmd, Add, Clear, Disable, Enable, List, Rm, Weight

### Community 120 - "Community 120"
Cohesion: 0.29
Nodes (3): Handle, POLICY_VERSION, START_INSTANT

### Community 121 - "Community 121"
Cohesion: 0.29
Nodes (8): sources, platform, settings, sources, type, buildPhase, path, NetWardenProxy

### Community 122 - "Community 122"
Cohesion: 0.43
Nodes (7): check(), down(), inb(), NETWARDEN_CONFIG_DIR, say(), linux-e2e.sh script, up()

### Community 126 - "Community 126"
Cohesion: 0.33
Nodes (5): Feature, Active, Idle, NeedsAdmin, Unavailable

### Community 127 - "Community 127"
Cohesion: 0.33
Nodes (6): Level, Critical, High, Low, Normal, Priority

### Community 128 - "Community 128"
Cohesion: 0.62
Nodes (5): integer(), parse_sni(), record_end(), take(), vector()

### Community 129 - "Community 129"
Cohesion: 0.29
Nodes (7): release, contents, environment, if, needs, permissions, runs-on

### Community 130 - "Community 130"
Cohesion: 0.29
Nodes (6): macOS, name, options, deploymentTarget, settings, targets

### Community 131 - "Community 131"
Cohesion: 0.29
Nodes (6): Android pass 3: plan and parallel groups, Group 1 (running), Group 2 (after group 1), Group 3, Group 4, Not delegated / dropped

### Community 132 - "Community 132"
Cohesion: 0.33
Nodes (4): FlowKey, parse_packet(), parses_ipv4_tcp(), unmap()

### Community 133 - "Community 133"
Cohesion: 0.33
Nodes (6): SIGNED, macos, env, environment, needs, runs-on

### Community 134 - "Community 134"
Cohesion: 0.33
Nodes (6): version, version, id, outputs, runs-on, steps

### Community 135 - "Community 135"
Cohesion: 0.33
Nodes (6): on, pull_request, push, workflow_dispatch, branches, tags

### Community 136 - "Community 136"
Cohesion: 0.47
Nodes (3): netwarden_cli(), netwarden_main(), run()

### Community 137 - "Community 137"
Cohesion: 0.40
Nodes (5): NetWarden Linux Icon, Pulse Waveform, Pulse Waveform, Turquoise Shield, Shield and Pulse Icon

### Community 138 - "Community 138"
Cohesion: 0.50
Nodes (5): NetWarden icon: turquoise shield with pulse waveform on dark background, Pulse trace inside shield, Activity-monitoring pulse waveform, Protective shield motif, Teal shield outline

### Community 140 - "Community 140"
Cohesion: 0.40
Nodes (5): com.apple.networkextension.app-proxy, com.apple.networkextension.filter-data, NEMachServiceName, NEProviderClasses, NetworkExtension

### Community 141 - "Community 141"
Cohesion: 0.80
Nodes (5): netandroid, netcli, netcore, netplatform, netwarden

### Community 142 - "Community 142"
Cohesion: 0.40
Nodes (4): ChartStream, Both, Download, Upload

### Community 143 - "Community 143"
Cohesion: 0.50
Nodes (3): MAESTRO_CLI_ANALYSIS_NOTIFICATION_DISABLED, MAESTRO_CLI_NO_ANALYTICS, run.sh script

### Community 145 - "Community 145"
Cohesion: 0.50
Nodes (4): embed, framework, target, dependencies

### Community 146 - "Community 146"
Cohesion: 0.67
Nodes (4): Cross-user policy overwrite, Per-user policy file design, Network extension sandbox file denial, Admin-gated macOS policy changes

### Community 147 - "Community 147"
Cohesion: 0.50
Nodes (3): Goal, Key decisions (see android/PLAN.md), Status

### Community 156 - "Community 156"
Cohesion: 0.67
Nodes (3): Activity waveform, NetWarden macOS app icon, Protective shield

## Knowledge Gaps
- **217 isolated node(s):** `AddRule`, `DeleteRules`, `EditLimit`, `EditRule`, `Elevate` (+212 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1037 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **74 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `AppKey` connect `Community 30` to `Community 32`, `Community 67`, `Enforcer Decisions`, `Community 102`, `Community 39`, `Community 110`, `Desktop UI Frame`, `Controller Engine Caps`, `Community 82`, `Connection Labels`, `Community 49`, `Desktop History Chart`, `Community 118`, `Rule Actions`?**
  _High betweenness centrality (0.062) - this node is a cross-community bridge._
- **Are the 11 inferred relationships involving `FakeNetCore` (e.g. with `.actionsCallCoreWithRightArgumentsAndTriggerRefresh()` and `.errorIsStampedOnceAndKeepsItsFirstTimeAndNewErrorGetsNewTime()`) actually correct?**
  _`FakeNetCore` has 11 INFERRED edges - model-reasoned connections that need verification._
- **What connects `AddRule`, `DeleteRules`, `EditLimit` to the rest of the system?**
  _217 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Rules Screen Sections` be split into smaller, more focused modules?**
  _Cohesion score 0.06340326340326341 - nodes in this community are weakly interconnected._
- **Why does `TokenBucket` connect `Community 76` to `Community 116`, `Community 85`, `Community 77`?**
  _High betweenness centrality (0.059) - this node is a cross-community bridge._
- **Are the 12 inferred relationships involving `MainViewModel` (e.g. with `AndroidDeviceInfo` and `.actionsCallCoreWithRightArgumentsAndTriggerRefresh()`) actually correct?**
  _`MainViewModel` has 12 INFERRED edges - model-reasoned connections that need verification._
- **Should `Budget Notifier` be split into smaller, more focused modules?**
  _Cohesion score 0.0629800307219662 - nodes in this community are weakly interconnected._