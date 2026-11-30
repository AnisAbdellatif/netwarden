//! "Application List" (every app seen, with its totals) and "Blocker" (deny an app's
//! connections in or out) tabs.

use super::{theme, Action, NetWardenApp};
use eframe::egui::{self, vec2, Align, Color32, Layout, RichText, Sense};
use egui_extras::{Column, TableBuilder};
use netcore::{units, AppKey, Dir, FwAction, RuleKind};

struct Item {
    key: AppKey,
    name: String,
    path: String,
    online: bool,
    total_in: u64,
    total_out: u64,
}

fn items(app: &NetWardenApp) -> Vec<Item> {
    let f = app.filter.to_lowercase();
    let mut v: Vec<Item> = app
        .engine
        .apps
        .values()
        .filter(|a| {
            f.is_empty() || a.name.to_lowercase().contains(&f) || a.path.to_lowercase().contains(&f)
        })
        .map(|a| Item {
            key: a.key.clone(),
            name: a.name.clone(),
            path: a.path.clone(),
            online: a.is_active(),
            total_in: a.total_in,
            total_out: a.total_out,
        })
        .collect();
    v.sort_by_key(|i| i.name.to_lowercase());
    v
}

fn name_cell(
    app: &mut NetWardenApp,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    it: &Item,
    budget: &mut usize,
) {
    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    if it.online {
        ui.painter().circle_filled(r.center(), 3.5, theme::ONLINE);
    }
    match app.icon(ctx, &it.key, budget) {
        Some(t) => {
            ui.add(egui::Image::new((t.id(), vec2(20.0, 20.0))));
        }
        None => {
            let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            ui.painter()
                .rect_filled(rect.shrink(1.0), 3.0, theme::app_color(&it.name));
        }
    }
    ui.add(egui::Label::new(&it.name).truncate());
}

pub fn applications(
    app: &mut NetWardenApp,
    ui: &mut egui::Ui,
    actions: &mut Vec<Action>,
    ctx: &egui::Context,
) {
    let list = items(app);
    let mut budget = super::ICONS_PER_FRAME;
    ui.label(RichText::new(format!("{} applications", list.len())).color(theme::DIM));
    TableBuilder::new(ui)
        .striped(true)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .resizable(true)
        .column(Column::initial(390.0).at_least(140.0).clip(true))
        .column(Column::initial(280.0).at_least(130.0).clip(true))
        .column(Column::initial(120.0).clip(true))
        .column(Column::remainder().at_least(100.0).clip(true))
        .min_scrolled_height(0.0)
        .header(30.0, |mut h| {
            for t in ["Description", "File Name", "Tags", "Path"] {
                h.col(|ui| {
                    ui.label(RichText::new(t).color(theme::DIM));
                });
            }
        })
        .body(|mut body| {
            for it in &list {
                body.row(28.0, |mut row| {
                    row.set_selected(app.selected.as_deref() == Some(it.key.as_str()));
                    row.col(|ui| name_cell(app, ui, ctx, it, &mut budget));
                    row.col(|ui| {
                        let file = it
                            .path
                            .rsplit(['\\', '/'])
                            .next()
                            .filter(|s| !s.is_empty())
                            .unwrap_or(&it.name);
                        ui.add(egui::Label::new(file).truncate())
                            .on_hover_text(&it.path);
                    });
                    row.col(|_| {});
                    row.col(|ui| {
                        ui.add(
                            egui::Label::new(RichText::new(&it.path).size(13.0).color(theme::DIM))
                                .truncate(),
                        )
                        .on_hover_text(format!(
                            "Received {} · Sent {}",
                            units::format_bytes(it.total_in as f64, app.bits),
                            units::format_bytes(it.total_out as f64, app.bits)
                        ));
                    });
                    if row.response().clicked() {
                        actions.push(Action::Select(Some(it.key.clone())));
                    }
                });
            }
        });
}

pub fn blocker(
    app: &mut NetWardenApp,
    ui: &mut egui::Ui,
    actions: &mut Vec<Action>,
    ctx: &egui::Context,
) {
    let list = items(app);
    let mut budget = super::ICONS_PER_FRAME;
    ui.horizontal(|ui| {
        let on = app.engine.rules.blocker_on;
        let ready = app.engine.status().firewall.is_ok();
        let status = match (on, ready) {
            (true, true) => "Blocker is on: block rules are enforced.",
            (true, false) => "Blocker is on, but enforcement is unavailable. See Status.",
            (false, _) => "Blocker is off: block rules are kept but not enforced.",
        };
        ui.label(RichText::new(status).color(if on && ready { theme::IN } else { theme::WARN }));
        if ui.button(if on { "Turn off" } else { "Turn on" }).clicked() {
            actions.push(Action::SetBlocker(!on));
        }
    });
    ui.weak(
        "This version blocks by application; zone blocking and prompt requests are unavailable.",
    );
    ui.separator();
    ui.strong("List of block rules");
    ui.weak("Higher rule weights take precedence.");
    ui.add_space(4.0);
    let state = |key: &str, dir: Dir| {
        let rule = app.engine.rules.fw_rule(key, dir);
        let checked = rule.is_some_and(|r| {
            r.enabled
                && matches!(
                    r.kind,
                    RuleKind::Firewall {
                        action: FwAction::Deny
                    }
                )
        });
        let effective = app.engine.rules.effective_fw(key, dir) == Some(FwAction::Deny);
        (checked, effective, rule.is_some_and(|r| r.dir == dir))
    };
    let states: Vec<_> = list
        .iter()
        .map(|it| (state(&it.key, Dir::In), state(&it.key, Dir::Out)))
        .collect();
    TableBuilder::new(ui)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::remainder().at_least(200.0).clip(true))
        .column(Column::exact(200.0))
        .column(Column::exact(200.0))
        .min_scrolled_height(0.0)
        .header(30.0, |mut h| {
            for t in ["Application", "Block incoming connections", "Block internet access"] {
                h.col(|ui| {
                    ui.label(RichText::new(t).color(theme::DIM));
                });
            }
        })
        .body(|mut body| {
            for (it, (din, dout)) in list.iter().zip(states) {
                body.row(28.0, |mut row| {
                    row.col(|ui| name_cell(app, ui, ctx, it, &mut budget));
                    for (d, (on, effective, exact)) in [(Dir::In, din), (Dir::Out, dout)] {
                        row.col(|ui| {
                            let color = if effective {
                                theme::DENY
                            } else {
                                Color32::from_gray(200)
                            };
                            let resp = theme::mark(ui, theme::Mark::Check(on), color, 20.0);
                            if on && !exact {
                                resp.on_hover_text("Edit this shared rule in Rule List");
                                ui.label(if effective { "Both" } else { "Overridden" });
                            } else {
                                let label = match (on, effective) {
                                    (true, true) => "Blocked",
                                    (true, false) => "Overridden",
                                    (false, true) => "Other rule",
                                    (false, false) => "",
                                };
                                ui.label(RichText::new(label).color(color));
                                if resp.clicked() {
                                    actions.push(Action::SetFw(
                                        it.key.clone(),
                                        d,
                                        if on { None } else { Some(FwAction::Deny) },
                                    ));
                                }
                            }
                        });
                    }
                });
            }
        });
}
