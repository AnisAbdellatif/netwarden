#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;

use eframe::egui;
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let screenshot = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    // Captures keep a predictable size and never overwrite the saved window size.
    let mut backend = netplatform::create_backend(netplatform::BackendOptions { passive: screenshot.is_some() });
    // Always run as administrator: relaunch through UAC. If it is declined, carry on in limited mode.
    if screenshot.is_none() && !backend.status().elevated && backend.request_elevation().is_ok() {
        return Ok(());
    }
    let saved_size = if screenshot.is_none() { ui::settings::load_window_size(&backend.config_dir()) } else { None };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("NetWarden")
        .with_inner_size(saved_size.unwrap_or([1422.0, 1012.0]))
        .with_min_inner_size([900.0, 560.0])
        // The window draws its own title bar, in the original's light Windows style.
        .with_decorations(false)
        .with_resizable(true);
    if screenshot.is_some() {
        // Never steal focus from the person during an automated picture.
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        options.event_loop_builder = Some(Box::new(|builder| {
            use eframe::winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        "NetWarden",
        options,
        Box::new(move |cc| Ok(Box::new(ui::NetWardenApp::new(cc, backend, screenshot)))),
    )
}
