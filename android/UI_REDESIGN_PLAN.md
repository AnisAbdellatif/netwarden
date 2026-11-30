# NetWarden Android: UI redesign plan

Branch `feat/android-ui-redesign` (from `feat/android-implementation`).

## Design references
- Rendered PNGs: `~/Downloads/NetWarden Android-project/png/` — `Main.png` (Apps, VPN on), `HomeOffDark.png` (Apps, VPN off, dark), `AppDetail.png`, `Rules.png`, `Status.png` (Status + Settings merged), `Onboarding.png`, `Tablet.png` (expanded: rail + list-detail), `Surfaces.png` (notification, tile, consent text).
- HTML sources (exact text, sizes, colours): `~/Downloads/NetWarden Android-project/*.dc.html`. Open the PNG first; grep the HTML for exact copy.
- Follow the PNGs for layout, hierarchy and copy. Where a design shows data the app does not have (e.g. "started 09:14", "Yesterday, 18:42", "342 MB today"), drop the missing part — never fake data. Totals are "since reset", so write "N total", not "today".

## Global rules
- Material 3 only (Compose `material3`), M3 components and `MaterialTheme` tokens. No hard-coded colours outside `ui/theme/`.
- Dynamic colour stays on (Android 12+). The PNG colours are the static fallback scheme.
- Light + dark. Edge-to-edge (already enabled).
- Accessibility: 48dp touch targets; whole-row toggles (`Modifier.toggleable(role = Role.Switch)` with `Switch(onCheckedChange = null)`, existing pattern); state never colour-only (keep ↓ ↑ glyphs, badge text); content descriptions on icon buttons; font scaling.
- Rate numbers use tabular figures (`TextStyle(fontFeatureSettings = "tnum")`) so rows don't jitter at the 1 s refresh.
- All user text in string resources. **Each work package adds its strings in its own file** `res/values/strings_<pkg>.xml` (`strings_shell.xml`, `strings_apps.xml`, `strings_detail.xml`, `strings_rules_status.xml`, `strings_surfaces.xml`). Do not delete strings from `strings.xml`; unused ones are pruned at the end.
- Icons: `androidx.compose.material:material-icons-extended` (added in WP1) → `Icons.Outlined.*` / `Icons.Rounded.*` (Shield, Block, Speed, PowerSettingsNew, GridView, Checklist/Rule, MonitorHeart/ShowChart, Pause, ErrorOutline, Info, Lock, Delete, MoreVert, ChevronRight, Search).
- Keep the existing data layer (`MainViewModel`, uniffi `Snapshot`/`AppRow`/`RuleRow`, `formatRate`, `formatBytes`, `parseRate`). Don't change Rust.
- Every changed screen keeps/updates its `@Preview` and its androidTest in `app/src/androidTest/.../ui/`.
- Verify before committing: `cd android && ./gradlew :app:assembleDebug :app:testDebugUnitTest :app:compileDebugAndroidTestKotlin` must pass. Commit on your branch with a clear message.

## Theme (WP1) — static fallback, from the PNGs (seed #006A6A)
Light: primary 006A6A, onPrimary FFFFFF, primaryContainer 9CF1F0, onPrimaryContainer 002020, secondary 4A6363, onSecondary FFFFFF, secondaryContainer CCE8E7, onSecondaryContainer 051F1F, tertiary 4B607C, onTertiary FFFFFF, tertiaryContainer D3E4FF, onTertiaryContainer 041C35, error BA1A1A, errorContainer FFDAD6, onErrorContainer 410002, background/surface F4FBFA, onBackground/onSurface 161D1D, surfaceVariant DAE5E4, onSurfaceVariant 3F4948, outline 6F7979, outlineVariant BEC9C8, surfaceContainerLowest FFFFFF, surfaceContainerLow EFF5F4, surfaceContainer E9EFEE, surfaceContainerHigh E3E9E9, surfaceContainerHighest DDE4E3, inverseSurface 2B3231, inverseOnSurface ECF2F1, inversePrimary 80D5D4.
Dark: primary 80D5D4, onPrimary 003737, primaryContainer 004F4F, onPrimaryContainer 9CF1F0, secondary B0CCCB, onSecondary 1B3534, secondaryContainer 324B4B, onSecondaryContainer CCE8E7, tertiary B3C8E8, onTertiary 1C314B, tertiaryContainer 334863, onTertiaryContainer D3E4FF, error FFB4AB, onError 690005, errorContainer 93000A, onErrorContainer FFDAD6, background/surface 0E1514, onSurface DDE4E3, surfaceVariant 3F4948, onSurfaceVariant BEC9C8, outline 899392, outlineVariant 3F4948, surfaceContainerLowest 090F0F, surfaceContainerLow 161D1D, surfaceContainer 1A2121, surfaceContainerHigh 252B2B, surfaceContainerHighest 2F3636, inverseSurface DDE4E3, inverseOnSurface 2B3231, inversePrimary 006A6A.
Shapes: default M3, except `large = RoundedCornerShape(24.dp)` (cards), `extraLarge = 28.dp` (hero). Typography: default M3 (Roboto); package names and IP addresses use `FontFamily.Monospace`.

## Navigation (WP1)
- Top-level destinations: **Apps**, **Rules**, **Status** (Settings merges into Status in WP4). Icons: GridView, Checklist, MonitorHeart (or ShowChart).
- Compact width (< 600dp): `NavigationBar` at the bottom. Medium/expanded: `NavigationRail` on the left with a header **power FAB** (`LargeFloatingActionButton`-ish, primary container when on; starts/stops the VPN) as in `Tablet.png`. Use `currentWindowAdaptiveInfo().windowSizeClass` (already a dependency); hand-roll with `Row { NavigationRail; content }` / `Scaffold(bottomBar)`, no new navigation-suite dependency.
- Nav chrome hidden on `OnboardingRoute`, and on `AppDetailRoute` when the detail is shown alone (compact). Shown when list + detail are side by side.
- Selecting a tab resets the back stack to `[TabRoute]`; reselecting the current tab pops to its root. Back from a non-Apps tab root goes to Apps, then exits.
- Keep Navigation 3 `NavDisplay` + `ListDetailSceneStrategy` (Apps → detail and Rules → detail stay list-detail on wide screens).

## Screens
### Apps — VPN on (`Main.png`, `Tablet.png` left pane) — WP2
- Top bar: shield icon + "NetWarden" (titleLarge), search action icon. Tapping search expands a pill `TextField`/`SearchBar`-style field below the bar (rounded full, surfaceContainerHigh, leading search icon, clear button); on rail layouts the field is always visible (`Tablet.png`).
- **Hero card** (primaryContainer, extraLarge shape): label "MONITORING ON" (labelMedium, letter-spaced), rates `↓ 3.42 MB/s ↑ 1.31 MB/s` with the number in headlineMedium and the unit smaller (split `formatRate` output at the last space), subline "N apps online · nothing leaves this phone" (online = `apps.count { it.connections > 0u }`, plural resource). Square-rounded power button (primary, 64dp, 20dp corners, `PowerSettingsNew`) on the right stops the VPN — hidden when the rail shows its FAB (param `showPowerButton`).
  Inside, a surface-coloured inner card (large shape) with two whole-row toggle rows divided by a divider: **Blocker** (Block icon, subtitle "N block rules · applied" / "· **not applied**") and **Limiter** (Speed icon, "N limits saved · applied/not applied"). Counts from `rules`: blocks = `count { it.blocked }`, limits = `count { it.limitDown != null || it.limitUp != null }`; zero → "No block rules"/"No limits". On rail layouts the two rows are side-by-side compact chips-with-switch (`Tablet.png`).
- Section row: "Live · N apps" (titleSmall) + single-choice segmented button Rate/Total/Name (check icon on selected).
- **App row**: 40dp app icon (`AppIcon`, WP1), name (titleMedium); second line either badges (Blocked / Limit paused / Limited, `RuleBadge`, WP1) or "X total" (bodySmall). Trailing column: `↓ rate` (labelLarge, tnum) over `↑ rate` (bodySmall, onSurfaceVariant). Whole row clickable → detail; selected row (wide layout, current detail key) uses secondaryContainer background with large shape. Keep `apps_row_content_description` semantics.
- Empty: existing "No apps match" / "No traffic yet." centered with an icon.

### Apps — VPN off (`HomeOffDark.png`) — WP2
- If `snapshot.lastError != null`: error banner (errorContainer, large shape, ErrorOutline icon) with the error text and the hint "Starting NetWarden will turn that VPN off." when the error is the revoked/other-VPN case (show the hint always; it is harmless).
- **Hero off card** (surfaceContainerHigh): "MONITORING OFF", "Rules aren't enforced" (headlineSmall) when any rules exist, else "Not monitoring"; subline "N blocks and N limits are waiting" (or "Start monitoring to see live traffic"); outlined square power button; full-width pill `Button` "Start monitoring" (primary container colours as in PNG).
- "Usage today" (titleSmall, primary) + trailing "From Android usage stats" (labelMedium). Rows: icon, name, a thin `LinearProgressIndicator` (value = total / max total, `drawStopIndicator = {}`), total right (`formatBytes(rx+tx)`).
- No usage access: keep existing permission card (restyled as a tonal card with a "Grant usage access" button). Usage empty: existing text.

### App detail (`AppDetail.png`, `Tablet.png` right pane) — WP3
- Top bar: back (hidden when shown beside the list), overflow `MoreVert` menu with "Reset totals" (replaces the TextButton).
- Header: 56dp `AppIcon`, name (headlineSmall), package (bodySmall, Monospace, onSurfaceVariant).
- 2×2 stat tiles (surfaceContainer, medium shape 16dp): "↓ Download now", "↑ Upload now", "↓ Total", "↑ Total" (labelMedium + titleLarge tnum). Wide layout: a single row of three stats in the header ("↓ now", "↑ now", "Total").
- **Live traffic card** (outlined with outlineVariant, large shape): title + segmented 2 / 10 / 20 min; `TrafficChart` redesign: download = solid primary line + translucent primary area fill, upload = dashed tertiary line; dashed horizontal gridlines at max and max/2 with right-aligned labels (`formatRate`); x labels "−N min" and "now"; legend below `━ ↓ Download  ┅ ↑ Upload` (custom drawn swatches). Keep the existing content description.
- "Rules for this app" (titleSmall, primary).
- Notice card (tertiaryContainer, large shape, Info icon) when a rule exists for this app and its global switch is off: "The global **Limiter** is off. These limits are saved but not applied." + `TextButton` "Turn on Limiter"; same for Blocker ("…This block is saved but not applied." / "Turn on Blocker"). New params `blockerOn/limiterOn` come from snapshot; new callbacks `onSetBlockerOn`, `onSetLimiterOn` (wire to `viewModel.setBlockerOn/setLimiterOn` in `MainActivity`).
- Rules card (surfaceContainer, large shape) with dividers:
  - **Block internet** (Block icon, subtitle "Wi-Fi and mobile data", switch).
  - **Download limit** / **Upload limit** (↓ / ↑ glyph, subtitle "≤ 1 MB/s", "≤ 1 MB/s · paused" when limiter off, "Off" when no limit; switch). When on: `FlowRow` of `FilterChip`s 256 KB/s · 1 MB/s · 5 MB/s · Custom (presets via `parseRate("256KB")` etc.; selected = equal to current limit; Custom selected when the limit matches no preset or the user tapped it). Custom shows an `OutlinedTextField` "Custom download/upload rate", suffix "/s", supporting text "Number plus KB or MB, e.g. 500KB, 2MB", error text on bad parse, IME Done applies, plus a trailing check `IconButton` (cd "Apply") that applies. Switching on with no value applies 1 MB/s (existing behaviour). Once a custom value is applied the Custom chip reads "Custom · 500KB" (`Tablet.png`).
- "Open connections · N" (titleSmall): rows with remote address (Monospace bodyMedium; "Listening on :port" when remote is empty — derive port from `local` if present, else existing "listening" string) and trailing `proto · state` (labelSmall). Keep the 50-row cap + "+N more".
- Wide (≥ 600dp content width, use `BoxWithConstraints`): two columns — left = chart + connections, right = notice + rules (`Tablet.png`).

### Rules (`Rules.png`) — WP4
- Top-level tab, no back button. Top bar title "Rules".
- `FilterChip` row: "All · N", "Blocked · N", "Limited · N" (rememberSaveable local filter).
- Banner (tertiaryContainer, large shape, Speed/Block icon) when limiter off and any limits: "Limiter is off · N limit rules paused" + `TextButton` "Turn on"; same for blocker off with block rules.
- Rows: `AppIcon`, name, badges (`RuleBadge`: Blocked; "↓ ≤ 1 MB/s" / "↑ ≤ 500 KB/s", with " · paused" when the matching switch is off), trailing Delete `IconButton` (existing cd). Click row → detail.
- Confirm dialog (`AlertDialog`, Delete icon): "Remove rules for %s?", body "It gets full, unlimited internet access again. Its traffic totals are kept.", Cancel / Remove (Remove in error colour).
- Empty state: centred Checklist icon + existing `rules_empty`.
- New params: `blockerOn`, `limiterOn`, `onSetBlockerOn`, `onSetLimiterOn`; remove `onBack`.

### Status + Settings (`Status.png`) — WP4
- Top-level tab, title "Status". Delete `SettingsScreen.kt` and `SettingsRoute`; fold `SettingsScreenTest` into `StatusScreenTest`.
- Hero tile: primaryContainer when on (Shield icon, "VPN on", "Local only"), surfaceContainerHigh when off ("VPN off", "Not running").
- "Features" (titleSmall primary) card: Monitor ("Counts traffic per app"), Blocker ("Switch on · N rules" / "Switch off · N rules paused"), Limiter (same). Trailing status pill: Active (primaryContainer, check icon), Idle (outlined, Pause icon), Needs admin / Unavailable (errorContainer, warning icon).
- "Traffic now" card: Internet and Local network rows: label + `↓ x · ↑ y` and a `LinearProgressIndicator` showing that row's share of internet+local.
- "Last error" card (only if any): ErrorOutline icon + text.
- "Settings" card: Show speeds in bits, Hide system apps, **Start after reboot** (new, WP1 plumbing), Usage access (chevron, "Granted · shows today's usage while off" / "Not granted · tap to allow"), How NetWarden works (chevron → onboarding).
- Footer: "NetWarden for Android · version X".

### Onboarding (`Onboarding.png`) — WP4
- Illustration panel (surfaceContainer, extraLarge, ~220dp): Compose `Canvas` drawing — rounded phone outline with four tonal app squares, curved lines into a primary shield (Shield icon over a primary circle), dashed line to a globe icon; the bottom app's line ends in a short red (error) stroke = blocked.
- Headline "See and control every app's internet" (headlineMedium). Four rows: tonal 40dp rounded icon tile + title (titleMedium) + body (bodyMedium) — How it works (MonitorHeart), Stays on your phone (Shield), One VPN at a time (ErrorOutline/Info), Permissions (Lock). Copy from the PNG.
- Bottom-right pill `Button` "Continue". Scrollable.

### System surfaces (`Surfaces.png`) — WP5
- Foreground notification: title "Monitoring N apps" (plural; N = apps with connections), text "↓ x · ↑ y · Blocker on/off · Limiter on/off"; actions **Stop** and **Open**. Small icon: shield vector drawable.
- Revoked notification: title "NetWarden stopped", text "Another VPN app started. Block and limit rules are off until you restart.", action **Restart** → opens `MainActivity` with `action = ACTION_START_VPN` (constant on `MainActivity`; WP1 handles it).
- Quick Settings tile: label "NetWarden", subtitle (API 29+) "On · ↓ 3.4 MB/s" / "Off", shield icon.
- Consent pre-dialog text (WP1).

## Work packages
WP1 runs first (shared foundation). WP2–WP5 then run in parallel in separate worktrees branched from the WP1 commit; each touches only its listed files (+ its own `strings_<pkg>.xml` and its call site block in `MainActivity.kt`).

**WP1 — foundation & shell**: `gradle/libs.versions.toml` + `app/build.gradle.kts` (icons-extended from the BOM), `ui/theme/Theme.kt`, new `ui/components/Components.kt`, `ui/MainActivity.kt` (tabs, bar/rail + power FAB, chrome visibility, consent pre-dialog, `ACTION_START_VPN` intent handling incl. `onNewIntent`), `ui/Settings.kt` (`startOnBoot: Boolean = true`, `setStartOnBoot`, key `start_on_boot`), `ui/MainViewModel.kt` (`setStartOnBoot`), `boot/BootReceiver.kt` (also require `startOnBoot`), `test/.../Fakes.kt`, `MainViewModelTest.kt` (one test for `setStartOnBoot`), `strings_shell.xml`.
  `Components.kt` API:
  - `@Composable fun AppIcon(packageName: String?, name: String, size: Dp = 40.dp, modifier: Modifier = Modifier)` — real launcher icon (move the cached `getApplicationIcon` → `toBitmap` logic out of `AppsScreen`, process-wide `LruCache`/map keyed by package+size), fallback monogram (first letter, titleMedium) on a rounded (size*0.3 corners) tonal tile picked by `name.hashCode()` from primaryContainer/secondaryContainer/tertiaryContainer/errorContainer/surfaceContainerHighest with matching on-colour.
  - `enum class BadgeTone { Blocked, Limited, Paused }` + `@Composable fun RuleBadge(text: String, tone: BadgeTone, icon: ImageVector? = null, modifier: Modifier = Modifier)` — 24dp-high small-shape chip, labelMedium: Blocked = errorContainer; Limited = secondaryContainer; Paused = transparent with dashed outline border (outline colour).
  - `@Composable fun SectionHeader(text: String, modifier: Modifier = Modifier, trailing: @Composable (() -> Unit)? = null)` — titleSmall, primary, 16dp horizontal padding.
  - `@Composable fun RateValue(rate: String, numberStyle: TextStyle, unitStyle: TextStyle, prefix: String = "")` — splits "3.42 MB/s" at the last space, tnum.
  - `@Composable fun NoticeCard(text: AnnotatedString, icon: ImageVector, actionLabel: String?, onAction: () -> Unit, modifier: Modifier = Modifier)` — tertiaryContainer, large shape.
  - `@Composable fun ToggleRow(title: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit, modifier: Modifier = Modifier, subtitle: AnnotatedString? = null, leading: ImageVector? = null)` — whole-row toggleable `ListItem` with transparent container.
  - `@Composable fun LinkRow(title: String, subtitle: String?, onClick: () -> Unit)` — ListItem + ChevronRight.
  - `val TabularNumbers: TextStyle = TextStyle(fontFeatureSettings = "tnum")`.
  Existing screens keep compiling (minimal call-site updates only; Settings route stays until WP4; Rules/Status keep `onBack` until WP4 — pass a no-op).

**WP2 — Apps screen**: `ui/AppsScreen.kt`, `MainActivity.kt` Apps entry + `EmptyDetailPlaceholder` restyle (icon + text), `androidTest/.../AppsScreenTest.kt`, `strings_apps.xml`.

**WP3 — App detail + chart**: `ui/AppDetailScreen.kt`, `ui/TrafficChart.kt`, `MainActivity.kt` detail entry, new `androidTest/.../AppDetailScreenTest.kt` (block toggle, preset chip applies limit, bad custom input shows error, notice "Turn on Limiter" calls back), `strings_detail.xml`.

**WP4 — Rules, Status+Settings, Onboarding**: `ui/RulesScreen.kt`, `ui/StatusScreen.kt`, delete `ui/SettingsScreen.kt`, `ui/OnboardingScreen.kt`, `MainActivity.kt` Rules/Status/Settings/Onboarding entries and `SettingsRoute` removal, tests `RulesScreenTest`, `StatusScreenTest` (absorbs `SettingsScreenTest`, delete that file), `OnboardingScreenTest`, `strings_rules_status.xml`.

**WP5 — system surfaces**: `vpn/NetWardenVpnService.kt` (notification text/actions), `tile/VpnTileService.kt`, new `res/drawable/ic_shield.xml` (24dp vector, Material Symbols "shield"), `strings_surfaces.xml`. Does not touch `MainActivity.kt` (only uses `MainActivity.ACTION_START_VPN` from WP1).

**Final (orchestrator)**: merge WP2–WP5, prune unused strings (`./gradlew :app:lintDebug` UnusedResources), move kept strings files as needed, run tests, emulator screenshots of every screen in light/dark/compact/expanded, compare to the PNGs, request fixes.
