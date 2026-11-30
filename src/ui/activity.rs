//! Activity view: the computer at the top, every app using the network under it, with
//! download/upload rates and a rule-status strip; connections under each app.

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
    ui.add_space(4.0);
    filter_row(app, ui);
    ui.add_space(6.0);
    table(app, ui, actions, ctx);
}

fn filter_row(app: &mut NetWardenApp, ui: &mut egui::Ui) {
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
            if ui
                .add(egui::Label::new(RichText::new("⚙").size(19.0)).sense(Sense::click()))
                .on_hover_text("Show totals and connection columns")
                .clicked()
            {
                app.more_columns = !app.more_columns;
            }
            if ui
                .add(egui::Label::new(RichText::new("⟳").size(19.0)).sense(Sense::click()))
                .on_hover_text("Reset sorting")
                .clicked()
            {
                app.sort = SortCol::Status;
                app.sort_desc = true;
            }
            if theme::mark(ui, theme::Mark::Collapse, theme::TEXT, 22.0)
                .on_hover_text("Collapse all")
                .clicked()
            {
                app.expanded.clear();
            }
        });
    });
}

fn header(ui: &mut egui::Ui, title: &str, descending: Option<bool>) {
    ui.vertical_centered(|ui| {
        ui.add_space(12.0);
        let label = ui.label(RichText::new(title).size(14.5));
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
    let more = app.more_columns;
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
    // Column widths of the original: Name 362, DL 106, UL 106, Rule Status 168, then blank.
    let mut tb = TableBuilder::new(ui)
        .striped(false)
        .resizable(true)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::initial(362.0).at_least(160.0).clip(true))
        .column(Column::initial(106.0).at_least(80.0))
        .column(Column::initial(106.0).at_least(80.0))
        .column(Column::exact(176.0));
    if more {
        tb = tb
            .columns(Column::initial(86.0).at_least(60.0), 2)
            .column(Column::initial(56.0).at_least(40.0));
    }
    // Every row has `ncols` cells; the last is the blank remainder.
    let ncols = if more { 8 } else { 5 };
    let value = |v: f64| rate_or_zero(v, bits);
    tb.column(Column::remainder().at_least(0.0))
        .min_scrolled_height(0.0)
        .header(44.0, |mut h| {
            let mut sort_header = |title: &str, col| {
                let direction = (app.sort == col).then_some(app.sort_desc);
                let (_, resp) = h.col(|ui| header(ui, title, direction));
                let tip = if col == SortCol::RuleStatus {
                    "Sort by number of enabled rule indicators"
                } else {
                    "Click to sort; click again to reverse"
                };
                if resp.on_hover_text(tip).clicked() {
                    actions.push(Action::Sort(col));
                }
            };
            sort_header("Name", SortCol::Name);
            sort_header("DL Rate", SortCol::RateIn);
            sort_header("UL Rate", SortCol::RateOut);
            sort_header("Rule Status", SortCol::RuleStatus);
            if more {
                sort_header("Total in", SortCol::TotalIn);
                sort_header("Total out", SortCol::TotalOut);
                sort_header("Conns", SortCol::Conns);
            }
            h.col(|_| {});
        })
        .body(|mut body| {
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
                row.col(|ui| value_cell(ui, tin, value(tin), monitor_on, root_selected));
                row.col(|ui| value_cell(ui, tout, value(tout), monitor_on, root_selected));
                row.col(|ui| status_pill(ui, app.bits, None, None, None, None, None, "", false, "computer", actions));
                for _ in 4..ncols {
                    row.col(|_| {});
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
                    match rates {
                        Some((i, o)) => {
                            row.col(|ui| value_cell(ui, i, value(i), monitor_on, false));
                            row.col(|ui| value_cell(ui, o, value(o), monitor_on, false));
                            row.col(|ui| {
                                status_pill(ui, app.bits, None, None, None, None, None, "", false, "computer", actions)
                            });
                        }
                        _ => {
                            for _ in 0..3 {
                                row.col(|_| {});
                            }
                        }
                    }
                    for _ in 4..ncols {
                        row.col(|_| {});
                    }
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
                    let mut hovered = false;
                    row.col(|ui| {
                        dot(ui, r.online);
                        ui.add_space(INDENT - 14.0);
                        let arrow_color = if is_sel { Color32::WHITE } else { theme::TEXT };
                        if r.conns.is_empty() {
                            ui.add_space(12.0 + ui.spacing().item_spacing.x);
                        } else if theme::mark(ui, theme::Mark::Expand(is_open), arrow_color, 12.0)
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
                    row.col(|ui| value_cell(ui, vin, value(vin), monitor_on, is_sel));
                    row.col(|ui| value_cell(ui, vout, value(vout), monitor_on, is_sel));
                    row.col(|ui| {
                        hovered = ui.rect_contains_pointer(ui.max_rect().expand2(vec2(600.0, 0.0)));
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
                    });
                    if more {
                        row.col(|ui| {
                            ui.label(
                                RichText::new(bytes_or_blank(r.total_in, bits)).color(theme::DIM),
                            );
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(bytes_or_blank(r.total_out, bits)).color(theme::DIM),
                            );
                        });
                        row.col(|ui| {
                            if !r.conns.is_empty() {
                                ui.label(
                                    RichText::new(r.conns.len().to_string()).color(theme::DIM),
                                );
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
                                let t =
                                    format!("{} :{} → {}", c.proto.label(), c.local.port(), remote);
                                ui.label(RichText::new(t).size(13.0).color(if closed {
                                    Color32::from_gray(100)
                                } else {
                                    theme::DIM
                                }));
                            });
                            row.col(|ui| {
                                ui.label(RichText::new(&c.state).size(12.5).color(theme::DIM));
                            });
                            for _ in 2..ncols {
                                row.col(|_| {});
                            }
                        });
                    }
                }
            }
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
        let id = ui.id().with(("slot", key, i));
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
                    p.text(c, Align2::CENTER_CENTER, letter, FontId::proportional(10.0), Color32::WHITE);
                } else {
                    p.circle_filled(c, 1.6, Color32::from_gray(110));
                }
                if resp.on_hover_text(priority_tip).clicked() {
                    actions.push(Action::SetPriority(key.to_string(), super::next_priority(priority)));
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
