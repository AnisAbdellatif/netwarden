//! Saved filters (the "Manage filters" modal), quotas (the quota editor modal) and the Networks page.
use super::kit::{self, Kind, Size, Tone};
use super::theme::{self, icon};
use super::{NetWardenApp, Tab, Visibility};
use eframe::egui::{self, pos2, vec2, Align, Layout, Rect, RichText, Sense, UiBuilder};
use netcore::{units, AppKey};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SavedViews {
    filters: BTreeMap<String, String>,
    quotas: BTreeMap<AppKey, u64>,
}

#[derive(Default)]
pub(super) struct Views {
    saved: SavedViews,
    filter_name: String,
    filter_query: String,
    filter_selected: Option<String>,
    filter_editing: bool,
    filters_open: bool,
    quota_editing: bool,
    quota_app: Option<AppKey>,
    quota_mib: String,
    error: Option<String>,
}

impl Views {
    pub(super) fn load(dir: &Path) -> Self {
        let saved = std::fs::read(dir.join("views.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            saved,
            quota_mib: "1024".into(),
            ..Self::default()
        }
    }

    fn save(&mut self, dir: &Path) {
        let result = (|| -> std::io::Result<()> {
            let bytes = serde_json::to_vec_pretty(&self.saved).map_err(std::io::Error::other)?;
            netcore::fsuser::as_user(dir, || {
                std::fs::create_dir_all(dir)?;
                std::fs::write(dir.join("views.json"), bytes)
            })
        })();
        self.error = result.err().map(|e| format!("Could not save lists: {e}"));
    }

    pub(super) fn open_filters(&mut self) {
        self.filters_open = true;
    }

    /// Opens the quota editor on `key`'s budget (or a new one).
    pub(super) fn open_quota(&mut self, key: Option<AppKey>) {
        self.quota_mib = key
            .as_ref()
            .and_then(|k| self.saved.quotas.get(k))
            .map_or_else(|| "1024".into(), |b| (b / (1024 * 1024)).to_string());
        self.quota_app = key;
        self.quota_editing = true;
    }

    /// Dev aid for `NETWARDEN_SHOT_SEED`: not saved.
    pub(super) fn set_quota_in_memory(&mut self, key: AppKey, bytes: u64) {
        self.saved.quotas.insert(key, bytes);
    }

    pub(super) fn quotas(&self) -> &BTreeMap<AppKey, u64> {
        &self.saved.quotas
    }

    pub(super) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub(super) fn remove_quota(&mut self, key: &str, dir: &Path) {
        if self.saved.quotas.remove(key).is_some() {
            self.save(dir);
        }
    }
}


// ---------------------------------------------------------------- table helpers

/// Column width: fixed px or an equal share of what is left.
#[derive(Clone, Copy)]
enum W {
    Px(f32),
    Fill,
}

/// Horizontal page padding of tables.
const PAD: f32 = theme::PAGE_INSET;

fn col_rects(rect: Rect, ws: &[W]) -> Vec<Rect> {
    let inner = rect.shrink2(vec2(PAD, 0.0));
    let fixed: f32 = ws
        .iter()
        .map(|w| if let W::Px(p) = w { *p } else { 0.0 })
        .sum();
    let fills = ws.iter().filter(|w| matches!(w, W::Fill)).count().max(1);
    let fill = ((inner.width() - fixed) / fills as f32).max(40.0);
    let mut x = inner.left();
    ws.iter()
        .map(|w| {
            let wd = match w {
                W::Px(p) => *p,
                W::Fill => fill,
            };
            let r = Rect::from_min_size(pos2(x, rect.top()), vec2((wd - 8.0).max(0.0), rect.height()));
            x += wd;
            r
        })
        .collect()
}

/// Header row: caption cells on BG_APP with a subtle bottom line.
fn table_header(ui: &mut egui::Ui, ws: &[W], titles: &[(&str, Align)]) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::HEADER_H), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, theme::BG_APP);
    p.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
    );
    for (r, (t, a)) in col_rects(rect, ws).into_iter().zip(titles) {
        let mut c = ui.new_child(UiBuilder::new().max_rect(r));
        c.set_clip_rect(r.intersect(ui.clip_rect()));
        kit::table_header_cell(&mut c, t, None, *a);
    }
}

/// One table row: hover/selected background, then `cell(ui, column, row_hovered)` per column.
fn table_row(
    ui: &mut egui::Ui,
    ws: &[W],
    selected: bool,
    mut cell: impl FnMut(&mut egui::Ui, usize, bool),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), theme::ROW_H), Sense::click());
    if ui.is_rect_visible(rect) {
        let hov = ui.rect_contains_pointer(rect);
        kit::row_bg(ui.painter(), rect, hov, selected);
        for (i, r) in col_rects(rect, ws).into_iter().enumerate() {
            let mut c = ui.new_child(
                UiBuilder::new()
                    .max_rect(r)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            c.set_clip_rect(r.intersect(ui.clip_rect()));
            cell(&mut c, i, hov);
        }
    }
    resp
}

fn txt(ui: &mut egui::Ui, s: impl Into<String>, color: egui::Color32) {
    ui.add(egui::Label::new(RichText::new(s).color(color)).truncate().selectable(false));
}

/// Page body: scrolls, no padding (rows pad themselves).
fn page(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

/// 20 px side padding for non-table content.
fn padded(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(PAD);
        ui.vertical(|ui| {
            ui.set_width(ui.available_width() - PAD);
            ui.spacing_mut().item_spacing.y = 8.0;
            add(ui);
        });
    });
}

fn error_text(ui: &mut egui::Ui, e: &str) {
    ui.add(egui::Label::new(kit::rt::small(e).color(theme::DANGER)).selectable(false));
}

/// Trash / pencil style row action.
fn row_action(ui: &mut egui::Ui, ic: &'static str, tip: &str) -> bool {
    ui.add(kit::IconButton::new(ic).size(Size::Sm))
        .on_hover_text(tip)
        .clicked()
}


// ---------------------------------------------------------------- filters modal

enum FilterAct {
    Edit(String),
    Delete(String),
    Show(String),
}

/// "Manage filters": the filter list, with the add / edit dialog stacked on top of it.
pub(super) fn filters_modal(app: &mut NetWardenApp, ctx: &egui::Context) {
    if !app.views.filters_open {
        return;
    }
    let v = &mut app.views;
    let builtins = [
        ("Any", "Filter", "All applications"),
        ("Internet", "Zone", "Internet traffic"),
        ("LocalNetwork", "Zone", "Local network traffic"),
    ];
    let rows: Vec<(String, &str, String, bool)> = builtins
        .into_iter()
        .map(|(n, k, q)| (n.to_string(), k, q.to_string(), false))
        .chain(v.saved.filters.iter().map(|(n, q)| (n.clone(), "Filter", q.clone(), true)))
        .collect();
    let ws = [W::Px(190.0), W::Px(90.0), W::Fill, W::Px(96.0)];
    let (add, mut open, mut act) = (std::cell::Cell::new(false), true, None);
    let error = v.error.clone();
    kit::Modal::new("filters", "Manage filters")
        .width(640.0)
        .padding(0.0)
        .busy(v.filter_editing)
        .footer(|ui| {
            if kit::button_icon(ui, icon::PLUS, "Add filter", Kind::Primary).clicked() {
                add.set(true);
            }
            if let Some(error) = &error {
                error_text(ui, error);
            }
        })
        .show(ctx, &mut open, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            table_header(
                ui,
                &ws,
                &[("Name", Align::Min), ("Type", Align::Min), ("Notes", Align::Min), ("", Align::Min)],
            );
            for (name, kind, query, editable) in &rows {
                let selected = *editable && v.filter_selected.as_deref() == Some(name.as_str());
                let resp = table_row(ui, &ws, selected, |ui, i, hov| match i {
                    0 => {
                        ui.label(theme::icon_text(icon::FUNNEL, 14.0).color(theme::TEXT_3));
                        txt(ui, name, theme::TEXT);
                    }
                    1 => txt(ui, *kind, theme::TEXT_2),
                    2 => txt(ui, query, theme::TEXT_2),
                    _ if hov && *editable => {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if row_action(ui, icon::TRASH, "Delete filter") {
                                act = Some(FilterAct::Delete(name.clone()));
                            }
                            if row_action(ui, icon::PENCIL_SIMPLE, "Edit filter") {
                                act = Some(FilterAct::Edit(name.clone()));
                            }
                            if row_action(ui, icon::ARROW_SQUARE_OUT, "Show in Activity") {
                                act = Some(FilterAct::Show(name.clone()));
                            }
                        });
                    }
                    _ => {}
                });
                if resp.clicked() && act.is_none() && !v.filter_editing {
                    v.filter_selected = editable.then(|| name.clone());
                }
            }
            ui.add_space(8.0);
        });
    if add.get() {
        v.filter_selected = None;
        v.filter_name.clear();
        v.filter_query.clear();
        v.filter_editing = true;
    }
    match act {
        Some(FilterAct::Edit(name)) => {
            v.filter_selected = Some(name.clone());
            v.filter_query = v.saved.filters.get(&name).cloned().unwrap_or_default();
            v.filter_name = name;
            v.filter_editing = true;
        }
        Some(FilterAct::Delete(name)) => {
            v.saved.filters.remove(&name);
            v.filter_selected = None;
            v.filter_editing = false;
            v.save(app.engine.config_dir());
        }
        Some(FilterAct::Show(name)) => {
            if let Some(query) = v.saved.filters.get(&name) {
                app.filter.clone_from(query);
                app.visibility = Visibility::All;
                app.tab = Tab::Activity;
                open = false;
            }
        }
        None => {}
    }
    if v.filter_editing {
        filter_editor(app, ctx);
    }
    if !open && !app.views.filter_editing {
        app.views.filters_open = false;
    }
}

fn filter_editor(app: &mut NetWardenApp, ctx: &egui::Context) {
    let v = &mut app.views;
    let (mut open, mut save, mut cancel) = (true, false, false);
    let name = v.filter_name.trim().to_owned();
    let query = v.filter_query.trim().to_owned();
    let duplicate = v.saved.filters.contains_key(&name) && v.filter_selected.as_deref() != Some(name.as_str());
    let valid = !name.is_empty() && !query.is_empty() && !duplicate;
    kit::Modal::new("filter-editor", "Activity filter")
        .width(440.0)
        .footer(|ui| {
            if ui.add_enabled(valid, kit::Button::new("Save filter", Kind::Primary)).clicked() {
                save = true;
            }
            if kit::button(ui, "Cancel", Kind::Ghost).clicked() {
                cancel = true;
            }
        })
        .show(ctx, &mut open, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.add(kit::TextField::new(&mut v.filter_name).hint("Filter name").error(duplicate).id_salt("filter-name"));
            ui.add(kit::TextField::new(&mut v.filter_query).hint("App name or path contains…").id_salt("filter-query"));
            if duplicate {
                error_text(ui, "That name is already used.");
            }
        });
    if save {
        // Uses the values the button was enabled for.
        if let Some(old) = v.filter_selected.take() {
            v.saved.filters.remove(&old);
        }
        v.saved.filters.insert(name.clone(), query);
        v.filter_selected = Some(name);
        v.filter_editing = false;
        v.save(app.engine.config_dir());
    } else if cancel || !open {
        v.filter_editing = false;
    }
}

// ---------------------------------------------------------------- networks

pub(super) fn networks(app: &NetWardenApp, ui: &mut egui::Ui) {
    let search = app.filter.to_lowercase();
    let ws = [W::Px(48.0), W::Px(240.0), W::Fill, W::Px(100.0)];
    table_header(
        ui,
        &ws,
        &[("#", Align::Min), ("Name", Align::Min), ("Description", Align::Min), ("Status", Align::Min)],
    );
    page(ui, "network-interfaces", |ui| {
        let interfaces = app.engine.interfaces();
        if interfaces.is_empty() {
            kit::empty_state(ui, icon::GLOBE, "No network adapters", "No network adapters were reported.", None);
        }
        for adapter in interfaces {
            if !adapter.name.to_lowercase().contains(&search)
                && !adapter.description.to_lowercase().contains(&search)
            {
                continue;
            }
            table_row(ui, &ws, false, |ui, i, _| match i {
                0 => {
                    kit::mono_cell(ui, &adapter.index.to_string(), false);
                }
                1 => txt(ui, &adapter.name, theme::TEXT),
                2 => txt(ui, &adapter.description, theme::TEXT_2),
                _ => {
                    kit::chip(
                        ui,
                        if adapter.active { "Active" } else { "Inactive" },
                        if adapter.active { Tone::Success } else { Tone::Neutral },
                    );
                }
            });
        }
        ui.add_space(8.0);
        padded(ui, |ui| {
            kit::section_label(ui, "Traffic and remote addresses");
        });
        network_traffic(app, ui);
    });
}

fn network_traffic(app: &NetWardenApp, ui: &mut egui::Ui) {
    padded(ui, |ui| {
        kit::card(ui, |ui| {
            for (name, (rx, tx)) in [
                ("Internet", app.engine.internet_rate),
                ("Local Network", app.engine.local_rate),
            ] {
                kit::setting_row(ui, name, None, |ui| {
                    kit::chip_icon(ui, icon::ARROW_UP, &units::format_rate(tx, app.bits), Tone::Out);
                    kit::chip_icon(ui, icon::ARROW_DOWN, &units::format_rate(rx, app.bits), Tone::In);
                });
            }
        });
    });
    ui.add_space(12.0);
    let mut peers = BTreeMap::new();
    for item in app.engine.apps.values() {
        for conn in &item.connections {
            if conn.state == netcore::engine::CLOSED {
                continue;
            }
            if let Some(addr) = conn.remote {
                *peers.entry(addr.ip()).or_insert(0usize) += 1;
            }
        }
    }
    let search = app.filter.to_lowercase();
    let ws = [W::Px(240.0), W::Px(140.0), W::Fill];
    table_header(
        ui,
        &ws,
        &[("Remote address", Align::Min), ("Zone", Align::Min), ("Connections", Align::Min)],
    );
    if peers.is_empty() {
        ui.add_space(8.0);
        padded(ui, |ui| {
            kit::small(ui, "No current remote addresses were reported.");
        });
    }
    for (ip, count) in peers {
        let local = netcore::zones::is_local(ip);
        let zone = if local { "Local Network" } else { "Internet" };
        if !(ip.to_string().contains(&search) || zone.to_lowercase().contains(&search)) {
            continue;
        }
        table_row(ui, &ws, false, |ui, i, _| match i {
            0 => {
                kit::mono_cell(ui, &ip.to_string(), false);
            }
            1 => {
                kit::chip(ui, zone, if local { Tone::Accent } else { Tone::Neutral });
            }
            _ => {
                kit::mono_cell(ui, &count.to_string(), false);
            }
        });
    }
}

fn mib_bytes(text: &str) -> Option<u64> {
    text.trim()
        .parse::<u64>()
        .ok()
        .filter(|n| *n > 0)?
        .checked_mul(1024 * 1024)
}

// ---------------------------------------------------------------- quota editor

/// Add / edit / delete one app's usage budget.
pub(super) fn quota_modal(app: &mut NetWardenApp, ctx: &egui::Context) {
    use std::cell::Cell;
    if !app.views.quota_editing {
        return;
    }
    let views = &mut app.views;
    let apps = &app.engine.apps;
    let mut options: Vec<Option<AppKey>> = apps.keys().cloned().map(Some).collect();
    options.sort_by_key(|o| o.as_ref().and_then(|k| apps.get(k)).map(|a| a.name.to_lowercase()));
    let bytes = mib_bytes(&views.quota_mib);
    let existing = views.quota_app.as_ref().filter(|k| views.saved.quotas.contains_key(*k)).cloned();
    let valid = views.quota_app.is_some() && bytes.is_some();
    let (save, delete, cancel) = (Cell::new(false), Cell::new(false), Cell::new(false));
    let mut open = true;
    let monitor_ok = app.engine.status().monitor.is_ok();
    kit::Modal::new("quota-editor", if existing.is_some() { "Edit quota" } else { "Add quota" })
        .width(440.0)
        .footer(|ui| {
            if ui.add_enabled(valid, kit::Button::new("Save", Kind::Primary)).on_disabled_hover_text("Choose an app and enter a positive whole number of MiB").clicked() {
                save.set(true);
            }
            if kit::button(ui, "Cancel", Kind::Secondary).clicked() {
                cancel.set(true);
            }
            if existing.is_some() {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if kit::button(ui, "Delete", Kind::DangerGhost).clicked() {
                        delete.set(true);
                    }
                });
            }
        })
        .show(ctx, &mut open, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            kit::small(ui, "Usage only: quotas do not block traffic or reset on a schedule.");
            if !monitor_ok {
                kit::chip_icon(ui, icon::WARNING, "Live per-app measurements are unavailable; showing recorded totals.", Tone::Warning);
            }
            ui.add_space(6.0);
            ui.label(kit::rt::small("Application").color(theme::TEXT_2));
            ui.add(
                kit::Select::new("quota-app", &mut views.quota_app, &options, |o| {
                    o.as_ref()
                        .and_then(|k| apps.get(k))
                        .map_or("Choose an application".to_string(), |a| a.name.clone())
                })
                .width(392.0),
            );
            ui.add_space(6.0);
            ui.label(kit::rt::small("Budget").color(theme::TEXT_2));
            ui.add(
                kit::TextField::new(&mut views.quota_mib)
                    .width(180.0)
                    .mono(true)
                    .suffix("MiB")
                    .error(bytes.is_none())
                    .id_salt("quota-mib"),
            );
        });
    let dir = app.engine.config_dir().to_path_buf();
    if let (true, Some(key), Some(bytes)) = (save.get(), views.quota_app.clone(), bytes) {
        views.saved.quotas.insert(key, bytes);
        views.save(&dir);
        views.quota_editing = false;
    } else if let (true, Some(key)) = (delete.get(), existing) {
        views.remove_quota(&key, &dir);
        views.quota_editing = false;
    } else if cancel.get() || !open {
        views.quota_editing = false;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn quota_accepts_positive_whole_mebibytes_without_overflow() {
        assert_eq!(super::mib_bytes(" 2 "), Some(2_097_152));
        for invalid in ["0", "-3", "0.5", "18446744073709551615"] {
            assert_eq!(super::mib_bytes(invalid), None);
        }
    }
}
