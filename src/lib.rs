//! The NetWarden desktop app. `main.rs` runs it; on macOS the app bundle's Swift `main` calls
//! [`netwarden_main`] instead, handing over the network-extension controls.

mod ui;

use eframe::egui;
use std::path::PathBuf;

pub fn run() -> eframe::Result<()> {
    crash_reports(netplatform::config_dir());
    let args: Vec<String> = std::env::args().collect();
    let screenshot = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    // Only one process enforces rules; another one (the app, `netwarden-cli run`) holds the lock
    // -> watch only. Held for the life of the process.
    // A relaunch as administrator/root waits for the process it replaces to let go of the lock.
    // Started by start-at-login: no password prompt then (More > Restart as administrator still works).
    let at_login = args.iter().any(|a| a == netplatform::autostart::LOGIN_ARG);
    let relaunched = std::env::var_os("NETWARDEN_RELAUNCHED").is_some();
    let acquire = || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let l = netcore::engine::EnforcerLock::acquire(&netplatform::config_dir());
            if l.is_ok() || !relaunched || std::time::Instant::now() >= deadline {
                return l;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    };
    let lock = screenshot.is_none().then(acquire);
    let watch_only = matches!(lock, Some(Err(_)));
    let lock_notice = lock.as_ref().and_then(|l| l.as_ref().err().cloned());
    // Captures keep a predictable size and never overwrite the saved window size.
    let mut backend = netplatform::create_backend(netplatform::BackendOptions {
        passive: screenshot.is_some() || watch_only,
    });
    // Always run as administrator: relaunch through UAC (Windows) or polkit (Linux). If it is declined, carry on in limited mode.
    // Not again after a relaunch (declined, or an elevation that didn't take): no loops.
    if screenshot.is_none() && !watch_only && !relaunched && !at_login && !backend.status().elevated && backend.request_elevation().is_ok() {
        return Ok(());
    }
    let saved_size = if screenshot.is_none() {
        ui::settings::load_window_size(&backend.config_dir())
    } else {
        None
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("NetWarden")
        .with_inner_size(saved_size.unwrap_or([1422.0, 1012.0]))
        .with_min_inner_size([900.0, 560.0])
        // On Windows the window draws its own title bar, in the original's light style.
        .with_decorations(!cfg!(windows))
        .with_app_id("netwarden")
        .with_resizable(true);
    // macOS takes the bundle's icon. eframe would otherwise set its own "e" icon in the Dock; an empty IconData opts out.
    #[cfg(target_os = "macos")]
    {
        viewport = viewport.with_icon(egui::IconData::default());
    }
    #[cfg(not(target_os = "macos"))]
    {
        let png: &[u8] = if cfg!(windows) { include_bytes!("../assets/icon.png") } else { include_bytes!("../assets/icon-linux.png") };
        if let Ok(icon) = eframe::icon_data::from_png_bytes(png) {
            viewport = viewport.with_icon(icon);
        }
    }
    if screenshot.is_some() {
        // Never steal focus from the person during an automated picture.
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        "NetWarden",
        options,
        Box::new(move |cc| Ok(Box::new(ui::Desktop::new(cc, backend, screenshot, lock_notice, lock.and_then(Result::ok), at_login)))),
    )
}

/// Entry point for the macOS app bundle (`macos/NetWarden/main.swift`).
#[cfg(target_os = "macos")]
#[no_mangle]
pub extern "C" fn netwarden_main(shim: netplatform::MacShim) -> i32 {
    netplatform::set_mac_shim(shim);
    run().map_or(1, |_| 0)
}

/// CLI entry point for the macOS app bundle: `NetWarden.app/Contents/MacOS/NetWarden <command>`.
#[cfg(target_os = "macos")]
#[no_mangle]
pub extern "C" fn netwarden_cli(shim: netplatform::MacShim, argc: i32, argv: *const *const std::ffi::c_char) -> i32 {
    netplatform::set_mac_shim(shim);
    let args = (0..argc.max(0) as usize)
        .map(|i| unsafe { std::ffi::CStr::from_ptr(*argv.add(i)) }.to_string_lossy().into_owned())
        .collect();
    netcli::main(args)
}

/// Saves each panic, with a backtrace, as `<config dir>/reports/crash-<time>.txt` (beside the
/// doctor's reports), then lets the default hook print it.
fn crash_reports(dir: PathBuf) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        let text = format!(
            "NetWarden {} on {} ({}) crashed in thread {thread}\n\n{info}\n\n{}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::backtrace::Backtrace::force_capture()
        );
        let _ = netcore::doctor::save_report(&dir, "crash", &text);
        prev(info);
    }));
}
