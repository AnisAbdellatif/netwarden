//! Activity view: the computer at the top, every app using the network under it, with
//! download/upload rates and a rule-status strip; connections under each app.

use super::settings::Col;
use super::kit::{self, rt, Dir as KDir, Kind, Size, Tone};
use super::theme::{self, icon};
use super::{next_priority, priority_tip, rate_or_zero, Action, NetWardenApp, SortCol, Visibility};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, FontId, Layout, Rangef, Rect, Sense, Stroke,
};
use egui_extras::{Column, TableBuilder};
use netcore::{units, AppKey, ConnInfo, Dir, FwAction, Priority, RuleKind};

const ROW_H: f32 = theme::ROW_H;
const CONN_H: f32 = 26.0;

struct Row {
    key: AppKey,
    name: String,
    path: String,
    online: bool,
    rate_in: f64,
    rate_out: f64,
    total_in: u64,
    total_out: u64,
    limit_in: Option<(u32, bool)>,
    limit_out: Option<(u32, bool)>,
    fw_in: Option<(FwAction, bool)>,
    fw_out: Option<(FwAction, bool)>,
    priority: Option<Priority>,
    has_rules: bool,
    conns: Vec<ConnInfo>,
}

impl Row {
    fn enabled_rule_count(&self) -> usize {
        [self.limit_in, self.limit_out]
            .into_iter()
            .flatten()
            .filter(|&(_, enabled)| enabled)
            .count()
            + [self.fw_in, self.fw_out]
                .into_iter()
                .flatten()
                .filter(|&(_, enabled)| enabled)
                .count()
    }
}

/// Sort key: enabled limits by value, unset or disabled ones last.
fn limit_key(l: Option<(u32, bool)>) -> u32 {
    l.filter(|l| l.1).map_or(u32::MAX, |l| l.0)
}

/// Sort key: not set, then allowed, then blocked.
fn fw_key(f: Option<(FwAction, bool)>) -> u8 {
    match f.filter(|f| f.1).map(|f| f.0) {
        None => 0,
        Some(FwAction::Allow) => 1,
        Some(FwAction::Deny) => 2,
    }
}

fn rows(app: &NetWardenApp) -> Vec<Row> {
    let e = &app.engine;
    let filter = app.filter.to_lowercase();
    let lim = |k: &str, d: Dir| {
        e.rules.limit_rule(k, d).and_then(|r| match r.kind {
            RuleKind::Limit { bytes_per_sec } => Some((bytes_per_sec, r.enabled)),
            _ => None,
        })
    };
    let fw = |k: &str, d: Dir| {
        e.rules.fw_rule(k, d).and_then(|r| match r.kind {
            RuleKind::Firewall { action } => Some((action, r.enabled)),
            _ => None,
        })
    };
    let mut v: Vec<Row> = e
        .apps
        .values()
        .filter(|a| match app.visibility {
            Visibility::All => {
                a.is_active()
                    || a.total_in + a.total_out > 0
                    || e.rules.rules.iter().any(|r| r.key() == a.key)
            }
            Visibility::Online => a.is_active(),
            Visibility::Offline => !a.is_active(),
        })
        .filter(|a| {
            filter.is_empty()
                || a.name.to_lowercase().contains(&filter)
                || a.path.to_lowercase().contains(&filter)
        })
        .map(|a| Row {
            key: a.key.clone(),
            name: a.name.clone(),
            path: a.path.clone(),
            online: a.is_active(),
            rate_in: a.rate_in,
            rate_out: a.rate_out,
            total_in: a.total_in,
            total_out: a.total_out,
            limit_in: lim(&a.key, Dir::In),
            limit_out: lim(&a.key, Dir::Out),
            fw_in: fw(&a.key, Dir::In),
            fw_out: fw(&a.key, Dir::Out),
            priority: e.rules.effective_priority(&a.key),
            has_rules: e.rules.rules.iter().any(|r| r.key() == a.key),
            conns: a.connections.clone(),
        })
        .collect();
    v.sort_by(|a, b| {
        let o = match app.sort {
            SortCol::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortCol::Status => a
                .online
                .cmp(&b.online)
                .then_with(|| (a.rate_in + a.rate_out).total_cmp(&(b.rate_in + b.rate_out))),
            SortCol::RuleStatus => a.enabled_rule_count().cmp(&b.enabled_rule_count()),
            SortCol::RateIn => a.rate_in.total_cmp(&b.rate_in),
            SortCol::RateOut => a.rate_out.total_cmp(&b.rate_out),
            SortCol::TotalIn => a.total_in.cmp(&b.total_in),
            SortCol::TotalOut => a.total_out.cmp(&b.total_out),
            SortCol::Conns => a.conns.len().cmp(&b.conns.len()),
            SortCol::LimitIn => limit_key(a.limit_in).cmp(&limit_key(b.limit_in)),
            SortCol::LimitOut => limit_key(a.limit_out).cmp(&limit_key(b.limit_out)),
            SortCol::Priority => a.priority.map(|p| p as u8).cmp(&b.priority.map(|p| p as u8)),
            SortCol::FwIn => fw_key(a.fw_in).cmp(&fw_key(b.fw_in)),
            SortCol::FwOut => fw_key(a.fw_out).cmp(&fw_key(b.fw_out)),
            SortCol::Path => a.path.to_lowercase().cmp(&b.path.to_lowercase()),
        };
        let o = if app.sort_desc { o.reverse() } else { o };
        o.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    v
}

pub fn show(
    app: &mut NetWardenApp,
    ui: &mut egui::Ui,
    actions: &mut Vec<Action>,
    ctx: &egui::Context,
) {
    table(app, ui, actions, ctx);
}


/// Page-header controls for Activity (visibility filter, reset totals, settings); called by the shell.
/// Compact, left-to-right: the shell decides where it goes.
pub fn header_controls(app: &mut NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let mut v = app.visibility;
        let items = [
            (Visibility::All, "All"),
            (Visibility::Online, "Online"),
            (Visibility::Offline, "Offline"),
        ];
        if kit::segmented(ui, &mut v, &items).changed() {
            app.visibility = v;
        }
        if kit::icon_button(ui, icon::ARROW_COUNTER_CLOCKWISE)
            .on_hover_text("Reset all totals")
            .clicked()
        {
            actions.push(Action::ResetTotals(None));
        }
        if kit::icon_button(ui, icon::GEAR_SIX)
            .on_hover_text("Activity settings")
            .clicked()
        {
            let mut dialog = super::settings_dialog::SettingsDialog::new(app);
            dialog.page = super::settings_dialog::ACTIVITY_PAGE;
            app.settings_dialog = Some(dialog);
        }
    });
}

/// Right-click menu on a column header: every column as a checkbox row (same flags as Settings).
fn column_menu(ui: &mut egui::Ui, mut cols: super::settings::Columns, actions: &mut Vec<Action>) {
    ui.set_min_width(170.0);
    for c in Col::ALL {
        if let Some(on) = cols.flag_mut(c).map(|f| *f) {
            if kit::menu_item_checked(ui, None, c.header().0, on).clicked() {
                actions.push(Action::ToggleCol(c));
            }
        }
    }
}

/// Paints the cell's row background (hover / selected); returns whether the row is hovered.
fn bg(ui: &egui::Ui, xr: Rangef, selected: bool, first: bool) -> bool {
    kit::table_row_bg(ui, xr, selected, first)
}

/// 8 px slot with a SUCCESS dot for apps online now; nothing when offline.
fn status_dot(ui: &mut egui::Ui, on: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
    if on {
        ui.painter().circle_filled(rect.center(), 3.5, theme::IN);
    }
}

/// Expand chevron slot (16 px); clickable when `enabled`, empty slot otherwise. True when clicked.
fn chevron(ui: &mut egui::Ui, open: bool, enabled: bool) -> bool {
    let (rect, resp) =
        ui.allocate_exact_size(vec2(16.0, 16.0), if enabled { Sense::click() } else { Sense::hover() });
    if enabled {
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let color = if resp.hovered() { theme::TEXT_2 } else { theme::TEXT_3 };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            if open { icon::CARET_DOWN } else { icon::CARET_RIGHT },
            theme::icon_font(12.0),
            color,
        );
        return resp.clicked();
    }
    false
}

/// A rate cell, or a dash when nothing is measured.
fn rate(ui: &mut egui::Ui, v: f64, max: f64, dir: KDir, bits: bool, measured: bool) {
    if measured {
        kit::rate_cell(ui, v, max, dir, &rate_or_zero(v, bits), true);
    } else {
        kit::mono_cell(ui, "", true);
    }
}

fn table(
    app: &mut NetWardenApp,
    ui: &mut egui::Ui,
    actions: &mut Vec<Action>,
    ctx: &egui::Context,
) {
    let rows = rows(app);
    if rows.is_empty() && !app.filter.is_empty() {
        kit::empty_state(ui, icon::MAGNIFYING_GLASS, "No results", "No application matches your search.", None);
        return;
    }
    let bits = app.bits;
    let cols = app.cols;
    let root_selected = app.selected.is_none();
    let selected = app.selected.clone();
    let expanded = app.expanded.clone();
    let monitor_on = app.engine.status().monitor.is_ok();
    let (tin, tout) = app.engine.total_rate;
    let internet = app.engine.internet_rate;
    let local = app.engine.local_rate;
    let host = app.host.clone();
    let any_online = rows.iter().any(|r| r.online);
    let max_in = rows.iter().map(|r| r.rate_in).fold(tin, f64::max);
    let max_out = rows.iter().map(|r| r.rate_out).fold(tout, f64::max);

    // Icons for the visible rows, a few per frame.
    let mut budget = super::ICONS_PER_FRAME;
    let icons: Vec<Option<egui::TextureHandle>> = rows
        .iter()
        .map(|r| app.icon(ctx, &r.key, &mut budget))
        .collect();
    if budget == 0 {
        ctx.request_repaint();
    }

    kit::table_style(ui);
    let vis = cols.visible();
    // The remainder column must not see the scroll area's unbounded width.
    let viewport = ui.available_width();
    let mut dragged: Option<Col> = None;
    let mut dragging: Option<Col> = None;
    let mut header_rects: Vec<(Col, Rect)> = Vec::new();
    let right_aligned = |c: Col| {
        matches!(c, Col::RateIn | Col::RateOut | Col::TotalIn | Col::TotalOut | Col::Conns)
    };
    egui::ScrollArea::horizontal()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.set_max_width(viewport);
            let xr = ui.clip_rect().x_range();
            let mut tb = TableBuilder::new(ui)
                .striped(false)
                .resizable(true)
                .sense(Sense::click_and_drag())
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::remainder().at_least(180.0).clip(true));
            for c in &vis {
                tb = tb.column(match c {
                    // Fixed, content-fitting widths; the Name column takes the rest.
                    Col::RateIn | Col::RateOut => Column::initial(104.0).at_least(96.0),
                    Col::RuleStatus => Column::exact(180.0),
                    Col::TotalIn | Col::TotalOut => Column::initial(88.0).at_least(72.0),
                    Col::Conns => Column::initial(60.0).at_least(48.0),
                    Col::LimitIn | Col::LimitOut => Column::initial(104.0).at_least(100.0),
                    Col::Priority => Column::initial(88.0).at_least(80.0),
                    Col::FwIn | Col::FwOut => Column::initial(84.0).at_least(72.0),
                    Col::Path => Column::initial(280.0).at_least(120.0).clip(true),
                });
            }
            tb.min_scrolled_height(0.0)
                .header(theme::HEADER_H, |mut h| {
                    let (_, resp) = h.col(|ui| {
                        kit::table_header_label(
                            ui,
                            "Name",
                            (app.sort == SortCol::Name).then_some(!app.sort_desc),
                            Align::Min,
                        )
                    });
                    let resp = resp.on_hover_text("Click to sort; click again to reverse");
                    resp.context_menu(|ui| column_menu(ui, cols, actions));
                    if resp.clicked() {
                        actions.push(Action::Sort(SortCol::Name));
                    }
                    for &c in &vis {
                        let (title, sort) = c.header();
                        let direction = (app.sort == sort).then_some(!app.sort_desc);
                        let align = if right_aligned(c) { Align::Max } else { Align::Min };
                        let (rect, resp) =
                            h.col(|ui| kit::table_header_label(ui, title, direction, align));
                        header_rects.push((c, rect));
                        let tip = if c == Col::RuleStatus {
                            "Sort by number of enabled rule indicators"
                        } else {
                            "Click to sort, click again to reverse; drag to reorder"
                        };
                        let resp = resp.on_hover_text(tip);
                        resp.context_menu(|ui| column_menu(ui, cols, actions));
                        if resp.dragged() {
                            dragging = Some(c);
                            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                            if let Some(pos) = ctx.pointer_interact_pos() {
                                // The dragged header follows the pointer.
                                let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("column-drag")));
                                let ghost = Rect::from_center_size(pos2(pos.x, rect.center().y), rect.size());
                                painter.rect_filled(ghost, theme::R_SM, theme::BG_ELEVATED);
                                painter.rect_stroke(ghost, theme::R_SM, Stroke::new(1.5_f32, theme::ACCENT), egui::StrokeKind::Inside);
                                painter.text(ghost.center(), Align2::CENTER_CENTER, title.to_uppercase(), FontId::proportional(11.0), theme::TEXT);
                            }
                        }
                        if resp.drag_stopped() {
                            dragged = Some(c);
                        } else if resp.clicked() {
                            actions.push(Action::Sort(sort));
                        }
                    }
                })
                .body(|mut body| {
                    if let (Some(from), Some(pos)) = (dragging, ctx.pointer_interact_pos()) {
                        // Mark the column the drop would swap into.
                        if let Some((_, r)) = header_rects.iter().find(|(c, r)| *c != from && r.x_range().contains(pos.x)) {
                            ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("column-drop")))
                                .rect_stroke(r.shrink(1.0), theme::R_SM, Stroke::new(2.0_f32, theme::ACCENT), egui::StrokeKind::Inside);
                        }
                    }
                    if let (Some(from), Some(pos)) = (dragged, ctx.pointer_interact_pos()) {
                        if let Some((to, _)) = header_rects
                            .iter()
                            .find(|(_, r)| r.x_range().contains(pos.x))
                        {
                            if *to != from {
                                actions.push(Action::MoveCol(from, *to));
                            }
                        }
                    }
                    // The computer.
                    body.row(ROW_H, |mut row| {
                        row.col(|ui| {
                            bg(ui, xr, root_selected, true);
                            kit::table_cell(ui, |ui| {
                                status_dot(ui, any_online);
                                chevron(ui, true, false);
                                ui.label(theme::icon_text(icon::DESKTOP, 16.0).color(theme::TEXT_2));
                                ui.add(egui::Label::new(egui::RichText::new(&host).color(theme::TEXT)).truncate());
                            });
                        });
                        for c in &vis {
                            row.col(|ui| {
                                bg(ui, xr, root_selected, false);
                                kit::table_cell(ui, |ui| match c {
                                    Col::RateIn => rate(ui, tin, max_in, KDir::In, bits, monitor_on),
                                    Col::RateOut => rate(ui, tout, max_out, KDir::Out, bits, monitor_on),
                                    _ => {}
                                });
                            });
                        }
                        if row.response().clicked() {
                            actions.push(Action::Select(None));
                        }
                    });

                    // The original's predefined nodes under the computer: Filters, Tags, and the
                    // Internet / LocalNetwork zones with their own rates.
                    let zone_rows: [(theme::Mark, &str, bool, Option<(f64, f64)>); 4] = [
                        (theme::Mark::Funnel, "Filters", false, None),
                        (theme::Mark::Tags, "Tags", true, None),
                        (theme::Mark::Funnel, "Internet", false, Some(internet)),
                        (theme::Mark::Funnel, "LocalNetwork", false, Some(local)),
                    ];
                    for (mark, name, arrow, rates) in zone_rows {
                        body.row(ROW_H, |mut row| {
                            row.col(|ui| {
                                bg(ui, xr, false, true);
                                kit::table_cell(ui, |ui| {
                                    ui.add_space(8.0 + kit::ROW_INDENT);
                                    if arrow {
                                        ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover())
                                            .1
                                            .on_hover_text("Tags aren't available in this version");
                                    } else {
                                        chevron(ui, false, false);
                                    }
                                    theme::mark(ui, mark, theme::TEXT_3, 16.0);
                                    ui.label(egui::RichText::new(name).color(theme::TEXT_2));
                                });
                            });
                            for c in &vis {
                                row.col(|ui| {
                                    bg(ui, xr, false, false);
                                    kit::table_cell(ui, |ui| match (rates, c) {
                                        (Some((i, _)), Col::RateIn) => rate(ui, i, max_in, KDir::In, bits, monitor_on),
                                        (Some((_, o)), Col::RateOut) => rate(ui, o, max_out, KDir::Out, bits, monitor_on),
                                        _ => {}
                                    });
                                });
                            }
                            if name == "Filters" {
                                let resp = row.response().on_hover_text("Manage filters");
                                resp.context_menu(|ui| {
                                    if kit::menu_item(ui, Some(icon::FUNNEL), "Manage filters…", None).clicked() {
                                        actions.push(Action::OpenFilters);
                                        ui.close();
                                    }
                                });
                                if resp.clicked() {
                                    actions.push(Action::OpenFilters);
                                }
                            }
                        });
                    }

                    for (r, tex) in rows.iter().zip(icons) {
                        let is_open = expanded.contains(&r.key);
                        let is_sel = selected.as_deref() == Some(r.key.as_str());
                        body.row(ROW_H, |mut row| {
                            row.col(|ui| {
                                bg(ui, xr, is_sel, true);
                                kit::table_cell(ui, |ui| {
                                    status_dot(ui, r.online);
                                    if chevron(ui, is_open, !r.conns.is_empty()) {
                                        actions.push(Action::ToggleExpand(r.key.clone()));
                                    }
                                    kit::app_avatar(ui, tex.as_ref(), &r.name, 22.0);
                                    let color = if r.online || is_sel { theme::TEXT } else { theme::TEXT_2 };
                                    ui.add(egui::Label::new(egui::RichText::new(&r.name).color(color)).truncate())
                                        .on_hover_text(&r.path);
                                });
                            });
                            for c in &vis {
                                row.col(|ui| {
                                    let hovered = bg(ui, xr, is_sel, false);
                                    kit::table_cell(ui, |ui| match c {
                                        Col::RateIn => rate(ui, r.rate_in, max_in, KDir::In, bits, monitor_on),
                                        Col::RateOut => rate(ui, r.rate_out, max_out, KDir::Out, bits, monitor_on),
                                        Col::RuleStatus => status_chips(ui, r, bits, hovered, &super::priority_tip(app, &r.key), actions),
                                        Col::TotalIn => {
                                            kit::num_cell(ui, r.total_in, &units::format_bytes(r.total_in as f64, bits), true);
                                        }
                                        Col::TotalOut => {
                                            kit::num_cell(ui, r.total_out, &units::format_bytes(r.total_out as f64, bits), true);
                                        }
                                        Col::LimitIn => limit_cell(ui, r.limit_in, Dir::In, &r.key, bits, hovered, actions),
                                        Col::LimitOut => limit_cell(ui, r.limit_out, Dir::Out, &r.key, bits, hovered, actions),
                                        Col::Priority => priority_cell(ui, r.priority, &priority_tip(app, &r.key), &r.key, hovered, actions),
                                        Col::FwIn => fw_cell(ui, r.fw_in, Dir::In, &r.key, actions),
                                        Col::FwOut => fw_cell(ui, r.fw_out, Dir::Out, &r.key, actions),
                                        Col::Conns => {
                                            kit::num_cell(ui, r.conns.len() as u64, &r.conns.len().to_string(), true);
                                        }
                                        Col::Path => {
                                            ui.add(egui::Label::new(rt::small(&r.path).color(theme::TEXT_3)).truncate().selectable(false))
                                                .on_hover_text(format!(
                                                    "{}\nReceived {} · Sent {}",
                                                    r.path,
                                                    units::format_bytes(r.total_in as f64, bits),
                                                    units::format_bytes(r.total_out as f64, bits)
                                                ));
                                        }
                                    });
                                });
                            }
                            let resp = row.response();
                            if resp.clicked() {
                                actions.push(Action::Select(Some(r.key.clone())));
                            }
                            if resp.double_clicked() {
                                actions.push(Action::ToggleExpand(r.key.clone()));
                            }
                            resp.context_menu(|ui| {
                                ui.set_min_width(190.0);
                                if kit::menu_item(ui, Some(icon::CHART_LINE), "Traffic stats…", None).clicked() {
                                    actions.push(Action::TrafficStats(Some(r.key.clone())));
                                    ui.close();
                                }
                                if kit::menu_item(ui, Some(icon::PLUS), "Add rule…", None).clicked() {
                                    actions.push(Action::NewRuleFor(r.key.clone()));
                                    ui.close();
                                }
                                let quota = app.views.quotas().contains_key(&r.key);
                                let label = if quota { "Edit quota…" } else { "Set quota…" };
                                if kit::menu_item(ui, Some(icon::CHART_PIE_SLICE), label, None).clicked() {
                                    actions.push(Action::EditQuota(r.key.clone()));
                                    ui.close();
                                }
                                if kit::menu_item(ui, Some(icon::ARROW_COUNTER_CLOCKWISE), "Reset totals", None).clicked() {
                                    actions.push(Action::ResetTotals(Some(r.key.clone())));
                                    ui.close();
                                }
                                if r.has_rules && kit::menu_item(ui, Some(icon::TRASH), "Delete rules", None).clicked() {
                                    actions.push(Action::DeleteRules(r.key.clone()));
                                    ui.close();
                                }
                            });
                        });
                        if is_open {
                            for c in &r.conns {
                                body.row(CONN_H, |mut row| {
                                    row.col(|ui| {
                                        kit::table_cell(ui, |ui| {
                                            ui.add_space(kit::ROW_INDENT * 2.0 + 14.0);
                                            let remote = c
                                                .remote
                                                .map(|r| r.to_string())
                                                .unwrap_or_else(|| "listening".into());
                                            let closed = c.state == netcore::engine::CLOSED;
                                            let t = format!("{} :{} → {}", c.proto.label(), c.local.port(), remote);
                                            ui.label(rt::num(t).color(if closed { theme::TEXT_3 } else { theme::TEXT_2 }));
                                        });
                                    });
                                    if !vis.is_empty() {
                                        row.col(|ui| {
                                            kit::table_cell(ui, |ui| {
                                                ui.label(rt::small(&c.state).color(theme::TEXT_3));
                                            });
                                        });
                                    }
                                });
                            }
                        }
                    }
                });
        });
}

/// Rule Status: five fixed slots (priority, limit in/out, blocker in/out). Set rules are icon chips;
/// unset slots appear as faint placeholders while the row is hovered so every rule stays reachable.
fn status_chips(
    ui: &mut egui::Ui,
    r: &Row,
    bits: bool,
    hovered: bool,
    priority_tip: &str,
    actions: &mut Vec<Action>,
) {
    let key = &r.key;
    ui.spacing_mut().item_spacing.x = 6.0;
    // Priority
    let slot = |ui: &mut egui::Ui, set: bool, w: f32, add: &mut dyn FnMut(&mut egui::Ui) -> egui::Response| {
        if set || hovered {
            Some(add(ui))
        } else {
            ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
            None
        }
    };
    let resp = slot(ui, r.priority.is_some(), 20.0, &mut |ui| {
        let tone = if r.priority == Some(Priority::Critical) { Tone::Danger } else { Tone::Warning };
        kit::icon_chip(ui, icon::ARROWS_DOWN_UP, tone, None, r.priority.is_none())
    });
    if let Some(resp) = resp {
        if resp.on_hover_text(priority_tip).clicked() {
            actions.push(Action::SetPriority(key.clone(), next_priority(r.priority)));
        }
    }
    // Limits
    for (lim, dir, down) in [(r.limit_in, Dir::In, true), (r.limit_out, Dir::Out, false)] {
        let on = lim.is_some_and(|l| l.1);
        let resp = slot(ui, on, 30.0, &mut |ui| kit::icon_chip(ui, icon::GAUGE, Tone::Accent, Some(down), !on));
        if let Some(resp) = resp {
            let tip = match lim {
                Some((v, en)) => format!(
                    "{} limit {} {}",
                    if down { "Download" } else { "Upload" },
                    units::format_rate(v as f64, bits),
                    if en { "(on)" } else { "(off)" }
                ),
                None => format!("Set a {} limit", if down { "download" } else { "upload" }),
            };
            if resp.on_hover_text(tip).clicked() {
                actions.push(Action::EditLimit(key.clone(), dir));
            }
        }
    }
    // Blocker
    for (fw, dir, down) in [(r.fw_in, Dir::In, true), (r.fw_out, Dir::Out, false)] {
        let state = fw.filter(|f| f.1).map(|f| f.0);
        let resp = slot(ui, state.is_some(), 30.0, &mut |ui| match state {
            Some(FwAction::Deny) => kit::icon_chip(ui, icon::PROHIBIT, Tone::Danger, Some(down), false),
            Some(FwAction::Allow) => kit::icon_chip(ui, icon::CHECK, Tone::Success, Some(down), false),
            None => kit::icon_chip(ui, icon::PROHIBIT, Tone::Danger, Some(down), true),
        });
        if let Some(resp) = resp {
            if resp.on_hover_text(fw_tip(state, dir)).clicked() {
                actions.push(Action::SetFw(key.clone(), dir, next_fw(state)));
            }
        }
    }
}

/// Click order of the blocker cells: not set → deny → allow → not set.
fn next_fw(state: Option<FwAction>) -> Option<FwAction> {
    match state {
        None => Some(FwAction::Deny),
        Some(FwAction::Deny) => Some(FwAction::Allow),
        Some(FwAction::Allow) => None,
    }
}

fn fw_tip(state: Option<FwAction>, dir: Dir) -> String {
    format!(
        "{}: {} — click to change",
        dir.connection_label(),
        match state {
            Some(FwAction::Deny) => "blocked",
            Some(FwAction::Allow) => "allowed",
            None => "not set",
        }
    )
}

/// DL/UL Limit: unset = dash (ghost "Set" on row hover); set = enable checkbox + value (click edits).
fn limit_cell(
    ui: &mut egui::Ui,
    lim: Option<(u32, bool)>,
    dir: Dir,
    key: &str,
    bits: bool,
    hovered: bool,
    actions: &mut Vec<Action>,
) {
    match lim {
        None if hovered => {
            if ui
                .add(kit::Button::new("Set", Kind::Ghost).size(Size::Sm))
                .on_hover_text("Set a limit")
                .clicked()
            {
                actions.push(Action::EditLimit(key.to_string(), dir));
            }
        }
        None => {
            kit::mono_cell(ui, "", false);
        }
        Some((v, on)) => {
            let mut en = on;
            if kit::checkbox(ui, &mut en, "")
                .on_hover_text(if on { "Limit on: click to turn off" } else { "Limit off: click to turn on" })
                .changed()
            {
                actions.push(Action::ToggleLimit(key.to_string(), dir, en));
            }
            let color = if on { theme::TEXT } else { theme::TEXT_3 };
            let resp = ui
                .add(
                    egui::Label::new(rt::num(units::format_rate(v as f64, bits)).color(color))
                        .selectable(false)
                        .sense(Sense::click()),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Click to edit the limit");
            if resp.clicked() {
                actions.push(Action::EditLimit(key.to_string(), dir));
            }
        }
    }
}

/// Priority column: chip with the level; unset = dash (ghost "Set" chip on row hover). Click cycles.
fn priority_cell(
    ui: &mut egui::Ui,
    priority: Option<Priority>,
    tip: &str,
    key: &str,
    hovered: bool,
    actions: &mut Vec<Action>,
) {
    let resp = match priority {
        Some(p) => {
            let tone = match p {
                Priority::Critical => Tone::Danger,
                Priority::High => Tone::Warning,
                _ => Tone::Neutral,
            };
            Some(kit::chip_button(ui, Some(icon::ARROWS_DOWN_UP), p.label(), tone))
        }
        None if hovered => Some(kit::chip_button(ui, Some(icon::PLUS), "Set", Tone::Neutral)),
        None => {
            kit::mono_cell(ui, "", false);
            None
        }
    };
    if let Some(resp) = resp {
        if resp.on_hover_text(tip).clicked() {
            actions.push(Action::SetPriority(key.to_string(), next_priority(priority)));
        }
    }
}

/// An In/Out Blocker cell: a Danger "Deny" or Success "Allow" chip, a dash when not set. Click cycles.
fn fw_cell(ui: &mut egui::Ui, fw: Option<(FwAction, bool)>, dir: Dir, key: &str, actions: &mut Vec<Action>) {
    let state = fw.filter(|f| f.1).map(|f| f.0);
    let resp = match state {
        Some(FwAction::Deny) => kit::chip_button(ui, None, "Deny", Tone::Danger),
        Some(FwAction::Allow) => kit::chip_button(ui, None, "Allow", Tone::Success),
        None => ui.add(
            egui::Label::new(rt::num("—").color(theme::TEXT_3))
                .selectable(false)
                .sense(Sense::click()),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand),
    };
    if resp.on_hover_text(fw_tip(state, dir)).clicked() {
        actions.push(Action::SetFw(key.to_string(), dir, next_fw(state)));
    }
}
