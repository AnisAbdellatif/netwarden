//! Right pane: Info View (the selected app's rules and tools) and the Traffic chart.

use super::{chart, rate_or_zero, theme, Action, NetWardenApp};
use eframe::egui::{self, vec2, Align, Align2, Color32, FontId, Layout, RichText, Sense, Stroke};
use netcore::{units, Dir, FwAction, RuleKind};

const CELL_W: f32 = 94.0;
const LABEL_W: f32 = 72.0;
const CELL_H: f32 = 28.0;

pub fn show(app: &mut NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    if app.with_chart {
        egui::TopBottomPanel::bottom("chart")
            .exact_height(192.0)
            .frame(egui::Frame::new().fill(theme::PANEL))
            .show_inside(ui, |ui| traffic_chart(app, ui));
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::PANEL))
        .show_inside(ui, |ui| {
            title_bar(ui, "Info View");
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin {
                            left: 8,
                            right: 10,
                            top: 8,
                            bottom: 8,
                        })
                        .show(ui, |ui| {
                            info(app, ui, actions);
                        });
                });
        });
}

/// A pane title bar with the original's ⏷ and ✕ marks.
fn title_bar(ui: &mut egui::Ui, title: &str) {
    egui::Frame::new()
        .fill(theme::STRIP)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).size(15.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    theme::mark(ui, theme::Mark::Close, theme::TEXT, 16.0);
                    ui.add_space(10.0);
                    ui.label(RichText::new("⏷").size(14.0).color(theme::TEXT));
                });
            });
        });
}

/// Section header: a round chevron and a title; returns true when clicked.
fn section(ui: &mut egui::Ui, title: &str, open: bool) -> bool {
    let resp = ui
        .horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
            ui.painter()
                .circle_filled(r.center(), 10.0, Color32::from_gray(225));
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                if open { "⏶" } else { "⏷" },
                FontId::proportional(11.0),
                Color32::from_gray(30),
            );
            ui.label(RichText::new(title).size(15.0));
        })
        .response;
    ui.interact(resp.rect, ui.id().with(title), Sense::click())
        .clicked()
}

/// What a value cell starts with: a drawn mark or a text symbol.
enum CellMark<'a> {
    Shape(theme::Mark),
    Text(&'a str),
}

/// A grey value cell with a mark and text, like the original's "◯ Not set".
fn cell(
    ui: &mut egui::Ui,
    width: f32,
    mark: CellMark,
    mark_color: Color32,
    text: &str,
    enabled: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, CELL_H),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let fill = if enabled && resp.hovered() {
        theme::CELL_HI
    } else {
        Color32::from_rgb(0x33, 0x33, 0x33)
    };
    let p = ui.painter();
    p.rect_filled(rect, 1.0, fill);
    let mc = rect.left_center() + vec2(18.0, 0.0);
    match mark {
        CellMark::Shape(m) => theme::draw_mark(p, mc, m, mark_color),
        CellMark::Text(t) => {
            p.text(
                mc,
                Align2::CENTER_CENTER,
                t,
                FontId::proportional(15.0),
                mark_color,
            );
        }
    }
    // The original keeps "Not set" white even where it can't be changed.
    let color = theme::TEXT;
    p.text(
        rect.left_center() + vec2(36.0, 0.0),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(14.5),
        color,
    );
    resp
}

fn info(app: &mut NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let sel = app
        .selected
        .clone()
        .and_then(|k| app.engine.apps.get(&k).cloned());
    let title = sel
        .as_ref()
        .map(|a| a.name.clone())
        .unwrap_or_else(|| app.host.clone());
    // Speeds, totals and the program's path show when hovering the name.
    let bits = app.bits;
    let tip = match &sel {
        Some(a) => format!(
            "{}\nDownload {} · Upload {}\nReceived {} · Sent {}\n{} connections",
            a.path,
            rate_or_zero(a.rate_in, bits),
            rate_or_zero(a.rate_out, bits),
            units::format_bytes(a.total_in as f64, app.bits),
            units::format_bytes(a.total_out as f64, app.bits),
            a.connections.len()
        ),
        None => {
            let (si, so) = app.engine.session_total;
            format!(
                "This session: received {} · sent {}",
                units::format_bytes(si as f64, app.bits),
                units::format_bytes(so as f64, app.bits)
            )
        }
    };
    ui.label(RichText::new(title).size(19.0).color(theme::LINK))
        .on_hover_text(tip);
    ui.add_space(10.0);

    if section(ui, "Rules", app.info_rules_open) {
        app.info_rules_open = !app.info_rules_open;
    }
    if app.info_rules_open {
        ui.add_space(4.0);
        rules_grid(app, ui, sel.as_ref().map(|a| a.key.clone()), actions);
        ui.add_space(2.0);
        let add = ui.add_enabled(
            sel.is_some(),
            egui::Link::new(RichText::new("Add rule").color(theme::LINK)),
        );
        if add.clicked() {
            if let Some(a) = &sel {
                actions.push(Action::NewRuleFor(a.key.clone()));
            }
        }
    }
    ui.add_space(14.0);
    if section(ui, "Tools", app.info_tools_open) {
        app.info_tools_open = !app.info_tools_open;
    }
    if app.info_tools_open {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            if ui
                .link(RichText::new("Traffic stats").color(theme::LINK))
                .clicked()
            {
                app.with_chart = true;
            }
            let has_conns = sel.as_ref().is_some_and(|a| !a.connections.is_empty());
            if ui
                .add_enabled(
                    has_conns,
                    egui::Link::new(RichText::new("Connection history").color(theme::LINK)),
                )
                .clicked()
            {
                if let Some(a) = &sel {
                    actions.push(Action::ToggleExpand(a.key.clone()));
                }
            }
            let has_rules = sel
                .as_ref()
                .is_some_and(|a| app.engine.rules.rules.iter().any(|r| r.key() == a.key));
            if ui
                .add_enabled(
                    has_rules,
                    egui::Link::new(RichText::new("Delete rules").color(theme::LINK)),
                )
                .clicked()
            {
                if let Some(a) = &sel {
                    actions.push(Action::DeleteRules(a.key.clone()));
                }
            }
            ui.add_enabled(false, egui::Link::new("Kill connections"))
                .on_disabled_hover_text("Not available in this version");
        });
    }
}

fn rules_grid(
    app: &NetWardenApp,
    ui: &mut egui::Ui,
    key: Option<String>,
    actions: &mut Vec<Action>,
) {
    let enabled = key.is_some();
    let k = key.clone().unwrap_or_default();
    let rules = &app.engine.rules;
    let fw = |d: Dir| {
        rules.fw_rule(&k, d).and_then(|r| match r.kind {
            RuleKind::Firewall { action } if r.enabled => Some(action),
            _ => None,
        })
    };
    let lim = |d: Dir| {
        rules.limit_rule(&k, d).and_then(|r| match r.kind {
            RuleKind::Limit { bytes_per_sec } => Some((bytes_per_sec, r.enabled)),
            _ => None,
        })
    };
    egui::Frame::new()
        .stroke(Stroke::new(1.0_f32, theme::LINE))
        .inner_margin(egui::Margin {
            left: 6,
            right: 6,
            top: 4,
            bottom: 6,
        })
        .show(ui, |ui| {
            // Leave room for the 1 px border on each side, or the pane grows every frame.
            ui.set_width(ui.available_width() - 2.0);
            ui.spacing_mut().item_spacing = vec2(4.0, 7.0);
            let label = |ui: &mut egui::Ui, t: &str, dim: bool| {
                let (rect, _) = ui.allocate_exact_size(vec2(LABEL_W, CELL_H), Sense::hover());
                let color = if dim { theme::DIM } else { theme::TEXT };
                ui.painter().text(
                    rect.left_center(),
                    Align2::LEFT_CENTER,
                    t,
                    FontId::proportional(15.0),
                    color,
                );
            };
            ui.horizontal(|ui| {
                label(ui, "Type", true);
                label(ui, "In", true);
                ui.add_space(CELL_W - LABEL_W);
                label(ui, "Out", true);
            });

            ui.horizontal(|ui| {
                label(ui, "Blocker", false);
                for d in [Dir::In, Dir::Out] {
                    let state = if enabled { fw(d) } else { None };
                    let (mark, color, text) = match state {
                        None => (CellMark::Shape(theme::Mark::Radio), theme::TEXT, "Not set"),
                        Some(FwAction::Allow) => (CellMark::Text("✔"), theme::IN, "Allow"),
                        Some(FwAction::Deny) => (CellMark::Text("⛔"), theme::DENY, "Block"),
                    };
                    let resp = cell(ui, CELL_W, mark, color, text, enabled);
                    if enabled {
                        egui::Popup::menu(&resp).show(|ui| {
                            for (a, l) in [
                                (None, "Not set"),
                                (Some(FwAction::Allow), "Allow"),
                                (Some(FwAction::Deny), "Block"),
                            ] {
                                if ui.selectable_label(state == a, l).clicked() {
                                    actions.push(Action::SetFw(k.clone(), d, a));
                                }
                            }
                        });
                    }
                }
            });

            ui.horizontal(|ui| {
                label(ui, "Limit", false);
                for d in [Dir::In, Dir::Out] {
                    let l = if enabled { lim(d) } else { None };
                    let text = match l {
                        Some((v, _)) => {
                            let u = units::auto_unit(v as f64, app.bits);
                            format!("{} {}/s", units::limit_in_unit(v, u), u.label())
                        }
                        None => "Not set".into(),
                    };
                    let on = l.is_some_and(|x| x.1);
                    let resp = cell(
                        ui,
                        CELL_W,
                        CellMark::Shape(theme::Mark::Check(on)),
                        theme::TEXT,
                        &text,
                        enabled,
                    );
                    if enabled && l.is_some() {
                        let id = rules.limit_rule(&k, d).map(|r| r.id);
                        resp.context_menu(|ui| {
                            if ui.button("Edit limit…").clicked() {
                                actions.push(Action::EditLimit(k.clone(), d));
                                ui.close();
                            }
                            if let Some(id) = id {
                                if ui.button("Delete limit").clicked() {
                                    actions.push(Action::RemoveRule(id));
                                    ui.close();
                                }
                            }
                        });
                    }
                    if enabled {
                        // Clicking the box switches the limit; clicking the text edits it.
                        let on_box = resp
                            .interact_pointer_pos()
                            .is_some_and(|p| p.x < resp.rect.left() + 30.0);
                        if resp.clicked() {
                            if on_box && l.is_some() {
                                actions.push(Action::ToggleLimit(k.clone(), d, !on));
                            } else {
                                actions.push(Action::EditLimit(k.clone(), d));
                            }
                        }
                    }
                }
            });

            ui.horizontal(|ui| {
                label(ui, "Priority", false);
                let level = if enabled { rules.effective_priority(&k) } else { None };
                let resp = cell(
                    ui,
                    CELL_W * 2.0 + 4.0,
                    CellMark::Shape(theme::Mark::Minus),
                    if level.is_some() { theme::TEXT } else { theme::DIM },
                    level.map_or("Not set", |l| l.label()),
                    enabled,
                );
                if enabled && resp.on_hover_text(super::priority_tip(app, &k)).clicked() {
                    actions.push(Action::SetPriority(k.clone(), super::next_priority(level)));
                }
            });

            ui.horizontal(|ui| {
                label(ui, "Quota", false);
                for _ in 0..2 {
                    cell(
                        ui,
                        CELL_W,
                        CellMark::Shape(theme::Mark::Hex),
                        Color32::from_gray(120),
                        "Not set",
                        false,
                    )
                    .on_hover_text("Not available in this version");
                }
            });
        });
}

fn traffic_chart(app: &mut NetWardenApp, ui: &mut egui::Ui) {
    title_bar(ui, "Traffic chart");
    let sel = app.selected.clone().and_then(|k| app.engine.apps.get(&k));
    let (name, live) = match sel {
        Some(a) => (a.name.clone(), &a.history),
        None => (app.host.clone(), &app.engine.total_history),
    };
    let hist = app.chart_paused.as_ref().unwrap_or(live).clone();
    let shown = app.chart_buckets;
    let paused = app.chart_paused.is_some();
    let mut toggle_pause = false;
    let mut next_span = None;
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 8,
            right: 6,
            top: 4,
            bottom: 4,
        })
        .show(ui, |ui| {
            let h = ui.available_height();
            toggle_pause = chart::draw(
                ui,
                &hist,
                shown,
                &name,
                paused,
                h,
                (app.chart_stream, app.chart_shared_axis),
                &mut next_span,
                app.bits,
            );
        });
    if toggle_pause {
        app.chart_paused = if paused { None } else { Some(live.clone()) };
    }
    if let Some(s) = next_span {
        app.chart_buckets = s;
    }
}
