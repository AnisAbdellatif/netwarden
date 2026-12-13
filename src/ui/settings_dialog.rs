//! Options dialog, laid out after the eleven reference screenshots (reference/settings_*.png):
//! light title strip, tree navigation on the left, accent page title and section rules, and a
//! footer with Save / Apply / Cancel. Settings NetWarden does not have are shown disabled.
use super::{
    settings::{ChartStream, UiSettings, ZOOMS},
    theme, NetWardenApp,
};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Layout, Rect, RichText, Sense, Stroke, UiBuilder,
};

const SERVICE: &[&str] = &["General", "Blocker", "Stats"];
const CLIENT: &[&str] = &[
    "General",
    "Languages",
    "Theme",
    "Activity",
    "Tray Icon",
    "Version Checker",
    "Connection History",
    "Traffic Chart",
];
const TITLES: &[&str] = &[
    "Service general Options",
    "Service Blocker Options",
    "Traffic stats Options",
    "Client general options",
    "Language settings",
    "Theme Settings",
    "Activity View",
    "Tray Icon Options",
    "Version checker options",
    "Connection History options",
    "Traffic Chart Options",
];
const NA: &str = "Not available in NetWarden";

// Sizes measured on the reference (672 × 742 window with a 38 px caption).
const TITLE_H: f32 = 37.0;
const NAV_W: f32 = 194.0;
const ROW_H: f32 = 27.5;
const FOOTER_H: f32 = 58.0;
const FIELD_H: f32 = 30.0;

pub(super) struct SettingsDialog {
    pub(super) page: usize,
    ui: UiSettings,
    blocker: bool,
    limiter: bool,
    priorities: bool,
    /// The values when the dialog opened (or was last applied); Save/Apply are enabled once they differ.
    saved: (UiSettings, bool, bool, bool),
    error: Option<String>,
}

impl SettingsDialog {
    pub(super) fn new(app: &NetWardenApp) -> Self {
        let (ui, blocker, limiter, priorities) = (
            app.ui_settings(),
            app.engine.rules.blocker_on,
            app.engine.rules.limiter_on,
            app.engine.rules.priorities_on,
        );
        Self {
            page: 0,
            saved: (ui.clone(), blocker, limiter, priorities),
            ui,
            blocker,
            limiter,
            priorities,
            error: None,
        }
    }

    fn dirty(&self) -> bool {
        (&self.saved.0, self.saved.1, self.saved.2, self.saved.3)
            != (&self.ui, self.blocker, self.limiter, self.priorities)
    }
}

/// Accent section heading with a grey rule under it.
fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(13.0);
    let r = ui.label(RichText::new(title).color(theme::ACCENT)).rect;
    let y = r.bottom() + 1.5;
    ui.painter().hline(
        r.left()..=ui.max_rect().right(),
        y,
        Stroke::new(1.0_f32, theme::LINE),
    );
    ui.add_space(14.0);
}

/// The dialog's checkbox: a 19 px box, blue with a white tick when on. Returns the new state when clicked.
fn toggle(ui: &mut egui::Ui, on: bool, label: &str, enabled: bool, tip: &str) -> Option<bool> {
    let font = FontId::proportional(15.0);
    let width = 27.0
        + ui.painter()
            .layout_no_wrap(label.into(), font.clone(), theme::TEXT)
            .size()
            .x;
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, 23.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let resp = if tip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tip)
    };
    let b = Rect::from_center_size(pos2(rect.left() + 11.5, rect.center().y), vec2(19.0, 19.0));
    let p = ui.painter();
    let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.55) };
    if on {
        p.rect_filled(b, 2.0, dim(theme::SELECT));
        let tick = [
            b.left_top() + vec2(4.5, 9.5),
            b.left_top() + vec2(8.0, 13.0),
            b.left_top() + vec2(14.5, 5.5),
        ];
        p.line(tick.to_vec(), Stroke::new(2.0_f32, dim(Color32::WHITE)));
    } else {
        p.rect_stroke(
            b.shrink(0.5),
            1.0,
            Stroke::new(1.5_f32, dim(Color32::from_gray(200))),
            egui::StrokeKind::Inside,
        );
    }
    p.text(
        pos2(rect.left() + 27.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        if enabled { theme::TEXT } else { theme::DIM },
    );
    (enabled && resp.clicked()).then_some(!on)
}

fn check(ui: &mut egui::Ui, value: &mut bool, label: &str) {
    if let Some(v) = toggle(ui, *value, label, true, "") {
        *value = v;
    }
}

/// A checkbox for a setting NetWarden doesn't have, fixed at `on`.
fn off(ui: &mut egui::Ui, on: bool, label: &str) {
    toggle(ui, on, label, false, NA);
}

/// A label above the control that follows it.
fn caption(ui: &mut egui::Ui, text: &str) {
    ui.add_space(9.0);
    ui.label(text);
    ui.add_space(6.0);
}

/// A disabled drop-down showing a fixed value.
fn fixed_combo(ui: &mut egui::Ui, id: &str, width: f32, value: &str) -> egui::Response {
    ui.add_enabled_ui(false, |ui| {
        egui::ComboBox::from_id_salt(id)
            .width(width)
            .selected_text(value)
            .show_ui(ui, |_| {})
            .response
    })
    .inner
    .on_disabled_hover_text(NA)
}

fn fixed_field(ui: &mut egui::Ui, width: f32, value: &str) {
    let mut text = value.to_owned();
    ui.add_enabled(
        false,
        egui::TextEdit::singleline(&mut text)
            .desired_width(width)
            .min_size(vec2(width, FIELD_H))
            .vertical_align(egui::Align::Center),
    )
    .on_disabled_hover_text(NA);
}

fn fixed_button(ui: &mut egui::Ui, width: f32, label: &str) {
    ui.add_enabled(
        false,
        egui::Button::new(label).min_size(vec2(width, FIELD_H + 2.0)),
    )
    .on_disabled_hover_text(NA);
}

/// Colour swatch drawn inside a drop-down, before its text (padded with spaces).
fn swatch(ui: &egui::Ui, combo: &egui::Response, color: Color32) {
    let r = Rect::from_min_size(
        pos2(combo.rect.left() + 12.0, combo.rect.center().y - 9.0),
        vec2(44.0, 18.0),
    );
    ui.painter().rect_filled(r, 0.0, color);
    ui.painter().rect_stroke(
        r,
        0.0,
        Stroke::new(1.0_f32, Color32::from_gray(200)),
        egui::StrokeKind::Inside,
    );
}

fn page(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    draft: &mut SettingsDialog,
    data_dir: &std::path::Path,
) {
    let full = ui.available_width();
    ui.label(
        RichText::new(TITLES[draft.page])
            .color(theme::ACCENT)
            .size(20.0),
    );
    match draft.page {
        0 => {
            section(ui, "Features");
            check(ui, &mut draft.limiter, "Limiter enabled");
            check(ui, &mut draft.priorities, "Priorities enabled");
            off(ui, true, "Stats enabled");
            section(ui, "Remote Connect");
            off(ui, false, "Listen for remote connections");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.weak("Tcp Port:");
                fixed_field(ui, 128.0, "");
            });
            section(ui, "Virus Total settings");
            off(ui, false, "Use VT file checks");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.weak("VT API key:");
                fixed_field(ui, 100.0, "");
            });
        }
        1 => {
            section(ui, "General");
            check(ui, &mut draft.blocker, "Blocker enabled");
            off(ui, false, "Start client on pending firewall request");
            section(ui, "Default Blocker Action");
            egui::Grid::new("blocker-defaults")
                .spacing(vec2(6.0, 15.0))
                .show(ui, |ui| {
                    ui.label("Default Blocker Action In");
                    fixed_combo(ui, "blocker-in", 108.0, "Allow");
                    ui.end_row();
                    ui.label("Default Blocker Action Out");
                    fixed_combo(ui, "blocker-out", 108.0, "Allow");
                    ui.end_row();
                });
        }
        2 => {
            section(ui, "Features");
            for text in [
                "Save Internet traffic",
                "Save Local network traffic",
                "Save Loopback/Localhost traffic",
            ] {
                off(ui, false, text);
            }
            ui.add_space(9.0);
            caption(ui, "Database location");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                fixed_field(
                    ui,
                    (full - 228.0).max(80.0),
                    &data_dir.display().to_string(),
                );
                fixed_button(ui, 82.0, "Change...");
                off(ui, false, "Move DB files");
            });
            caption(ui, "Update Time (seconds)");
            ui.horizontal(|ui| {
                fixed_field(ui, (full - 94.0).max(80.0), "30");
                fixed_button(ui, 78.0, "Set");
            });
            ui.add_space(10.0);
            off(ui, false, "Notify me when database is bigger then (in GB)");
            ui.add_space(6.0);
            fixed_field(ui, full - 8.0, "");
        }
        3 => {
            section(ui, "General Options");
            off(ui, false, "Run the client on system startup");
            caption(ui, "First day of month");
            fixed_combo(ui, "first-day", 108.0, "1");
            caption(ui, "Unit System");
            fixed_combo(ui, "unit-system", 182.0, "Windows (KB = 1024 B)");
        }
        4 => {
            section(ui, "Language");
            ui.label("Select language");
            ui.add_space(6.0);
            fixed_combo(ui, "language", full - 24.0, "English");
        }
        5 => {
            section(ui, "Accent Colors");
            for (id, label, value, color) in [
                ("base", "Base Color", "Dark", theme::BG),
                ("accent", "Accent Color", "Light Blue", theme::SELECT),
                ("alt-accent", "Alternate Accent Color", "Lime", theme::LIME),
            ] {
                if id != "base" {
                    ui.add_space(14.0);
                }
                ui.label(label);
                ui.add_space(6.0);
                let combo = fixed_combo(ui, id, full - 24.0, &format!("             {value}"));
                swatch(ui, &combo, color);
            }
            section(ui, "Font");
            ui.label("Font Size");
            ui.add_space(6.0);
            egui::ComboBox::from_id_salt("settings-zoom")
                .width(full - 24.0)
                .selected_text(format!("{:.0}%", draft.ui.zoom * 100.0))
                .show_ui(ui, |ui| {
                    for scale in ZOOMS {
                        ui.selectable_value(
                            &mut draft.ui.zoom,
                            scale,
                            format!("{:.0}%", scale * 100.0),
                        );
                    }
                    let native = ctx.native_pixels_per_point().unwrap_or(1.0);
                    if !cfg!(target_os = "macos") {
                        ui.selectable_value(
                            &mut draft.ui.zoom,
                            native,
                            format!("System scale ({:.0}%)", native * 100.0),
                        );
                    }
                });
            section(ui, "Other");
            off(ui, true, "Custom title bar enabled");
        }
        6 => {
            section(ui, "Auto Refresh");
            check(ui, &mut draft.ui.auto_refresh, "Auto Refresh enabled");
            section(ui, "Columns to show");
            egui::Grid::new("activity-columns")
                .num_columns(2)
                .min_col_width(110.0)
                .spacing(vec2(4.0, 5.0))
                .show(ui, |ui| {
                    let c = &mut draft.ui.cols;
                    let flags = [
                        None,
                        Some(&mut c.rate_in),
                        Some(&mut c.rate_out),
                        Some(&mut c.total_in),
                        Some(&mut c.total_out),
                        Some(&mut c.limit_in),
                        Some(&mut c.limit_out),
                    ];
                    for (i, (label, flag)) in [
                        "Name", "DL Rate", "UL Rate", "DL Total", "UL Total", "DL Limit",
                        "UL Limit",
                    ]
                    .into_iter()
                    .zip(flags)
                    .enumerate()
                    {
                        match flag {
                            Some(flag) => check(ui, flag, label),
                            None => off(ui, true, label),
                        }
                        let value = if i == 0 {
                            "File description"
                        } else {
                            "Default units"
                        };
                        ui.add_enabled_ui(false, |ui| {
                            egui::ComboBox::from_id_salt(("column-unit", i))
                                .width(170.0)
                                .selected_text(value)
                                .show_ui(ui, |_| {})
                        })
                        .response
                        .on_disabled_hover_text("Units follow the toolbar's Units menu");
                        ui.end_row();
                    }
                });
            ui.add_space(2.0);
            let c = &mut draft.ui.cols;
            check(ui, &mut c.fw_in, "In Blocker");
            check(ui, &mut c.fw_out, "Out Blocker");
            check(ui, &mut c.priority, "Priority");
            check(ui, &mut c.rule_status, "Rule Status");
            section(ui, "In/Out value highlighters");
            egui::Grid::new("highlighters")
                .spacing(vec2(10.0, 10.0))
                .show(ui, |ui| {
                    for (id, label) in [("in-hl", "Ingoing value"), ("out-hl", "Outgoing value")] {
                        ui.label(label);
                        fixed_combo(ui, id, full - 140.0, "Default");
                        ui.end_row();
                    }
                });
        }
        7 => {
            section(ui, "Tray Icon");
            for label in ["Show Tray icon", "Minimize to Tray", "Close to Tray"] {
                off(ui, false, label);
            }
        }
        8 => {
            ui.add_space(8.0);
            off(ui, false, "Version checker enabled");
            section(ui, "Version checker");
            for label in [
                "Check for new NetWarden version",
                "Notify about testing versions",
                "Check for new location database version",
            ] {
                off(ui, false, label);
            }
            section(ui, "Ignored version");
            for (i, label) in [
                "Ignored version:",
                "Ignored testing version:",
                "Ignored location database version:",
            ]
            .into_iter()
            .enumerate()
            {
                if i > 0 {
                    ui.add_space(10.0);
                }
                ui.label(label);
                ui.add_space(6.0);
                fixed_field(ui, full - 8.0, "");
            }
            ui.add_space(18.0);
            ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| {
                ui.add_space(4.0);
                fixed_button(ui, 120.0, "Clean");
            });
        }
        9 => {
            section(ui, "Select columns");
            for label in [
                "Application",
                "IP Address",
                "Port",
                "Port description",
                "Data In",
                "Data Out",
                "First transfer time",
                "Last transfer time",
                "Location",
                "Hostname",
            ] {
                off(ui, false, label);
            }
            section(ui, "Miscellaneous options");
            off(ui, false, "Autoresize columns");
        }
        10 => {
            section(ui, "General");
            ui.label("Stream:");
            ui.add_space(6.0);
            egui::ComboBox::from_id_salt("chart-stream")
                .width(170.0)
                .selected_text(draft.ui.chart_stream.label())
                .show_ui(ui, |ui| {
                    for stream in [
                        ChartStream::Both,
                        ChartStream::Upload,
                        ChartStream::Download,
                    ] {
                        ui.selectable_value(&mut draft.ui.chart_stream, stream, stream.label());
                    }
                });
            caption(ui, "Time:");
            egui::ComboBox::from_id_salt("chart-time")
                .width(108.0)
                .selected_text(format!("{} mins", draft.ui.chart_buckets / 30))
                .show_ui(ui, |ui| {
                    for (span, label) in [(60, "2 mins"), (300, "10 mins"), (600, "20 mins")] {
                        ui.selectable_value(&mut draft.ui.chart_buckets, span, label);
                    }
                });
            ui.add_space(6.0);
            let both = draft.ui.chart_stream == ChartStream::Both;
            if let Some(v) = toggle(
                ui,
                draft.ui.chart_shared_axis,
                "Single Y Axis for both streams",
                both,
                if both { "" } else { "Needs both streams" },
            ) {
                draft.ui.chart_shared_axis = v;
            }
            check(ui, &mut draft.ui.with_chart, "Show traffic chart");
        }
        _ => unreachable!(),
    }
}

/// The light caption strip with the app mark, "Options" and a close button. Returns true when closed.
fn caption_bar(ui: &mut egui::Ui, rect: Rect) -> bool {
    let p = ui.painter();
    p.rect_filled(rect, 0.0, theme::TITLE_BG);
    let icon = Rect::from_center_size(pos2(rect.left() + 19.0, rect.center().y), vec2(17.0, 17.0));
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
        pos2(rect.left() + 37.0, rect.center().y),
        Align2::LEFT_CENTER,
        "Options",
        FontId::proportional(14.0),
        Color32::from_gray(20),
    );
    let close = Rect::from_min_size(
        pos2(rect.right() - 46.0, rect.top()),
        vec2(46.0, rect.height()),
    );
    let resp = ui.interact(close, ui.id().with("options-close"), Sense::click());
    let fg = if resp.hovered() {
        ui.painter()
            .rect_filled(close, 0.0, Color32::from_rgb(0xc4, 0x2b, 0x1c));
        Color32::WHITE
    } else {
        Color32::from_gray(20)
    };
    let (c, d) = (close.center(), 5.0);
    let s = Stroke::new(1.0_f32, fg);
    ui.painter()
        .line_segment([c + vec2(-d, -d), c + vec2(d, d)], s);
    ui.painter()
        .line_segment([c + vec2(-d, d), c + vec2(d, -d)], s);
    resp.clicked()
}

/// The Service / Client tree. The selected page gets a blue box around its label.
fn nav(ui: &mut egui::Ui, rect: Rect, draft: &mut SettingsDialog) {
    let font = FontId::proportional(15.0);
    let mut y = rect.top() + 7.0;
    for (section, offset, items) in [("Service", 0, SERVICE), ("Client", SERVICE.len(), CLIENT)] {
        let c = pos2(rect.left() + 13.0, y + ROW_H / 2.0);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                c + vec2(-4.5, -2.5),
                c + vec2(4.5, -2.5),
                c + vec2(0.0, 2.5),
            ],
            theme::TEXT,
            Stroke::NONE,
        ));
        ui.painter().text(
            pos2(rect.left() + 28.0, c.y),
            Align2::LEFT_CENTER,
            section,
            font.clone(),
            theme::TEXT,
        );
        y += ROW_H;
        for (i, label) in items.iter().enumerate() {
            let index = offset + i;
            let row = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), ROW_H));
            if ui
                .interact(row, ui.id().with(("options-nav", index)), Sense::click())
                .clicked()
            {
                draft.page = index;
            }
            let galley = ui
                .painter()
                .layout_no_wrap(label.to_string(), font.clone(), theme::TEXT);
            let text_pos = pos2(rect.left() + 43.0, row.center().y - galley.size().y / 2.0);
            if draft.page == index {
                let hi =
                    Rect::from_min_size(text_pos - vec2(6.0, 0.0), galley.size() + vec2(12.0, 0.0))
                        .expand2(vec2(0.0, (24.0 - galley.size().y) / 2.0));
                ui.painter().rect_filled(hi, 0.0, theme::SELECT);
            }
            ui.painter().galley(text_pos, galley, theme::TEXT);
            y += ROW_H;
        }
    }
}

pub(super) fn show(app: &mut NetWardenApp, ctx: &egui::Context) {
    let Some(mut draft) = app.settings_dialog.take() else {
        return;
    };
    let (mut apply, mut close, mut cancel) = (false, false, false);
    let screen = ctx.screen_rect();
    let size = vec2(
        (screen.width() - 24.0).clamp(320.0, 672.0),
        (screen.height() - 24.0).clamp(300.0, 742.0),
    );
    let modal = egui::Modal::new(egui::Id::new("settings-dialog"))
        .frame(
            egui::Frame::new()
                .fill(theme::BG)
                .stroke(Stroke::new(1.0_f32, theme::LINE)),
        )
        .show(ctx, |ui| {
            let (outer, _) = ui.allocate_exact_size(size, Sense::hover());
            let title = Rect::from_min_size(outer.min, vec2(size.x, TITLE_H));
            let footer =
                Rect::from_min_max(pos2(outer.left(), outer.bottom() - FOOTER_H), outer.max);
            let body = Rect::from_min_max(
                pos2(outer.left(), title.bottom()),
                pos2(outer.right(), footer.top()),
            );
            cancel |= caption_bar(ui, title);

            let nav_w = NAV_W.min(size.x * 0.34);
            nav(
                ui,
                Rect::from_min_size(body.min, vec2(nav_w, body.height())),
                &mut draft,
            );
            ui.painter().vline(
                body.left() + nav_w,
                (body.top() + 7.0)..=(body.bottom() - 21.0),
                Stroke::new(1.0_f32, theme::LINE),
            );

            let pane = Rect::from_min_max(
                pos2(body.left() + nav_w + 18.0, body.top() + 12.0),
                pos2(body.right() - 12.0, body.bottom() - 21.0),
            );
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(pane)
                    .layout(Layout::top_down(egui::Align::Min)),
            );
            egui::ScrollArea::vertical()
                .id_salt(("options-page", draft.page))
                .auto_shrink([false, false])
                .show(&mut child, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.spacing_mut().interact_size.y = FIELD_H;
                    page(ui, ctx, &mut draft, app.engine.config_dir());
                });
            if draft.page == 4 {
                child.painter().text(
                    pos2(pane.left(), pane.bottom() - 2.0),
                    Align2::LEFT_BOTTOM,
                    "Open NetWarden in lang debug mode",
                    FontId::proportional(15.0),
                    theme::DIM,
                );
            }

            ui.painter().rect_filled(footer, 0.0, theme::PANEL2);
            let mut bar = ui.new_child(
                UiBuilder::new()
                    .max_rect(footer.shrink2(vec2(15.0, 12.5)))
                    .layout(Layout::left_to_right(egui::Align::Center)),
            );
            bar.spacing_mut().item_spacing.x = 14.0;
            let dirty = draft.dirty();
            let button = |text: &str| {
                egui::Button::new(text)
                    .min_size(vec2(82.0, 33.0))
                    .fill(Color32::from_gray(0x3c))
            };
            if bar.add_enabled(dirty, button("Save")).clicked() {
                apply = true;
                close = true;
            }
            if bar.add_enabled(dirty, button("Apply")).clicked() {
                apply = true;
            }
            if bar.add(button("Cancel")).clicked() {
                cancel = true;
            }
            if let Some(error) = &draft.error {
                bar.label(RichText::new(error).color(theme::DENY));
            }
        });
    if cancel || modal.should_close() {
        return;
    }
    if apply {
        if let Err(error) = draft.ui.try_save(app.engine.config_dir()) {
            draft.error = Some(format!("Could not save settings: {error}"));
        } else {
            draft.error = None;
            draft.saved = (draft.ui.clone(), draft.blocker, draft.limiter, draft.priorities);
            app.zoom = draft.ui.zoom;
            app.bits = draft.ui.bits;
            app.with_chart = draft.ui.with_chart;
            app.cols = draft.ui.cols;
            app.auto_refresh = draft.ui.auto_refresh;
            app.chart_buckets = draft.ui.chart_buckets;
            app.chart_stream = draft.ui.chart_stream;
            app.chart_shared_axis = draft.ui.chart_shared_axis;
            if (app.engine.rules.blocker_on, app.engine.rules.limiter_on, app.engine.rules.priorities_on)
                != (draft.blocker, draft.limiter, draft.priorities)
            {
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
