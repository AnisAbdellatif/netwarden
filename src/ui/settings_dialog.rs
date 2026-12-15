//! Settings dialog: `kit::Modal` 820 x min(640, window - 80) with a flat nav of four pages (General, Activity,
//! Priorities, Data) and cards of setting rows. Save/Apply cover everything here; the protection switches
//! live only in the sidebar.
use super::{
    kit::{self, Badge, Kind},
    settings::{Col, ChartStream, UiSettings, ZOOMS},
    theme::{self, icon, Icon},
    NetWardenApp,
};
use eframe::egui::{self, vec2, Align, Layout, RichText};
use netcore::{CapacityMode, PrioritySettings};

/// (label, icon) per page. Indices are used elsewhere (`PRIORITIES_PAGE`, `ACTIVITY_PAGE`, `NETWARDEN_SHOT_OPTIONS`).
const NAV: [(&str, Icon); PAGES] = [
    ("General", icon::SLIDERS_HORIZONTAL),
    ("Activity", icon::PULSE),
    ("Priorities", icon::ARROWS_DOWN_UP),
    ("Data", icon::DATABASE),
];
pub(super) const PAGES: usize = 4;
pub(super) const ACTIVITY_PAGE: usize = 1;
pub(super) const PRIORITIES_PAGE: usize = 2;
const NAV_W: f32 = 200.0;
const HEIGHT: f32 = 640.0;
/// Choices for "Keep history", in days; `i32::MAX` is forever.
const HISTORY: [i32; 5] = [7, 30, 93, 365, i32::MAX];

/// What Save/Apply compare and write.
#[derive(Clone, PartialEq)]
struct Values {
    ui: UiSettings,
    speed: PrioritySettings,
    history_days: i32,
    /// Start at login, as the OS reports it.
    autostart: bool,
}

pub(super) struct SettingsDialog {
    pub(super) page: usize,
    v: Values,
    /// The values when the dialog opened (or was last applied); Save/Apply are enabled once they differ.
    saved: Values,
    error: Option<String>,
    /// "Reset all totals" waits for a second click.
    confirm_reset: bool,
}

impl SettingsDialog {
    pub(super) fn new(app: &NetWardenApp) -> Self {
        let v = Values {
            ui: app.ui_settings(),
            speed: app.engine.rules.priority,
            history_days: app.engine.rules.history_days,
            autostart: netplatform::autostart::is_enabled(),
        };
        Self { page: 0, saved: v.clone(), v, error: None, confirm_reset: false }
    }

    fn dirty(&self) -> bool {
        self.saved != self.v
    }
}

/// Row with a live switch.
fn row(ui: &mut egui::Ui, label: &str, desc: Option<&str>, value: &mut bool) {
    kit::setting_row(ui, label, desc, |ui| {
        kit::switch(ui, value);
    });
}

fn history_label(d: &i32) -> String {
    match *d {
        i32::MAX => "Forever".into(),
        d => format!("{d} days"),
    }
}

fn page(ui: &mut egui::Ui, ctx: &egui::Context, draft: &mut SettingsDialog, data_dir: &std::path::Path, held: usize, limiter: bool, reset: &mut bool) {
    kit::page_title(ui, NAV[draft.page].0);
    ui.add_space(8.0);
    let v = &mut draft.v;
    match draft.page {
        0 => {
            kit::card_titled(ui, "Interface", |ui| {
                let native = ctx.native_pixels_per_point().unwrap_or(1.0);
                let mut opts = ZOOMS.to_vec();
                if !cfg!(target_os = "macos") && !ZOOMS.contains(&native) {
                    opts.push(native);
                }
                kit::setting_row(ui, "Interface size", None, |ui| {
                    ui.add(
                        kit::Select::new("settings-zoom", &mut v.ui.zoom, &opts, |z| {
                            if ZOOMS.contains(z) {
                                format!("{:.0}%", z * 100.0)
                            } else {
                                format!("System scale ({:.0}%)", z * 100.0)
                            }
                        })
                        .width(200.0),
                    );
                });
            });
            kit::card_titled(ui, "Units", |ui| {
                kit::setting_row(ui, "Units", Some("For rates and totals in Activity."), |ui| {
                    kit::segmented(ui, &mut v.ui.bits, &[(false, "Bytes"), (true, "Bits")]);
                });
                kit::setting_row(ui, "Unit base", Some("1000 matches Finder and what providers advertise; 1024 is what memory and disks count in."), |ui| {
                    kit::segmented(ui, &mut v.ui.binary_units, &[(false, "1000 (KB)"), (true, "1024 (KiB)")]);
                });
            });
            super::notify::settings_card(ui, &mut v.ui);
            kit::card_titled(ui, "Startup", |ui| {
                row(ui, "Start at login", Some("Opens NetWarden when you sign in, without asking for administrator rights."), &mut v.autostart);
            });
            super::tray::settings_card(ui, &mut v.ui);
            kit::card_titled(ui, "Updates", |ui| {
                kit::setting_row(ui, "Update channel", Some("Beta builds arrive first and may be less stable."), |ui| {
                    kit::segmented(ui, &mut v.ui.beta, &[(false, "Stable"), (true, "Beta (pre-releases)")]);
                });
            });
        }
        ACTIVITY_PAGE => {
            kit::card_titled(ui, "Columns", |ui| {
                // Right-clicking an Activity column header toggles the same flags.
                for c in Col::ALL {
                    if let Some(flag) = v.ui.cols.flag_mut(c) {
                        row(ui, c.header().0, None, flag);
                    }
                }
            });
            kit::card(ui, |ui| row(ui, "Update continuously", Some("Off: the list refreshes only when you use the window."), &mut v.ui.auto_refresh));
            kit::card_titled(ui, "Traffic chart", |ui| {
                row(ui, "Show", None, &mut v.ui.with_chart);
                kit::setting_row(ui, "Stream", None, |ui| {
                    let opts = [ChartStream::Both, ChartStream::Upload, ChartStream::Download];
                    ui.add(kit::Select::new("chart-stream", &mut v.ui.chart_stream, &opts, |s| s.label().to_string()).width(210.0));
                });
                kit::setting_row(ui, "Time span", None, |ui| {
                    ui.add(kit::Select::new("chart-time", &mut v.ui.chart_buckets, &[60, 300, 600], |b| format!("{} mins", b / 30)).width(170.0));
                });
                let both = v.ui.chart_stream == ChartStream::Both;
                kit::setting_row(ui, "Single Y axis", Some("One scale for download and upload."), |ui| {
                    ui.add_enabled(both, |ui: &mut egui::Ui| kit::switch(ui, &mut v.ui.chart_shared_axis))
                        .on_disabled_hover_text("Needs both streams");
                });
            });
        }
        PRIORITIES_PAGE => priorities_page(ui, draft, held, limiter),
        _ => {
            kit::card_titled(ui, "Data folder", |ui| {
                let reveal = if cfg!(target_os = "macos") {
                    "Show in Finder"
                } else if cfg!(windows) {
                    "Show in Explorer"
                } else {
                    "Open folder"
                };
                kit::setting_row(ui, "Rules, settings and totals", None, |ui| {
                    if kit::button_icon(ui, icon::FOLDER_OPEN, reveal, Kind::Secondary).clicked() {
                        super::update::open_external(&data_dir.to_string_lossy());
                    }
                });
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(data_dir.display().to_string()).monospace().size(12.0).color(theme::TEXT_2)).selectable(true));
                ui.add_space(10.0);
            });
            kit::card_titled(ui, "History", |ui| {
                let mut opts = HISTORY.to_vec();
                if !opts.contains(&v.history_days) {
                    opts.insert(0, v.history_days);
                }
                kit::setting_row(ui, "Keep history", Some("How long NetWarden keeps per-day usage and apps it has not seen running. Older entries are deleted."), |ui| {
                    ui.add(kit::Select::new("keep-history", &mut v.history_days, &opts, history_label).width(140.0));
                });
            });
            kit::card_titled(ui, "Totals", |ui| {
                kit::setting_row(ui, "Reset all totals", Some("Sets every app's download and upload totals to zero. Daily history is kept."), |ui| {
                    if draft.confirm_reset {
                        if kit::button(ui, "Reset", Kind::Danger).clicked() {
                            *reset = true;
                            draft.confirm_reset = false;
                        }
                        if kit::button(ui, "Keep", Kind::Ghost).clicked() {
                            draft.confirm_reset = false;
                        }
                    } else if kit::button(ui, "Reset all totals", Kind::Danger).clicked() {
                        draft.confirm_reset = true;
                    }
                });
            });
        }
    }
}

/// Mbit/s text field over a bytes/s value; keeps what is typed until it parses to a different value.
fn mbit_field(ui: &mut egui::Ui, id: &str, v: &mut u32) {
    let key = egui::Id::NULL.with(("prio-mbit", id));
    let fmt = |v: u32| format!("{}", v as f64 / 125_000.0);
    let parse = |t: &str| t.trim().parse::<f64>().ok().filter(|m| *m >= 0.0).map(|m| (m * 125_000.0) as u32);
    let mut text: String = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| fmt(*v));
    let parsed = parse(&text);
    if parsed.is_some_and(|p| p != *v) && !ui.memory(|m| m.focused().is_some()) {
        text = fmt(*v);
    }
    let changed = ui
        .add(kit::TextField::new(&mut text).width(150.0).mono(true).suffix("Mbit/s").error(parsed.is_none()).id_salt(("prio-mbit-field", id)))
        .changed();
    if let (true, Some(p)) = (changed, parse(&text)) {
        *v = p;
    }
    ui.data_mut(|d| d.insert_temp(key, text));
}

/// Connection speed for priority (the rule weights live in the Rules table).
fn priorities_page(ui: &mut egui::Ui, draft: &mut SettingsDialog, held: usize, limiter: bool) {
    kit::small(ui, "When your connection is full, apps with a higher priority keep their speed and lower ones are slowed. Set an app's priority in Activity (Rule Status) or with a Priority rule. Apps without one are Normal.");
    let p = &mut draft.v.speed;
    let tip = match p.mode {
        CapacityMode::Peak => "The highest total speed seen in the last minutes. Nothing to set; can lag after your line gets faster or slower.",
        CapacityMode::Manual => "The speeds you enter below. Most precise when they match your plan.",
        CapacityMode::Delay => "Slows lower priorities when the delay to the internet rises, a sign your router's queue is filling. Adapts by itself; sends a small DNS query every half second.",
    };
    kit::card(ui, |ui| {
        kit::setting_row(ui, "Connection speed", None, |ui| {
            kit::segmented(
                ui,
                &mut p.mode,
                &[(CapacityMode::Peak, "Measured peak"), (CapacityMode::Manual, "Entered"), (CapacityMode::Delay, "Delay-based")],
            );
        });
        if p.mode == CapacityMode::Manual {
            // Line speeds are sold in Mbit/s; stored in bytes/s.
            kit::setting_row(ui, "Download", None, |ui| mbit_field(ui, "down", &mut p.down));
            kit::setting_row(ui, "Upload", None, |ui| mbit_field(ui, "up", &mut p.up));
        }
    });
    kit::small(ui, tip);
    if p.mode == CapacityMode::Manual && (p.down == 0 || p.up == 0) {
        ui.label(RichText::new("Enter both speeds; priority does nothing in a direction set to 0.").size(12.0).color(theme::DANGER));
    }
    if !limiter {
        kit::chip_icon(ui, icon::WARNING, "Priority works through the Limiter; switch the Limiter on to use it.", kit::Tone::Warning);
    } else if held > 0 {
        kit::small(ui, &format!("{held} app(s) slowed right now for higher-priority apps."));
    }
}

/// Flat nav.
fn nav(ui: &mut egui::Ui, draft: &mut SettingsDialog) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.add_space(8.0);
    for (i, (label, glyph)) in NAV.into_iter().enumerate() {
        if kit::nav_item(ui, glyph, label, draft.page == i, Badge::None).clicked() {
            draft.page = i;
            draft.confirm_reset = false;
        }
    }
}

pub(super) fn show(app: &mut NetWardenApp, ctx: &egui::Context) {
    let Some(mut draft) = app.settings_dialog.take() else {
        return;
    };
    let (mut apply, mut close, mut open, mut reset) = (false, false, true, false);
    let height = HEIGHT.min(ctx.content_rect().height() - 80.0);
    let body_h = height - 52.0 - 1.0 - 65.0;
    let dirty = draft.dirty();
    let error = draft.error.clone();
    let data_dir = app.engine.config_dir().to_path_buf();
    let held = app.engine.priority_caps.len();
    let limiter = app.engine.rules.limiter_on;
    kit::Modal::new("settings-dialog", "Settings")
        .width(820.0)
        .height(height)
        .padding(0.0)
        .footer(|ui| {
            // Right-to-left: rightmost first.
            if ui.add_enabled(dirty, kit::Button::new("Save", Kind::Primary).size(kit::Size::Lg)).clicked() {
                apply = true;
                close = true;
            }
            if ui.add_enabled(dirty, kit::Button::new("Apply", Kind::Secondary).size(kit::Size::Lg)).clicked() {
                apply = true;
            }
            if ui.add(kit::Button::new("Cancel", Kind::Ghost).size(kit::Size::Lg)).clicked() {
                close = true;
            }
            if let Some(error) = &error {
                ui.label(RichText::new(error).size(12.0).color(theme::DANGER));
            }
        })
        .show(ctx, &mut open, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(NAV_W, body_h), egui::Sense::hover());
                ui.painter().rect_filled(rect, 0.0, theme::BG_SURFACE);
                ui.painter().vline(rect.right(), rect.y_range(), egui::Stroke::new(1.0, theme::BORDER_SUBTLE));
                let mut left = ui.new_child(
                    egui::UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 0.0))).layout(Layout::top_down(Align::Min)),
                );
                egui::ScrollArea::vertical().id_salt("settings-nav").auto_shrink([false, false]).show(&mut left, |ui| {
                    nav(ui, &mut draft);
                });
                let pane = egui::Rect::from_min_size(rect.right_top() + vec2(1.0, 0.0), vec2(820.0 - NAV_W - 1.0, body_h));
                let mut right = ui.new_child(egui::UiBuilder::new().max_rect(pane).layout(Layout::top_down(Align::Min)));
                egui::ScrollArea::vertical().id_salt(("settings-page", draft.page)).auto_shrink([false, false]).show(&mut right, |ui| {
                    egui::Frame::new().inner_margin(egui::Margin::same(24)).show(ui, |ui| {
                        ui.set_width(pane.width() - 48.0);
                        ui.spacing_mut().item_spacing = vec2(8.0, 16.0);
                        page(ui, ctx, &mut draft, &data_dir, held, limiter, &mut reset);
                    });
                });
            });
        });
    if reset {
        app.engine.reset_totals(None);
    }
    if close && !apply || !open {
        return;
    }
    if apply {
        let v = draft.v.clone();
        let autostart = (v.autostart != draft.saved.autostart).then(|| netplatform::autostart::set_enabled(v.autostart));
        if let Some(Err(error)) = autostart {
            draft.error = Some(format!("Could not change start at login: {error}"));
        } else if let Err(error) = v.ui.try_save(app.engine.config_dir()) {
            draft.error = Some(format!("Could not save settings: {error}"));
        } else {
            draft.error = None;
            draft.saved = v.clone();
            app.zoom = v.ui.zoom;
            app.updater.set_beta(v.ui.beta);
            app.bits = v.ui.bits;
            app.binary_units = v.ui.binary_units;
            super::apply_unit_base(v.ui.binary_units);
            app.with_chart = v.ui.with_chart;
            app.cols = v.ui.cols;
            app.auto_refresh = v.ui.auto_refresh;
            app.chart_buckets = v.ui.chart_buckets;
            app.chart_stream = v.ui.chart_stream;
            app.chart_shared_axis = v.ui.chart_shared_axis;
            (app.notifier.new_apps, app.notifier.quotas) = (v.ui.notify_new_apps, v.ui.notify_quotas);
            app.tray = super::tray::Prefs::of(&v.ui);
            if (app.engine.rules.priority, app.engine.rules.history_days) != (v.speed, v.history_days) {
                app.engine.rules.priority = v.speed;
                app.engine.rules.history_days = v.history_days;
                app.engine.rules_changed();
            }
            if close {
                return;
            }
        }
    }
    app.settings_dialog = Some(draft);
}
