//! The window. Talks only to `netcore::Engine`; nothing here is OS-specific.
//!
//! App shell (docs/design/ui-redesign.md): title bar, collapsible sidebar (host, pages,
//! protection switches, Status / Settings / More), page header, content, inspector, status bar.

mod about;
mod gallery;
mod kit;
mod activity;
mod chart;
mod doctor;
mod extra_views;
mod notify;
mod info_view;
mod rules_view;
pub(crate) mod settings;
mod settings_dialog;
mod traffic_stats;
mod tray;
mod status_view;
mod theme;
mod update;

use eframe::egui::{self, Color32, RichText};
use netcore::units::{self, ByteUnit};
use netcore::{AppKey, Dir, Engine, FeatureState, FwAction, NetBackend, RuleKind};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Value proposed when a limit is switched on for an app that has none yet: 5 KB/s.
pub const DEFAULT_LIMIT_BPS: u32 = 5 * 1024;
/// Frames drawn before the automated picture is taken.
const SCREENSHOT_FRAMES: u32 = 120;
/// Icons loaded per frame, so a long list doesn't stall a frame.
const ICONS_PER_FRAME: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Activity,
    Rules,
    Networks,
    Status,
}

/// The sidebar's pages, in order. Status sits in the sidebar footer.
const TABS: [(Tab, theme::Icon, &str); 3] = [
    (Tab::Activity, theme::icon::PULSE, "Activity"),
    (Tab::Rules, theme::icon::LIST_CHECKS, "Rules"),
    (Tab::Networks, theme::icon::GLOBE, "Networks"),
];

/// Window size at zoom 1.0 (with its title bar), like the reference picture.
const WINDOW_SIZE: [f32; 2] = [1422.0, 1012.0];
/// Height of the drawn title bar.
const TITLE_H: f32 = 38.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortCol {
    Status,
    RuleStatus,
    Name,
    RateIn,
    RateOut,
    TotalIn,
    TotalOut,
    Conns,
    LimitIn,
    LimitOut,
    Priority,
    FwIn,
    FwOut,
    Path,
}

/// Which apps the activity list shows (the original's All / Online / Offline).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    All,
    Online,
    Offline,
}

/// Something the person did, applied after drawing (so the engine isn't borrowed twice).
enum Uninstall {
    Confirm,
    Running(std::sync::mpsc::Receiver<Result<Vec<String>, String>>),
    Done(Result<Vec<String>, String>),
}

pub enum Action {
    /// None selects the computer row.
    Select(Option<AppKey>),
    ToggleExpand(AppKey),
    ToggleLimit(AppKey, Dir, bool),
    EditLimit(AppKey, Dir),
    SetFw(AppKey, Dir, Option<FwAction>),
    SetPriority(AppKey, Option<netcore::Priority>),
    RemoveRule(u64),
    EnableRule(u64, bool),
    SetRuleWeight(u64, i32),
    EditRule {
        id: u64,
        key: AppKey,
        dir: Dir,
        kind: RuleKind,
    },
    AddRule {
        key: AppKey,
        dir: Dir,
        kind: RuleKind,
    },
    /// Open the Rules page with this app chosen.
    NewRuleFor(AppKey),
    DeleteRules(AppKey),
    SetBlocker(bool),
    SetLimiter(bool),
    SetPriorities(bool),
    Elevate,
    TrafficStats(Option<AppKey>),
    ResetTotals(Option<AppKey>),
    Sort(SortCol),
    OpenFilters,
    /// Open the quota editor on this app's budget.
    EditQuota(AppKey),
    MoveCol(settings::Col, settings::Col),
    ToggleCol(settings::Col),
}

/// Click order of the priority cells: not set (Normal) → High → Critical → Low → not set.
fn next_priority(p: Option<netcore::Priority>) -> Option<netcore::Priority> {
    use netcore::Priority::*;
    match p {
        None | Some(Normal) => Some(High),
        Some(High) => Some(Critical),
        Some(Critical) => Some(Low),
        Some(Low) => None,
    }
}

/// Hover text of a priority cell, with the cap priority puts on the app right now.
fn priority_tip(app: &NetWardenApp, key: &str) -> String {
    let level = app.engine.rules.effective_priority(key);
    let mut tip = format!(
        "Priority: {}",
        level.map_or("Normal (not set)", |l| l.label())
    );
    if let Some(&(cin, cout)) = app.engine.priority_caps.get(key) {
        let f = |v: Option<u32>| {
            v.map_or("—".to_string(), |v| {
                format!("{}/s", units::format_bytes(v as f64, app.bits))
            })
        };
        tip += &format!(
            "\nHeld back for higher-priority apps: download {}, upload {}",
            f(cin),
            f(cout)
        );
    }
    tip + "\nClick to change"
}

/// The one-line health summary shown in the status bar and as the sidebar's Status badge.
struct StatusLine {
    color: Color32,
    text: String,
    tip: String,
    click: StatusClick,
    attention: bool,
}

enum StatusClick {
    Status,
    Elevate,
}

pub struct LimitEditor {
    key: AppKey,
    name: String,
    dir: Dir,
    text: String,
    unit: ByteUnit,
    error: Option<String>,
    /// The limit rule being edited, so it can be deleted from the dialog.
    existing: Option<u64>,
    /// Quick picks: limits used before (newest first), then the standard values.
    suggestions: Vec<u32>,
}

struct Screenshot {
    path: PathBuf,
    frames: u32,
    requested: bool,
    image: std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>>>,
}

pub struct NetWardenApp {
    engine: Engine,
    claim: Option<std::sync::Arc<netcore::engine::EnforcerLock>>,
    stopped: bool,
    host: String,
    tab: Tab,
    /// None = the computer row.
    selected: Option<AppKey>,
    expanded: HashSet<AppKey>,
    sort: SortCol,
    sort_desc: bool,
    filter: String,
    visibility: Visibility,
    bits: bool,
    binary_units: bool,
    /// "Default with Chart" layout (chart under the Info View).
    with_chart: bool,
    /// Extra columns (totals, connections) in the activity list.
    cols: settings::Columns,
    auto_refresh: bool,
    settings_dialog: Option<settings_dialog::SettingsDialog>,
    chart_paused: Option<netcore::meter::History>,
    limit_editor: Option<LimitEditor>,
    new_rule: rules_view::NewRuleForm,
    notice: Option<String>,
    uninstall: Option<Uninstall>,
    traffic_stats: Option<traffic_stats::Stats>,
    about: bool,
    /// Sidebar shown as a 60 px icon rail (persisted).
    sidebar_collapsed: bool,
    /// Inspector panel shown (persisted).
    inspector_open: bool,
    // tray
    tray: tray::Prefs,
    more_open: bool,
    /// Draw the custom title bar (always on Windows; a dev aid elsewhere).
    custom_title_bar: bool,
    /// Dev aid: `NETWARDEN_SHOT_GALLERY=<page>` draws the kit gallery instead of the app.
    gallery: Option<u8>,
    screenshot: Option<Screenshot>,
    /// 2-second history buckets shown across the chart.
    chart_buckets: usize,
    chart_stream: settings::ChartStream,
    chart_shared_axis: bool,
    icons: HashMap<AppKey, Option<egui::TextureHandle>>,
    /// Screen pixels per point the person chose.
    zoom: f32,
    /// Frames since start; the window is sized once the zoom is in place.
    frame: u32,
    window_size: Option<[f32; 2]>,
    /// When the window size last changed and hasn't been written yet.
    size_changed: Option<Instant>,
    views: extra_views::Views,
    updater: update::Updater,
    doctor: doctor::Doctor,
    notifier: notify::Notifier,
}

/// Makes every byte/bit formatter and parser use the chosen base (1000 KB or 1024 KiB).
fn apply_unit_base(binary: bool) {
    units::set_base(if binary { units::UnitBase::Binary } else { units::UnitBase::Decimal });
}

impl NetWardenApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        backend: Box<dyn NetBackend>,
        screenshot: Option<PathBuf>,
        // Set when another process enforces the rules: this one only watches.
        watch_only: Option<String>,
        claim: Option<netcore::engine::EnforcerLock>,
    ) -> Self {
        theme::apply(&cc.egui_ctx);
        // The zoom is ours (Window ▸ Zoom), so the keyboard shortcuts don't fight it.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let engine = Engine::new(backend, screenshot.is_some() || watch_only.is_some());
        let host = engine.host_name();
        let ui_settings = settings::UiSettings::load(engine.config_dir());
        let window_size = if screenshot.is_none() {
            settings::load_window_size(engine.config_dir())
        } else {
            None
        };
        let views = extra_views::Views::load(engine.config_dir());
        let config_dir = engine.config_dir().to_path_buf();
        apply_unit_base(ui_settings.binary_units);
        let mut app = NetWardenApp {
            engine,
            claim: claim.map(std::sync::Arc::new),
            stopped: false,
            host,
            tab: Tab::Activity,
            selected: None,
            expanded: HashSet::new(),
            sort: SortCol::Status,
            sort_desc: true,
            filter: String::new(),
            visibility: Visibility::All,
            bits: ui_settings.bits,
            binary_units: ui_settings.binary_units,
            with_chart: ui_settings.with_chart,
            cols: ui_settings.cols,
            auto_refresh: ui_settings.auto_refresh,
            settings_dialog: None,
            chart_paused: None,
            limit_editor: None,
            new_rule: Default::default(),
            uninstall: None,
            traffic_stats: None,
            about: false,
            sidebar_collapsed: ui_settings.sidebar_collapsed,
            inspector_open: ui_settings.inspector_open,
            // tray
            tray: tray::Prefs::of(&ui_settings),
            more_open: false,
            custom_title_bar: cfg!(windows),
            gallery: None,
            notice: watch_only
                .map(|m| format!("{m}.\nThis window only watches; rule changes are disabled.")),
            screenshot: screenshot.map(|path| Screenshot {
                path,
                frames: 0,
                requested: false,
                image: Default::default(),
            }),
            chart_buckets: match ui_settings.chart_buckets {
                n @ (60 | 300 | 600) => n,
                _ => 300,
            },
            chart_stream: ui_settings.chart_stream,
            chart_shared_axis: ui_settings.chart_shared_axis,
            icons: HashMap::new(),
            zoom: ui_settings.zoom,
            frame: 0,
            window_size,
            size_changed: None,
            views,
            updater: update::Updater::new(ui_settings.beta),
            doctor: doctor::Doctor::default(),
            notifier: notify::Notifier::new(&config_dir, &ui_settings),
        };
        app.about = app.screenshot.is_some() && std::env::var_os("NETWARDEN_SHOT_ABOUT").is_some();
        if app.screenshot.is_some() {
            app.gallery = std::env::var("NETWARDEN_SHOT_GALLERY")
                .ok()
                .map(|p| p.parse().unwrap_or(1));
            // Shell dev aids: _MORE opens the More menu, _LIMIT the limit editor, _COLLAPSED the icon rail,
            // _TITLEBAR draws the custom title bar, _UNINSTALL the uninstall dialog.
            let flag = |n: &str| std::env::var_os(n).is_some();
            app.more_open = flag("NETWARDEN_SHOT_MORE");
            app.custom_title_bar |= flag("NETWARDEN_SHOT_TITLEBAR");
            if flag("NETWARDEN_SHOT_COLLAPSED") {
                app.sidebar_collapsed = true;
            }
            if flag("NETWARDEN_SHOT_UNINSTALL") {
                app.uninstall = Some(Uninstall::Confirm);
            }
            if flag("NETWARDEN_SHOT_LIMIT") {
                if let Some(k) = app.engine.apps.keys().next().cloned() {
                    app.open_limit_editor(&k, Dir::In);
                }
            }
            // `NETWARDEN_SHOT_TAB=<name>` opens that tab; removed pages map to their new home
            // (blocker/priorities/quotas -> Rules with that filter, filters/apps -> Activity).
            // _FILTERS opens Manage filters, _QUOTA the quota editor, `NETWARDEN_SHOT_SELECT=1` selects an app row.
            let tab = std::env::var("NETWARDEN_SHOT_TAB").unwrap_or_default();
            use rules_view::RuleFilter as F;
            if let Some((_, t, f)) = [
                ("activity", Tab::Activity, F::All),
                ("rules", Tab::Rules, F::All),
                ("filters", Tab::Activity, F::All),
                ("apps", Tab::Activity, F::All),
                ("networks", Tab::Networks, F::All),
                ("blocker", Tab::Rules, F::Block),
                ("priorities", Tab::Rules, F::Priority),
                ("quotas", Tab::Rules, F::Quota),
                ("status", Tab::Status, F::All),
            ]
            .into_iter()
            .find(|(n, ..)| *n == tab)
            {
                app.tab = t;
                app.new_rule.filter = f;
            }
            if flag("NETWARDEN_SHOT_PATH") {
                app.cols.path = true;
                app.cols.move_col(settings::Col::Path, settings::Col::RateIn);
            }
            if flag("NETWARDEN_SHOT_FILTERS") {
                app.views.open_filters();
            }
            if flag("NETWARDEN_SHOT_QUOTA") {
                let key = app.engine.apps.keys().next().cloned();
                app.views.open_quota(key);
            }
        }
        // Dev aid: `NETWARDEN_SHOT_OPTIONS=<page>` with --screenshot captures the Options dialog on that page.
        if let Some(page) = app
            .screenshot
            .as_ref()
            .and(std::env::var("NETWARDEN_SHOT_OPTIONS").ok())
            .and_then(|p| p.parse().ok())
            .filter(|&p: &usize| p < settings_dialog::PAGES)
        {
            let mut dialog = settings_dialog::SettingsDialog::new(&app);
            dialog.page = page;
            app.settings_dialog = Some(dialog);
        }
        app
    }

    /// Desktop notifications, after each engine tick; never in screenshot mode.
    fn notify(&mut self) {
        if self.screenshot.is_none() {
            self.notifier.poll(&self.engine, self.views.quotas(), self.bits);
        }
    }

    fn ui_settings(&self) -> settings::UiSettings {
        settings::UiSettings {
            zoom: self.zoom,
            bits: self.bits,
            binary_units: self.binary_units,
            with_chart: self.with_chart,
            cols: self.cols,
            auto_refresh: self.auto_refresh,
            chart_buckets: self.chart_buckets,
            chart_stream: self.chart_stream,
            chart_shared_axis: self.chart_shared_axis,
            beta: self.updater.beta(),
            sidebar_collapsed: self.sidebar_collapsed,
            inspector_open: self.inspector_open,
            // notifications
            notify_new_apps: self.notifier.new_apps,
            notify_quotas: self.notifier.quotas,
            // tray
            tray_icon: self.tray.icon,
            tray_rates: self.tray.rates,
            tray_keep_running: self.tray.keep,
        }
    }

    fn update_banner(&mut self, ui: &mut egui::Ui) {
        use update::State;
        let (text, button, dismiss) = match &self.updater.state {
            State::Idle => return,
            State::Available(v) => (format!("NetWarden {v} is available."), Some("Update"), "Later"),
            State::Downloading(v) => (format!("Downloading NetWarden {v}…"), None, ""),
            State::Ready(v) => (
                format!("NetWarden {v} is ready."),
                Some("Restart to update"),
                "Later",
            ),
            State::Installing => ("Updating NetWarden…".to_string(), None, ""),
            State::Failed(e) => (format!("Update: {e}"), None, "Dismiss"),
        };
        egui::Panel::top("update")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(0x7c, 0x8c, 0xff, 36))
                    .inner_margin(egui::Margin::symmetric(20, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::icon_text(theme::icon::ARROW_CIRCLE_UP, 16.0).color(theme::ACCENT));
                    kit::small(ui, &text);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !dismiss.is_empty()
                            && ui.add(kit::Button::new(dismiss, kit::Kind::Ghost).size(kit::Size::Sm)).clicked()
                        {
                            self.updater.dismiss();
                        }
                        if let Some(b) = button {
                            if ui.add(kit::Button::new(b, kit::Kind::Primary).size(kit::Size::Sm)).clicked() {
                                self.updater.install();
                            }
                        }
                    });
                });
            });
    }

    /// Keeps egui's scale at the chosen zoom (screen pixels per point), whatever Windows'
    /// display scaling is; sizes the window once at start.
    fn apply_zoom(&mut self, ctx: &egui::Context) {
        let native = ctx.native_pixels_per_point().unwrap_or(1.0);
        let want = self.zoom * settings::unit_scale(native) / native;
        if (ctx.zoom_factor() - want).abs() > 0.001 {
            ctx.set_zoom_factor(want);
        }
        self.frame = self.frame.saturating_add(1);
        if self.window_size.is_some() && self.frame <= 4 {
            return;
        }
        if self.screenshot.is_none() && self.frame > 4 {
            let size = ctx.input(|i| {
                let v = i.viewport();
                if v.maximized == Some(true)
                    || v.minimized == Some(true)
                    || v.fullscreen == Some(true)
                {
                    return None;
                }
                let native = v.native_pixels_per_point.unwrap_or(1.0);
                let size = v.inner_rect?.size() * (i.pixels_per_point / native);
                Some([size.x.round(), size.y.round()])
            });
            if let Some(size) = size.and_then(settings::valid_size) {
                if self.window_size != Some(size) {
                    self.window_size = Some(size);
                    self.size_changed = Some(Instant::now());
                }
            }
            // Save once the size has settled, so a kill or crash doesn't lose it (on_exit only runs on a clean close).
            if self
                .size_changed
                .is_some_and(|t| t.elapsed() > Duration::from_millis(500))
            {
                self.size_changed = None;
                if let Some(size) = self.window_size {
                    settings::save_window_size(self.engine.config_dir(), size);
                }
            }
        }
        // Size the window once the zoom is in effect (a few frames in), so the size is in the
        // final points; keep it inside the screen.
        if self.frame == 4 {
            let monitor = ctx.input(|i| i.viewport().monitor_size);
            let mut size = egui::vec2(WINDOW_SIZE[0], WINDOW_SIZE[1]);
            if let Some(m) = monitor {
                size = size.min(m - egui::vec2(0.0, 48.0));
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
    }

    fn set_zoom(&mut self, z: f32) {
        self.zoom = z;
        self.ui_settings().save(self.engine.config_dir());
    }

    /// The app's icon texture, loaded from the OS on first use (a few per frame).
    pub fn icon(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        budget: &mut usize,
    ) -> Option<egui::TextureHandle> {
        if let Some(t) = self.icons.get(key) {
            return t.clone();
        }
        if *budget == 0 {
            return None;
        }
        *budget -= 1;
        let path = self.engine.apps.get(key).map(|a| a.path.clone())?;
        let tex = self.engine.app_icon(&path).map(|ic| {
            let img = egui::ColorImage::from_rgba_unmultiplied(
                [ic.width as usize, ic.height as usize],
                &ic.rgba,
            );
            ctx.load_texture(format!("icon-{key}"), img, egui::TextureOptions::LINEAR)
        });
        self.icons.insert(key.to_string(), tex.clone());
        tex
    }

    fn apply(&mut self, actions: Vec<Action>, ctx: &egui::Context) {
        for a in actions {
            match a {
                Action::Select(k) => self.selected = k,
                Action::ToggleExpand(k) => {
                    if !self.expanded.remove(&k) {
                        self.expanded.insert(k);
                    }
                }
                Action::ToggleLimit(k, dir, on) => {
                    if !self.engine.toggle_limit(&k, dir, on) && on {
                        self.open_limit_editor(&k, dir);
                    }
                }
                Action::EditLimit(k, dir) => self.open_limit_editor(&k, dir),
                Action::SetFw(k, dir, act) => self.engine.set_fw(&k, dir, act),
                Action::SetPriority(k, level) => self.engine.set_priority(&k, level),
                Action::RemoveRule(id) => {
                    self.engine.rules.remove(id);
                    self.engine.rules_changed();
                }
                Action::EnableRule(id, on) => {
                    if let Some(r) = self.engine.rules.get_mut(id) {
                        r.enabled = on;
                    }
                    self.engine.rules_changed();
                }
                Action::SetRuleWeight(id, weight) => {
                    if let Some(rule) = self.engine.rules.get_mut(id) {
                        rule.weight = weight;
                        self.engine.rules_changed();
                    }
                }
                Action::EditRule { id, key, dir, kind } => {
                    let (path, name) = self.engine.path_name(&key);
                    if let Some(rule) = self.engine.rules.get_mut(id) {
                        rule.app_path = path;
                        rule.app_name = name;
                        rule.dir = dir;
                        rule.kind = kind;
                        self.engine.rules_changed();
                    }
                }
                Action::AddRule { key, dir, kind } => {
                    let (path, name) = self.engine.path_name(&key);
                    self.engine.rules.add(&path, &name, dir, kind);
                    self.engine.rules_changed();
                }
                Action::NewRuleFor(k) => {
                    self.new_rule.choose(k);
                    self.tab = Tab::Rules;
                }
                Action::DeleteRules(k) => self.engine.delete_rules(&k),
                Action::SetBlocker(on) => {
                    self.engine.rules.blocker_on = on;
                    self.engine.rules_changed();
                }
                Action::SetPriorities(on) => {
                    self.engine.rules.priorities_on = on;
                    self.engine.rules_changed();
                }
                Action::SetLimiter(on) => {
                    self.engine.rules.limiter_on = on;
                    self.engine.rules_changed();
                }
                Action::Elevate => match self.engine.request_elevation() {
                    Ok(()) => tray::quit(ctx),
                    Err(e) => self.notice = Some(e),
                },
                Action::TrafficStats(key) => self.traffic_stats = Some(traffic_stats::Stats::new(key)),
                Action::ResetTotals(k) => self.engine.reset_totals(k.as_deref()),
                Action::OpenFilters => self.views.open_filters(),
                Action::EditQuota(k) => self.views.open_quota(Some(k)),
                Action::MoveCol(a, b) => {
                    self.cols.move_col(a, b);
                    self.ui_settings().save(self.engine.config_dir());
                }
                Action::ToggleCol(c) => {
                    if let Some(flag) = self.cols.flag_mut(c) {
                        *flag = !*flag;
                        self.ui_settings().save(self.engine.config_dir());
                    }
                }
                Action::Sort(c) => {
                    if self.sort == c {
                        self.sort_desc = !self.sort_desc;
                    } else {
                        self.sort = c;
                        self.sort_desc = c != SortCol::Name;
                    }
                }
            }
        }
    }

    fn open_limit_editor(&mut self, key: &str, dir: Dir) {
        let (_, name) = self.engine.path_name(key);
        let name = self
            .engine
            .apps
            .get(key)
            .map(|a| a.name.clone())
            .unwrap_or(name);
        let existing = self.engine.rules.limit_rule(key, dir);
        let existing_id = existing.map(|r| r.id);
        let value = existing
            .and_then(|r| match r.kind {
                RuleKind::Limit { bytes_per_sec } => Some(bytes_per_sec),
                _ => None,
            })
            .unwrap_or(DEFAULT_LIMIT_BPS);
        let mut history: Vec<(u64, u32)> = self
            .engine
            .rules
            .rules
            .iter()
            .filter_map(|r| match r.kind {
                RuleKind::Limit { bytes_per_sec } => Some((r.id, bytes_per_sec)),
                _ => None,
            })
            .collect();
        history.sort_by(|a, b| b.0.cmp(&a.0));
        let mut suggestions: Vec<u32> = Vec::new();
        for v in history.into_iter().map(|h| h.1).chain([64 << 10, 256 << 10, 1 << 20, 5 << 20]) {
            if suggestions.len() < 6 && !suggestions.contains(&v) {
                suggestions.push(v);
            }
        }
        let unit = units::auto_unit(value as f64, self.bits);
        self.limit_editor = Some(LimitEditor {
            key: key.to_string(),
            name,
            dir,
            text: units::limit_in_unit(value, unit),
            unit,
            error: None,
            existing: existing_id,
            suggestions,
        });
    }

    /// More ▸ Uninstall…: confirm, remove the system components and settings on a worker
    /// thread, then close without saving (a normal exit would write the settings back).
    fn uninstall_window(&mut self, ctx: &egui::Context) {
        use std::cell::Cell;
        let Some(mut state) = self.uninstall.take() else {
            return;
        };
        if let Uninstall::Running(rx) = &state {
            if let Ok(r) = rx.try_recv() {
                state = Uninstall::Done(r);
            }
        }
        let stopped = self.stopped;
        // Only the confirmation and a failure that left the app running can be dismissed.
        let busy = match &state {
            Uninstall::Confirm => false,
            Uninstall::Done(Err(_)) => stopped,
            _ => true,
        };
        let (start, dismiss) = (Cell::new(false), Cell::new(false));
        let mut open = true;
        kit::Modal::new("uninstall", "Uninstall NetWarden")
            .width(460.0)
            .busy(busy)
            .footer(|ui| match &state {
                Uninstall::Confirm => {
                    if kit::button(ui, "Uninstall", kit::Kind::Danger).clicked() {
                        start.set(true);
                    }
                    if kit::button(ui, "Cancel", kit::Kind::Secondary).clicked() {
                        dismiss.set(true);
                    }
                }
                Uninstall::Running(_) => {}
                Uninstall::Done(Ok(_)) => {
                    if kit::button(ui, "Close NetWarden", kit::Kind::Primary).clicked() {
                        std::process::exit(0);
                    }
                }
                Uninstall::Done(Err(_)) if stopped => {
                    if kit::button(ui, "Close NetWarden", kit::Kind::Primary).clicked() {
                        tray::quit(ctx);
                    }
                }
                Uninstall::Done(Err(_)) => {
                    if kit::button(ui, "OK", kit::Kind::Primary).clicked() {
                        dismiss.set(true);
                    }
                }
            })
            .show(ctx, &mut open, |ui| match &state {
                Uninstall::Confirm => {
                    kit::body_2(ui, "Remove NetWarden's system components (driver, network extension, firewall rules) and its settings?");
                }
                Uninstall::Running(_) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        kit::body_2(ui, "Removing… (macOS may ask you to approve)");
                    });
                }
                Uninstall::Done(Ok(removed)) => {
                    kit::card_titled(ui, "Removed", |ui| {
                        if removed.is_empty() {
                            kit::small(ui, "Nothing to remove");
                        }
                        for r in removed {
                            ui.label(r);
                        }
                    });
                    let exe = std::env::current_exe().map(|e| e.display().to_string()).unwrap_or_default();
                    kit::small(ui, &format!("Now delete the program: {exe}"));
                }
                Uninstall::Done(Err(e)) => {
                    ui.label(RichText::new(format!("Couldn't uninstall: {e}")).color(theme::DANGER));
                }
            });
        if start.get() {
            let (tx, rx) = std::sync::mpsc::channel();
            // Only an enforcing instance has to stop; a watch-only one stays usable if this fails.
            if self.claim.is_some() {
                self.engine.shutdown();
                self.stopped = true;
            }
            let claim = self.claim.clone();
            let dir = self.engine.config_dir().to_path_buf();
            std::thread::spawn(move || {
                let result = match claim {
                    Some(lock) => netplatform::uninstall_locked(&dir, false, &lock),
                    None => netplatform::uninstall(&dir, false),
                };
                let _ = tx.send(result);
            });
            state = Uninstall::Running(rx);
        } else if dismiss.get() || (!open && !busy) {
            return;
        }
        self.uninstall = Some(state);
    }

    fn limit_editor_window(&mut self, ctx: &egui::Context) {
        use std::cell::Cell;
        let Some(ed) = &mut self.limit_editor else {
            return;
        };
        let bits = self.bits;
        let (save, delete, cancel): (Cell<Option<u32>>, Cell<Option<u64>>, Cell<bool>) =
            (Cell::new(None), Cell::new(None), Cell::new(false));
        let mut open = true;
        let (word, blurb) = if ed.dir == Dir::In {
            ("Download", "Caps how fast this app can receive data.")
        } else {
            ("Upload", "Caps how fast this app can send data.")
        };
        let title = format!("{word} limit · {}", ed.name);
        let parsed = units::parse_limit(&ed.text, ed.unit);
        let valid = parsed.as_ref().ok().copied();
        let existing = ed.existing;
        let bad_text = parsed.is_err() && !ed.text.trim().is_empty();
        kit::Modal::new("limit-editor", &title)
            .width(420.0)
            .footer(|ui| {
                if ui.add_enabled(valid.is_some(), kit::Button::new("Save", kit::Kind::Primary)).clicked() {
                    save.set(valid);
                }
                if kit::button(ui, "Cancel", kit::Kind::Secondary).clicked() {
                    cancel.set(true);
                }
                if let Some(id) = existing {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if kit::button(ui, "Delete", kit::Kind::DangerGhost).clicked() {
                            delete.set(Some(id));
                        }
                    });
                }
            })
            .show(ctx, &mut open, |ui| {
                kit::small(ui, blurb);
                ui.horizontal(|ui| {
                    let r = ui.add(
                        kit::TextField::new(&mut ed.text)
                            .width(260.0)
                            .mono(true)
                            .error(bad_text),
                    );
                    if !r.has_focus() && ed.error.is_none() && !r.lost_focus() {
                        r.request_focus();
                    }
                    if r.changed() {
                        ed.error = None;
                    }
                    let unit_options = ByteUnit::ALL;
                    ui.add(
                        kit::Select::new("limit-unit", &mut ed.unit, &unit_options, |u| format!("{}/s", u.label()))
                            .width(100.0),
                    );
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        match &parsed {
                            Ok(v) => save.set(Some(*v)),
                            Err(e) => ed.error = Some(e.to_string()),
                        }
                    }
                });
                match &parsed {
                    Ok(v) => kit::small(ui, &format!("= {}", units::format_rate(*v as f64, !bits))),
                    Err(e) => ui.label(RichText::new(e.to_string()).size(12.0).color(theme::DANGER)),
                };
                ui.add_space(4.0);
                kit::caption(ui, "Quick picks");
                ui.horizontal_wrapped(|ui| {
                    for v in ed.suggestions.clone() {
                        let u = units::auto_unit(v as f64, bits);
                        let label = format!("{} {}/s", units::limit_in_unit(v, u), u.label());
                        if kit::chip_button(ui, None, &label, kit::Tone::Neutral).clicked() {
                            ed.unit = u;
                            ed.text = units::limit_in_unit(v, u);
                            ed.error = None;
                        }
                    }
                });
                if let Some(e) = &ed.error {
                    ui.label(RichText::new(e).size(12.0).color(theme::DANGER));
                }
            });
        let (k, d) = (ed.key.clone(), ed.dir);
        if let Some(id) = delete.get() {
            self.engine.rules.remove(id);
            self.engine.rules_changed();
            self.limit_editor = None;
        } else if let Some(v) = save.get() {
            self.engine.set_limit(&k, d, v);
            self.limit_editor = None;
        } else if cancel.get() || !open {
            self.limit_editor = None;
        }
    }

    /// What the status bar and the sidebar's Status badge say about the backend right now.
    fn status_line(&mut self) -> StatusLine {
        let st = self.engine.status().clone();
        if !st.elevated {
            return StatusLine {
                color: theme::WARNING,
                text: "Limited mode — restart as administrator".into(),
                tip: "Speeds, blocking and limits need administrator rights".into(),
                click: StatusClick::Elevate,
                attention: true,
            };
        }
        let failing = [st.monitor.is_ok(), st.firewall.is_ok(), st.limiter.is_ok()]
            .iter()
            .filter(|ok| !**ok)
            .count();
        if failing > 0 {
            let s = if failing == 1 { "feature needs" } else { "features need" };
            return StatusLine {
                color: theme::WARNING,
                text: format!("{failing} {s} attention"),
                tip: "Open Status".into(),
                click: StatusClick::Status,
                attention: true,
            };
        }
        if let Some(c) = self.doctor.failure(self.engine.backend_checks()) {
            return StatusLine {
                color: theme::DANGER,
                text: format!("{}: problem", c.name),
                tip: c.detail,
                click: StatusClick::Status,
                attention: true,
            };
        }
        StatusLine {
            color: theme::SUCCESS,
            text: "All features working".into(),
            tip: "Open Status".into(),
            click: StatusClick::Status,
            attention: false,
        }
    }

    fn page_name(&self) -> &'static str {
        TABS.iter()
            .find(|(t, ..)| *t == self.tab)
            .map_or("Status", |(_, _, l)| l)
    }

    /// A Blocker / Limiter / Priorities switch; returns the new state when flipped.
    fn protection_row(ui: &mut egui::Ui, collapsed: bool, name: &str, on: bool, tip: &str) -> Option<bool> {
        let mut v = on;
        let resp = if collapsed {
            let r = ui.vertical_centered(|ui| kit::switch(ui, &mut v)).inner;
            r.on_hover_text(format!("{name}: {tip}"))
        } else {
            ui.horizontal(|ui| {
                ui.set_height(theme::H_MD);
                ui.add_space(10.0);
                kit::body_2(ui, name).on_hover_text(tip);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(10.0);
                    kit::switch(ui, &mut v).on_hover_text(tip)
                })
                .inner
            })
            .inner
        };
        resp.changed().then_some(v)
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>, ctx: &egui::Context, status: &StatusLine) {
        use theme::icon;
        let collapsed = self.sidebar_collapsed;
        let margin = if collapsed { 8 } else { 12 };
        let r = egui::Panel::left("sidebar")
            .exact_size(if collapsed { 60.0 } else { 216.0 })
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_SIDEBAR)
                    .inner_margin(egui::Margin::same(margin)),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    // Footer, bottom-most first.
                    let more = if collapsed {
                        kit::nav_item_collapsed(ui, icon::DOTS_THREE, "More", self.more_open, kit::Badge::None)
                    } else {
                        kit::nav_item(ui, icon::DOTS_THREE, "More", self.more_open, kit::Badge::None)
                    };
                    if more.clicked() {
                        self.more_open = !self.more_open;
                    }
                    self.more_menu(&more, actions, ctx);
                    let settings = if collapsed {
                        kit::nav_item_collapsed(ui, icon::GEAR, "Settings", false, kit::Badge::None)
                    } else {
                        kit::nav_item(ui, icon::GEAR, "Settings", false, kit::Badge::None)
                    };
                    if settings.clicked() {
                        self.settings_dialog = Some(settings_dialog::SettingsDialog::new(self));
                    }
                    let badge = if status.attention { kit::Badge::Dot(status.color) } else { kit::Badge::None };
                    let sel = self.tab == Tab::Status;
                    let st = if collapsed {
                        kit::nav_item_collapsed(ui, icon::WARNING, "Status", sel, badge)
                    } else {
                        kit::nav_item(ui, icon::WARNING, "Status", sel, badge)
                    };
                    if st.clicked() {
                        self.tab = Tab::Status;
                    }
                    kit::hline(ui, 6.0);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| self.sidebar_top(ui, actions, collapsed));
                });
            });
        let rect = r.response.rect;
        ui.painter().vline(
            rect.right() - 0.5,
            rect.y_range(),
            egui::Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
        );
    }

    fn sidebar_top(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>, collapsed: bool) {
        use theme::icon;
        // Host header.
        let toggle_tip = if collapsed { "Expand sidebar" } else { "Collapse sidebar" };
        let mut toggle = false;
        if collapsed {
            ui.vertical_centered(|ui| {
                toggle = kit::icon_button(ui, icon::SIDEBAR_SIMPLE).on_hover_text(toggle_tip).clicked();
            });
        } else {
            let row = ui.horizontal(|ui| {
                let host = ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        kit::dot(ui, theme::SUCCESS);
                        ui.add(egui::Label::new(kit::rt::title(&self.host)).truncate().selectable(false));
                    });
                    kit::small(ui, "This computer");
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    toggle = kit::icon_button(ui, icon::SIDEBAR_SIMPLE).on_hover_text(toggle_tip).clicked();
                });
                host.response.rect
            });
            // Clicking the host selects its row, as clicking the name in the old toolbar did.
            let host_rect = row.inner.with_max_x(ui.min_rect().right() - 36.0);
            let r = ui
                .interact(host_rect, ui.scope_id().with("host-header"), egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Show this computer");
            if r.clicked() {
                actions.push(Action::Select(None));
            }
        }
        if toggle {
            self.sidebar_collapsed = !self.sidebar_collapsed;
            self.ui_settings().save(self.engine.config_dir());
        }
        ui.add_space(8.0);
        for (t, ic, label) in TABS {
            let sel = self.tab == t;
            let r = if collapsed {
                kit::nav_item_collapsed(ui, ic, label, sel, kit::Badge::None)
            } else {
                kit::nav_item(ui, ic, label, sel, kit::Badge::None)
            };
            if r.clicked() {
                self.tab = t;
            }
        }
        if !collapsed {
            kit::section_label(ui, "Protection");
        } else {
            kit::hline(ui, 6.0);
        }
        if let Some(on) = Self::protection_row(ui, collapsed, "Blocker", self.engine.rules.blocker_on, "Enforce Deny rules") {
            actions.push(Action::SetBlocker(on));
        }
        if let Some(on) = Self::protection_row(ui, collapsed, "Limiter", self.engine.rules.limiter_on, "Enforce speed limits") {
            actions.push(Action::SetLimiter(on));
        }
        if let Some(on) = Self::protection_row(
            ui,
            collapsed,
            "Priorities",
            self.engine.rules.priorities_on,
            "Slow lower-priority apps when the connection is full",
        ) {
            actions.push(Action::SetPriorities(on));
        }
    }

    /// The More menu: what the File, Tools, Window, Zoom and Help menus held (the page list
    /// and Settings / Status live in the sidebar).
    fn more_menu(&mut self, anchor: &egui::Response, actions: &mut Vec<Action>, ctx: &egui::Context) {
        use theme::icon;
        let mut open = self.more_open;
        egui::Popup::menu(anchor)
            .align(egui::RectAlign::RIGHT_END)
            .gap(16.0)
            .frame(kit::popup_frame())
            .width(230.0)
            .open_bool(&mut open)
            .show(|ui| {
                ui.set_min_width(222.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                if !self.engine.status().elevated
                    && kit::menu_item(ui, Some(icon::SHIELD_WARNING), "Restart as administrator", None).clicked()
                {
                    actions.push(Action::Elevate);
                }
                if kit::menu_item(ui, Some(icon::FUNNEL), "Filters…", None).clicked() {
                    self.views.open_filters();
                }
                if kit::menu_item(ui, Some(icon::CHART_LINE), "Traffic stats…", None).clicked() {
                    actions.push(Action::TrafficStats(None));
                }
                if kit::menu_item(ui, Some(icon::ARROW_COUNTER_CLOCKWISE), "Reset all totals", None).clicked() {
                    actions.push(Action::ResetTotals(None));
                }
                if kit::menu_item_checked(ui, Some(icon::CHART_LINE), "Traffic chart", self.with_chart).clicked() {
                    self.with_chart = !self.with_chart;
                    self.ui_settings().save(self.engine.config_dir());
                }
                kit::hline(ui, 4.0);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    kit::caption(ui, &format!("Zoom ({:.0}%)", self.zoom * 100.0));
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                    ui.add_space(4.0);
                    for z in settings::ZOOMS {
                        let tone = if (self.zoom - z).abs() < 0.001 { kit::Tone::Accent } else { kit::Tone::Neutral };
                        if kit::chip_button(ui, None, &format!("{:.0}%", z * 100.0), tone).clicked() {
                            self.set_zoom(z);
                        }
                    }
                    let native = ctx.native_pixels_per_point().unwrap_or(1.0);
                    // On macOS 100% already follows the display's scale.
                    if !cfg!(target_os = "macos") {
                        let tone = if (self.zoom - native).abs() < 0.001 { kit::Tone::Accent } else { kit::Tone::Neutral };
                        if kit::chip_button(ui, None, &format!("Windows scaling ({:.0}%)", native * 100.0), tone).clicked() {
                            self.set_zoom(native);
                        }
                    }
                });
                ui.add_space(4.0);
                kit::hline(ui, 4.0);
                if kit::menu_item(ui, Some(icon::INFO), "About NetWarden", None).clicked() {
                    self.about = true;
                }
                if kit::menu_item(ui, Some(icon::TRASH), "Uninstall…", None).clicked() {
                    self.uninstall = Some(Uninstall::Confirm);
                }
                if kit::menu_item(ui, Some(icon::SIGN_OUT), "Exit", None).clicked() {
                    tray::quit(ctx);
                }
            });
        self.more_open = open;
    }

    fn page_header(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let activity = self.tab == Tab::Activity;
        let inspector = matches!(self.tab, Tab::Activity | Tab::Status);
        let r = egui::Panel::top("page-header")
            .exact_size(56.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_APP)
                    .inner_margin(egui::Margin::symmetric(20, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let right_w = 240.0 + if inspector { 36.0 } else { 0.0 } + if activity { 112.0 } else { 0.0 };
                    let left_w = (ui.available_width() - right_w - 16.0).max(0.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_w, 56.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                            kit::page_title(ui, self.page_name());
                            if activity {
                                ui.add_space(8.0);
                                activity::header_controls(self, ui, actions);
                            }
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if inspector
                            && kit::inspector_toggle(ui, self.inspector_open)
                                .on_hover_text(if self.inspector_open { "Hide inspector" } else { "Show inspector" })
                                .clicked()
                        {
                            self.inspector_open = !self.inspector_open;
                            self.ui_settings().save(self.engine.config_dir());
                        }
                        kit::search_field(ui, &mut self.filter);
                        if activity {
                            let mut bits = self.bits;
                            let r = ui.add(
                                kit::Select::new("units", &mut bits, &[false, true], |b| {
                                    if *b { "autoBit" } else { "autoByte" }.to_string()
                                })
                                .width(104.0),
                            );
                            if r.changed() {
                                self.bits = bits;
                                self.ui_settings().save(self.engine.config_dir());
                            }
                            r.on_hover_text("Units for rates and totals");
                        }
                    });
                });
            });
        let rect = r.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            egui::Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
        );
    }

    fn status_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>, status: &StatusLine) {
        let r = egui::Panel::bottom("statusbar")
            .exact_size(26.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_SIDEBAR)
                    .inner_margin(egui::Margin::symmetric(12, 0)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    kit::dot(ui, status.color);
                    let r = ui
                        .add(egui::Label::new(kit::rt::small(&status.text)).sense(egui::Sense::click()).selectable(false))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(&status.tip);
                    if r.clicked() {
                        match status.click {
                            StatusClick::Status => self.tab = Tab::Status,
                            StatusClick::Elevate => actions.push(Action::Elevate),
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if (self.visibility != Visibility::All || !self.filter.is_empty())
                            && kit::chip_button(ui, Some(theme::icon::FUNNEL), "Filtered view", kit::Tone::Accent)
                                .on_hover_text("Click to show everything again")
                                .clicked()
                        {
                            self.visibility = Visibility::All;
                            self.filter.clear();
                        }
                    });
                });
            });
        let rect = r.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.top() + 0.5,
            egui::Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
        );
    }

    fn content(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG_APP))
            .show(ui, |ui| match self.tab {
                Tab::Activity => activity::show(self, ui, actions, ctx),
                Tab::Rules => rules_view::show(self, ui, actions),
                Tab::Status => status_view::show(self, ui, actions),
                Tab::Networks => extra_views::networks(self, ui),
            });
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.screenshot else {
            return;
        };
        let image = shot.image.lock().unwrap().take();
        if let Some(img) = image {
            let [w, h] = img.resolution();
            let mut buf = Vec::with_capacity(w * h * 4);
            for p in img.pixels() {
                buf.extend_from_slice(&p.to_srgba_unmultiplied());
            }
            if let Some(dir) = shot.path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Err(e) = image::save_buffer(
                &shot.path,
                &buf,
                w as u32,
                h as u32,
                image::ExtendedColorType::Rgba8,
            ) {
                eprintln!("couldn't save screenshot: {e}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        shot.frames += 1;
        if shot.frames >= SCREENSHOT_FRAMES && !shot.requested {
            shot.requested = true;
            let slot = shot.image.clone();
            ctx.request_screenshot(move |img| *slot.lock().unwrap() = Some(img));
        }
        ctx.request_repaint();
    }
}

impl NetWardenApp {
    fn update(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        if self.stopped {
            self.uninstall_window(ctx);
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }
        self.apply_zoom(ctx);
        if let Some(page) = self.gallery {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(theme::BG_APP))
                .show(ui, |ui| gallery::show(ui, page));
            self.handle_screenshot(ctx);
            return;
        }
        if self.frame == 10 && self.screenshot.is_some() && std::env::var_os("NETWARDEN_SHOT_SEED").is_some() {
            self.shot_seed();
        }
        // Wait for rates so the busiest (top) row is the one selected.
        if self.screenshot.as_ref().is_some_and(|s| s.frames >= SCREENSHOT_FRAMES / 2)
            && self.selected.is_none()
            && std::env::var_os("NETWARDEN_SHOT_SELECT").is_some()
        {
            self.selected = self.engine.apps.values().max_by(|a, b| (a.rate_in + a.rate_out).total_cmp(&(b.rate_in + b.rate_out))).map(|a| a.key.clone());
        }
        if self.screenshot.is_none() {
            let engine = &self.engine;
            self.doctor
                .tick(ctx, false, false, || doctor::snapshot(engine));
        }
        let mut actions = Vec::new();

        // Other systems keep their native title bar; see the viewport in lib.rs.
        if self.custom_title_bar {
            egui::Panel::top("titlebar")
                .exact_size(TITLE_H)
                .frame(egui::Frame::new().fill(theme::BG_SIDEBAR))
                .show(ui, |ui| title_bar(ui, ctx));
        }

        if self.screenshot.is_none() {
            self.updater.tick();
        }
        if self.updater.restart {
            tray::quit(ctx);
        }

        let status = self.status_line();
        self.status_bar(ui, &mut actions, &status);
        self.sidebar(ui, &mut actions, ctx, &status);
        if self.inspector_open && matches!(self.tab, Tab::Activity | Tab::Status) {
            let r = egui::Panel::right("info")
                .resizable(false)
                .exact_size(340.0)
                .frame(egui::Frame::new().fill(theme::BG_SURFACE))
                .show(ui, |ui| info_view::show(self, ui, &mut actions));
            let rect = r.response.rect;
            ui.painter().vline(rect.left() + 0.5, rect.y_range(), egui::Stroke::new(1.0_f32, theme::BORDER_SUBTLE));
        }
        self.page_header(ui, &mut actions);
        self.update_banner(ui);
        self.content(ui, &mut actions, ctx);

        if let Some(n) = self.notice.clone() {
            let mut open = true;
            let ok = std::cell::Cell::new(false);
            kit::Modal::new("notice", "Notice")
                .footer(|ui| ok.set(kit::button(ui, "OK", kit::Kind::Primary).clicked()))
                .show(ctx, &mut open, |ui| {
                    ui.label(n);
                });
            if !open || ok.get() {
                self.notice = None;
            }
        }
        self.uninstall_window(ctx);
        if self.screenshot.as_ref().is_some_and(|s| s.frames == SCREENSHOT_FRAMES / 2) && std::env::var_os("NETWARDEN_SHOT_STATS").is_some() {
            self.traffic_stats = Some(traffic_stats::Stats::new(self.selected.clone()));
        }
        traffic_stats::show(self, ctx);
        about::show(self, ctx);
        if self.stopped {
            ctx.request_repaint();
            return;
        }
        self.limit_editor_window(ctx);
        extra_views::filters_modal(self, ctx);
        extra_views::quota_modal(self, ctx);
        settings_dialog::show(self, ctx);
        if self.screenshot.is_none() && self.settings_dialog.is_none() {
            resize_window_at_edge(ctx);
        }
        self.apply(actions, ctx);
        self.handle_screenshot(ctx);
        if self.auto_refresh || !matches!(self.tab, Tab::Activity) {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    /// Dev aid: `NETWARDEN_SHOT_SEED=1` adds demo rules and quotas in memory (nothing is saved or applied).
    fn shot_seed(&mut self) {
        let mut apps: Vec<_> = self.engine.apps.values().collect();
        apps.sort_by(|a, b| (b.rate_in + b.rate_out).total_cmp(&(a.rate_in + a.rate_out)));
        let keys: Vec<AppKey> = apps.iter().take(4).map(|a| a.key.clone()).collect();
        for (i, key) in keys.iter().enumerate() {
            let (path, name) = self.engine.path_name(key);
            let r = &mut self.engine.rules;
            match i {
                0 => {
                    r.add(&path, &name, Dir::In, RuleKind::Limit { bytes_per_sec: 512 << 10 });
                    r.add(&path, &name, Dir::Out, RuleKind::Firewall { action: FwAction::Deny });
                    let id = r.add(&path, &name, Dir::Both, RuleKind::Firewall { action: FwAction::Allow });
                    if let Some(rule) = r.get_mut(id) {
                        rule.weight = -1;
                    }
                }
                1 => {
                    r.add(&path, &name, Dir::Both, RuleKind::Priority { level: netcore::Priority::High });
                }
                2 => {
                    r.add(&path, &name, Dir::Out, RuleKind::Limit { bytes_per_sec: 64 << 10 });
                }
                _ => {}
            }
            if i >= 2 {
                self.views.set_quota_in_memory(key.clone(), if i == 2 { 1 << 30 } else { 1 << 20 });
            }
        }
    }

    fn shutdown(&mut self) {
        if self.stopped {
            return;
        }
        if self.screenshot.is_none() {
            if let Some(size) = self.window_size {
                settings::save_window_size(self.engine.config_dir(), size);
            }
        }
        self.engine.shutdown();
    }
}

/// Poll even when the compositor stops delivering frames to a hidden window.
pub struct Desktop {
    app: std::sync::Arc<std::sync::Mutex<NetWardenApp>>,
    stop: std::sync::mpsc::Sender<()>,
    worker: Option<std::thread::JoinHandle<()>>,
    /// The tray icon (main thread only); none in screenshot mode.
    tray: Option<tray::Tray>,
    tray_requested: bool,
    login: bool,
}

impl Desktop {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        backend: Box<dyn NetBackend>,
        screenshot: Option<PathBuf>,
        notice: Option<String>,
        claim: Option<netcore::engine::EnforcerLock>,
        at_login: bool,
    ) -> Self {
        let app = std::sync::Arc::new(std::sync::Mutex::new(NetWardenApp::new(
            cc, backend, screenshot, notice, claim,
        )));
        let state = app.clone();
        let (stop, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || loop {
            {
                let mut app = state.lock().unwrap();
                if app.stopped {
                    break;
                }
                app.engine.tick();
                app.notify();
            }
            if rx.recv_timeout(netcore::engine::TICK)
                != Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            {
                break;
            }
        });
        Self {
            app,
            stop,
            worker: Some(worker),
            tray: None,
            tray_requested: false,
            login: at_login,
        }
    }
}

impl eframe::App for Desktop {
    // eframe skips ui() while the window is hidden, but still runs logic().
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let prefs = {
            let app = self.app.lock().unwrap();
            if app.screenshot.is_some() || app.stopped {
                return;
            }
            app.tray
        };
        if prefs.icon != self.tray_requested {
            self.tray_requested = prefs.icon;
            self.tray = if prefs.icon { tray::Tray::new(&self.app, ctx) } else { None };
            if prefs.icon && self.tray.is_none() {
                self.app.lock().unwrap().notice = Some(
                    "System tray unavailable. Closing the window will exit NetWarden.".into(),
                );
            }
        }
        let login = std::mem::take(&mut self.login);
        if let Some(tray) = &mut self.tray {
            tray.handle_close(ctx, prefs.keep, login);
            let rates = prefs.rates || !cfg!(target_os = "macos");
            tray.sync(&self.app.lock().unwrap(), rates);
            if rates {
                ctx.request_repaint_after(netcore::engine::TICK);
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.app.lock().unwrap().update(ui);
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        self.app.lock().unwrap().shutdown();
    }
}

/// A borderless window has no native resize border; start a native resize from
/// a narrow strip inside each edge or corner instead.
fn resize_window_at_edge(ctx: &egui::Context) {
    use egui::{pos2, vec2, Area, CursorIcon, Id, Order, ResizeDirection, Sense, ViewportCommand};
    if ctx.input(|i| i.viewport().maximized == Some(true) || i.viewport().fullscreen == Some(true))
    {
        return;
    }
    let r = ctx.content_rect();
    // Keep the grip usable even at a small UI zoom.
    let g = 6.0 / ctx.pixels_per_point();
    let (l, t, rgt, b) = (r.left(), r.top(), r.right(), r.bottom());
    if r.width() <= g * 2.0 || r.height() <= g * 2.0 {
        return;
    }
    let grips = [
        (
            "nw",
            l,
            t,
            l + g,
            t + g,
            ResizeDirection::NorthWest,
            CursorIcon::ResizeNwSe,
        ),
        (
            "n",
            l + g,
            t,
            rgt - g,
            t + g,
            ResizeDirection::North,
            CursorIcon::ResizeVertical,
        ),
        (
            "ne",
            rgt - g,
            t,
            rgt,
            t + g,
            ResizeDirection::NorthEast,
            CursorIcon::ResizeNeSw,
        ),
        (
            "w",
            l,
            t + g,
            l + g,
            b - g,
            ResizeDirection::West,
            CursorIcon::ResizeHorizontal,
        ),
        (
            "e",
            rgt - g,
            t + g,
            rgt,
            b - g,
            ResizeDirection::East,
            CursorIcon::ResizeHorizontal,
        ),
        (
            "sw",
            l,
            b - g,
            l + g,
            b,
            ResizeDirection::SouthWest,
            CursorIcon::ResizeNeSw,
        ),
        (
            "s",
            l + g,
            b - g,
            rgt - g,
            b,
            ResizeDirection::South,
            CursorIcon::ResizeVertical,
        ),
        (
            "se",
            rgt - g,
            b - g,
            rgt,
            b,
            ResizeDirection::SouthEast,
            CursorIcon::ResizeNwSe,
        ),
    ];
    for (side, x0, y0, x1, y1, direction, cursor) in grips {
        let grip = Area::new(Id::unique(("window-resize", side)))
            .order(Order::Foreground)
            .fixed_pos(pos2(x0, y0))
            .constrain(false)
            .default_size(vec2(x1 - x0, y1 - y0))
            .sense(Sense::drag())
            .show(ctx, |ui| ui.set_min_size(vec2(x1 - x0, y1 - y0)))
            .response;
        if grip.hovered() {
            ctx.set_cursor_icon(cursor);
        }
        if grip.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}

/// The window's own title bar: drag to move, double-click to maximise, window buttons on the right.
fn title_bar(ui: &mut egui::Ui, ctx: &egui::Context) {
    use egui::{Align2, FontId, Sense, ViewportCommand};
    use theme::icon;
    let full = ui.max_rect();
    let drag = ui.interact(full, ui.scope_id().with("title-drag"), Sense::click_and_drag());
    if drag.double_clicked() {
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
    } else if drag.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    ui.painter().text(
        full.center(),
        Align2::CENTER_CENTER,
        "NetWarden",
        FontId::proportional(13.0),
        theme::TEXT_2,
    );
    ui.painter().hline(full.x_range(), full.bottom() - 0.5, egui::Stroke::new(1.0_f32, theme::BORDER_SUBTLE));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(full.shrink2(egui::vec2(8.0, 0.0)))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if ui.add(kit::IconButton::new(icon::X).danger()).on_hover_text("Close").clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            if kit::icon_button(ui, icon::SQUARE).on_hover_text(if max { "Restore" } else { "Maximize" }).clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
            }
            if kit::icon_button(ui, icon::MINUS).on_hover_text("Minimize").clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
        },
    );
}

/// "18.58 kbit/s" — zero shows as "0 bit/s" / "0 B/s" like the original.
pub fn rate_or_zero(bps: f64, bits: bool) -> String {
    let s = units::format_rate(bps, bits);
    if s.is_empty() {
        if bits {
            "0 bit/s".into()
        } else {
            "0 B/s".into()
        }
    } else {
        s
    }
}

pub fn feature_badge(s: &FeatureState) -> (Color32, String) {
    match s {
        FeatureState::Active => (theme::IN, "on".into()),
        FeatureState::Idle => (theme::ACCENT, "ready".into()),
        FeatureState::NeedsAdmin => (theme::WARNING, "needs administrator".into()),
        FeatureState::Unavailable(r) => (theme::DANGER, r.clone()),
    }
}
