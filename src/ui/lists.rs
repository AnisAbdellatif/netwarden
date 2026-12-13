//! "Applications" (every app seen, with its totals) and "Blocker" (deny an app's
//! connections in or out) tabs.

use super::kit::{self, Kind, Tone};
use super::theme::{self, icon};
use super::{Action, NetWardenApp};
use eframe::egui::{self, Align, Layout, Sense};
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

/// Online dot slot, app icon / avatar, name.
fn name_cell(
    app: &mut NetWardenApp,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    it: &Item,
    budget: &mut usize,
) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
    if it.online {
        ui.painter().circle_filled(r.center(), 3.0, theme::SUCCESS);
    }
    let tex = app.icon(ctx, &it.key, budget);
    kit::app_avatar(ui, tex.as_ref(), &it.name, 18.0);
    ui.add(egui::Label::new(egui::RichText::new(&it.name).color(theme::TEXT)).truncate());
}

fn no_results(ui: &mut egui::Ui) {
    kit::empty_state(
        ui,
        icon::MAGNIFYING_GLASS,
        "No results",
        "No application matches your search.",
        None,
    );
}

pub fn applications(
    app: &mut NetWardenApp,
    ui: &mut egui::Ui,
    actions: &mut Vec<Action>,
    ctx: &egui::Context,
) {
    let list = items(app);
    if list.is_empty() {
        no_results(ui);
        return;
    }
    let mut budget = super::ICONS_PER_FRAME;
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(theme::PAGE_INSET);
        ui.label(kit::rt::small(format!("{} applications", list.len())).color(theme::TEXT_3));
    });
    ui.add_space(4.0);
    kit::table_style(ui);
    let xr = ui.clip_rect().x_range();
    TableBuilder::new(ui)
        .striped(false)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .resizable(true)
        .column(Column::initial(340.0).at_least(140.0).clip(true))
        .column(Column::initial(240.0).at_least(130.0).clip(true))
        .column(Column::initial(120.0).clip(true))
        .column(Column::remainder().at_least(100.0).clip(true))
        .min_scrolled_height(0.0)
        .header(theme::HEADER_H, |mut h| {
            for t in ["Description", "File Name", "Tags", "Path"] {
                h.col(|ui| kit::table_header_label(ui, t, None, Align::Min));
            }
        })
        .body(|mut body| {
            for it in &list {
                let sel = app.selected.as_deref() == Some(it.key.as_str());
                body.row(theme::ROW_H, |mut row| {
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, true);
                        kit::table_cell(ui, |ui| name_cell(app, ui, ctx, it, &mut budget));
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| {
                            let file = it
                                .path
                                .rsplit(['\\', '/'])
                                .next()
                                .filter(|s| !s.is_empty())
                                .unwrap_or(&it.name);
                            ui.add(
                                egui::Label::new(egui::RichText::new(file).color(theme::TEXT_2))
                                    .truncate(),
                            )
                            .on_hover_text(&it.path);
                        });
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| {
                            ui.add(
                                egui::Label::new(kit::rt::small(&it.path).color(theme::TEXT_3))
                                    .truncate(),
                            )
                            .on_hover_text(format!(
                                "Received {} · Sent {}",
                                units::format_bytes(it.total_in as f64, app.bits),
                                units::format_bytes(it.total_out as f64, app.bits)
                            ));
                        });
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
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.add_space(theme::PAGE_INSET);
        let on = app.engine.rules.blocker_on;
        let ready = app.engine.status().firewall.is_ok();
        let (tone, status) = match (on, ready) {
            (true, true) => (Tone::Success, "Blocker is on: block rules are enforced."),
            (true, false) => (
                Tone::Warning,
                "Blocker is on, but enforcement is unavailable. See Status.",
            ),
            (false, _) => (
                Tone::Neutral,
                "Blocker is off: block rules are kept but not enforced.",
            ),
        };
        kit::chip(ui, if on { "On" } else { "Off" }, tone);
        ui.label(kit::rt::body_2(status));
        let kind = if on { Kind::Secondary } else { Kind::Primary };
        if kit::button(ui, if on { "Turn off" } else { "Turn on" }, kind).clicked() {
            actions.push(Action::SetBlocker(!on));
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(theme::PAGE_INSET);
        ui.label(
            kit::rt::small(
                "This version blocks by application; zone blocking and prompt requests are unavailable. Higher rule weights take precedence.",
            )
            .color(theme::TEXT_3),
        );
    });
    ui.add_space(12.0);
    if list.is_empty() {
        no_results(ui);
        return;
    }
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
    kit::table_style(ui);
    let xr = ui.clip_rect().x_range();
    TableBuilder::new(ui)
        .striped(false)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::remainder().at_least(200.0).clip(true))
        .column(Column::exact(240.0))
        .column(Column::exact(240.0))
        .min_scrolled_height(0.0)
        .header(theme::HEADER_H, |mut h| {
            for t in ["Application", "Block incoming connections", "Block internet access"] {
                h.col(|ui| kit::table_header_label(ui, t, None, Align::Min));
            }
        })
        .body(|mut body| {
            for (it, (din, dout)) in list.iter().zip(states) {
                body.row(theme::ROW_H, |mut row| {
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, false, true);
                        kit::table_cell(ui, |ui| name_cell(app, ui, ctx, it, &mut budget));
                    });
                    for (d, (on, effective, exact)) in [(Dir::In, din), (Dir::Out, dout)] {
                        row.col(|ui| {
                            kit::table_row_bg(ui, xr, false, false);
                            kit::table_cell(ui, |ui| {
                                let shared = on && !exact;
                                let mut value = on;
                                let resp = ui
                                    .add_enabled_ui(!shared, |ui| kit::checkbox(ui, &mut value, ""))
                                    .inner;
                                if shared {
                                    resp.on_disabled_hover_text("Edit this shared rule in Rules");
                                } else if resp.changed() {
                                    actions.push(Action::SetFw(
                                        it.key.clone(),
                                        d,
                                        if on { None } else { Some(FwAction::Deny) },
                                    ));
                                }
                                let (label, tone) = match (on, effective) {
                                    _ if shared => (
                                        if effective { "Both" } else { "Overridden" },
                                        if effective { Tone::Danger } else { Tone::Warning },
                                    ),
                                    (true, true) => ("Blocked", Tone::Danger),
                                    (true, false) => ("Overridden", Tone::Warning),
                                    (false, true) => ("Other rule", Tone::Neutral),
                                    (false, false) => ("", Tone::Neutral),
                                };
                                if !label.is_empty() {
                                    kit::chip(ui, label, tone);
                                }
                            });
                        });
                    }
                });
            }
        });
}
