//! Help > About: version and what's running, laid out like NetLimiter's About box.

use super::{feature_badge, theme, NetWardenApp};
use eframe::egui::{self, RichText};

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(text).color(theme::ACCENT));
    ui.separator();
}

/// Draws the window while `app.about` is set; OK or the close button clears it.
pub fn show(app: &mut NetWardenApp, ctx: &egui::Context) {
    if !app.about {
        return;
    }
    let st = app.engine.status().clone();
    let mut open = true;
    let mut ok = false;
    egui::Window::new("About").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.set_min_width(340.0);
        ui.label(RichText::new("NetWarden").size(20.0).color(theme::ACCENT));
        heading(ui, "Version");
        ui.label(env!("CARGO_PKG_VERSION"));
        ui.label(format!("{} ({})", st.platform, std::env::consts::ARCH));
        heading(ui, "Status");
        for (name, s) in [("Usage tracking", &st.monitor), ("Blocking", &st.firewall), ("Speed limits", &st.limiter)] {
            let (c, t) = feature_badge(s);
            ui.horizontal(|ui| {
                ui.label(RichText::new("•").color(c));
                ui.label(format!("{name}: {t}"));
            });
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ok = ui.button("OK").clicked();
            ui.hyperlink_to("NetWarden website", "https://github.com/AnisAbdellatif/netwarden");
        });
    });
    app.about = open && !ok;
}
