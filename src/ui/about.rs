//! Help > About: what NetWarden is, which build is running, and what works on this machine.

use super::{feature_badge, theme, NetWardenApp};
use eframe::egui::{self, RichText};

const REPO: &str = "https://github.com/AnisAbdellatif/netwarden";

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(text).color(theme::ACCENT));
    ui.separator();
}

fn row(ui: &mut egui::Ui, name: &str, value: impl Into<String>) {
    ui.label(RichText::new(name).color(theme::DIM));
    ui.label(value.into());
    ui.end_row();
}

/// Draws the window while `app.about` is set; OK or the close button clears it.
pub fn show(app: &mut NetWardenApp, ctx: &egui::Context) {
    if !app.about {
        return;
    }
    let st = app.engine.status().clone();
    let channel = if app.updater.beta() { "Beta" } else { "Stable" };
    let mut open = true;
    let mut ok = false;
    egui::Window::new("About NetWarden")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(RichText::new("NetWarden").size(26.0).strong().color(theme::ACCENT));
            ui.label(env!("CARGO_PKG_DESCRIPTION"));
            heading(ui, "Version");
            egui::Grid::new("about-version").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
                row(ui, "Version", env!("CARGO_PKG_VERSION"));
                row(ui, "Update channel", channel);
                row(ui, "Platform", format!("{} ({})", st.platform, std::env::consts::ARCH));
                row(ui, "License", env!("CARGO_PKG_LICENSE"));
            });
            heading(ui, "Features on this machine");
            for (name, s) in [
                ("Usage tracking", &st.monitor),
                ("Blocking", &st.firewall),
                ("Speed limits", &st.limiter),
            ] {
                let (c, t) = feature_badge(s);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("●").color(c));
                    ui.label(format!("{name}: {t}"));
                });
            }
            heading(ui, "Links");
            ui.horizontal(|ui| {
                ui.hyperlink_to("Website", REPO);
                ui.hyperlink_to("Release notes", format!("{REPO}/releases"));
                ui.hyperlink_to("Report an issue", format!("{REPO}/issues"));
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ok = ui.button("Close").clicked();
                if ui.button("Copy version info").clicked() {
                    ui.ctx().copy_text(format!(
                        "NetWarden {} ({channel}), {} {}",
                        env!("CARGO_PKG_VERSION"),
                        st.platform,
                        std::env::consts::ARCH
                    ));
                }
            });
        });
    app.about = open && !ok;
}
