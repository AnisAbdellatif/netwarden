//! Inspector contents: the selected app's header, rules, tools and traffic. The panel container
//! (width, fill, border) belongs to the shell; this renders inside it with 16 px padding.

use super::kit::{self, Kind, Tone};
use super::theme::{self, icon};
use super::{chart, rate_or_zero, Action, NetWardenApp};
use eframe::egui::{self, vec2, Align, Align2, Color32, FontId, Layout, RichText, Sense};
use netcore::{units, Dir, FwAction, RuleKind};

pub fn show(app: &mut NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 12.0;
                    inspector(app, ui, actions);
                });
        });
}

fn inspector(app: &mut NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let sel = app
        .selected
        .clone()
        .and_then(|k| app.engine.apps.get(&k).cloned());
    let Some(sel) = sel else {
        ui.allocate_ui(vec2(ui.available_width(), 220.0), |ui| {
            kit::empty_state(
                ui,
                icon::CURSOR_CLICK,
                "Select an app",
                "Pick a row to see its rules and traffic.",
                None,
            );
        });
        if app.with_chart {
            traffic_card(app, ui);
        }
        return;
    };

    header(app, ui, &sel, actions);
    let key = sel.key.clone();
    kit::card_titled(ui, "Rules", |ui| {
        rules_grid(app, ui, &key, actions);
        ui.add_space(4.0);
        if kit::button_icon(ui, icon::PLUS, "Add rule", Kind::Ghost).clicked() {
            actions.push(Action::NewRuleFor(key.clone()));
        }
    });

    kit::card_titled(ui, "Tools", |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let tool = |ui: &mut egui::Ui, enabled: bool, ic, label: &str, kind| {
            ui.add_enabled(enabled, kit::Button::new(label, kind).icon(ic))
                .clicked()
        };
        if tool(ui, true, icon::CHART_LINE, "Traffic stats", Kind::Ghost) {
            app.with_chart = true;
        }
        let has_conns = !sel.connections.is_empty();
        if tool(
            ui,
            has_conns,
            icon::CLOCK_COUNTER_CLOCKWISE,
            "Connection history",
            Kind::Ghost,
        ) {
            actions.push(Action::ToggleExpand(key.clone()));
        }
        let has_rules = app.engine.rules.rules.iter().any(|r| r.key() == key);
        if tool(
            ui,
            has_rules,
            icon::TRASH,
            "Delete rules",
            Kind::DangerGhost,
        ) {
            actions.push(Action::DeleteRules(key.clone()));
        }
        ui.add_enabled(
            false,
            kit::Button::new("Kill connections", Kind::DangerGhost).icon(icon::PLUGS),
        )
        .on_disabled_hover_text("Not available in this version");
    });

    if app.with_chart {
        traffic_card(app, ui);
    }
}

/// App icon 32 + name + path, close button on the right.
fn header(
    app: &mut NetWardenApp,
    ui: &mut egui::Ui,
    a: &netcore::engine::AppStats,
    actions: &mut Vec<Action>,
) {
    let mut budget = 1;
    let tex = app.icon(&ui.ctx().clone(), &a.key, &mut budget);
    let bits = app.bits;
    // Speeds, totals and the program's path show when hovering the name.
    let tip = format!(
        "{}\nDownload {} · Upload {}\nReceived {} · Sent {}\n{} connections",
        a.path,
        rate_or_zero(a.rate_in, bits),
        rate_or_zero(a.rate_out, bits),
        units::format_bytes(a.total_in as f64, bits),
        units::format_bytes(a.total_out as f64, bits),
        a.connections.len()
    );
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        avatar(ui, tex.as_ref(), &a.name);
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width() - theme::H_MD - 8.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(egui::Label::new(kit::rt::title(&a.name)).truncate())
                .on_hover_text(tip);
            ui.add(
                egui::Label::new(
                    RichText::new(middle(&a.path, 34))
                        .size(12.0)
                        .color(theme::TEXT_3),
                )
                .selectable(false),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(kit::IconButton::new(icon::X))
                .on_hover_text("Close")
                .clicked()
            {
                actions.push(Action::Select(None));
            }
        });
    });
}

/// 32 px icon with R_SM clip; letter avatar fallback.
fn avatar(ui: &mut egui::Ui, tex: Option<&egui::TextureHandle>, name: &str) {
    let size = vec2(32.0, 32.0);
    match tex {
        Some(t) => {
            ui.add(egui::Image::new((t.id(), size)).corner_radius(theme::R_SM));
        }
        None => {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let c = theme::app_color(name);
            ui.painter().rect_filled(
                rect,
                theme::R_SM,
                Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 51),
            );
            let letter = name.chars().next().map_or('?', |c| c.to_ascii_uppercase());
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                letter,
                FontId::proportional(15.0),
                c,
            );
        }
    }
}

/// The string with its middle cut out when longer than `max` chars.
fn middle(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let head: String = s.chars().take(max / 2 - 1).collect();
    let tail: String = s.chars().skip(n - (max - max / 2)).collect();
    format!("{head}…{tail}")
}

fn rules_grid(app: &NetWardenApp, ui: &mut egui::Ui, k: &str, actions: &mut Vec<Action>) {
    let rules = &app.engine.rules;
    let fw = |d: Dir| {
        rules.fw_rule(k, d).and_then(|r| match r.kind {
            RuleKind::Firewall { action } if r.enabled => Some(action),
            _ => None,
        })
    };
    let lim = |d: Dir| {
        rules.limit_rule(k, d).and_then(|r| match r.kind {
            RuleKind::Limit { bytes_per_sec } => Some((bytes_per_sec, r.enabled, r.id)),
            _ => None,
        })
    };
    let label = |ui: &mut egui::Ui, t: &str| {
        ui.add(egui::Label::new(kit::rt::body_2(t)).selectable(false));
    };
    let head = |ui: &mut egui::Ui, t: &str, ic: theme::Icon, c: Color32| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add(egui::Label::new(kit::rt::caption(t).color(c)).selectable(false));
            ui.add(egui::Label::new(theme::icon_text(ic, 11.0).color(c)).selectable(false));
        });
    };
    egui::Grid::new("inspector-rules")
        .num_columns(3)
        .spacing([10.0, 10.0])
        .show(ui, |ui| {
            ui.label("");
            head(ui, "In", icon::ARROW_DOWN, theme::IN);
            head(ui, "Out", icon::ARROW_UP, theme::OUT);
            ui.end_row();

            label(ui, "Blocker");
            for d in [Dir::In, Dir::Out] {
                let state = fw(d);
                let (ic, text, tone) = match state {
                    None => (icon::PLUS, "Not set", Tone::Neutral),
                    Some(FwAction::Allow) => (icon::CHECK, "Allowed", Tone::Success),
                    Some(FwAction::Deny) => (icon::PROHIBIT, "Blocked", Tone::Danger),
                };
                let resp = kit::chip_button(ui, Some(ic), text, tone);
                egui::Popup::menu(&resp).show(|ui| {
                    for (a, l) in [
                        (None, "Not set"),
                        (Some(FwAction::Allow), "Allow"),
                        (Some(FwAction::Deny), "Block"),
                    ] {
                        if kit::option_item(ui, None, l, state == a).clicked() {
                            actions.push(Action::SetFw(k.to_string(), d, a));
                            ui.close();
                        }
                    }
                });
            }
            ui.end_row();

            label(ui, "Limit");
            for d in [Dir::In, Dir::Out] {
                match lim(d) {
                    None => {
                        if kit::chip_button(ui, Some(icon::PLUS), "Not set", Tone::Neutral)
                            .clicked()
                        {
                            actions.push(Action::EditLimit(k.to_string(), d));
                        }
                    }
                    Some((v, on, id)) => {
                        let u = units::auto_unit(v as f64, app.bits);
                        let text = format!("{} {}/s", units::limit_in_unit(v, u), u.label());
                        let tone = if on { Tone::Accent } else { Tone::Neutral };
                        let resp = kit::chip_button(ui, Some(icon::GAUGE), &text, tone)
                            .on_hover_text(if on { "Limit on" } else { "Limit off" });
                        egui::Popup::menu(&resp).show(|ui| {
                            if kit::menu_item(ui, Some(icon::PENCIL_SIMPLE), "Edit limit…", None)
                                .clicked()
                            {
                                actions.push(Action::EditLimit(k.to_string(), d));
                                ui.close();
                            }
                            let (toggle, tgt) = if on {
                                ("Turn limit off", false)
                            } else {
                                ("Turn limit on", true)
                            };
                            if kit::menu_item(ui, Some(icon::GAUGE), toggle, None).clicked() {
                                actions.push(Action::ToggleLimit(k.to_string(), d, tgt));
                                ui.close();
                            }
                            if kit::menu_item(ui, Some(icon::TRASH), "Delete limit", None).clicked()
                            {
                                actions.push(Action::RemoveRule(id));
                                ui.close();
                            }
                        });
                    }
                }
            }
            ui.end_row();

            label(ui, "Priority");
            let level = rules.effective_priority(k);
            let (ic, text, tone) = match level {
                Some(l) => (icon::ARROWS_DOWN_UP, l.label(), Tone::Warning),
                None => (icon::PLUS, "Not set", Tone::Neutral),
            };
            if kit::chip_button(ui, Some(ic), text, tone)
                .on_hover_text(super::priority_tip(app, k))
                .clicked()
            {
                actions.push(Action::SetPriority(
                    k.to_string(),
                    super::next_priority(level),
                ));
            }
            ui.label("");
            ui.end_row();

            label(ui, "Quota");
            // One budget for the app's total data, so a single chip (like Priority).
            let (ic, text, tone) = match app.views.quotas().get(k) {
                Some(&b) => (icon::CHART_PIE_SLICE, units::format_bytes(b as f64, app.bits), Tone::Accent),
                None => (icon::PLUS, "Not set".to_string(), Tone::Neutral),
            };
            if kit::chip_button(ui, Some(ic), &text, tone)
                .on_hover_text("Usage budget for this app: click to set or edit")
                .clicked()
            {
                actions.push(Action::EditQuota(k.to_string()));
            }
            ui.label("");
            ui.end_row();
        });
}

fn traffic_card(app: &mut NetWardenApp, ui: &mut egui::Ui) {
    let sel = app.selected.clone().and_then(|k| app.engine.apps.get(&k));
    let live = match sel {
        Some(a) => &a.history,
        None => &app.engine.total_history,
    };
    let hist = app.chart_paused.as_ref().unwrap_or(live).clone();
    let live = live.clone();
    let shown = app.chart_buckets;
    let paused = app.chart_paused.is_some();
    let mut next_span = None;
    let toggle_pause = kit::card(ui, |ui| {
        chart::draw(
            ui,
            &hist,
            shown,
            paused,
            120.0,
            (app.chart_stream, app.chart_shared_axis),
            &mut next_span,
            app.bits,
        )
    });
    if toggle_pause {
        app.chart_paused = if paused { None } else { Some(live) };
    }
    if let Some(s) = next_span {
        app.chart_buckets = s;
    }
}
