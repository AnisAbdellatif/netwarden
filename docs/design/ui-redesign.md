# NetWarden desktop UI redesign: design spec

Status: source of truth for the egui redesign on `feat/ui-redesign`. Implementers follow this; when the spec and the code disagree, the spec wins. When the spec is silent, pick the option most consistent with it and note it in your report.

## Goals

1. No widget should look like stock egui. Every interactive element goes through the kit in `src/ui/kit.rs`.
2. Move from a cloned NetLimiter layout (menu bar + tab strip + checkboxes) to a modern app shell: sidebar navigation, page header, inspector panel.
3. Data first: the traffic table is the product. Quiet chrome, readable numbers, colour only where it carries meaning.
4. Keep every feature. Redesign moves and restyles; it never drops an action. If you remove a control from one place, it must be reachable from another.

Non-goals: light theme (tokens are structured to allow it later), Android, macOS native menu bar.

## Design tokens (`src/ui/theme.rs`)

Replace the current palette constants. Keep old names only where callers need them during migration; remove them by the end.

### Colour (dark)

| Token | Value | Use |
|---|---|---|
| `BG_APP` | `#111214` | window / table background |
| `BG_SIDEBAR` | `#16171A` | title bar, sidebar, status bar |
| `BG_SURFACE` | `#1B1C20` | inspector, cards |
| `BG_ELEVATED` | `#232429` | popups, menus, modals, tooltips |
| `BG_INPUT` | `#141518` | text fields, selects, segmented track |
| `BG_CONTROL` | `#2A2B31` | secondary buttons, switch-off track uses `#3A3B41` |
| `HOVER` | white @ 5% | hover overlay on rows, ghost buttons, nav items |
| `PRESSED` | white @ 8% | pressed overlay, active nav item |
| `BORDER_SUBTLE` | white @ 6% | dividers, card outlines |
| `BORDER` | white @ 10% | input outlines, secondary button outline |
| `BORDER_STRONG` | white @ 18% | hovered input outline, unchecked checkbox |
| `TEXT` | `#ECEDEE` | primary text |
| `TEXT_2` | `#A0A1A7` | secondary text, inactive nav |
| `TEXT_3` | `#6B6C72` | captions, column headers, zero values, placeholders |
| `TEXT_DISABLED` | `#4A4B50` | |
| `ACCENT` | `#7C8CFF` | focus, selection, primary buttons, on-switches, active nav icon |
| `ACCENT_HOVER` | `#909EFF` | |
| `IN` | `#3DD68C` | download / incoming (rates, chart) |
| `OUT` | `#FF8A4C` | upload / outgoing |
| `SUCCESS` | `#46C97A` | allow, online dot, healthy status |
| `WARNING` | `#F5B841` | |
| `DANGER` | `#F2555A` | block/deny, destructive buttons, errors |

"X @ N%" means `Color32::from_rgba_unmultiplied` (or premultiplied equivalent) over the surface below. Tinted fills (chips, selection) are the colour at 14% alpha with the text in the full colour.

The per-app letter-avatar colours (`app_color`) stay, but desaturate them ~25% so they don't outshout the data.

### Type

System UI font (already loaded by `netplatform::system_ui_font`). Add a monospace family from the system (SF Mono / Menlo on macOS, Cascadia Mono / Consolas on Windows, DejaVu Sans Mono / Liberation Mono on Linux; fall back to egui's default) and use it **only** for numeric table cells, rates, byte counts, ports and IPs, so digits don't jitter.

| Style | Size | Colour | Notes |
|---|---|---|---|
| `page_title` | 18 | TEXT | semibold if a bold face can be loaded, else regular |
| `title` | 15 | TEXT | dialog titles, inspector app name |
| `body` | 13 | TEXT | default |
| `body_2` | 13 | TEXT_2 | |
| `small` | 12 | TEXT_2 | descriptions, tooltips |
| `caption` | 11 | TEXT_3 | column headers, section labels: uppercase, +0.6 letter spacing (`TextFormat::extra_letter_spacing`) |
| `num` | 12 | TEXT | monospace |

Register these as egui `TextStyle::Name(...)` entries and expose helpers (`kit::caption(ui, "Rules")` etc.) so call sites don't hand-build `RichText` sizes.

### Spacing, radius, size, elevation

- 4 px grid. Common gaps: 4, 8, 12, 16, 24.
- Radius: `R_SM = 4` (checkbox, chips, menu items), `R_MD = 6` (buttons, inputs, nav items), `R_LG = 10` (cards, popups), `R_XL = 12` (modals).
- Control heights: `H_SM = 24` (inside tables, compact toolbars), `H_MD = 28` (default), `H_LG = 32` (dialog footer buttons, sidebar nav items).
- Shadow for popups/menus/modals: offset (0, 8), blur 24, black @ 45%. Tooltips: offset (0, 4), blur 12, black @ 35%. Nothing else casts shadows.
- Focus ring: 2 px `ACCENT` @ 60% outside the control's rect (expand 2), radius = control radius + 2. Show on keyboard focus.
- Disabled: draw the control at 40% opacity, no hover.
- Motion: hover/press colour changes and switch knob animate with `ctx.animate_bool_with_time(id, on, 0.12)`. No other animation.

### Icons

Add the `egui-phosphor` crate at the version matching our egui (check its Cargo.toml), Regular weight, merged into the proportional family. Icons are 16 px in controls, 18 px in sidebar nav, 14 px inline in tables. Icon colour follows the text colour of its context unless stated. The existing `theme::Mark` drawings (filter funnel, tag, network marks) can stay where they encode data, restyled to the palette.

## Global egui style (`theme::apply`)

Set `Visuals`/`Style` so that anything not yet migrated already looks close:
- All widget states: `corner_radius = R_MD`, `expansion = 0`, no `bg_stroke` on inactive except text inputs (`BORDER`).
- inactive `weak_bg_fill = BG_CONTROL`, hovered = BG_CONTROL lightened 6%, active = lightened 10%.
- `selection.bg_fill = ACCENT @ 30%`, `selection.stroke = ACCENT`.
- `window_fill = BG_ELEVATED`, `window_stroke = BORDER_SUBTLE`, `window_corner_radius = R_XL`, `window_shadow` and `popup_shadow` per elevation above, `menu_corner_radius = R_LG`.
- `panel_fill = BG_APP`, `extreme_bg_color = BG_INPUT`, `faint_bg_color = HOVER`.
- `spacing.button_padding = (12, 5)`, `interact_size.y = H_MD`, `item_spacing = (8, 8)`, `menu_margin = 4`, `window_margin = 16`.
- Scrollbars: floating, `bar_width = 8`, `floating_width = 4`, handle `TEXT_3` @ 50% (80% on hover), no track.
- Tooltips: BG_ELEVATED, R_MD, padding (8, 6), `small` text.
- `override_text_color = None` (colour comes from styles); default text TEXT via `widgets.noninteractive.fg_stroke`.

## Widget kit (`src/ui/kit.rs`, new)

Each is a function (or a small builder where options multiply) returning `egui::Response`, drawn with `ui.allocate_exact_size` + painter so the look is fully ours. All take `enabled` via `ui.add_enabled`/`ui.is_enabled()` and support focus + keyboard (Space/Enter) where egui's originals did. Tooltips are added by callers via `.on_hover_text`.

| Widget | Spec |
|---|---|
| `button(ui, label, Kind)` / `button_icon(ui, icon, label, Kind)` | Height H_MD (or `.size(Size::Sm/Lg)`), padding-x 12, R_MD, 6 px icon-label gap. **Primary**: ACCENT fill, white text, hover ACCENT_HOVER. **Secondary**: BG_CONTROL fill + 1 px BORDER, TEXT; hover lighten. **Ghost**: no fill, TEXT_2 → TEXT on hover with HOVER fill. **Danger**: DANGER @ 14% fill, DANGER text; hover @ 22%. Pressed = PRESSED overlay. |
| `icon_button(ui, icon)` | Square H_MD (or H_SM), R_MD, ghost behaviour, icon TEXT_2 → TEXT. Optional `selected` state: PRESSED fill + ACCENT icon. |
| `switch(ui, &mut bool)` + `switch_labeled` | Track 32×18, radius 9; off `#3A3B41`, on ACCENT; knob 14 px white, animated. Label to the left in settings rows, to the right elsewhere. |
| `checkbox(ui, &mut bool, label)` | Only for multi-select lists and table row toggles; settings use `switch`. Box 16×16 R_SM; unchecked 1.5 px BORDER_STRONG on BG_INPUT; checked ACCENT fill + white 2 px check; indeterminate dash. |
| `segmented(ui, &mut T, &[(T, &str)])` | Track BG_INPUT, R_MD, padding 2, height H_MD; segment H_MD-4, R_SM; selected segment BG_CONTROL + TEXT, others TEXT_2 (hover TEXT). Replaces radio groups and `selectable_label` filter rows. |
| `select(ui, id, &mut T, options, fmt)` | Wraps `ComboBox`/popup. Closed: looks like a text field (BG_INPUT, 1 px BORDER, R_MD, H_MD) with `CARET_DOWN` icon in TEXT_3 at the right. Popup: BG_ELEVATED, R_LG, padding 4, shadow; items H_MD, R_SM, hover HOVER; selected item shows `CHECK` icon in ACCENT at the right. Optional colour swatch leading slot (used by Theme settings). |
| `text_field(ui, &mut String)` builder | BG_INPUT, 1 px BORDER (BORDER_STRONG on hover, ACCENT on focus + 3 px ACCENT @ 20% ring), R_MD, H_MD, padding-x 10, placeholder TEXT_3, optional `.width`, `.leading_icon`, `.suffix("KB/s")`, `.error(bool)` (DANGER border). |
| `search_field(ui, &mut String)` | `text_field` with `MAGNIFYING_GLASS` leading icon, `X` clear icon button when non-empty, placeholder "Search", Esc clears. |
| `chip(ui, text, Tone)` | Height 20, radius 10, padding-x 8, 11 px text. Tones: Neutral (white @ 8% / TEXT_2), Accent, Success, Warning, Danger, In, Out (colour @ 14% / colour). Optional leading icon 12 px. Clickable variant gets hover +6% alpha. |
| `dot(ui, color)` | 6 px status dot. |
| `card(ui, |ui| …)` | Frame: BG_SURFACE, 1 px BORDER_SUBTLE, R_LG, inner margin 16. `card_titled(ui, "RULES", …)` puts a `caption` header with 12 px gap. |
| `setting_row(ui, label, description, |ui| control)` | Inside a card: label TEXT 13 + optional description TEXT_2 12 on the left, control right-aligned, vertical padding 10, 1 px BORDER_SUBTLE divider between consecutive rows (not after the last). |
| `section_label(ui, text)` | `caption` style, 16 px top margin, 8 px bottom. |
| `nav_item(ui, icon, label, selected, badge)` | H_LG, R_MD, padding-x 10, icon 18 + 10 px gap + label 13. Inactive TEXT_2; hover HOVER + TEXT; selected PRESSED fill, TEXT, icon ACCENT. Optional trailing badge (count chip or warning dot). Collapsed mode: icon only, centred, tooltip = label. |
| `tabs(ui, &mut T, &[(T, &str)])` | Underline tabs for in-page sub-views: TEXT_2, selected TEXT with 2 px ACCENT underline, hover TEXT. |
| `modal(ctx, id, title, open, |ui| body, |ui| footer)` | Scrim black @ 50% over the whole window; centred panel BG_ELEVATED, R_XL, shadow; header 52 px: `title` + close `icon_button(X)`; body padding 24; footer right-aligned buttons, 16 px padding, top divider BORDER_SUBTLE. Esc and scrim click close (unless the caller marks it busy). |
| `menu_item(ui, icon, label, shortcut)` | H_MD, R_SM, icon 16 TEXT_2, label TEXT, shortcut TEXT_3 right-aligned; for use inside egui menus/popups. |
| `empty_state(ui, icon, title, body)` | Centred icon 32 TEXT_3, `title`, `small` body, optional button. |

Table helpers (also in kit, used by every list view):
- `table_header_cell(ui, label, sort: Option<bool>, align)` → `caption` text, sort arrow `CARET_UP/DOWN` 12 px ACCENT when sorted, hover TEXT_2. Header row height 32, background BG_APP, 1 px BORDER_SUBTLE bottom. No vertical grid lines anywhere.
- Row height 30 (`H_SM + 6`). Hover: HOVER fill across the full row. Selected: ACCENT @ 14% fill across the row + 2 px ACCENT bar on the left edge; text stays TEXT. No zebra striping. Group/child rows indent 20 px per level.
- `num_cell(ui, value, text, align_right)` → monospace `num`; zero/empty renders as `—` in TEXT_3.
- `rate_cell(ui, bps, max_bps, Dir)` → `num_cell` plus a 2 px tall bar at the cell bottom, width ∝ bps/max (sqrt scale), colour IN/OUT @ 60%. Replaces the grey "busy cell" backgrounds.

Add a dev aid: `NETWARDEN_SHOT_GALLERY=1` with `--screenshot` renders a full-window gallery of every kit widget in every state (normal, hover is impossible in a shot so show a "forced hover" variant via a debug flag, selected, disabled, focus). This is how the designer reviews the kit.

Also add `NETWARDEN_SHOT_TAB=<activity|rules|networks|status>` (the removed names still work: blocker/priorities/quotas open Rules on that filter, filters/apps open Activity) so screenshots can capture each page, plus `NETWARDEN_SHOT_FILTERS` / `_QUOTA` (open those modals), `_PATH` (Path column first), `_SEED` (demo rules and quotas, in memory), and `NETWARDEN_SHOT_SELECT=1` to pre-select the first app row so the inspector is populated.

## App shell (`src/ui/mod.rs`)

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ title bar 38 px (BG_SIDEBAR): window controls · "NetWarden" TEXT_2 centred   │
├─────────────┬────────────────────────────────────────────┬───────────────────┤
│ SIDEBAR     │ PAGE HEADER 56 px                          │ INSPECTOR 340 px  │
│ 216 px      │ Title · page controls ········ search  [⊟] │ (when selection)  │
│ BG_SIDEBAR  ├────────────────────────────────────────────┤                   │
│             │ CONTENT (table)                            │                   │
│ host ● name │                                            │                   │
│ ─────────── │                                            │                   │
│ ◉ Activity  │                                            │                   │
│ ☰ Rules     │                                            │                   │
│ ⌂ Networks  │                                            │                   │
│             │                                            │                   │
│ PROTECTION  │                                            │                   │
│ Blocker  ⬤○ │                                            │                   │
│ Limiter  ○⬤ │                                            │                   │
│ Priority ○⬤ │                                            │                   │
│ ─────────── │                                            │                   │
│ ⚠ Status  ! │                                            │                   │
│ ⚙ Settings  │                                            │                   │
│ ⋯ More      │                                            │                   │
├─────────────┴────────────────────────────────────────────┴───────────────────┤
│ status bar 26 px (BG_SIDEBAR): ● 3 features need attention · Filtered view  │
└──────────────────────────────────────────────────────────────────────────────┘
```

- **Title bar**: keep the custom draggable title bar and edge resizing; restyle to BG_SIDEBAR, 38 px, title text TEXT_2 13, window buttons as `icon_button`s (close hover DANGER fill). No 1 px light Windows-style bar.
- **Sidebar** (216 px, 1 px BORDER_SUBTLE right edge, padding 12):
  - Header: host name (`title`, TEXT) with an online `dot`, subtitle "This computer" `small`. Clicking it selects the host row (what clicking the host did before).
  - Nav: three pages as `nav_item`s: Activity `PULSE`, Rules `LIST_CHECKS`, Networks `GLOBE`. The former Filters, Applications, Blocker, Priorities and Quotas pages are folded into these (see Pages); Status stays in the footer.
  - "PROTECTION" `section_label`, then three rows: label + `switch` for Blocker / Limiter / Priorities (replacing the title-bar checkboxes). Disabled-with-tooltip behaviour must match what `toolbar_check` does today.
  - Footer pinned to bottom: `nav_item` Status (warning badge when any feature isn't working; this replaces the "Some features aren't working — see Status" text), `nav_item` Settings (opens the Options modal), `nav_item` More (`DOTS_THREE`) opening a menu with everything from today's File / Tools / Window / Zoom / Help menus, grouped with separators and `menu_item`s.
  - Collapsible to 60 px icon rail via a `SIDEBAR_SIMPLE` icon button in the sidebar header; persist in UI settings.
- **Page header** (56 px, padding-x 20, 1 px BORDER_SUBTLE bottom): `page_title` + page-specific controls left (Activity: `segmented` All/Online/Offline; Units `select`), right: page actions as `icon_button`s with tooltips (reset totals, column settings, chart toggle), `search_field` 240 px, inspector toggle `icon_button(SIDEBAR_SIMPLE mirrored)` selected when open.
- **Units** select moves from the title bar to the Activity page header (and is also in Settings).
- **Status bar** 26 px: left `small` status text with coloured dot (SUCCESS / WARNING / DANGER); right "Filtered view" becomes a clickable Accent `chip` with `FUNNEL` icon when a filter is active.
- **Update banner** (`update_banner`): a slim bar under the page header, ACCENT @ 14% background, `ARROW_CIRCLE_UP` icon, text, Primary sm "Update" + ghost "Later".

## Pages

### Activity (`activity.rs`)
- Table per the table helpers. Columns keep their order/visibility logic (`settings::Col`, `MoveCol`) and sort behaviour.
- Name cell: online `dot` (SUCCESS, or nothing when offline: don't draw a dim dot), expand chevron `CARET_RIGHT`/`CARET_DOWN` 12 px TEXT_3, app icon 18 px with R_SM clip (letter avatar fallback: R_SM rounded square, desaturated `app_color` @ 20% bg + full colour letter), name TEXT; child/group rows (Filters, Tags, Internet, LocalNetwork) TEXT_2 with their Mark icon in TEXT_3.
- Rates: `rate_cell`. Totals/connections: `num_cell`.
- Rule Status: replace the dotted capsule. Show only rules that are set, as compact 18 px icon chips in a row (blocker in/out: `PROHIBIT` DANGER or `CHECK` SUCCESS; limit: `GAUGE` Accent; priority: `ARROWS_DOWN_UP` Warning; quota: `CHART_PIE_SLICE`), each with an arrow glyph or tooltip for In/Out; nothing set → empty cell. Clicking keeps the current actions.
- Limit cells (DL/UL Limit): unset → `—` TEXT_3, on row hover shows a ghost "Set" text button; set → `checkbox` (enabled state) + monospace value, clicking value opens the limit editor. Same actions as today.
- Firewall cells (`fw_cell`): Allow/Deny/unset as chips (Success "Allow", Danger "Deny", `—`).
- Empty search result → `empty_state`.

### Rules, Networks (and what the removed pages became)
Same table helpers, same header, same row behaviour.
- **Rules**: a `segmented` filter bar (All / Block / Limit / Priority / Quota, with counts) under the page header, combined with the header search. One table holds engine rules and quotas (quotas live in `views.json`, one total-data budget per app; columns that don't apply show `—`). The Weight column is a −/+ stepper (`Action::SetRuleWeight`) and sortable, as are Type and For. Block filter: Blocker status + on/off and the "by application" note; Priority filter: "Priority works through the Limiter" warning when the limiter is off, held-app count, and a "Connection speed…" link to Settings. "Add rule" offers Quota, which routes to the quota editor (`kit::Modal`).
- **Activity** absorbs Applications (optional **Path** column, `settings::Col::Path`, off by default) and Blocker (In/Out Blocker columns). Row context menu: Add rule, Set/Edit quota, Reset totals, Delete rules. The "Filters" tree row (click or context menu) and More ▸ Filters… open the **Manage filters** modal (list + editor).
- **Settings ▸ Priorities** (page 2): connection speed (Measured peak / Entered / Delay-based, Mbit/s fields; line speeds are always decimal). Applied with Apply/Save.
- Inspector Quota row: one chip (budget is not directional) opening the quota editor for the selected app.
Enable/disable switches use `checkbox` inside tables, `switch` elsewhere. Row actions (edit/delete) as `icon_button`s (`PENCIL_SIMPLE`, `TRASH`) visible on row hover only. Inline weight/priority editors use `select` or `segmented`.

### Inspector (`info_view.rs`, `chart.rs`)
- Panel BG_SURFACE, 340 px, 1 px BORDER_SUBTLE left edge, padding 16, scrollable.
- Header: app icon 32 + name (`title`) + path/kind `small` TEXT_3 (truncate middle), close `icon_button(X)`. No "Info View" title bar.
- `card_titled("RULES")`: four rows Blocker / Limit / Priority / Quota; each row: label `body_2` left, then In and Out controls as clickable chips showing the current state ("Not set" Neutral with `PLUS` icon; "Blocked" Danger; "Allowed" Success; "512 KB/s" Accent; …). Header cells "In ↓" / "Out ↑" as `caption`, tinted IN/OUT. Below: ghost button "Add rule" with `PLUS`.
- `card_titled("TOOLS")`: vertical list of ghost buttons with icons (Traffic stats `CHART_LINE`, Connection history `CLOCK_COUNTER_CLOCKWISE`, Delete rules `TRASH` Danger-ghost, Kill connections `PLUGS` Danger-ghost).
- Traffic chart as `card_titled("TRAFFIC")` at the bottom of the inspector (not a separate pane with its own title bar): legend as two chips (In ↓ 1.29 Gbit, Out ↑ 1.22 Gbit), pause/reset as `icon_button`s in the card header. Chart: no box border, horizontal grid lines only at BORDER_SUBTLE, axis labels `caption` (not uppercase) TEXT_3, series as lines 1.5 px in IN/OUT with area fill colour @ 18% fading to 0 (draw a vertical gradient mesh), upload drawn second.
- Nothing selected → `empty_state(CURSOR_CLICK, "Select an app", "Pick a row to see its rules and traffic.")`.

### Status / Doctor (`status_view.rs`, `doctor.rs`)
Cards per feature: icon, name, state chip (Success "Working", Warning "Needs permission", Danger "Not working"), explanation `small`, action buttons (Primary for the fix action).

### Dialogs (`settings_dialog.rs`, `about.rs`, `update.rs`, limit editor + uninstall in `mod.rs`)
- All use `kit::modal`.
- **Settings** (was "Options"): 820 × min(640, window − 80). Left nav 200 px (BG_SURFACE), four flat `nav_item`s (H_MD, no groups): **General** (interface size, Units bytes/bits, Unit base 1000 KB / 1024 KiB, Start at login, Update channel), **Activity** (column switches, Update continuously, Traffic chart card), **Priorities**, **Data** (data folder + reveal button, Keep history 7/30/93/365 days/Forever, Reset all totals with a confirm step). Settings NetWarden does not have are not shown. Blocker/Limiter/Priorities on/off live only in the sidebar PROTECTION switches. Right-clicking an Activity column header opens the same column toggles. Unit base is `netcore::units::set_base` (a process-wide atomic; CLI/Android keep the classic 1024 + KB default); Start at login is read from the OS (`netplatform::autostart`, entry passes `--login` so no elevation prompt); Keep history is `RuleSet::history_days` in rules.json. Right: `page_title`, then cards of `setting_row`s; every boolean is a `switch`. Footer: ghost "Cancel", secondary "Apply", primary "Save".
- **Limit editor**: title "Download limit · <app>"; body: `text_field` with `select` for unit side by side, suggestions as clickable chips, history list rows; footer Danger-ghost "Delete" left, Cancel / Save right.
- **About**: app icon 64, name `page_title`, version chip, links as ghost buttons with icons, credits `small`.
- **Update**: release notes in a scrollable card, progress via a 4 px ACCENT progress bar (R 2) on BG_INPUT track.
- **Uninstall**: Danger primary button; result list in a card.

## Verification (every implementer)

- `cargo build` + `cargo clippy --all-targets` clean; `cargo test` passes.
- Screenshot every page/dialog you changed with the `--screenshot` dev aids (`NETWARDEN_SHOT_TAB`, `NETWARDEN_SHOT_SELECT`, `NETWARDEN_SHOT_OPTIONS=<0..3>`, `NETWARDEN_SHOT_ABOUT`, `NETWARDEN_SHOT_GALLERY`) into `/tmp/nw-shots/<area>-*.png`, look at each, and fix what doesn't match this spec before reporting. List the screenshot paths in your report.
- No stock-looking egui widget (`ui.button`, `ui.checkbox`, `ui.radio_value`, `ui.selectable_label`, raw `ComboBox`, raw `TextEdit`) left in files you own, except inside `kit.rs`. `grep` for them before reporting.
