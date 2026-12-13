//! Dev aid: `NETWARDEN_SHOT_GALLERY=1|2|3` with `--screenshot` renders every kit widget in every state.
//! 1 = controls by state, 2 = chips/nav/tabs/cards/table helpers, 3 = a modal.

use super::kit::{self, Badge, Dir, Force, Kind, Size, Tone};
use super::theme::{self, icon, *};
use eframe::egui::{self, Align, Color32, Layout, Rect, RichText, Ui, UiBuilder, Vec2};

#[derive(Clone, Copy, PartialEq)]
enum S {
    Normal,
    Hover,
    On,
    Focus,
    Disabled,
    Error,
}

const STATES: [(S, &str); 6] = [
    (S::Normal, "normal"),
    (S::Hover, "forced hover"),
    (S::On, "selected / on"),
    (S::Focus, "focus"),
    (S::Disabled, "disabled"),
    (S::Error, "error"),
];

/// Draws one cell of the state grid; `on` is true in the selected/on column.
fn cell(ui: &mut Ui, s: S, f: impl FnOnce(&mut Ui, bool)) {
    ui.vertical(|ui| {
        let f_ = match s {
            S::Hover => Force::Hover,
            S::Focus => Force::Focus,
            _ => Force::None,
        };
        kit::force(ui.ctx(), f_);
        ui.add_enabled_ui(s != S::Disabled, |ui| f(ui, s == S::On));
        kit::force(ui.ctx(), Force::None);
    });
}

fn row(ui: &mut Ui, name: &str, mut f: impl FnMut(&mut Ui, S, bool)) {
    kit::small(ui, name);
    for (s, _) in STATES {
        cell(ui, s, |ui, on| f(ui, s, on));
    }
    ui.end_row();
}

pub fn show(ui: &mut Ui, page: u8) {
    egui::Frame::new().inner_margin(20).show(ui, |ui| match page {
        2 => page2(ui),
        3 => page3(ui),
        _ => page1(ui),
    });
}

fn page1(ui: &mut Ui) {
    kit::page_title(ui, "Kit gallery: controls");
    ui.add_space(8.0);
    egui::Grid::new("g1").num_columns(7).spacing([20.0, 10.0]).min_col_width(110.0).show(ui, |ui| {
        kit::caption(ui, "widget");
        for (_, n) in STATES {
            kit::caption(ui, n);
        }
        ui.end_row();
        for (name, kind) in [
            ("button primary", Kind::Primary),
            ("button secondary", Kind::Secondary),
            ("button ghost", Kind::Ghost),
            ("button danger", Kind::Danger),
            ("button danger ghost", Kind::DangerGhost),
        ] {
            row(ui, name, |ui, s, on| {
                if !on && s != S::Error {
                    kit::button_icon(ui, icon::FLOPPY_DISK, "Save", kind);
                }
            });
        }
        row(ui, "button sm / lg", |ui, s, on| {
            if !on && s != S::Error {
                ui.horizontal(|ui| {
                    ui.add(kit::Button::new("Small", Kind::Primary).size(Size::Sm));
                    ui.add(kit::Button::new("Large", Kind::Secondary).size(Size::Lg));
                });
            }
        });
        row(ui, "icon button", |ui, s, on| {
            if s != S::Error {
                ui.horizontal(|ui| {
                    ui.add(kit::IconButton::new(icon::GEAR).selected(on));
                    ui.add(kit::IconButton::new(icon::TRASH).size(Size::Sm).selected(on));
                    ui.add(kit::IconButton::new(icon::X).danger());
                });
            }
        });
        row(ui, "switch", |ui, s, on| {
            if s != S::Error {
                kit::switch(ui, &mut on.clone());
            }
        });
        row(ui, "switch labeled", |ui, s, on| {
            if s != S::Error {
                kit::switch_labeled(ui, &mut on.clone(), "Blocker", true);
            }
        });
        row(ui, "checkbox", |ui, s, on| {
            if s != S::Error {
                kit::checkbox(ui, &mut on.clone(), "Enabled");
            }
        });
        row(ui, "checkbox mixed", |ui, s, on| {
            if s != S::Error {
                kit::checkbox_mixed(ui, &mut false, on, "Some");
            }
        });
        row(ui, "segmented", |ui, s, on| {
            if s != S::Error {
                let mut v = on as u8;
                kit::segmented(ui, &mut v, &[(0, "All"), (1, "Online"), (2, "Offline")]);
            }
        });
        row(ui, "select", |ui, s, _| {
            if s != S::Error {
                let mut v = 1;
                ui.add(kit::Select::new(("sel", s as u8), &mut v, &[0, 1, 2], |i| ["KB/s", "MB/s", "Auto"][*i].to_string()).width(120.0));
            }
        });
        row(ui, "select + swatch", |ui, s, _| {
            if s != S::Error {
                let mut v = 0;
                ui.add(
                    kit::Select::new(("sw", s as u8), &mut v, &[0, 1], |i| ["Indigo", "Mint"][*i].to_string())
                        .width(120.0)
                        .swatch(|i| Some([ACCENT, IN][*i])),
                );
            }
        });
        row(ui, "text field", |ui, s, _| {
            let mut t = String::new();
            ui.add(kit::TextField::new(&mut t).hint("Placeholder").width(130.0).error(s == S::Error).id_salt(("tf", s as u8)));
        });
        row(ui, "text field filled", |ui, s, _| {
            let mut t = "192.168.1.10".to_string();
            ui.add(kit::TextField::new(&mut t).mono(true).width(130.0).error(s == S::Error).id_salt(("tf2", s as u8)));
        });
        row(ui, "field icon + suffix", |ui, s, _| {
            let mut t = "512".to_string();
            ui.add(
                kit::TextField::new(&mut t)
                    .leading_icon(icon::GAUGE)
                    .suffix("KB/s")
                    .width(130.0)
                    .error(s == S::Error)
                    .id_salt(("tf3", s as u8)),
            );
        });
        row(ui, "search (empty / filled)", |ui, s, on| {
            if s != S::Error {
                let mut t = if on { "firefox".to_string() } else { String::new() };
                ui.add(kit::TextField::new(&mut t).hint("Search").leading_icon(icon::MAGNIFYING_GLASS).clearable(true).width(130.0).id_salt(("se", s as u8)));
            }
        });
    });
}

fn page2(ui: &mut Ui) {
    kit::page_title(ui, "Kit gallery: chips, navigation, cards, tables");
    ui.add_space(12.0);
    ui.columns(3, |cols| {
        // Column 1: chips, dots, nav, tabs, menu, type
        let ui = &mut cols[0];
        kit::section_label(ui, "chips");
        for (clickable, f) in [(false, Force::None), (true, Force::None), (true, Force::Hover)] {
            kit::force(ui.ctx(), f);
            ui.horizontal_wrapped(|ui| {
                for (t, n) in [
                    (Tone::Neutral, "Neutral"),
                    (Tone::Accent, "Accent"),
                    (Tone::Success, "Allow"),
                    (Tone::Warning, "Warning"),
                    (Tone::Danger, "Deny"),
                    (Tone::In, "In 1.2"),
                    (Tone::Out, "Out 3.4"),
                ] {
                    if clickable {
                        kit::chip_button(ui, Some(icon::FUNNEL), n, t);
                    } else {
                        kit::chip(ui, n, t);
                    }
                }
            });
        }
        kit::force(ui.ctx(), Force::None);
        ui.horizontal(|ui| {
            kit::dot(ui, SUCCESS);
            kit::dot(ui, WARNING);
            kit::dot(ui, DANGER);
            kit::chip_icon(ui, icon::PROHIBIT, "Blocked", Tone::Danger);
        });
        kit::section_label(ui, "nav items");
        egui::Frame::new().fill(BG_SIDEBAR).inner_margin(12).corner_radius(8).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.set_width(216.0);
            kit::nav_item(ui, icon::PULSE, "Activity", true, Badge::None);
            kit::nav_item(ui, icon::LIST_CHECKS, "Rules", false, Badge::None);
            kit::force(ui.ctx(), Force::Hover);
            kit::nav_item(ui, icon::FUNNEL, "Filters (hover)", false, Badge::None);
            kit::force(ui.ctx(), Force::Focus);
            kit::nav_item(ui, icon::GLOBE, "Networks (focus)", false, Badge::Count(3));
            kit::force(ui.ctx(), Force::None);
            kit::nav_item(ui, icon::WARNING, "Status", false, Badge::Dot(WARNING));
            ui.add_enabled_ui(false, |ui| kit::nav_item(ui, icon::GEAR, "Disabled", false, Badge::None));
            ui.horizontal(|ui| {
                for (i, sel) in [icon::PULSE, icon::GEAR, icon::DOTS_THREE].iter().zip([true, false, false]) {
                    ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(ui.cursor().min, Vec2::new(36.0, 32.0))), |ui| {
                        kit::nav_item_collapsed(ui, i, "Collapsed", sel, Badge::None);
                    });
                    ui.add_space(36.0 - 8.0);
                }
            });
        });
        kit::section_label(ui, "tabs");
        let mut t = 1;
        kit::tabs(ui, &mut t, &[(0, "Overview"), (1, "Connections"), (2, "History")]);
        kit::section_label(ui, "menu / select popup");
        kit::popup_frame().show(ui, |ui| {
            ui.set_width(220.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            kit::menu_item(ui, Some(icon::ARROW_COUNTER_CLOCKWISE), "Reset totals", Some("Ctrl+R"));
            kit::force(ui.ctx(), Force::Hover);
            kit::menu_item(ui, Some(icon::GEAR), "Settings (hover)", Some("Ctrl+,"));
            kit::force(ui.ctx(), Force::None);
            kit::option_item(ui, Some(ACCENT), "Indigo (selected)", true);
            kit::option_item(ui, Some(IN), "Mint", false);
        });
        // Column 2: cards and setting rows, empty state
        let ui = &mut cols[1];
        kit::card_titled(ui, "General", |ui| {
            kit::setting_row(ui, "Start with system", Some("Launch NetWarden when you sign in."), |ui| {
                kit::switch(ui, &mut true);
            });
            kit::setting_row(ui, "Show tray icon", None, |ui| {
                kit::switch(ui, &mut false);
            });
            kit::setting_row(ui, "Units", Some("How rates are shown."), |ui| {
                let mut v = 0;
                ui.add(kit::Select::new("u", &mut v, &[0, 1], |i| ["Auto", "Bits"][*i].to_string()).width(110.0));
            });
            kit::setting_row(ui, "Refresh", None, |ui| {
                let mut v = 0u8;
                kit::segmented(ui, &mut v, &[(0, "1 s"), (1, "5 s")]);
            });
        });
        ui.add_space(12.0);
        kit::card(ui, |ui| {
            kit::empty_state(ui, icon::CURSOR_CLICK, "Select an app", "Pick a row to see its rules and traffic.", Some("Browse apps"));
        });
        ui.add_space(12.0);
        kit::card_titled(ui, "Rules", |ui| {
            ui.horizontal(|ui| {
                kit::caption(ui, "Blocker");
                kit::chip_button(ui, Some(icon::PLUS), "Not set", Tone::Neutral);
                kit::chip_button(ui, None, "Blocked", Tone::Danger);
                kit::chip_button(ui, None, "512 KB/s", Tone::Accent);
            });
            kit::button_icon(ui, icon::PLUS, "Add rule", Kind::Ghost);
            kit::button_icon(ui, icon::TRASH, "Delete rules", Kind::DangerGhost);
        });

        // Column 3: table helpers
        let ui = &mut cols[2];
        kit::section_label(ui, "table");
        table(ui);
        kit::section_label(ui, "type");
        kit::page_title(ui, "Page title 18");
        kit::title(ui, "Title 15");
        ui.label(RichText::new("Body 13").color(TEXT));
        kit::body_2(ui, "Body 2 (13, TEXT_2)");
        kit::small(ui, "Small 12 description text");
        kit::caption(ui, "Caption 11 label");
        kit::num(ui, "1,234,567  192.168.0.1:443");
    });
}

fn table(ui: &mut Ui) {
    let w = ui.available_width();
    egui::Frame::new().fill(BG_APP).show(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let cols = [w * 0.38, w * 0.31, w * 0.31];
        // Header row
        let (hr, _) = ui.allocate_exact_size(Vec2::new(w, HEADER_H), egui::Sense::hover());
        let mut x = hr.left();
        for (i, (n, sort)) in [("Name", None), ("Down", Some(false)), ("Up", None)].into_iter().enumerate() {
            let r = Rect::from_min_size(egui::pos2(x + 8.0, hr.top()), Vec2::new(cols[i] - 16.0, HEADER_H));
            ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                kit::table_header_cell(ui, n, sort, if i == 0 { Align::Min } else { Align::Max });
            });
            x += cols[i];
        }
        ui.painter().rect_filled(Rect::from_min_size(egui::pos2(hr.left(), hr.bottom() - 1.0), Vec2::new(w, 1.0)), 0.0, BORDER_SUBTLE);
        let rows = [("Firefox", 4_200_000.0, 90_000.0, false, false), ("Slack (hover)", 1_000_000.0, 0.0, true, false), ("Code (selected)", 250_000.0, 12_000.0, false, true), ("Mail", 0.0, 0.0, false, false)];
        for (name, d, u, hover, sel) in rows {
            let (rr, _) = ui.allocate_exact_size(Vec2::new(w, ROW_H), egui::Sense::hover());
            kit::row_bg(ui.painter(), rr, hover, sel);
            let mut x = rr.left();
            for (i, _) in cols.iter().enumerate() {
                let r = Rect::from_min_size(egui::pos2(x + 8.0, rr.top()), Vec2::new(cols[i] - 16.0, ROW_H));
                ui.scope_builder(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center)), |ui| match i {
                    0 => {
                        kit::dot(ui, SUCCESS);
                        ui.add_space(6.0);
                        ui.label(RichText::new(name).color(TEXT));
                    }
                    1 => {
                        kit::rate_cell(ui, d, 4_200_000.0, Dir::In, &format!("{:.1} MB/s", d / 1e6), true);
                    }
                    _ => {
                        kit::rate_cell(ui, u, 90_000.0, Dir::Out, &format!("{:.0} KB/s", u / 1e3), true);
                    }
                });
                x += cols[i];
            }
        }
    });
    let _ = (Color32::WHITE, theme::H_MD);
}

fn page3(ui: &mut Ui) {
    kit::page_title(ui, "Page behind the modal");
    ui.add_space(8.0);
    kit::small(ui, "Scrim is black at 50% over the whole window.");
    let ctx = ui.ctx().clone();
    let mut open = true;
    let mut name = String::from("firefox.exe");
    let mut unit = 1;
    kit::Modal::new("g_modal", "Download limit · Firefox")
        .width(480.0)
        .footer(|ui| {
            kit::button(ui, "Save", Kind::Primary);
            kit::button(ui, "Cancel", Kind::Ghost);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                kit::button_icon(ui, icon::TRASH, "Delete", Kind::DangerGhost);
            });
        })
        .show(&ctx, &mut open, |ui| {
            ui.horizontal(|ui| {
                ui.add(kit::TextField::new(&mut name).width(260.0).mono(true));
                ui.add(kit::Select::new("m_unit", &mut unit, &[0, 1], |i| ["KB/s", "MB/s"][*i].to_string()).width(110.0));
            });
            ui.horizontal(|ui| {
                for s in ["64 KB/s", "256 KB/s", "1 MB/s"] {
                    kit::chip_button(ui, None, s, Tone::Neutral);
                }
            });
            kit::card(ui, |ui| {
                kit::setting_row(ui, "Enabled", Some("Apply this limit now."), |ui| {
                    kit::switch(ui, &mut true);
                });
            });
        });
}
