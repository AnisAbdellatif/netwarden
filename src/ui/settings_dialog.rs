//! Settings dialog (was "Options"): `kit::Modal` 820 x min(640, window - 80) with a flat nav (SERVICE / CLIENT groups) and
//! cards of setting rows. Settings NetWarden does not have are shown disabled with a tooltip.
use super::{
    kit::{self, Badge, Kind},
    settings::{ChartStream, UiSettings, ZOOMS},
    theme::{self, icon, Icon},
    NetWardenApp,
};
use eframe::egui::{self, vec2, Align, Layout, RichText};
use netcore::{CapacityMode, PrioritySettings};

/// (label, icon) per page; pages 0..3 and `PRIORITIES_PAGE` are SERVICE, the rest CLIENT.
/// Indices are used elsewhere (`page = 6`, `NETWARDEN_SHOT_OPTIONS`): only append.
const NAV: [(&str, Icon); PAGES] = [
    ("General", icon::GEAR),
    ("Blocker", icon::PROHIBIT),
    ("Stats", icon::CHART_BAR),
    ("General", icon::SLIDERS_HORIZONTAL),
    ("Languages", icon::TRANSLATE),
    ("Theme", icon::PALETTE),
    ("Activity", icon::PULSE),
    ("Tray Icon", icon::APP_WINDOW),
    ("Updates", icon::ARROW_CIRCLE_UP),
    ("Connection History", icon::CLOCK_COUNTER_CLOCKWISE),
    ("Traffic Chart", icon::CHART_LINE),
    ("Priorities", icon::ARROWS_DOWN_UP),
];
pub(super) const PAGES: usize = 12;
pub(super) const PRIORITIES_PAGE: usize = 11;
const NA: &str = "Not available in NetWarden";
const NAV_W: f32 = 200.0;
const HEIGHT: f32 = 640.0;

pub(super) struct SettingsDialog {
    pub(super) page: usize,
    ui: UiSettings,
    blocker: bool,
    limiter: bool,
    priorities: bool,
    speed: PrioritySettings,
    /// The values when the dialog opened (or was last applied); Save/Apply are enabled once they differ.
    saved: (UiSettings, bool, bool, bool, PrioritySettings),
    error: Option<String>,
}

impl SettingsDialog {
    pub(super) fn new(app: &NetWardenApp) -> Self {
        let (ui, blocker, limiter, priorities, speed) = (
            app.ui_settings(),
            app.engine.rules.blocker_on,
            app.engine.rules.limiter_on,
            app.engine.rules.priorities_on,
            app.engine.rules.priority,
        );
        Self {
            page: 0,
            saved: (ui.clone(), blocker, limiter, priorities, speed),
            ui,
            blocker,
            limiter,
            priorities,
            speed,
            error: None,
        }
    }

    fn dirty(&self) -> bool {
        (&self.saved.0, self.saved.1, self.saved.2, self.saved.3, self.saved.4)
            != (&self.ui, self.blocker, self.limiter, self.priorities, self.speed)
    }
}


/// A switch for a setting NetWarden doesn't have, fixed at `on`.
fn off(ui: &mut egui::Ui, on: bool) {
    let mut on = on;
    ui.add_enabled_ui(false, |ui| kit::switch(ui, &mut on))
        .inner
        .on_disabled_hover_text(NA);
}

/// A disabled drop-down showing a fixed value.
fn fixed_select(ui: &mut egui::Ui, id: &str, width: f32, value: &str, tip: &str) {
    let mut v = value.to_owned();
    let opts = [v.clone()];
    ui.add_enabled(false, kit::Select::new(id, &mut v, &opts, |s| s.clone()).width(width))
        .on_disabled_hover_text(tip);
}

fn fixed_field(ui: &mut egui::Ui, width: f32, value: &str) {
    let mut text = value.to_owned();
    ui.add_enabled(false, kit::TextField::new(&mut text).width(width))
        .on_disabled_hover_text(NA);
}

fn fixed_button(ui: &mut egui::Ui, label: &str) {
    ui.add_enabled(false, kit::Button::new(label, Kind::Secondary))
        .on_disabled_hover_text(NA);
}

/// Row with a live switch.
fn row(ui: &mut egui::Ui, label: &str, desc: Option<&str>, value: &mut bool) {
    kit::setting_row(ui, label, desc, |ui| {
        kit::switch(ui, value);
    });
}

/// Row with a disabled switch.
fn row_off(ui: &mut egui::Ui, label: &str, on: bool) {
    kit::setting_row(ui, label, None, |ui| off(ui, on));
}

fn page(ui: &mut egui::Ui, ctx: &egui::Context, draft: &mut SettingsDialog, data_dir: &std::path::Path, held: usize) {
    kit::page_title(ui, NAV[draft.page].0);
    ui.add_space(8.0);
    match draft.page {
        0 => {
            kit::card_titled(ui, "Features", |ui| {
                row(ui, "Limiter enabled", None, &mut draft.limiter);
                row(ui, "Priorities enabled", None, &mut draft.priorities);
                row_off(ui, "Stats enabled", true);
            });
            kit::card_titled(ui, "Remote connect", |ui| {
                row_off(ui, "Listen for remote connections", false);
                kit::setting_row(ui, "TCP port", None, |ui| fixed_field(ui, 120.0, ""));
            });
            kit::card_titled(ui, "VirusTotal", |ui| {
                row_off(ui, "Use VT file checks", false);
                kit::setting_row(ui, "VT API key", None, |ui| fixed_field(ui, 200.0, ""));
            });
        }
        1 => {
            kit::card_titled(ui, "General", |ui| {
                row(ui, "Blocker enabled", None, &mut draft.blocker);
                row_off(ui, "Start client on pending firewall request", false);
            });
            kit::card_titled(ui, "Default blocker action", |ui| {
                kit::setting_row(ui, "Incoming", None, |ui| fixed_select(ui, "blocker-in", 120.0, "Allow", NA));
                kit::setting_row(ui, "Outgoing", None, |ui| fixed_select(ui, "blocker-out", 120.0, "Allow", NA));
            });
        }
        2 => {
            kit::card_titled(ui, "Features", |ui| {
                for text in ["Save Internet traffic", "Save Local network traffic", "Save Loopback/Localhost traffic"] {
                    row_off(ui, text, false);
                }
            });
            kit::card_titled(ui, "Database", |ui| {
                kit::setting_row(ui, "Database location", None, |ui| {
                    fixed_button(ui, "Change...");
                    fixed_field(ui, 220.0, &data_dir.display().to_string());
                });
                row_off(ui, "Move DB files", false);
                kit::setting_row(ui, "Update time", Some("Seconds between writes"), |ui| {
                    fixed_button(ui, "Set");
                    fixed_field(ui, 80.0, "30");
                });
                kit::setting_row(ui, "Notify when database is bigger than", Some("In GB"), |ui| {
                    fixed_field(ui, 80.0, "");
                });
            });
        }
        3 => {
            kit::card_titled(ui, "Startup and units", |ui| {
                row_off(ui, "Run the client on system startup", false);
                kit::setting_row(ui, "First day of month", None, |ui| fixed_select(ui, "first-day", 100.0, "1", NA));
                kit::setting_row(ui, "Unit system", None, |ui| {
                    fixed_select(ui, "unit-system", 200.0, "Windows (KB = 1024 B)", NA);
                });
            });
        }
        4 => {
            kit::card_titled(ui, "Interface language", |ui| {
                kit::setting_row(ui, "Select language", None, |ui| fixed_select(ui, "language", 200.0, "English", NA));
            });
        }
        5 => {
            kit::card_titled(ui, "Accent colors", |ui| {
                for (id, label, value, color) in [
                    ("base", "Base color", "Dark", theme::BG_APP),
                    ("accent", "Accent color", "Light Blue", theme::ACCENT),
                    ("alt-accent", "Alternate accent color", "Lime", theme::WARNING),
                ] {
                    kit::setting_row(ui, label, None, |ui| {
                        let mut v = value;
                        let opts = [value];
                        ui.add_enabled(
                            false,
                            kit::Select::new(id, &mut v, &opts, |s| s.to_string())
                                .width(200.0)
                                .swatch(move |_| Some(color)),
                        )
                        .on_disabled_hover_text(NA);
                    });
                }
            });
            kit::card_titled(ui, "Font", |ui| {
                let native = ctx.native_pixels_per_point().unwrap_or(1.0);
                let mut opts = ZOOMS.to_vec();
                if !cfg!(target_os = "macos") && !ZOOMS.contains(&native) {
                    opts.push(native);
                }
                kit::setting_row(ui, "Font size", None, |ui| {
                    ui.add(
                        kit::Select::new("settings-zoom", &mut draft.ui.zoom, &opts, |z| {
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
            kit::card_titled(ui, "Other", |ui| row_off(ui, "Custom title bar enabled", true));
        }
        6 => {
            kit::card_titled(ui, "Auto refresh", |ui| {
                row(ui, "Auto refresh enabled", None, &mut draft.ui.auto_refresh);
            });
            kit::card_titled(ui, "Columns to show", |ui| {
                let c = &mut draft.ui.cols;
                let flags = [None, Some(&mut c.rate_in), Some(&mut c.rate_out), Some(&mut c.total_in), Some(&mut c.total_out), Some(&mut c.limit_in), Some(&mut c.limit_out)];
                for (i, (label, flag)) in ["Name", "DL Rate", "UL Rate", "DL Total", "UL Total", "DL Limit", "UL Limit"].into_iter().zip(flags).enumerate() {
                    kit::setting_row(ui, label, None, |ui| {
                        match flag {
                            Some(flag) => {
                                kit::switch(ui, flag);
                            }
                            None => off(ui, true),
                        }
                        let value = if i == 0 { "File description" } else { "Default units" };
                        fixed_select(ui, &format!("column-unit{i}"), 170.0, value, "Units follow the Units selector");
                    });
                }
                let c = &mut draft.ui.cols;
                row(ui, "In Blocker", None, &mut c.fw_in);
                row(ui, "Out Blocker", None, &mut c.fw_out);
                row(ui, "Priority", None, &mut c.priority);
                row(ui, "Rule Status", None, &mut c.rule_status);
                row(ui, "Path", None, &mut c.path);
            });
            kit::card_titled(ui, "In/Out value highlighters", |ui| {
                for (id, label) in [("in-hl", "Ingoing value"), ("out-hl", "Outgoing value")] {
                    kit::setting_row(ui, label, None, |ui| fixed_select(ui, id, 170.0, "Default", NA));
                }
            });
        }
        7 => {
            kit::card_titled(ui, "Behaviour", |ui| {
                for label in ["Show Tray icon", "Minimize to Tray", "Close to Tray"] {
                    row_off(ui, label, false);
                }
            });
        }
        8 => {
            kit::card_titled(ui, "Update channel", |ui| {
                kit::setting_row(ui, "Channel", Some("Beta builds arrive first and may be less stable."), |ui| {
                    kit::segmented(ui, &mut draft.ui.beta, &[(false, "Stable"), (true, "Beta (pre-releases)")]);
                });
            });
        }
        9 => {
            kit::card_titled(ui, "Select columns", |ui| {
                for label in ["Application", "IP Address", "Port", "Port description", "Data In", "Data Out", "First transfer time", "Last transfer time", "Location", "Hostname"] {
                    row_off(ui, label, false);
                }
            });
            kit::card_titled(ui, "Miscellaneous", |ui| row_off(ui, "Autoresize columns", false));
        }
        10 => {
            kit::card_titled(ui, "General", |ui| {
                kit::setting_row(ui, "Stream", None, |ui| {
                    let opts = [ChartStream::Both, ChartStream::Upload, ChartStream::Download];
                    ui.add(kit::Select::new("chart-stream", &mut draft.ui.chart_stream, &opts, |s| s.label().to_string()).width(210.0));
                });
                kit::setting_row(ui, "Time", None, |ui| {
                    ui.add(kit::Select::new("chart-time", &mut draft.ui.chart_buckets, &[60, 300, 600], |b| format!("{} mins", b / 30)).width(170.0));
                });
                let both = draft.ui.chart_stream == ChartStream::Both;
                kit::setting_row(ui, "Single Y axis for both streams", None, |ui| {
                    ui.add_enabled(both, |ui: &mut egui::Ui| kit::switch(ui, &mut draft.ui.chart_shared_axis))
                        .on_disabled_hover_text("Needs both streams");
                });
                row(ui, "Show traffic chart", None, &mut draft.ui.with_chart);
            });
        }
        PRIORITIES_PAGE => priorities_page(ui, draft, held),
        _ => unreachable!(),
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
fn priorities_page(ui: &mut egui::Ui, draft: &mut SettingsDialog, held: usize) {
    kit::small(ui, "When your connection is full, apps with a higher priority keep their speed and lower ones are slowed. Set an app's priority in Activity (Rule Status) or with a Priority rule. Apps without one are Normal.");
    let p = &mut draft.speed;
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
    if !draft.limiter {
        kit::chip_icon(ui, icon::WARNING, "Priority works through the Limiter; switch the Limiter on to use it.", kit::Tone::Warning);
    } else if held > 0 {
        kit::small(ui, &format!("{held} app(s) slowed right now for higher-priority apps."));
    }
}

/// Flat nav with SERVICE / CLIENT caption groups.
fn nav(ui: &mut egui::Ui, draft: &mut SettingsDialog) {
    ui.spacing_mut().item_spacing.y = 2.0;
    let service = [0, 1, 2, PRIORITIES_PAGE];
    for (group, range) in [("Service", service.to_vec()), ("Client", (3..PRIORITIES_PAGE).collect())] {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            kit::caption(ui, group);
        });
        ui.add_space(2.0);
        for i in range {
            if kit::nav_item(ui, NAV[i].1, NAV[i].0, draft.page == i, Badge::None).clicked() {
                draft.page = i;
            }
        }
    }
}

pub(super) fn show(app: &mut NetWardenApp, ctx: &egui::Context) {
    let Some(mut draft) = app.settings_dialog.take() else {
        return;
    };
    let (mut apply, mut close, mut open) = (false, false, true);
    let height = HEIGHT.min(ctx.content_rect().height() - 80.0);
    let body_h = height - 52.0 - 1.0 - 65.0;
    let dirty = draft.dirty();
    let error = draft.error.clone();
    let data_dir = app.engine.config_dir().to_path_buf();
    let held = app.engine.priority_caps.len();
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
                        page(ui, ctx, &mut draft, &data_dir, held);
                    });
                });
            });
        });
    if close && !apply || !open {
        return;
    }
    if apply {
        if let Err(error) = draft.ui.try_save(app.engine.config_dir()) {
            draft.error = Some(format!("Could not save settings: {error}"));
        } else {
            draft.error = None;
            draft.saved = (draft.ui.clone(), draft.blocker, draft.limiter, draft.priorities, draft.speed);
            app.zoom = draft.ui.zoom;
            app.updater.set_beta(draft.ui.beta);
            app.bits = draft.ui.bits;
            app.with_chart = draft.ui.with_chart;
            app.cols = draft.ui.cols;
            app.auto_refresh = draft.ui.auto_refresh;
            app.chart_buckets = draft.ui.chart_buckets;
            app.chart_stream = draft.ui.chart_stream;
            app.chart_shared_axis = draft.ui.chart_shared_axis;
            if (app.engine.rules.blocker_on, app.engine.rules.limiter_on, app.engine.rules.priorities_on, app.engine.rules.priority)
                != (draft.blocker, draft.limiter, draft.priorities, draft.speed)
            {
                app.engine.rules.priority = draft.speed;
                app.engine.rules.blocker_on = draft.blocker;
                app.engine.rules.limiter_on = draft.limiter;
                app.engine.rules.priorities_on = draft.priorities;
                app.engine.rules_changed();
            }
            if close {
                return;
            }
        }
    }
    app.settings_dialog = Some(draft);
}
