//! System tray / macOS menu bar icon: window show, the three protection switches, live rates,
//! and close-to-tray. The icon lives on the main thread (macOS requires it); menu clicks are
//! applied from tray-icon's handlers straight onto the shared app, so they work while the
//! window is hidden.

use super::{kit, settings::UiSettings, Action, NetWardenApp};
use eframe::egui;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

/// Set once the user chose to really exit (tray Quit, More > Exit, restart, uninstall).
static QUITTING: AtomicBool = AtomicBool::new(false);
/// What the tray reads from the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefs {
    pub icon: bool,
    pub rates: bool,
    pub keep: bool,
}

impl Prefs {
    pub fn of(s: &UiSettings) -> Self {
        Self {
            icon: s.tray_icon,
            rates: s.tray_rates,
            keep: s.tray_keep_running,
        }
    }
}

/// Really exit (the close request is no longer turned into "hide").
pub fn quit(ctx: &egui::Context) {
    QUITTING.store(true, Ordering::SeqCst);
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
}

fn show_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    ctx.request_repaint();
}

pub struct Tray {
    icon: TrayIcon,
    blocker: CheckMenuItem,
    limiter: CheckMenuItem,
    priorities: CheckMenuItem,
    title: String,
}

impl Tray {
    /// Must run on the main thread inside the event loop, without the app locked (call `sync` after). None if the OS refuses an icon.
    pub fn new(app: &Arc<Mutex<NetWardenApp>>, ctx: &egui::Context) -> Option<Self> {
        let show = MenuItem::new("Show NetWarden", true, None);
        let blocker = CheckMenuItem::new("Blocker", true, false, None);
        let limiter = CheckMenuItem::new("Limiter", true, false, None);
        let priorities = CheckMenuItem::new("Priorities", true, false, None);
        let settings = MenuItem::new("Settings…", true, None);
        let quit_item = MenuItem::new("Quit NetWarden", true, None);
        let menu = Menu::new();
        menu.append_items(&[
            &show,
            &PredefinedMenuItem::separator(),
            &blocker,
            &limiter,
            &priorities,
            &PredefinedMenuItem::separator(),
            &settings,
            &quit_item,
        ])
        .ok()?;

        let mac = cfg!(target_os = "macos");
        let builder = TrayIconBuilder::new();
        #[cfg(target_os = "macos")]
        let builder = builder.with_title("↓↑");
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(glyph()?);
        let icon = builder
            .with_tooltip("NetWarden")
            .with_menu(Box::new(menu))
            // macOS convention: the icon opens the menu. Elsewhere a left click shows the window.
            .with_menu_on_left_click(mac)
            .build()
            .ok()?;

        let (app, c) = (app.clone(), ctx.clone());
        let (show, blocker_id, limiter_id, prio_id, settings, quit_id) = (
            show.id().clone(),
            blocker.id().clone(),
            limiter.id().clone(),
            priorities.id().clone(),
            settings.id().clone(),
            quit_item.id().clone(),
        );
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            let mut app = app.lock().unwrap();
            let id = e.id;
            if id == show {
                show_window(&c);
            } else if id == blocker_id {
                let on = !app.engine.rules.blocker_on;
                app.apply(vec![Action::SetBlocker(on)], &c);
            } else if id == limiter_id {
                let on = !app.engine.rules.limiter_on;
                app.apply(vec![Action::SetLimiter(on)], &c);
            } else if id == prio_id {
                let on = !app.engine.rules.priorities_on;
                app.apply(vec![Action::SetPriorities(on)], &c);
            } else if id == settings {
                app.settings_dialog = Some(super::settings_dialog::SettingsDialog::new(&app));
                show_window(&c);
            } else if id == quit_id {
                quit(&c);
            }
            c.request_repaint();
        })));
        if !mac {
            let c = ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = e
                {
                    show_window(&c);
                }
            }));
        }
        Some(Self {
            icon,
            blocker,
            limiter,
            priorities,
            title: String::new(),
        })
    }

    /// Only a successfully created tray may hide the window.
    pub fn handle_close(&self, ctx: &egui::Context, keep: bool, login: bool) {
        if !keep || QUITTING.load(Ordering::SeqCst) {
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        } else if !login {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }

    /// Mirror the switches and the live rates (menu bar title on macOS, tooltip elsewhere).
    pub fn sync(&mut self, app: &NetWardenApp, rates: bool) {
        let r = &app.engine.rules;
        for (item, on) in [
            (&self.blocker, r.blocker_on),
            (&self.limiter, r.limiter_on),
            (&self.priorities, r.priorities_on),
        ] {
            if item.is_checked() != on {
                item.set_checked(on);
            }
        }
        let text = if rates {
            let (down, up) = app.engine.total_rate;
            let f = |v: f64| format!("{}/s", netcore::units::format_bytes(v, app.bits));
            format!("↓{} ↑{}", f(down), f(up))
        } else {
            String::new()
        };
        if text != self.title {
            if cfg!(target_os = "macos") {
                self.icon.set_title(Some(if text.is_empty() {
                    "↓↑"
                } else {
                    text.as_str()
                }));
            } else {
                let _ = self.icon.set_tooltip(Some(if text.is_empty() {
                    "NetWarden".to_string()
                } else {
                    format!("NetWarden  {text}")
                }));
            }
            self.title = text;
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        MenuEvent::set_event_handler(None);
    }
}

#[cfg(not(target_os = "macos"))]
fn glyph() -> Option<tray_icon::Icon> {
    let png: &[u8] = if cfg!(windows) {
        include_bytes!("../../assets/icon.png")
    } else {
        include_bytes!("../../assets/icon-linux.png")
    };
    let img = image::load_from_memory(png)
        .ok()?
        .thumbnail(64, 64)
        .to_rgba8();
    let (w, h) = img.dimensions();
    tray_icon::Icon::from_rgba(img.into_raw(), w, h).ok()
}

/// General page card.
pub(super) fn settings_card(ui: &mut egui::Ui, v: &mut UiSettings) {
    let mac = cfg!(target_os = "macos");
    kit::card_titled(ui, if mac { "Menu bar" } else { "Tray" }, |ui| {
        kit::setting_row(
            ui,
            if mac {
                "Show in menu bar"
            } else {
                "Show icon in system tray"
            },
            Some("Quick access to the window and the protection switches."),
            |ui| {
                kit::switch(ui, &mut v.tray_icon);
            },
        );
        ui.add_enabled_ui(v.tray_icon, |ui| {
            if mac {
                kit::setting_row(
                    ui,
                    "Show live rates in menu bar",
                    Some("Show download and upload speeds instead of arrows alone."),
                    |ui| {
                        kit::switch(ui, &mut v.tray_rates);
                    },
                );
            }
            kit::setting_row(
                ui,
                "Keep running when the window closes",
                Some("Use Quit NetWarden in the menu to exit."),
                |ui| {
                    kit::switch(ui, &mut v.tray_keep_running);
                },
            );
        });
    });
}
