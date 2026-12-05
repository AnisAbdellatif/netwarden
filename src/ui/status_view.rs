//! Status view: what works on this computer and what it needs.

use super::{feature_badge, theme, Action, NetWardenApp};
use eframe::egui::{self, RichText};
use netcore::FeatureState;

pub fn show(app: &mut NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let st = app.engine.status().clone();
    ui.add_space(4.0);
    ui.label(RichText::new("Status").size(18.0).strong());
    ui.label(RichText::new(format!("Running on {}", st.platform)).color(theme::DIM));
    ui.add_space(8.0);

    card(
        ui,
        "Usage tracking",
        &st.monitor,
        "Counts how many bytes each app sends and receives.",
    );
    card(ui, "Blocking", &st.firewall, "Deny stops an app from opening new connections (Out) or accepting them (In). Use Both to block new connections in either direction.");
    card(
        ui,
        "Speed limits",
        &st.limiter,
        "Holds back an app's packets so it stays under its download and upload limits.",
    );
    if let Some(h) = &st.limiter_hint {
        ui.label(RichText::new(h).color(theme::DIM));
    }
    ui.add_space(10.0);
    if !st.elevated {
        ui.label("These features need administrator rights. Without them NetWarden still lists apps and their connections.");
        if ui
            .button(RichText::new("🛡 Restart as administrator").color(theme::WARN))
            .clicked()
        {
            actions.push(Action::Elevate);
        }
    }
    if let Some(e) = &app.engine.last_error {
        ui.colored_label(theme::DENY, e);
    }
    ui.add_space(10.0);
    super::doctor::show(app, ui);
    ui.add_space(10.0);
    if ui.button("Reset all totals").clicked() {
        actions.push(Action::ResetTotals(None));
    }
}

fn card(ui: &mut egui::Ui, title: &str, s: &FeatureState, what: &str) {
    let (c, t) = feature_badge(s);
    egui::Frame::new()
        .fill(theme::PANEL2)
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(720.0));
            ui.horizontal(|ui| {
                ui.label(RichText::new("•").color(c).size(16.0));
                ui.label(RichText::new(title).strong().size(15.0));
                ui.label(RichText::new(t).color(c));
            });
            ui.label(RichText::new(what).color(theme::DIM));
        });
    ui.add_space(6.0);
}
