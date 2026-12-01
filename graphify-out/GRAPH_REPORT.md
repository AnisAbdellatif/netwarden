# Graph Report - graphify-update  (2026-12-01)

## Corpus Check
- 85 files · ~65,454 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 13 file(s) not represented in the graph (top: (none) 4, .plist 2, .entitlements 2)

## Summary
- 1498 nodes · 2883 edges · 102 communities (74 shown, 28 thin omitted)
- Extraction: 98% EXTRACTED · 2% INFERRED · 0% AMBIGUOUS · INFERRED: 72 edges (avg confidence: 0.7)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- Divert & Shaper
- Rules & Settings
- Update & Cli
- Shaper & Wfp
- Enforce
- Theme
- AppKit & NetWarden/main.swift
- Units
- Apps & Shaper
- Priority & Engine
- Action & AddRule
- Units
- Activity & Rules
- Conns & Enforce
- App & Frame
- Zones
- Engine
- windows/mod.rs & Lease
- Icons
- Diag & Backend
- Settings Dialog
- Backend & Engine
- Etw
- Units
- Engine & Meter
- Nl & Diag
- Filter
- Info View
- Lists & Rules View
- Extra Views & Rules View
- macos/mod.rs & bundle_name()
- Status View
- AddCmd & Allow
- Cli & Cmd
- Backend
- BackendOptions & LinuxBackend
- Nettop
- Rules
- Provider
- Provider
- Backend
- Provider
- Build
- Project
- Asc
- Chart
- Rules
- Fsuser
- Project
- Meter
- Build
- Build
- Tab & Activity
- CapacityMode & .from()
- Rules
- Adapters
- Rules
- Project
- SortCol & Conns
- RulesCmd & Add
- Project
- Settings Dialog
- Linux E2E
- Level & Critical
- egui & MacShim
- Build
- Project
- Build
- Build
- Rules View
- Icon Linux
- Icon
- Filter
- Project
- Settings
- Build
- Project
- 152249 Bd90 & 160727 F14A
- Cargo
- Icon Macos
- 091044 48Fe & Platforms
- Build
- Release
- Icons
- Readme & Windows Arm64 Qos Limiter
- Cli & Platforms
- Stream
- 021210 5Bfb & Plan
- 102939 D359
- Readme
- Ci Version
- Cli
- Platforms
- 111054 74Ec
- 152249 Bd90
- Plan
- Readme

## God Nodes (most connected - your core abstractions)
1. `NetWardenApp` - 63 edges
2. `Action` - 49 edges
3. `Engine` - 44 edges
4. `Dir` - 33 edges
5. `AppKey` - 31 edges
6. `RuleSet` - 30 edges
7. `NetBackend` - 29 edges
8. `Policy` - 26 edges
9. `Extension` - 26 edges
10. `ByteUnit` - 25 edges

## Surprising Connections (you probably didn't know these)
- `rows()` --calls--> `fw()`  [INFERRED]
  src/ui/activity.rs → crates/netcli/src/lib.rs
- `rules_grid()` --calls--> `fw()`  [INFERRED]
  src/ui/info_view.rs → crates/netcli/src/lib.rs
- `Row` --references--> `ConnInfo`  [EXTRACTED]
  src/ui/activity.rs → crates/netcore/src/backend.rs
- `feature_badge()` --references--> `FeatureState`  [EXTRACTED]
  src/ui/mod.rs → crates/netcore/src/backend.rs
- `card()` --references--> `FeatureState`  [EXTRACTED]
  src/ui/status_view.rs → crates/netcore/src/backend.rs

## Import Cycles
- 2-file cycle: `crates/netplatform/src/lib.rs -> crates/netplatform/src/macos/mod.rs -> crates/netplatform/src/lib.rs`

## Communities (102 total, 28 thin omitted)

### Community 0 - "Divert & Shaper"
Cohesion: 0.06
Nodes (39): VirtualClock, Bucket, CloseFn, describe_open_error(), DLL_NAME, EVENT_FLOW_DELETED, EVENT_FLOW_ESTABLISHED, FLAG_RECV_ONLY (+31 more)

### Community 1 - "Rules & Settings"
Cohesion: 0.07
Nodes (23): app_key(), CapacityMode, Delay, Manual, Peak, Dir, Both, In (+15 more)

### Community 2 - "Update & Cli"
Cohesion: 0.07
Nodes (38): add_list_and_policy(), edit_round_trip(), Env, errors_exit_1(), apply(), asset(), brew(), cask() (+30 more)

### Community 3 - "Shaper & Wfp"
Cohesion: 0.05
Nodes (19): Limits, default_devs(), del_class(), handle(), HOOK, IFB, line_devices(), MASK (+11 more)

### Community 4 - "Enforce"
Cohesion: 0.05
Nodes (40): alive(), CTA_MARK, Decisions, DENY, Enforcer, FIRST, FREE, ids_stay_stable_across_rule_changes() (+32 more)

### Community 5 - "Theme"
Cohesion: 0.07
Nodes (34): ACCENT, app_color(), apply(), BG, CELL, CELL_HI, DENY, DIM (+26 more)

### Community 6 - "AppKit & NetWarden/main.swift"
Cohesion: 0.09
Nodes (6): AppKit, appIcon(), Extension, isAdmin(), onMain(), SystemExtensions

### Community 7 - "Units"
Cohesion: 0.08
Nodes (23): auto_unit(), ByteUnit, .ALL, Bit, .BITS, Byte, .BYTES, Gbit (+15 more)

### Community 8 - "Apps & Shaper"
Cohesion: 0.12
Nodes (23): holds_the_rate(), MAX_BACKLOG, MAX_CREDIT, MAX_QUEUED_PACKETS, MIN_DELAY, small_lag_passes_and_credit_is_capped(), Apps, best() (+15 more)

### Community 9 - "Priority & Engine"
Cohesion: 0.11
Nodes (18): ACTIVE, allocate(), Caps, Controller, differs(), differs_ignores_small_moves(), dns_rtt(), FLOOR (+10 more)

### Community 10 - "Action & AddRule"
Cohesion: 0.09
Nodes (22): Action, AddRule, DeleteRules, EditLimit, EditRule, Elevate, EnableRule, NewRuleFor (+14 more)

### Community 11 - "Units"
Cohesion: 0.10
Nodes (12): AppRow, describe(), feature_json(), file_name(), main(), rate_text(), resolve_app(), rows_text() (+4 more)

### Community 12 - "Activity & Rules"
Cohesion: 0.14
Nodes (20): Priority, .ALL, Critical, High, Low, Normal, app_icon(), bytes_or_blank() (+12 more)

### Community 13 - "Conns & Enforce"
Cohesion: 0.10
Nodes (9): parse_ip(), connections(), ERROR_INSUFFICIENT_BUFFER, NO_ERROR, port(), read_table(), rows(), tcp_state() (+1 more)

### Community 14 - "App & Frame"
Cohesion: 0.16
Nodes (8): NetWardenApp, resize_window_at_edge(), Screenshot, title_bar(), Uninstall, Confirm, Done, Running

### Community 15 - "Zones"
Cohesion: 0.12
Nodes (10): NetworkInterface, is_local(), adapter_totals(), counts_own_download_after_baseline(), interfaces(), net_devices(), OTHER_PID, own_lan_ip() (+2 more)

### Community 17 - "windows/mod.rs & Lease"
Cohesion: 0.11
Nodes (3): Lease, watchdog(), WindowsBackend

### Community 18 - "Icons"
Cohesion: 0.09
Nodes (3): app_icon(), file_description(), is_remote()

### Community 19 - "Diag & Backend"
Cohesion: 0.14
Nodes (14): Proto, Tcp, Udp, find(), INET_DIAG_INFO, owners(), owners_in(), parse() (+6 more)

### Community 20 - "Settings Dialog"
Cohesion: 0.16
Nodes (19): caption(), check(), CLIENT, FIELD_H, fixed_button(), fixed_combo(), fixed_field(), FOOTER_H (+11 more)

### Community 21 - "Backend & Engine"
Cohesion: 0.13
Nodes (9): AppIcon, ConnInfo, HEARTBEAT, LEASE, NullBackend, PollResult, ProcInfo, TrafficSample (+1 more)

### Community 22 - "Etw"
Cohesion: 0.11
Nodes (8): Counters, EtwMonitor, IN_EVENTS, KERNEL_NETWORK, KEYWORDS, LOCAL_PSEUDO_PID, OUT_EVENTS, SESSION_NAME

### Community 23 - "Units"
Cohesion: 0.24
Nodes (4): app_rows(), Ctx, parse_rate(), create_backend()

### Community 24 - "Engine & Meter"
Cohesion: 0.15
Nodes (14): CLOSED, enforcer_lock_is_exclusive(), EnforcerLock, engine(), heartbeats_only_when_enforcing_and_every_heartbeat_period(), LINGER, periodic_save_keeps_outside_edits(), reloads_rules_edited_outside() (+6 more)

### Community 25 - "Nl & Diag"
Cohesion: 0.18
Nodes (9): open(), align(), attr(), attrs(), message(), messages(), round_trip(), Socket (+1 more)

### Community 27 - "Info View"
Cohesion: 0.20
Nodes (13): cell(), CELL_H, CELL_W, CellMark, Shape, Text, info(), LABEL_W (+5 more)

### Community 28 - "Lists & Rules View"
Cohesion: 0.22
Nodes (8): applications(), blocker(), Item, items(), name_cell(), add_form(), show(), start_edit()

### Community 29 - "Extra Views & Rules View"
Cohesion: 0.19
Nodes (11): AppKey, filters(), mib_bytes(), network_traffic(), networks(), priorities(), quotas(), SavedViews (+3 more)

### Community 30 - "macos/mod.rs & bundle_name()"
Cohesion: 0.16
Nodes (10): bundle_name(), bundle_names(), EXTENSION_ID, ICON_SIZE, line_counters(), MacShim, pid_path(), ports() (+2 more)

### Community 31 - "Status View"
Cohesion: 0.14
Nodes (13): DEFAULT_LIMIT_BPS, feature_badge(), ICONS_PER_FRAME, priority_tip(), SCREENSHOT_FRAMES, TITLE_H, Visibility, All (+5 more)

### Community 32 - "AddCmd & Allow"
Cohesion: 0.15
Nodes (16): AddCmd, Allow, Block, Limit, Priority, ConnDir, Both, In (+8 more)

### Community 33 - "Cli & Cmd"
Cohesion: 0.12
Nodes (17): Cli, Cmd, Apps, Monitor, Policy, Priority, Rules, Run (+9 more)

### Community 34 - "Backend"
Cohesion: 0.14
Nodes (9): feature_text(), status_text(), BackendStatus, FeatureState, Active, Idle, NeedsAdmin, Unavailable (+1 more)

### Community 35 - "BackendOptions & LinuxBackend"
Cohesion: 0.15
Nodes (3): BackendOptions, LinuxBackend, is_admin()

### Community 36 - "Nettop"
Cohesion: 0.21
Nodes (10): counter_drop_is_not_a_spike(), Differ, diffs_counters(), OUT, parse(), parse_addr(), parse_conn(), parses_processes_and_connections() (+2 more)

### Community 37 - "Rules"
Cohesion: 0.20
Nodes (3): TokenBucket, .currentRate, paced()

### Community 38 - "Provider"
Cohesion: 0.19
Nodes (5): flowError(), Interfaces, TCPRelay, Network, os.log

### Community 40 - "Backend"
Cohesion: 0.12
Nodes (3): NetBackend, CONFIG_FILES, uninstall()

### Community 42 - "Build"
Cohesion: 0.25
Nodes (16): steps, steps, steps, id, if, name, run, shell (+8 more)

### Community 43 - "Project"
Cohesion: 0.12
Nodes (16): CODE_SIGN_ENTITLEMENTS, CODE_SIGN_STYLE, CURRENT_PROJECT_VERSION, DEVELOPMENT_TEAM, ENABLE_HARDENED_RUNTIME, ENABLE_USER_SCRIPT_SANDBOXING, LIBRARY_SEARCH_PATHS, MARKETING_VERSION (+8 more)

### Community 44 - "Asc"
Cohesion: 0.26
Nodes (5): b64(), call(), der_to_raw(), profiles(), token()

### Community 45 - "Chart"
Cohesion: 0.18
Nodes (5): axis_label(), draw(), nice_max(), SPANS, time_label()

### Community 46 - "Rules"
Cohesion: 0.19
Nodes (4): AppPolicy, Policy, MacBackend, policy_text()

### Community 47 - "Fsuser"
Cohesion: 0.20
Nodes (5): as_user(), Fs, invoking_user(), is_roots(), passwd()

### Community 48 - "Project"
Cohesion: 0.17
Nodes (13): path, properties, info, info, CFBundleDisplayName, CFBundleIconFile, CFBundlePackageType, CFBundleShortVersionString (+5 more)

### Community 49 - "Meter"
Cohesion: 0.18
Nodes (7): HISTORY_BUCKET_SECONDS, HISTORY_BUCKETS, history_buckets_are_two_seconds(), meter_averages_closed_slots(), METER_SLOT_SECONDS, METER_SLOTS, RateMeter

### Community 50 - "Build"
Cohesion: 0.18
Nodes (10): env, CARGO_TERM_COLOR, jobs, linux, windows, needs, runs-on, name (+2 more)

### Community 51 - "Build"
Cohesion: 0.18
Nodes (11): ASC_ISSUER_ID, ASC_KEY_ID, ASC_KEY_P8, ASC_KEY_PATH, CERT_P12, CERT_PASSWORD, GH_TOKEN, TAP_TOKEN (+3 more)

### Community 52 - "Tab & Activity"
Cohesion: 0.18
Nodes (11): Tab, Activity, Apps, Blocker, Filters, Networks, Priorities, Quotas (+3 more)

### Community 53 - "CapacityMode & .from()"
Cohesion: 0.25
Nodes (8): CapacityMode, Mode, Delay, Manual, Peak, PrioCmd, Mode, Show

### Community 54 - "Rules"
Cohesion: 0.22
Nodes (7): FwAction, Allow, Deny, RuleKind, Firewall, Limit, Priority

### Community 56 - "Rules"
Cohesion: 0.44
Nodes (3): Darwin, AppRule, Rules

### Community 57 - "Project"
Cohesion: 0.22
Nodes (9): platform, preBuildScripts, scheme, settings, type, basedOnDependencyAnalysis, name, script (+1 more)

### Community 58 - "SortCol & Conns"
Cohesion: 0.22
Nodes (9): SortCol, Conns, Name, RateIn, RateOut, RuleStatus, Status, TotalIn (+1 more)

### Community 59 - "RulesCmd & Add"
Cohesion: 0.25
Nodes (8): RulesCmd, Add, Clear, Disable, Enable, List, Rm, Weight

### Community 60 - "Project"
Cohesion: 0.29
Nodes (8): sources, platform, settings, sources, type, buildPhase, path, NetWardenProxy

### Community 61 - "Settings Dialog"
Cohesion: 0.32
Nodes (4): caption_bar(), nav(), SettingsDialog, show()

### Community 62 - "Linux E2E"
Cohesion: 0.43
Nodes (7): check(), down(), inb(), NETWARDEN_CONFIG_DIR, say(), linux-e2e.sh script, up()

### Community 63 - "Level & Critical"
Cohesion: 0.33
Nodes (6): Level, Critical, High, Low, Normal, Priority

### Community 64 - "egui & MacShim"
Cohesion: 0.38
Nodes (3): netwarden_cli(), netwarden_main(), run()

### Community 65 - "Build"
Cohesion: 0.29
Nodes (7): release, contents, environment, if, needs, permissions, runs-on

### Community 66 - "Project"
Cohesion: 0.29
Nodes (6): macOS, name, options, deploymentTarget, settings, targets

### Community 67 - "Build"
Cohesion: 0.33
Nodes (6): SIGNED, macos, env, environment, needs, runs-on

### Community 68 - "Build"
Cohesion: 0.33
Nodes (6): on, pull_request, push, workflow_dispatch, branches, tags

### Community 69 - "Rules View"
Cohesion: 0.33
Nodes (6): next_priority(), NewKind, Allow, Deny, Limit, Priority

### Community 70 - "Icon Linux"
Cohesion: 0.40
Nodes (5): NetWarden Linux Icon, Pulse Waveform, Pulse Waveform, Turquoise Shield, Shield and Pulse Icon

### Community 71 - "Icon"
Cohesion: 0.50
Nodes (5): NetWarden icon: turquoise shield with pulse waveform on dark background, Pulse trace inside shield, Activity-monitoring pulse waveform, Protective shield motif, Teal shield outline

### Community 73 - "Project"
Cohesion: 0.40
Nodes (5): com.apple.networkextension.app-proxy, com.apple.networkextension.filter-data, NEMachServiceName, NEProviderClasses, NetworkExtension

### Community 74 - "Settings"
Cohesion: 0.40
Nodes (4): ChartStream, Both, Download, Upload

### Community 75 - "Build"
Cohesion: 0.50
Nodes (4): version, version, outputs, runs-on

### Community 76 - "Project"
Cohesion: 0.50
Nodes (4): embed, framework, target, dependencies

### Community 77 - "152249 Bd90 & 160727 F14A"
Cohesion: 0.67
Nodes (4): Cross-user policy overwrite, Per-user policy file design, Network extension sandbox file denial, Admin-gated macOS policy changes

### Community 78 - "Cargo"
Cohesion: 1.00
Nodes (4): netcli, netcore, netplatform, netwarden

### Community 79 - "Icon Macos"
Cohesion: 0.67
Nodes (3): Activity waveform, NetWarden macOS app icon, Protective shield

## Knowledge Gaps
- **159 isolated node(s):** `Rules`, `Switch`, `Priority`, `Policy`, `Status` (+154 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 602 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **28 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `NetWardenApp` connect `App & Frame` to `Update & Cli`, `Backend`, `Action & AddRule`, `Settings`, `Activity & Rules`, `Engine`, `Settings Dialog`, `Tab & Activity`, `Settings Dialog`, `SortCol & Conns`, `Info View`, `Lists & Rules View`, `Extra Views & Rules View`, `Status View`?**
  _High betweenness centrality (0.066) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `NetWardenApp` (e.g. with `Views` and `NewRuleForm`) actually correct?**
  _`NetWardenApp` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Rules`, `Switch`, `Priority` to the rest of the system?**
  _159 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Divert & Shaper` be split into smaller, more focused modules?**
  _Cohesion score 0.055130784708249496 - nodes in this community are weakly interconnected._
- **Why does `run` connect `Build` to `Shaper & Wfp`, `Enforce`?**
  _High betweenness centrality (0.057) - this node is a cross-community bridge._
- **Are the 2 inferred relationships involving `Engine` (e.g. with `Caps` and `Controller`) actually correct?**
  _`Engine` has 2 INFERRED edges - model-reasoned connections that need verification._
- **Should `Rules & Settings` be split into smaller, more focused modules?**
  _Cohesion score 0.06912442396313365 - nodes in this community are weakly interconnected._