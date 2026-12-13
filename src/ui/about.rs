//! Help > About: what NetWarden is, which build is running, and what works on this machine.

use super::{
    feature_badge,
    kit::{self, Kind, Tone},
    theme::icon,
    NetWardenApp,
};
use eframe::egui::{self, vec2};

const REPO: &str = "https://github.com/AnisAbdellatif/netwarden";

/// The app icon as a texture, decoded once and kept in the context.
fn app_icon(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::NULL.with("about-icon");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon-linux.png")).ok()?;
    let img = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    let t = ctx.load_texture("about-icon", img, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

fn row(ui: &mut egui::Ui, name: &str, value: &str) {
    kit::setting_row(ui, name, None, |ui| {
        kit::small(ui, value);
    });
}

/// Draws the dialog while `app.about` is set; Close, Esc or the scrim clears it.
pub fn show(app: &mut NetWardenApp, ctx: &egui::Context) {
    if !app.about {
        return;
    }
    let st = app.engine.status().clone();
    let channel = if app.updater.beta() { "Beta" } else { "Stable" };
    let mut open = true;
    let mut close = false;
    let tex = app_icon(ctx);
    kit::Modal::new("about-dialog", "About NetWarden")
        .width(440.0)
        .footer(|ui| {
            if kit::button(ui, "Close", Kind::Primary).clicked() {
                close = true;
            }
            if kit::button_icon(ui, icon::COPY, "Copy version info", Kind::Secondary).clicked() {
                ui.ctx().copy_text(format!(
                    "NetWarden {} ({channel}), {} {}",
                    env!("CARGO_PKG_VERSION"),
                    st.platform,
                    std::env::consts::ARCH
                ));
            }
        })
        .show(ctx, &mut open, |ui| {
            ui.vertical_centered(|ui| {
                if let Some(t) = &tex {
                    ui.add(egui::Image::new(egui::load::SizedTexture::new(t.id(), vec2(64.0, 64.0))));
                }
                kit::page_title(ui, "NetWarden");
                kit::chip(ui, &format!("v{}", env!("CARGO_PKG_VERSION")), Tone::Accent);
                kit::small(ui, env!("CARGO_PKG_DESCRIPTION"));
            });
            kit::card_titled(ui, "Version", |ui| {
                row(ui, "Update channel", channel);
                row(ui, "Platform", &format!("{} ({})", st.platform, std::env::consts::ARCH));
                row(ui, "License", env!("CARGO_PKG_LICENSE"));
            });
            kit::card_titled(ui, "Features on this machine", |ui| {
                for (name, s) in [("Usage tracking", &st.monitor), ("Blocking", &st.firewall), ("Speed limits", &st.limiter)] {
                    let (c, t) = feature_badge(s);
                    kit::setting_row(ui, name, Some(&t), |ui| {
                        kit::dot(ui, c);
                    });
                }
            });
            ui.horizontal(|ui| {
                for (ic, label, url) in [
                    (icon::GLOBE, "Website", REPO.to_string()),
                    (icon::NOTE, "Release notes", format!("{REPO}/releases")),
                    (icon::BUG, "Report an issue", format!("{REPO}/issues")),
                ] {
                    if kit::button_icon(ui, ic, label, Kind::Ghost).clicked() {
                        super::update::open_external(&url);
                    }
                }
            });
        });
    app.about = open && !close;
}
