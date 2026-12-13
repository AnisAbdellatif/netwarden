//! Activity view: the computer at the top, every app using the network under it, with
//! download/upload rates and a rule-status strip; connections under each app.

use super::settings::Col;
use super::{rate_or_zero, theme, Action, NetWardenApp, SortCol, Visibility};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, FontId, Layout, Rect, RichText, Sense, Stroke,
};
use egui_extras::{Column, TableBuilder};
use netcore::{units, AppKey, ConnInfo, Dir, FwAction, Priority, RuleKind};

const ROW_H: f32 = 30.0;
const INDENT: f32 = 22.0;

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
pub fn header_controls(app: &mut NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        // Keep the original filter strip height after removing the Rate and sort controls.
        ui.set_min_height(28.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        for (v, l) in [
            (Visibility::All, "All"),
            (Visibility::Online, "Online"),
            (Visibility::Offline, "Offline"),
        ] {
            let sel = app.visibility == v;
            let text = RichText::new(l).color(if sel { Color32::WHITE } else { theme::TEXT });
            let b = egui::Button::new(text)
                .fill(if sel {
                    theme::SELECT
                } else {
                    Color32::TRANSPARENT
                })
                .stroke(Stroke::NONE);
            if ui.add(b).clicked() {
                app.visibility = v;
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.add_space(6.0);
            let icon = |ui: &mut egui::Ui, g: &str, tip: &str| {
                ui.add(egui::Label::new(RichText::new(g).size(19.0)).sense(Sense::click()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(tip)
                    .clicked()
            };
            if icon(ui, "⚙", "Activity settings") {
                let mut dialog = super::settings_dialog::SettingsDialog::new(app);
                dialog.page = 6; // Client > Activity
                app.settings_dialog = Some(dialog);
            }
            if icon(ui, "↩", "Reset all totals") {
                actions.push(Action::ResetTotals(None));
            }
        });
    });
}

fn header(ui: &mut egui::Ui, title: &str, descending: Option<bool>) {
    ui.vertical_centered(|ui| {
        ui.add_space(12.0);
        let label = ui.add(egui::Label::new(RichText::new(title).size(14.5)).selectable(false));
        if let Some(descending) = descending {
            let x = (label.rect.right() + 7.0).min(ui.max_rect().right() - 4.0);
            let y = label.rect.center().y;
            let dy = if descending { 2.0 } else { -2.0 };
            ui.painter().add(egui::Shape::line(
                vec![
                    pos2(x - 3.0, y - dy),
                    pos2(x, y + dy),
                    pos2(x + 3.0, y - dy),
                ],
                Stroke::new(1.25_f32, theme::TEXT),
            ));
        }
    });
}

fn table(
    app: &mut NetWardenApp,
    ui: &mut egui::Ui,
    actions: &mut Vec<Action>,
    ctx: &egui::Context,
) {
    let rows = rows(app);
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

    // Icons for the visible rows, a few per frame.
    let mut budget = super::ICONS_PER_FRAME;
    let icons: Vec<Option<egui::TextureHandle>> = rows
        .iter()
        .map(|r| app.icon(ctx, &r.key, &mut budget))
        .collect();
    if budget == 0 {
        ctx.request_repaint();
    }

    // Rows sit right under each other (30 px apart, as in the original).
    ui.spacing_mut().item_spacing.y = 0.0;
    let vis = cols.visible();
    // Every row has the name, the visible columns, and a blank remainder.
    let ncols = vis.len() + 2;
    let value = |v: f64| rate_or_zero(v, bits);
    // The remainder column must not see the scroll area's unbounded width.
    let viewport = ui.available_width();
    let mut dragged: Option<Col> = None;
    let mut dragging: Option<Col> = None;
    let mut header_rects: Vec<(Col, Rect)> = Vec::new();
    egui::ScrollArea::horizontal()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.set_max_width(viewport);
            // Column widths of the original: Name 362, DL 106, UL 106, Rule Status 168, then blank.
            let mut tb = TableBuilder::new(ui)
                .striped(false)
                .resizable(true)
                .sense(Sense::click_and_drag())
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::initial(362.0).at_least(160.0).clip(true));
            for c in &vis {
                tb = tb.column(match c {
                    Col::RateIn | Col::RateOut => Column::initial(106.0).at_least(80.0),
                    Col::RuleStatus => Column::exact(176.0),
                    Col::TotalIn | Col::TotalOut => Column::initial(86.0).at_least(60.0),
                    Col::Conns => Column::initial(56.0).at_least(40.0),
                    Col::LimitIn | Col::LimitOut => Column::initial(96.0).at_least(60.0),
                    Col::Priority => Column::initial(80.0).at_least(60.0),
                    Col::FwIn | Col::FwOut => Column::initial(90.0).at_least(60.0),
                });
            }
            tb.column(Column::remainder().at_least(0.0))
                .min_scrolled_height(0.0)
                .header(44.0, |mut h| {
                    let (_, resp) = h.col(|ui| {
                        header(
                            ui,
                            "Name",
                            (app.sort == SortCol::Name).then_some(app.sort_desc),
                        )
                    });
                    if resp
                        .on_hover_text("Click to sort; click again to reverse")
                        .clicked()
                    {
                        actions.push(Action::Sort(SortCol::Name));
                    }
                    for &c in &vis {
                        let (title, sort) = c.header();
                        let direction = (app.sort == sort).then_some(app.sort_desc);
                        let (rect, resp) = h.col(|ui| header(ui, title, direction));
                        header_rects.push((c, rect));
                        let tip = if c == Col::RuleStatus {
                            "Sort by number of enabled rule indicators"
                        } else {
                            "Click to sort, click again to reverse; drag to reorder"
                        };
                        let resp = resp.on_hover_text(tip);
                        if resp.dragged() {
                            dragging = Some(c);
                            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                            if let Some(pos) = ctx.pointer_interact_pos() {
                                // The dragged header follows the pointer.
                                let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("column-drag")));
                                let ghost = Rect::from_center_size(pos2(pos.x, rect.center().y), rect.size());
                                painter.rect_filled(ghost, 4.0, theme::CELL);
                                painter.rect_stroke(ghost, 4.0, Stroke::new(1.5_f32, theme::ACCENT), egui::StrokeKind::Inside);
                                painter.text(ghost.center(), Align2::CENTER_CENTER, title, FontId::proportional(14.5), theme::TEXT);
                            }
                        }
                        if resp.drag_stopped() {
                            dragged = Some(c);
                        } else if resp.clicked() {
                            actions.push(Action::Sort(sort));
                        }
                    }
                    h.col(|_| {});
                })
                .body(|mut body| {
                    if let (Some(from), Some(pos)) = (dragging, ctx.pointer_interact_pos()) {
                // Mark the column the drop would swap into.
                if let Some((_, r)) = header_rects.iter().find(|(c, r)| *c != from && r.x_range().contains(pos.x)) {
                    ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("column-drop")))
                        .rect_stroke(r.shrink(1.0), 2.0, Stroke::new(2.0_f32, theme::ACCENT), egui::StrokeKind::Inside);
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
                        row.set_selected(root_selected);
                        row.col(|ui| {
                            dot(ui, any_online);
                            let c = if root_selected {
                                Color32::WHITE
                            } else {
                                theme::TEXT
                            };
                            theme::mark(ui, theme::Mark::Expand(true), c, 12.0);
                            ui.label(RichText::new("🖥").size(16.0).color(c));
                            ui.label(RichText::new(&host).color(c));
                        });
                        for c in &vis {
                            row.col(|ui| match c {
                                Col::RateIn => {
                                    value_cell(ui, tin, value(tin), monitor_on, root_selected)
                                }
                                Col::RateOut => {
                                    value_cell(ui, tout, value(tout), monitor_on, root_selected)
                                }
                                Col::RuleStatus => status_pill(
                                    ui, bits, None, None, None, None, None, "", false,
                                    "computer", actions,
                                ),
                                _ => {}
                            });
                        }
                        row.col(|_| {});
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
                                ui.add_space(10.0 + INDENT - 14.0 + ui.spacing().item_spacing.x);
                                if arrow {
                                    theme::mark(ui, theme::Mark::Expand(false), theme::TEXT, 12.0)
                                        .on_hover_text("Tags aren't available in this version");
                                } else {
                                    ui.add_space(12.0 + ui.spacing().item_spacing.x);
                                }
                                theme::mark(ui, mark, theme::FILTER_YELLOW, 20.0);
                                ui.label(name);
                            });
                            for c in &vis {
                                row.col(|ui| match (rates, c) {
                                    (Some((i, _)), Col::RateIn) => {
                                        value_cell(ui, i, value(i), monitor_on, false)
                                    }
                                    (Some((_, o)), Col::RateOut) => {
                                        value_cell(ui, o, value(o), monitor_on, false)
                                    }
                                    (Some(_), Col::RuleStatus) => status_pill(
                                        ui, bits, None, None, None, None, None, "", false,
                                        "computer", actions,
                                    ),
                                    _ => {}
                                });
                            }
                            row.col(|_| {});
                            if name == "Filters"
                                && row.response().on_hover_text("Open Filter List").clicked()
                            {
                                actions.push(Action::OpenFilters);
                            }
                        });
                    }

                    for (r, icon) in rows.iter().zip(icons) {
                        let is_open = expanded.contains(&r.key);
                        let is_sel = selected.as_deref() == Some(r.key.as_str());
                        let (vin, vout) = (r.rate_in, r.rate_out);
                        body.row(ROW_H, |mut row| {
                            row.set_selected(is_sel);
                            row.col(|ui| {
                                dot(ui, r.online);
                                ui.add_space(INDENT - 14.0);
                                let arrow_color = if is_sel { Color32::WHITE } else { theme::TEXT };
                                if r.conns.is_empty() {
                                    ui.add_space(12.0 + ui.spacing().item_spacing.x);
                                } else if theme::mark(
                                    ui,
                                    theme::Mark::Expand(is_open),
                                    arrow_color,
                                    12.0,
                                )
                                .clicked()
                                {
                                    actions.push(Action::ToggleExpand(r.key.clone()));
                                }
                                app_icon(ui, icon.as_ref(), &r.name);
                                let t = RichText::new(&r.name).color(if r.online || is_sel {
                                    theme::TEXT
                                } else {
                                    theme::DIM
                                });
                                ui.add(egui::Label::new(t).truncate())
                                    .on_hover_text(&r.path);
                            });
                            for c in &vis {
                                row.col(|ui| match c {
                                    Col::RateIn => {
                                        value_cell(ui, vin, value(vin), monitor_on, is_sel)
                                    }
                                    Col::RateOut => {
                                        value_cell(ui, vout, value(vout), monitor_on, is_sel)
                                    }
                                    Col::RuleStatus => {
                                        let hovered = ui.rect_contains_pointer(
                                            ui.max_rect().expand2(vec2(600.0, 0.0)),
                                        );
                                        status_pill(
                                            ui,
                                                                                        bits,
                                            r.limit_in,
                                            r.limit_out,
                                            r.fw_in,
                                            r.fw_out,
                                            r.priority,
                                            &super::priority_tip(app, &r.key),
                                            hovered,
                                            &r.key,
                                            actions,
                                        );
                                    }
                                    Col::TotalIn => {
                                        ui.label(
                                            RichText::new(bytes_or_blank(r.total_in, bits))
                                                .color(theme::DIM),
                                        );
                                    }
                                    Col::TotalOut => {
                                        ui.label(
                                            RichText::new(bytes_or_blank(r.total_out, bits))
                                                .color(theme::DIM),
                                        );
                                    }
                                    Col::LimitIn | Col::LimitOut => {
                                        let (lim, dir) = if *c == Col::LimitIn {
                                            (r.limit_in, Dir::In)
                                        } else {
                                            (r.limit_out, Dir::Out)
                                        };
                                        let on = lim.is_some_and(|l| l.1);
                                        let text = lim.map_or("None".to_string(), |(v, _)| {
                                            units::format_rate(v as f64, bits)
                                        });
                                        let color = if on { theme::TEXT } else { theme::DIM };
                                        let resp = ui
                                            .horizontal(|ui| {
                                                let (b, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                                                ui.painter().rect_stroke(
                                                    b.shrink(1.0),
                                                    2.0,
                                                    Stroke::new(1.5_f32, theme::DIM),
                                                    egui::StrokeKind::Inside,
                                                );
                                                if on {
                                                    ui.painter().rect_filled(b.shrink(4.0), 1.0, theme::ACCENT);
                                                }
                                                ui.label(RichText::new(text).color(color));
                                            })
                                            .response
                                            .interact(Sense::click())
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .on_hover_text("Click to edit the limit");
                                        if resp.clicked() {
                                            actions.push(Action::EditLimit(r.key.clone(), dir));
                                        }
                                    }
                                    Col::Priority => {
                                        let t = r.priority.map_or("None", |p| p.label());
                                        let color = if r.priority.is_some() { theme::TEXT } else { theme::DIM };
                                        let resp = ui
                                            .add(egui::Label::new(RichText::new(t).color(color)).sense(Sense::click()))
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .on_hover_text(super::priority_tip(app, &r.key));
                                        if resp.clicked() {
                                            actions.push(Action::SetPriority(r.key.clone(), super::next_priority(r.priority)));
                                        }
                                    }
                                    Col::FwIn | Col::FwOut => {
                                        let (fw, dir) = if *c == Col::FwIn {
                                            (r.fw_in, Dir::In)
                                        } else {
                                            (r.fw_out, Dir::Out)
                                        };
                                        fw_cell(ui, fw, dir, &r.key, actions);
                                    }
                                    Col::Conns => {
                                        if !r.conns.is_empty() {
                                            ui.label(
                                                RichText::new(r.conns.len().to_string())
                                                    .color(theme::DIM),
                                            );
                                        }
                                    }
                                });
                            }
                            row.col(|_| {});
                            let resp = row.response();
                            if resp.clicked() {
                                actions.push(Action::Select(Some(r.key.clone())));
                            }
                            if resp.double_clicked() {
                                actions.push(Action::ToggleExpand(r.key.clone()));
                            }
                        });
                        if is_open {
                            for c in &r.conns {
                                body.row(24.0, |mut row| {
                                    row.col(|ui| {
                                        ui.add_space(INDENT * 2.0 + 10.0);
                                        let remote = c
                                            .remote
                                            .map(|r| r.to_string())
                                            .unwrap_or_else(|| "listening".into());
                                        let closed = c.state == netcore::engine::CLOSED;
                                        let t = format!(
                                            "{} :{} → {}",
                                            c.proto.label(),
                                            c.local.port(),
                                            remote
                                        );
                                        ui.label(RichText::new(t).size(13.0).color(if closed {
                                            Color32::from_gray(100)
                                        } else {
                                            theme::DIM
                                        }));
                                    });
                                    row.col(|ui| {
                                        ui.label(
                                            RichText::new(&c.state).size(12.5).color(theme::DIM),
                                        );
                                    });
                                    for _ in 2..ncols {
                                        row.col(|_| {});
                                    }
                                });
                            }
                        }
                    }
                });
        });
}

/// Green dot at the row's left edge for apps online now.
fn dot(ui: &mut egui::Ui, on: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    if on {
        ui.painter()
            .circle_filled(rect.center(), 3.5, theme::ONLINE);
    }
}

fn app_icon(ui: &mut egui::Ui, icon: Option<&egui::TextureHandle>, name: &str) {
    let size = vec2(20.0, 20.0);
    match icon {
        Some(t) => {
            ui.add(egui::Image::new((t.id(), size)));
        }
        None => {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let c = theme::app_color(name);
            ui.painter().rect_filled(rect.shrink(1.0), 3.0, c);
            let letter = name
                .chars()
                .next()
                .map(|c| c.to_ascii_uppercase())
                .unwrap_or('?');
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                letter,
                FontId::proportional(12.0),
                Color32::WHITE,
            );
        }
    }
}

/// A rate or total: busy values sit on a darker band, idle ones are grey (as in the original).
/// Without measurements (no administrator rights) it shows a dash.
fn value_cell(ui: &mut egui::Ui, v: f64, text: String, measured: bool, selected: bool) {
    let rect = ui.max_rect();
    let busy = measured && v >= 0.5;
    if busy && !selected {
        ui.painter().rect_filled(
            Rect::from_min_max(rect.min - vec2(4.0, 2.0), rect.max + vec2(4.0, 2.0)),
            0.0,
            theme::CELL,
        );
    }
    let text = if measured { text } else { "—".into() };
    let color = if selected {
        Color32::WHITE
    } else if busy {
        theme::TEXT
    } else {
        theme::DIM
    };
    ui.label(RichText::new(text).color(color));
}

/// Seven slots, as in the original's Rule Status column:
/// priority, limit in, limit out, blocker in, blocker out, quota in, quota out.
/// Set rules show an icon; the rest are dots, and all icons appear while hovering.
#[allow(clippy::too_many_arguments)]
fn status_pill(
    ui: &mut egui::Ui,
    bits: bool,
    limit_in: Option<(u32, bool)>,
    limit_out: Option<(u32, bool)>,
    fw_in: Option<(FwAction, bool)>,
    fw_out: Option<(FwAction, bool)>,
    priority: Option<Priority>,
    priority_tip: &str,
    hovered: bool,
    key: &str,
    actions: &mut Vec<Action>,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(166.0, 24.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 12.0, theme::CELL);
    let is_app = key != "computer";
    let step = rect.width() / 7.0;
    for i in 0..7 {
        let c = pos2(rect.left() + step * (i as f32 + 0.5), rect.center().y);
        let r = Rect::from_center_size(c, vec2(18.0, 18.0));
        let id = ui.scope_id().with(("slot", key, i));
        let resp = if is_app {
            ui.interact(r, id, Sense::click())
        } else {
            ui.interact(r, id, Sense::hover())
        };
        let show_all = hovered && is_app;
        let p = ui.painter();
        match i {
            0 if is_app => {
                if priority.is_some() || show_all {
                    let fill = match priority {
                        Some(Priority::Critical) => theme::DENY,
                        Some(Priority::High) => theme::ACCENT,
                        Some(_) => Color32::from_gray(120),
                        None => Color32::from_gray(90),
                    };
                    p.rect_filled(r.shrink(1.0), 2.0, fill);
                    let letter = priority.map_or("N", |l| &l.label()[..1]);
                    p.text(
                        c,
                        Align2::CENTER_CENTER,
                        letter,
                        FontId::proportional(10.0),
                        Color32::WHITE,
                    );
                } else {
                    p.circle_filled(c, 1.6, Color32::from_gray(110));
                }
                if resp.on_hover_text(priority_tip).clicked() {
                    actions.push(Action::SetPriority(
                        key.to_string(),
                        super::next_priority(priority),
                    ));
                }
            }
            1 | 2 => {
                let (lim, dir) = if i == 1 {
                    (limit_in, Dir::In)
                } else {
                    (limit_out, Dir::Out)
                };
                let on = lim.is_some_and(|l| l.1);
                if on || show_all {
                    let fill = if on {
                        theme::ACCENT
                    } else {
                        Color32::from_gray(90)
                    };
                    p.rect_filled(r.shrink(1.0), 2.0, fill);
                    p.text(
                        c,
                        Align2::CENTER_CENTER,
                        if i == 1 { "⏷" } else { "⏶" },
                        FontId::proportional(12.0),
                        Color32::WHITE,
                    );
                } else {
                    p.circle_filled(c, 1.6, Color32::from_gray(110));
                }
                let tip = match lim {
                    Some((v, en)) => format!(
                        "{} limit {} {}",
                        if i == 1 { "Download" } else { "Upload" },
                        units::format_rate(v as f64, bits),
                        if en { "(on)" } else { "(off)" }
                    ),
                    None => format!("Set a {} limit", if i == 1 { "download" } else { "upload" }),
                };
                if resp.on_hover_text(tip).clicked() {
                    actions.push(Action::EditLimit(key.to_string(), dir));
                }
            }
            3 | 4 => {
                let (fw, dir) = if i == 3 {
                    (fw_in, Dir::In)
                } else {
                    (fw_out, Dir::Out)
                };
                let state = fw.filter(|f| f.1).map(|f| f.0);
                match state {
                    Some(FwAction::Deny) => {
                        p.circle_filled(c, 8.0, theme::DENY);
                        p.text(
                            c,
                            Align2::CENTER_CENTER,
                            "✖",
                            FontId::proportional(10.0),
                            Color32::WHITE,
                        );
                    }
                    Some(FwAction::Allow) => {
                        p.circle_filled(c, 8.0, theme::IN);
                        p.text(
                            c,
                            Align2::CENTER_CENTER,
                            "✔",
                            FontId::proportional(10.0),
                            Color32::WHITE,
                        );
                    }
                    None if show_all => {
                        p.circle_filled(c, 8.0, Color32::from_gray(90));
                        p.text(
                            c,
                            Align2::CENTER_CENTER,
                            "✔",
                            FontId::proportional(10.0),
                            Color32::WHITE,
                        );
                    }
                    None => {
                        p.circle_filled(c, 1.6, Color32::from_gray(110));
                    }
                }
                let next = match state {
                    None => Some(FwAction::Deny),
                    Some(FwAction::Deny) => Some(FwAction::Allow),
                    Some(FwAction::Allow) => None,
                };
                let tip = format!(
                    "{}: {} — click to change",
                    dir.connection_label(),
                    match state {
                        Some(FwAction::Deny) => "blocked",
                        Some(FwAction::Allow) => "allowed",
                        None => "not set",
                    }
                );
                if resp.on_hover_text(tip).clicked() {
                    actions.push(Action::SetFw(key.to_string(), dir, next));
                }
            }
            _ => {
                // Priority and quotas aren't available in this version.
                if show_all {
                    p.circle_filled(c, 8.0, Color32::from_gray(70));
                } else {
                    p.circle_filled(c, 1.6, Color32::from_gray(110));
                }
            }
        }
    }
}

fn bytes_or_blank(b: u64, bits: bool) -> String {
    if b == 0 {
        String::new()
    } else {
        units::format_bytes(b as f64, bits)
    }
}

/// An In/Out Blocker cell: a ring when not set, a red ✖ for blocked, a green ✔ for allowed.
fn fw_cell(ui: &mut egui::Ui, fw: Option<(FwAction, bool)>, dir: Dir, key: &str, actions: &mut Vec<Action>) {
    let state = fw.filter(|f| f.1).map(|f| f.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(60.0, 24.0), Sense::click());
    let c = rect.center();
    let p = ui.painter();
    p.rect_filled(rect, 12.0, theme::CELL);
    let (fill, glyph) = match state {
        Some(FwAction::Deny) => (Some(theme::DENY), "✖"),
        Some(FwAction::Allow) => (Some(theme::IN), "✔"),
        None => (None, ""),
    };
    match fill {
        Some(f) => {
            p.circle_filled(c, 9.0, f);
            p.text(c, Align2::CENTER_CENTER, glyph, FontId::proportional(11.0), Color32::WHITE);
        }
        None => {
            p.circle_stroke(c, 8.0, Stroke::new(1.5_f32, theme::DIM));
        }
    }
    let next = match state {
        None => Some(FwAction::Deny),
        Some(FwAction::Deny) => Some(FwAction::Allow),
        Some(FwAction::Allow) => None,
    };
    let tip = format!(
        "{}: {} — click to change",
        dir.connection_label(),
        match state {
            Some(FwAction::Deny) => "blocked",
            Some(FwAction::Allow) => "allowed",
            None => "not set",
        }
    );
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
        actions.push(Action::SetFw(key.to_string(), dir, next));
    }
}
