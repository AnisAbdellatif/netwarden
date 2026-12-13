//! The window. Talks only to `netcore::Engine`; nothing here is OS-specific.
//!
//! Layout follows the original: a toolbar (computer name, menus, units, Blocker/Limiter
//! switches, layout, search), a left pane with tabs (Activity, Rule List, Status), and a right
//! pane with the Info View and the Traffic chart.

mod about;
mod gallery;
mod kit;
mod activity;
mod chart;
mod doctor;
mod extra_views;
mod info_view;
mod lists;
mod rules_view;
pub(crate) mod settings;
mod settings_dialog;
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
    Apps,
    Blocker,
    Filters,
    Networks,
    Priorities,
    Quotas,
    Status,
}

/// The original's tab strip. Tabs without a `Tab` are features this version doesn't have.
const TABS: [(Option<Tab>, &str); 8] = [
    (Some(Tab::Activity), "Activity"),
    (Some(Tab::Rules), "Rule List"),
    (Some(Tab::Filters), "Filter List"),
    (Some(Tab::Apps), "Application List"),
    (Some(Tab::Networks), "Network List"),
    (Some(Tab::Blocker), "Blocker"),
    (Some(Tab::Priorities), "Priorities"),
    (Some(Tab::Quotas), "Quotas"),
];

/// Window size at zoom 1.0 (with its title bar), like the reference picture.
const WINDOW_SIZE: [f32; 2] = [1422.0, 1012.0];
/// Height of the drawn title bar.
const TITLE_H: f32 = 37.0;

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
    SetPrioritySettings(netcore::PrioritySettings),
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
    /// Open the Rule List with this app chosen.
    NewRuleFor(AppKey),
    DeleteRules(AppKey),
    SetBlocker(bool),
    SetLimiter(bool),
    SetPriorities(bool),
    Elevate,
    ResetTotals(Option<AppKey>),
    Sort(SortCol),
    OpenFilters,
    MoveCol(settings::Col, settings::Col),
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
    /// "Default with Chart" layout (chart under the Info View).
    with_chart: bool,
    /// Extra columns (totals, connections) in the activity list.
    cols: settings::Columns,
    auto_refresh: bool,
    settings_dialog: Option<settings_dialog::SettingsDialog>,
    info_rules_open: bool,
    info_tools_open: bool,
    chart_paused: Option<netcore::meter::History>,
    limit_editor: Option<LimitEditor>,
    new_rule: rules_view::NewRuleForm,
    notice: Option<String>,
    uninstall: Option<Uninstall>,
    about: bool,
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
            with_chart: ui_settings.with_chart,
            cols: ui_settings.cols,
            auto_refresh: ui_settings.auto_refresh,
            settings_dialog: None,
            info_rules_open: true,
            info_tools_open: true,
            chart_paused: None,
            limit_editor: None,
            new_rule: Default::default(),
            uninstall: None,
            about: false,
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
        };
        app.about = app.screenshot.is_some() && std::env::var_os("NETWARDEN_SHOT_ABOUT").is_some();
        if app.screenshot.is_some() {
            app.gallery = std::env::var("NETWARDEN_SHOT_GALLERY")
                .ok()
                .map(|p| p.parse().unwrap_or(1));
            // `NETWARDEN_SHOT_TAB=<name>` opens that tab; `NETWARDEN_SHOT_SELECT=1` selects an app row.
            let tab = std::env::var("NETWARDEN_SHOT_TAB").unwrap_or_default();
            if let Some((_, t)) = [
                ("activity", Tab::Activity),
                ("rules", Tab::Rules),
                ("filters", Tab::Filters),
                ("apps", Tab::Apps),
                ("networks", Tab::Networks),
                ("blocker", Tab::Blocker),
                ("priorities", Tab::Priorities),
                ("quotas", Tab::Quotas),
                ("status", Tab::Status),
            ]
            .into_iter()
            .find(|(n, _)| *n == tab)
            {
                app.tab = t;
            }
        }
        // Dev aid: `NETWARDEN_SHOT_OPTIONS=<page>` with --screenshot captures the Options dialog on that page.
        if let Some(page) = app
            .screenshot
            .as_ref()
            .and(std::env::var("NETWARDEN_SHOT_OPTIONS").ok())
            .and_then(|p| p.parse().ok())
            .filter(|&p: &usize| p < 11)
        {
            let mut dialog = settings_dialog::SettingsDialog::new(&app);
            dialog.page = page;
            app.settings_dialog = Some(dialog);
        }
        app
    }

    fn ui_settings(&self) -> settings::UiSettings {
        settings::UiSettings {
            zoom: self.zoom,
            bits: self.bits,
            with_chart: self.with_chart,
            cols: self.cols,
            auto_refresh: self.auto_refresh,
            chart_buckets: self.chart_buckets,
            chart_stream: self.chart_stream,
            chart_shared_axis: self.chart_shared_axis,
            beta: self.updater.beta(),
        }
    }

    fn update_banner(&mut self, ui: &mut egui::Ui) {
        use update::State;
        let (text, button, dismiss) = match &self.updater.state {
            State::Idle => return,
            State::Available(v) => (format!("NetWarden {v} is available."), Some("Update"), true),
            State::Downloading(v) => (format!("Downloading NetWarden {v}…"), None, false),
            State::Ready(v) => (
                format!("NetWarden {v} is ready."),
                Some("Restart to update"),
                true,
            ),
            State::Installing => ("Updating NetWarden…".to_string(), None, false),
            State::Failed(e) => (format!("Update: {e}"), None, true),
        };
        egui::Panel::top("update")
            .frame(
                egui::Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(egui::Margin::symmetric(8, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(text);
                    if button.is_some_and(|b| ui.button(b).clicked()) {
                        self.updater.install();
                    }
                    if dismiss && ui.button("Dismiss").clicked() {
                        self.updater.dismiss();
                    }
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
                Action::SetPrioritySettings(p) => {
                    self.engine.rules.priority = p;
                    self.engine.rules_changed();
                }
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
                    Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => self.notice = Some(e),
                },
                Action::ResetTotals(k) => self.engine.reset_totals(k.as_deref()),
                Action::OpenFilters => self.tab = Tab::Filters,
                Action::MoveCol(a, b) => {
                    self.cols.move_col(a, b);
                    self.ui_settings().save(self.engine.config_dir());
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

    /// File > Uninstall…: confirm, remove the system components and settings on a worker
    /// thread, then close without saving (a normal exit would write the settings back).
    fn uninstall_window(&mut self, ctx: &egui::Context) {
        let Some(state) = self.uninstall.take() else {
            return;
        };
        let dir = self.engine.config_dir().to_path_buf();
        let mut next = Some(state);
        egui::Window::new("Uninstall NetWarden").collapsible(false).resizable(false).show(ctx, |ui| {
            match next.take().unwrap() {
                Uninstall::Confirm => {
                    ui.label("Remove NetWarden's system components (driver, network extension,\nfirewall rules) and its settings?");
                    ui.horizontal(|ui| {
                        if ui.button("Uninstall").clicked() {
                            let (tx, rx) = std::sync::mpsc::channel();
                            // Only an enforcing instance has to stop; a watch-only one stays usable if this fails.
                            if self.claim.is_some() { self.engine.shutdown(); self.stopped = true; }
                            let claim = self.claim.clone();
                            let dir = dir.clone();
                            std::thread::spawn(move || {
                                let result = match claim {
                                    Some(lock) => netplatform::uninstall_locked(&dir, false, &lock),
                                    None => netplatform::uninstall(&dir, false),
                                };
                                let _ = tx.send(result);
                            });
                            next = Some(Uninstall::Running(rx));
                        } else if ui.button("Cancel").clicked() {
                            next = None;
                        } else {
                            next = Some(Uninstall::Confirm);
                        }
                    });
                }
                Uninstall::Running(rx) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Removing… (macOS may ask you to approve)");
                    });
                    next = Some(match rx.try_recv() {
                        Ok(r) => Uninstall::Done(r),
                        Err(_) => Uninstall::Running(rx),
                    });
                }
                Uninstall::Done(Ok(removed)) => {
                    let exe = std::env::current_exe().map(|e| e.display().to_string()).unwrap_or_default();
                    ui.label(format!("Removed: {}.\nNow delete the program: {exe}", if removed.is_empty() { "nothing to remove".into() } else { removed.join(", ") }));
                    if ui.button("Close NetWarden").clicked() {
                        std::process::exit(0);
                    }
                    next = Some(Uninstall::Done(Ok(removed)));
                }
                Uninstall::Done(Err(e)) => {
                    ui.label(format!("Couldn't uninstall: {e}"));
                    if self.stopped {
                        if ui.button("Close NetWarden").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                        next = Some(Uninstall::Done(Err(e)));
                    } else if !ui.button("OK").clicked() {
                        next = Some(Uninstall::Done(Err(e)));
                    }
                }
            }
        });
        self.uninstall = next;
    }

    fn limit_editor_window(&mut self, ctx: &egui::Context) {
        let Some(ed) = &mut self.limit_editor else {
            return;
        };
        let mut open = true;
        let mut save: Option<u32> = None;
        let mut delete: Option<u64> = None;
        let mut cancel = false;
        let title = format!(
            "{} limit",
            if ed.dir == Dir::In {
                "Download (In)"
            } else {
                "Upload (Out)"
            }
        );
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_min_width(330.0);
                ui.label(RichText::new(&ed.name).strong().size(16.0));
                ui.label(
                    RichText::new(if ed.dir == Dir::In {
                        "Caps how fast this app can receive data."
                    } else {
                        "Caps how fast this app can send data."
                    })
                    .color(theme::DIM),
                );
                ui.add_space(8.0);
                let parsed = units::parse_limit(&ed.text, ed.unit);
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut ed.text).desired_width(110.0));
                    if !r.has_focus() && ed.error.is_none() && !r.lost_focus() {
                        r.request_focus();
                    }
                    if r.changed() {
                        ed.error = None;
                    }
                    egui::ComboBox::from_id_salt("limit-unit")
                        .width(76.0)
                        .selected_text(format!("{}/s", ed.unit.label()))
                        .show_ui(ui, |ui| {
                            for u in ByteUnit::ALL {
                                ui.selectable_value(&mut ed.unit, u, format!("{}/s", u.label()));
                            }
                        });
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        match &parsed {
                            Ok(v) => save = Some(*v),
                            Err(e) => ed.error = Some(e.to_string()),
                        }
                    }
                });
                match &parsed {
                    Ok(v) => ui.label(
                        RichText::new(format!("= {}", units::format_rate(*v as f64, !self.bits)))
                            .color(theme::DIM),
                    ),
                    Err(e) => ui.colored_label(theme::DENY, e.to_string()),
                };
                ui.add_space(6.0);
                ui.label(RichText::new("Quick picks").color(theme::DIM));
                ui.horizontal_wrapped(|ui| {
                    for v in ed.suggestions.clone() {
                        let u = units::auto_unit(v as f64, self.bits);
                        let label = format!("{} {}/s", units::limit_in_unit(v, u), u.label());
                        if ui.small_button(label).clicked() {
                            ed.unit = u;
                            ed.text = units::limit_in_unit(v, u);
                            ed.error = None;
                        }
                    }
                });
                if let Some(e) = &ed.error {
                    ui.colored_label(theme::DENY, e);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            parsed.is_ok(),
                            egui::Button::new(RichText::new("Set limit").color(Color32::WHITE)),
                        )
                        .clicked()
                    {
                        if let Ok(v) = parsed {
                            save = Some(v);
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    if let Some(id) = ed.existing {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(RichText::new("Delete limit").color(theme::DENY)).clicked() {
                                delete = Some(id);
                            }
                        });
                    }
                });
            });
        if let Some(id) = delete {
            self.engine.rules.remove(id);
            self.engine.rules_changed();
            self.limit_editor = None;
        } else if let Some(v) = save {
            let (k, d) = (ed.key.clone(), ed.dir);
            self.engine.set_limit(&k, d, v);
            self.limit_editor = None;
        } else if cancel || !open {
            self.limit_editor = None;
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            ui.spacing_mut().button_padding.x = 5.0;
            ui.label(
                RichText::new(&self.host)
                    .size(19.0)
                    .strong()
                    .color(theme::LIME),
            );
            ui.add_space(6.0);
            // Plain-text menu titles, as in the original (no button frames).
            let saved = ui.visuals().widgets.clone();
            {
                let w = &mut ui.visuals_mut().widgets;
                w.inactive.weak_bg_fill = Color32::TRANSPARENT;
                w.inactive.bg_stroke = egui::Stroke::NONE;
                w.hovered.bg_stroke = egui::Stroke::NONE;
            }
            ui.menu_button("File", |ui| {
                if !self.engine.status().elevated && ui.button("Restart as administrator").clicked()
                {
                    actions.push(Action::Elevate);
                    ui.close();
                }
                if ui.button("Uninstall…").clicked() {
                    self.uninstall = Some(Uninstall::Confirm);
                    ui.close();
                }
                if ui.button("Exit").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Tools", |ui| {
                if ui.button("Settings…").clicked() {
                    self.settings_dialog = Some(settings_dialog::SettingsDialog::new(self));
                    ui.close();
                }
                if ui.button("Reset all totals").clicked() {
                    actions.push(Action::ResetTotals(None));
                    ui.close();
                }
                if ui.button("Status").clicked() {
                    self.tab = Tab::Status;
                    ui.close();
                }
            });
            ui.menu_button("Window", |ui| {
                for (t, label) in TABS
                    .iter()
                    .filter_map(|(t, l)| t.map(|t| (t, *l)))
                    .chain([(Tab::Status, "Status")])
                {
                    if ui.button(label).clicked() {
                        self.tab = t;
                        ui.close();
                    }
                }
                ui.separator();
                if ui.checkbox(&mut self.with_chart, "Traffic chart").changed() {
                    self.ui_settings().save(self.engine.config_dir());
                }
                ui.separator();
                ui.menu_button(format!("Zoom ({:.0}%)", self.zoom * 100.0), |ui| {
                    for z in settings::ZOOMS {
                        let label = if z == 1.0 {
                            "100%".to_string()
                        } else {
                            format!("{:.0}%", z * 100.0)
                        };
                        if ui
                            .selectable_label((self.zoom - z).abs() < 0.001, label)
                            .clicked()
                        {
                            self.set_zoom(z);
                            ui.close();
                        }
                    }
                    let native = ctx.native_pixels_per_point().unwrap_or(1.0);
                    // On macOS 100% already follows the display's scale.
                    if !cfg!(target_os = "macos")
                        && ui
                            .selectable_label(
                                (self.zoom - native).abs() < 0.001,
                                format!("Windows scaling ({:.0}%)", native * 100.0),
                            )
                            .clicked()
                    {
                        self.set_zoom(native);
                        ui.close();
                    }
                });
            });
            ui.menu_button("Help", |ui| {
                if ui.button("About NetWarden").clicked() {
                    self.about = true;
                    ui.close();
                }
            });
            ui.visuals_mut().widgets = saved;
            ui.add_space(8.0);
            ui.label("Units");
            let before = self.bits;
            egui::ComboBox::from_id_salt("units")
                .width(104.0)
                .selected_text(if self.bits { "autoBit" } else { "autoByte" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.bits, false, "autoByte");
                    ui.selectable_value(&mut self.bits, true, "autoBit");
                });
            ui.add_space(4.0);
            if let Some(on) = toolbar_check(
                ui,
                self.engine.rules.blocker_on,
                "Blocker On",
                true,
                "Enforce Deny rules",
            ) {
                actions.push(Action::SetBlocker(on));
            }
            if let Some(on) = toolbar_check(
                ui,
                self.engine.rules.limiter_on,
                "Limiter On",
                true,
                "Enforce speed limits",
            ) {
                actions.push(Action::SetLimiter(on));
            }
            if let Some(on) = toolbar_check(
                ui,
                self.engine.rules.priorities_on,
                "Priorities On",
                true,
                "Slow lower-priority apps when the connection is full",
            ) {
                actions.push(Action::SetPriorities(on));
            }
            if before != self.bits {
                self.ui_settings().save(self.engine.config_dir());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(4.0);
                egui::Frame::new()
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        Color32::from_rgb(0x55, 0x55, 0x55),
                    ))
                    .corner_radius(2.0)
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        // Text first, magnifier on the right, as in the original (about 245 px wide).
                        ui.allocate_ui_with_layout(
                            egui::vec2(226.0, 26.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.filter)
                                        .hint_text("Search")
                                        .frame(egui::Frame::NONE)
                                        .desired_width(196.0),
                                );
                                ui.label(RichText::new("🔍").size(16.0));
                            },
                        );
                    });
            });
        });
    }

    fn left_pane(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>, ctx: &egui::Context) {
        // Tab strip
        egui::Panel::top("tabs")
            .frame(egui::Frame::new().fill(theme::STRIP))
            .exact_size(36.0)
            .show(ui, |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("main-tabs")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            for (t, label) in TABS {
                                let sel = t == Some(self.tab);
                                let galley = ui.painter().layout_no_wrap(
                                    label.into(),
                                    egui::FontId::proportional(14.5),
                                    Color32::WHITE,
                                );
                                let size = egui::vec2(galley.size().x + 17.0, 36.0);
                                let sense = if t.is_some() {
                                    egui::Sense::click()
                                } else {
                                    egui::Sense::hover()
                                };
                                let (rect, resp) = ui.allocate_exact_size(size, sense);
                                let p = ui.painter();
                                if sel {
                                    p.rect_filled(
                                        rect.shrink2(egui::vec2(2.0, 4.0)),
                                        0.0,
                                        theme::LIME,
                                    );
                                } else if t.is_some() && resp.hovered() {
                                    p.rect_filled(
                                        rect.shrink2(egui::vec2(2.0, 4.0)),
                                        0.0,
                                        theme::CELL_HI,
                                    );
                                }
                                let color = if sel { Color32::BLACK } else { theme::TEXT };
                                p.text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    label,
                                    egui::FontId::proportional(14.5),
                                    color,
                                );
                                match t {
                                    Some(t) => {
                                        if resp.clicked() {
                                            self.tab = t;
                                        }
                                    }
                                    None => {
                                        resp.on_hover_text("Not available in this version");
                                    }
                                }
                            }
                        })
                    });
                // The lime line under the strip.
                let r = ui.max_rect();
                ui.painter().line_segment(
                    [r.left_bottom(), r.right_bottom()],
                    egui::Stroke::new(2.0_f32, theme::LIME),
                );
            });

        egui::Panel::bottom("filtered-view")
            .frame(
                egui::Frame::new()
                    .fill(theme::STRIP)
                    .inner_margin(egui::Margin::symmetric(10, 5)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let st = self.engine.status().clone();
                    if !st.elevated {
                        ui.label(RichText::new("•").color(theme::WARN));
                        if ui
                            .link(
                                RichText::new("Limited mode — restart as administrator")
                                    .size(13.0)
                                    .color(theme::WARN),
                            )
                            .on_hover_text("Speeds, blocking and limits need administrator rights")
                            .clicked()
                        {
                            actions.push(Action::Elevate);
                        }
                    } else if !(st.monitor.is_ok() && st.firewall.is_ok() && st.limiter.is_ok()) {
                        if ui
                            .link(
                                RichText::new("• Some features aren't working — see Status")
                                    .size(13.0)
                                    .color(theme::WARN),
                            )
                            .clicked()
                        {
                            self.tab = Tab::Status;
                        }
                    } else if let Some(c) = self.doctor.failure(self.engine.backend_checks()) {
                        if ui
                            .link(
                                RichText::new(format!("• {}: problem — see Status", c.name))
                                    .size(13.0)
                                    .color(theme::DENY),
                            )
                            .on_hover_text(&c.detail)
                            .clicked()
                        {
                            self.tab = Tab::Status;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = if self.visibility == Visibility::All {
                            "› Filtered view"
                        } else {
                            "› Full view"
                        };
                        if ui.link(RichText::new(label).color(theme::LINK)).clicked() {
                            self.visibility = if self.visibility == Visibility::All {
                                Visibility::Online
                            } else {
                                Visibility::All
                            };
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(egui::Margin::symmetric(6, 6)),
            )
            .show(ui, |ui| match self.tab {
                Tab::Activity => {
                activity::header_controls(self, ui, actions);
                activity::show(self, ui, actions, ctx)
            }
                Tab::Rules => rules_view::show(self, ui, actions),
                Tab::Status => status_view::show(self, ui, actions),
                Tab::Apps => lists::applications(self, ui, actions, ctx),
                Tab::Blocker => lists::blocker(self, ui, actions, ctx),
                Tab::Filters => extra_views::filters(self, ui),
                Tab::Networks => extra_views::networks(self, ui),
                Tab::Priorities => extra_views::priorities(self, ui, actions),
                Tab::Quotas => extra_views::quotas(self, ui),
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
        if cfg!(windows) {
            egui::Panel::top("titlebar")
                .exact_size(TITLE_H)
                .frame(egui::Frame::new().fill(theme::TITLE_BG))
                .show(ui, |ui| title_bar(ui, ctx));
        }

        egui::Panel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin {
                        left: 8,
                        right: 8,
                        top: 9,
                        bottom: 9,
                    }),
            )
            .show(ui, |ui| self.toolbar(ui, &mut actions, ctx));

        if self.screenshot.is_none() {
            self.updater.tick();
        }
        self.update_banner(ui);
        if self.updater.restart {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        // The original gives the Info View about 38% of the window.
        let info_w = (ctx.content_rect().width() * 0.38).clamp(340.0, 560.0);
        if matches!(self.tab, Tab::Activity | Tab::Status) {
            egui::Panel::right("info")
                .resizable(true)
                .default_size(info_w)
                .size_range(320.0..=(ctx.content_rect().width() * 0.6).max(info_w))
                .frame(
                    egui::Frame::new()
                        .fill(theme::PANEL)
                        .inner_margin(egui::Margin {
                            left: 6,
                            right: 0,
                            top: 0,
                            bottom: 0,
                        }),
                )
                .show(ui, |ui| info_view::show(self, ui, &mut actions));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::PANEL))
            .show(ui, |ui| self.left_pane(ui, &mut actions, ctx));

        if let Some(n) = self.notice.clone() {
            let mut open = true;
            egui::Window::new("Notice")
                .open(&mut open)
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label(n);
                });
            if !open {
                self.notice = None;
            }
        }
        self.uninstall_window(ctx);
        about::show(self, ctx);
        if self.stopped {
            ctx.request_repaint();
            return;
        }
        self.limit_editor_window(ctx);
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
}

impl Desktop {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        backend: Box<dyn NetBackend>,
        screenshot: Option<PathBuf>,
        notice: Option<String>,
        claim: Option<netcore::engine::EnforcerLock>,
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
        }
    }
}

impl eframe::App for Desktop {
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

/// The window's own title bar: icon and name, drag to move, double-click to maximise,
/// and minimise / maximise / close buttons.
fn title_bar(ui: &mut egui::Ui, ctx: &egui::Context) {
    use egui::{pos2, vec2, Align2, FontId, Rect, Sense, Stroke, ViewportCommand};
    let full = ui.max_rect();
    let drag = ui.interact(full, ui.scope_id().with("title-drag"), Sense::click_and_drag());
    if drag.double_clicked() {
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
    } else if drag.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let p = ui.painter();
    // App icon: a blue rounded square with a white mark.
    let icon = Rect::from_center_size(pos2(full.left() + 19.0, full.center().y), vec2(17.0, 17.0));
    p.rect_filled(icon, 3.0, theme::ACCENT);
    p.rect_filled(
        Rect::from_min_size(icon.min + vec2(4.0, 3.5), vec2(3.0, 10.0)),
        0.0,
        Color32::WHITE,
    );
    p.rect_filled(
        Rect::from_min_size(icon.min + vec2(4.0, 10.5), vec2(9.0, 3.0)),
        0.0,
        Color32::WHITE,
    );
    p.text(
        pos2(full.left() + 36.0, full.center().y),
        Align2::LEFT_CENTER,
        "NetWarden",
        FontId::proportional(14.0),
        Color32::from_gray(20),
    );

    // Caption buttons, 46 px wide each like Windows'.
    let w = 46.0;
    let buttons = [("min", 2), ("max", 1), ("close", 0)];
    for (name, i) in buttons {
        let r = Rect::from_min_size(
            pos2(full.right() - w * (i as f32 + 1.0), full.top()),
            vec2(w, full.height()),
        );
        let resp = ui.interact(r, ui.scope_id().with(name), Sense::click());
        let p = ui.painter();
        if resp.hovered() {
            let c = if name == "close" {
                Color32::from_rgb(0xc4, 0x2b, 0x1c)
            } else {
                Color32::from_gray(225)
            };
            p.rect_filled(r, 0.0, c);
        }
        let fg = if name == "close" && resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_gray(20)
        };
        let s = Stroke::new(1.0_f32, fg);
        let c = r.center();
        match name {
            "min" => {
                p.line_segment([pos2(c.x - 5.0, c.y), pos2(c.x + 5.0, c.y)], s);
            }
            "max" => {
                p.rect_stroke(
                    Rect::from_center_size(c, vec2(10.0, 10.0)),
                    1.0,
                    s,
                    egui::StrokeKind::Inside,
                );
            }
            _ => {
                p.line_segment([pos2(c.x - 5.0, c.y - 5.0), pos2(c.x + 5.0, c.y + 5.0)], s);
                p.line_segment([pos2(c.x - 5.0, c.y + 5.0), pos2(c.x + 5.0, c.y - 5.0)], s);
            }
        }
        if resp.clicked() {
            match name {
                "min" => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                "max" => {
                    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
                }
                _ => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
    }
}

/// A toolbar checkbox drawn like the original's (blue box with a white tick when on).
/// Returns the new state when clicked.
fn toolbar_check(
    ui: &mut egui::Ui,
    on: bool,
    label: &str,
    enabled: bool,
    tip: &str,
) -> Option<bool> {
    let galley = ui.painter().layout_no_wrap(
        label.into(),
        egui::FontId::proportional(15.0),
        Color32::WHITE,
    );
    let size = egui::vec2(24.0 + galley.size().x, 24.0);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let box_c = egui::pos2(rect.left() + 9.0, rect.center().y);
    let p = ui.painter();
    if on {
        theme::draw_mark(p, box_c, theme::Mark::Check(true), Color32::WHITE);
    } else {
        let r = egui::Rect::from_center_size(box_c, egui::vec2(17.0, 17.0));
        let c = if enabled {
            Color32::from_gray(200)
        } else {
            Color32::from_gray(110)
        };
        p.rect_stroke(
            r,
            1.0,
            egui::Stroke::new(1.0_f32, c),
            egui::StrokeKind::Inside,
        );
    }
    let text_c = if enabled { theme::TEXT } else { theme::DIM };
    p.text(
        egui::pos2(rect.left() + 24.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(15.0),
        text_c,
    );
    let resp = resp.on_hover_text(tip);
    (enabled && resp.clicked()).then_some(!on)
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
        FeatureState::NeedsAdmin => (theme::WARN, "needs administrator".into()),
        FeatureState::Unavailable(r) => (theme::DENY, r.clone()),
    }
}
