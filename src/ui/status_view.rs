//! Status view: what works on this computer and what it needs.

use super::kit::{self, Kind, Tone};
use super::theme::{self, icon};
use super::{Action, NetWardenApp};
use eframe::egui::{self, vec2, Align2, Color32, FontId, Sense};
use netcore::FeatureState;

pub fn show(app: &mut NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let st = app.engine.status().clone();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::same(20))
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width().min(720.0));
                    ui.spacing_mut().item_spacing.y = 12.0;
                    kit::small(ui, &format!("Running on {}", st.platform));
                    let mut elevate_shown = false;
                    for (ic, name, state, what) in [
                        (
                            icon::CHART_LINE,
                            "Usage tracking",
                            &st.monitor,
                            "Counts how many bytes each app sends and receives.",
                        ),
                        (
                            icon::PROHIBIT,
                            "Blocking",
                            &st.firewall,
                            "Deny stops an app from opening new connections (Out) or accepting them (In). Use Both to block new connections in either direction.",
                        ),
                        (
                            icon::GAUGE,
                            "Speed limits",
                            &st.limiter,
                            "Holds back an app's packets so it stays under its download and upload limits.",
                        ),
                    ] {
                        let hint = (name == "Speed limits")
                            .then_some(st.limiter_hint.as_deref())
                            .flatten();
                        elevate_shown |=
                            feature_card(ui, actions, ic, name, state, what, hint);
                    }
                    if !st.elevated && !elevate_shown {
                        kit::card(ui, |ui| {
                            kit::small(ui, "These features need administrator rights. Without them NetWarden still lists apps and their connections.");
                            ui.add_space(8.0);
                            if kit::button_icon(
                                ui,
                                icon::SHIELD_CHECK,
                                "Restart as administrator",
                                Kind::Primary,
                            )
                            .clicked()
                            {
                                actions.push(Action::Elevate);
                            }
                        });
                    }
                    if let Some(e) = &app.engine.last_error {
                        ui.add(
                            egui::Label::new(
                                kit::rt::small(e.as_str()).color(theme::DANGER),
                            )
                            .selectable(false),
                        );
                    }
                    super::doctor::show(app, ui);
                    if kit::button_icon(ui, icon::ARROW_U_UP_LEFT, "Reset all totals", Kind::Secondary)
                        .clicked()
                    {
                        actions.push(Action::ResetTotals(None));
                    }
                });
        });
}

/// One feature: icon tile, name, state chip, explanation and the fix action. Returns whether it
/// showed the "Restart as administrator" button.
fn feature_card(
    ui: &mut egui::Ui,
    actions: &mut Vec<Action>,
    ic: &'static str,
    name: &str,
    s: &FeatureState,
    what: &str,
    hint: Option<&str>,
) -> bool {
    let (tone, chip, reason) = match s {
        FeatureState::Active => (Tone::Success, "Working", None),
        FeatureState::Idle => (Tone::Success, "Ready", None),
        FeatureState::NeedsAdmin => (Tone::Warning, "Needs permission", None),
        FeatureState::Unavailable(r) => (Tone::Danger, "Not working", Some(r.as_str())),
    };
    let mut elevate = false;
    kit::card(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
            let c = tone.color();
            ui.painter().rect_filled(
                rect,
                theme::R_MD,
                Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 36),
            );
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                ic,
                FontId::proportional(18.0),
                c,
            );
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal(|ui| {
                    kit::title(ui, name);
                    kit::chip(ui, chip, tone);
                });
                kit::small(ui, what);
                for extra in [reason, hint].into_iter().flatten() {
                    ui.add(egui::Label::new(kit::rt::small(extra).color(c)).selectable(false));
                }
                if matches!(s, FeatureState::NeedsAdmin) {
                    ui.add_space(2.0);
                    if kit::button_icon(
                        ui,
                        icon::SHIELD_CHECK,
                        "Restart as administrator",
                        Kind::Primary,
                    )
                    .clicked()
                    {
                        actions.push(Action::Elevate);
                    }
                    elevate = true;
                }
            });
        });
    });
    elevate
}
