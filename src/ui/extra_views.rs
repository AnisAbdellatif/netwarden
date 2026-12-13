//! Views backed by observed connections, rule weights, and measured application totals.
use super::kit::{self, Kind, Size, Tone};
use super::theme::{self, icon};
use super::{Action, NetWardenApp, Tab, Visibility};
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

// ---------------------------------------------------------------- filters

enum FilterAct {
    Edit(String),
    Delete(String),
    Show(String),
}

pub(super) fn filters(app: &mut NetWardenApp, ui: &mut egui::Ui) {
    let v = &mut app.views;
    ui.add_space(12.0);
    padded(ui, |ui| {
        ui.horizontal(|ui| {
            if kit::button_icon(ui, icon::PLUS, "Add filter", Kind::Primary).clicked() {
                v.filter_selected = None;
                v.filter_name.clear();
                v.filter_query.clear();
                v.filter_editing = true;
            }
            if let Some(error) = &v.error {
                error_text(ui, error);
            }
        });
    });
    ui.add_space(12.0);

    let search = app.filter.to_lowercase();
    let builtins = [
        ("Any", "Filter", "All applications"),
        ("Internet", "Zone", "Internet traffic"),
        ("LocalNetwork", "Zone", "Local network traffic"),
    ];
    let rows: Vec<(String, &str, String, bool)> = builtins
        .into_iter()
        .map(|(n, k, q)| (n.to_string(), k, q.to_string(), false))
        .chain(
            v.saved
                .filters
                .iter()
                .map(|(n, q)| (n.clone(), "Filter", q.clone(), true)),
        )
        .filter(|(n, _, q, _)| n.to_lowercase().contains(&search) || q.to_lowercase().contains(&search))
        .collect();

    let ws = [W::Px(270.0), W::Px(125.0), W::Px(65.0), W::Fill, W::Px(96.0)];
    table_header(
        ui,
        &ws,
        &[("Name", Align::Min), ("Type", Align::Min), ("Rules", Align::Min), ("Notes", Align::Min), ("", Align::Min)],
    );
    let mut act = None;
    page(ui, "filter-rows", |ui| {
        if rows.is_empty() {
            kit::empty_state(ui, icon::FUNNEL, "No filters found", "No filter matches your search.", None);
        }
        for (name, kind, query, editable) in &rows {
            let selected = *editable && v.filter_selected.as_deref() == Some(name.as_str());
            let resp = table_row(ui, &ws, selected, |ui, i, hov| match i {
                0 => {
                    ui.label(theme::icon_text(icon::FUNNEL, 14.0).color(theme::TEXT_3));
                    txt(ui, name, theme::TEXT);
                }
                1 => txt(ui, *kind, theme::TEXT_2),
                2 => {
                    kit::mono_cell(ui, "", false)
                        .on_hover_text("Rules are attached to apps, not filters");
                }
                3 => txt(ui, query, theme::TEXT_2),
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
    });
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
            }
        }
        None => {}
    }

    if v.filter_editing {
        let (mut open, mut save, mut cancel) = (true, false, false);
        let name = v.filter_name.trim().to_owned();
        let query = v.filter_query.trim().to_owned();
        let duplicate =
            v.saved.filters.contains_key(&name) && v.filter_selected.as_deref() != Some(name.as_str());
        let valid = !name.is_empty() && !query.is_empty() && !duplicate;
        kit::Modal::new("filter-editor", "Activity filter")
            .width(440.0)
            .footer(|ui| {
                if ui
                    .add_enabled(valid, kit::Button::new("Save filter", Kind::Primary))
                    .clicked()
                {
                    save = true;
                }
                if kit::button(ui, "Cancel", Kind::Ghost).clicked() {
                    cancel = true;
                }
            })
            .show(ui.ctx(), &mut open, |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                ui.add(
                    kit::TextField::new(&mut v.filter_name)
                        .hint("Filter name")
                        .error(duplicate)
                        .id_salt("filter-name"),
                );
                ui.add(
                    kit::TextField::new(&mut v.filter_query)
                        .hint("App name or path contains…")
                        .id_salt("filter-query"),
                );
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

// ---------------------------------------------------------------- priorities

/// Mbit/s text field over a bytes/s value; keeps what is typed until it parses to a different value.
fn mbit_field(ui: &mut egui::Ui, id: &str, v: &mut u32) {
    let key = egui::Id::NULL.with(("prio-mbit", id));
    let fmt = |v: u32| format!("{}", v as f64 / 125_000.0);
    let mut text: String = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| fmt(*v));
    let parsed = text.trim().parse::<f64>().ok().filter(|m| *m >= 0.0).map(|m| (m * 125_000.0) as u32);
    if parsed.is_some_and(|p| p != *v) && !ui.memory(|m| m.focused().is_some()) {
        text = fmt(*v);
    }
    let changed = ui
        .add(
            kit::TextField::new(&mut text)
                .width(150.0)
                .mono(true)
                .suffix("Mbit/s")
                .error(parsed.is_none())
                .id_salt(("prio-mbit-field", id)),
        )
        .changed();
    if changed {
        if let Some(p) = text.trim().parse::<f64>().ok().filter(|m| *m >= 0.0).map(|m| (m * 125_000.0) as u32) {
            *v = p;
        }
    }
    ui.data_mut(|d| d.insert_temp(key, text));
}

pub(super) fn priorities(app: &NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    use netcore::CapacityMode;
    let mut p = app.engine.rules.priority;
    let search = app.filter.to_lowercase();
    let mut rules: Vec<_> = app
        .engine
        .rules
        .rules
        .iter()
        .filter(|r| {
            r.app_name.to_lowercase().contains(&search)
                || r.app_path.to_lowercase().contains(&search)
        })
        .collect();
    rules.sort_by(|a, b| {
        a.app_name
            .cmp(&b.app_name)
            .then(b.weight.cmp(&a.weight))
            .then(b.id.cmp(&a.id))
    });
    page(ui, "priorities", |ui| {
        ui.add_space(16.0);
        padded(ui, |ui| {
            kit::small(ui, "When your connection is full, apps with a higher priority keep their speed and lower ones are slowed. Set an app's priority in the Activity view (first slot of Rule Status) or with a Priority rule. Apps without one are Normal.");
            let tip = match p.mode {
                CapacityMode::Peak => "The highest total speed seen in the last minutes. Nothing to set; can lag after your line gets faster or slower.",
                CapacityMode::Manual => "The speeds you enter below. Most precise when they match your plan.",
                CapacityMode::Delay => "Slows lower priorities when the delay to the internet rises, a sign your router's queue is filling. Adapts by itself; sends a small DNS query every half second.",
            };
            kit::card(ui, |ui| {
                kit::setting_row(ui, "Connection speed", Some(tip), |ui| {
                    kit::segmented(
                        ui,
                        &mut p.mode,
                        &[
                            (CapacityMode::Peak, "Measured peak"),
                            (CapacityMode::Manual, "Entered"),
                            (CapacityMode::Delay, "Delay-based"),
                        ],
                    );
                });
                if p.mode == CapacityMode::Manual {
                    // Line speeds are sold in Mbit/s; stored in bytes/s.
                    kit::setting_row(ui, "Download", None, |ui| mbit_field(ui, "down", &mut p.down));
                    kit::setting_row(ui, "Upload", None, |ui| mbit_field(ui, "up", &mut p.up));
                }
            });
            if p.mode == CapacityMode::Manual && (p.down == 0 || p.up == 0) {
                error_text(ui, "Enter both speeds; priority does nothing in a direction set to 0.");
            }
            let held = app.engine.priority_caps.len();
            if !app.engine.rules.limiter_on {
                kit::chip_icon(ui, icon::WARNING, "Priority works through the Limiter; switch the Limiter on to use it.", Tone::Warning);
            } else if held > 0 {
                kit::small(ui, &format!("{held} app(s) slowed right now for higher-priority apps."));
            }
            kit::section_label(ui, "Rule weights");
            kit::small(ui, "Higher weights take precedence when an app has overlapping rules of the same type.");
        });
        ui.add_space(8.0);
        let ws = [W::Px(120.0), W::Px(220.0), W::Px(110.0), W::Px(90.0), W::Fill];
        table_header(
            ui,
            &ws,
            &[("Weight", Align::Min), ("Application", Align::Min), ("Type", Align::Min), ("Direction", Align::Min), ("Rule", Align::Min)],
        );
        if rules.is_empty() {
            kit::empty_state(ui, icon::PROHIBIT, "No matching rules", "Add a rule in Rules first.", None);
        }
        for rule in rules {
            table_row(ui, &ws, false, |ui, i, _| match i {
                0 => {
                    let mut weight = rule.weight;
                    if ui.add(kit::IconButton::new(icon::MINUS).size(Size::Sm)).on_hover_text("Lower weight").clicked() {
                        weight -= 1;
                    }
                    ui.add_sized([28.0, 20.0], egui::Label::new(kit::rt::num(weight.to_string())).selectable(false))
                        .on_hover_text("Rule weight");
                    if ui.add(kit::IconButton::new(icon::PLUS).size(Size::Sm)).on_hover_text("Raise weight").clicked() {
                        weight += 1;
                    }
                    if weight != rule.weight {
                        actions.push(Action::SetRuleWeight(rule.id, weight));
                    }
                }
                1 => {
                    ui.add(egui::Label::new(RichText::new(&rule.app_name).color(theme::TEXT)).truncate().selectable(false))
                        .on_hover_text(&rule.app_path);
                }
                2 => {
                    let kind = match rule.kind {
                        netcore::RuleKind::Limit { .. } => "Limit",
                        netcore::RuleKind::Firewall { action } => action.label(),
                        netcore::RuleKind::Priority { level } => level.label(),
                    };
                    txt(ui, kind, theme::TEXT_2);
                }
                3 => txt(ui, rule.dir.label(), theme::TEXT_2),
                _ => {
                    kit::mono_cell(ui, &format!("#{}", rule.id), false);
                    if !rule.enabled {
                        kit::chip(ui, "Disabled", Tone::Neutral);
                    }
                }
            });
        }
    });
    if p != app.engine.rules.priority {
        actions.push(Action::SetPrioritySettings(p));
    }
}

fn mib_bytes(text: &str) -> Option<u64> {
    text.trim()
        .parse::<u64>()
        .ok()
        .filter(|n| *n > 0)?
        .checked_mul(1024 * 1024)
}

// ---------------------------------------------------------------- quotas

pub(super) fn quotas(app: &mut NetWardenApp, ui: &mut egui::Ui) {
    if app.views.saved.quotas.is_empty() && !app.views.quota_editing {
        if kit::empty_state(
            ui,
            icon::CHART_PIE_SLICE,
            "There are no Quotas",
            "A quota tracks how much an app has used against a budget.",
            Some("Create Quota"),
        ) {
            app.views.quota_editing = true;
        }
        return;
    }
    let views = &mut app.views;
    let apps = &app.engine.apps;
    let bits = app.bits;
    let name = views
        .quota_app
        .as_ref()
        .and_then(|key| apps.get(key))
        .map(|a| a.name.clone());
    let mut remove = None;
    page(ui, "quotas", |ui| {
        ui.add_space(16.0);
        padded(ui, |ui| {
            kit::small(ui, "Usage only: quotas do not block traffic or reset on a schedule.");
            if !app.engine.status().monitor.is_ok() {
                kit::chip_icon(ui, icon::WARNING, "Live per-app measurements are unavailable; showing recorded totals.", Tone::Warning);
            }
            kit::card(ui, |ui| {
                kit::setting_row(ui, "Application", None, |ui| {
                    let mut options: Vec<Option<AppKey>> = vec![None];
                    options.extend(apps.keys().cloned().map(Some));
                    ui.add(
                        kit::Select::new("quota-app", &mut views.quota_app, &options, |o| {
                            o.as_ref()
                                .and_then(|k| apps.get(k))
                                .map_or("Choose an application".to_string(), |a| a.name.clone())
                        })
                        .width(240.0),
                    );
                });
                kit::setting_row(ui, "Budget", None, |ui| {
                    let valid = name.is_some() && mib_bytes(&views.quota_mib).is_some();
                    let key = views.quota_app.clone();
                    let set = ui
                        .add_enabled(valid, kit::Button::new("Set budget", Kind::Primary))
                        .on_disabled_hover_text("Choose an app and enter a positive whole number of MiB");
                    if let (true, Some(key), Some(bytes)) = (set.clicked(), key, mib_bytes(&views.quota_mib)) {
                        views.saved.quotas.insert(key, bytes);
                        views.save(app.engine.config_dir());
                    }
                    let bad = mib_bytes(&views.quota_mib).is_none();
                    ui.add(
                        kit::TextField::new(&mut views.quota_mib)
                            .width(130.0)
                            .mono(true)
                            .suffix("MiB")
                            .error(bad)
                            .id_salt("quota-mib"),
                    );
                });
            });
            if let Some(error) = &views.error {
                error_text(ui, error);
            }
        });
        ui.add_space(12.0);
        let ws = [W::Px(240.0), W::Fill, W::Px(44.0)];
        table_header(ui, &ws, &[("Application", Align::Min), ("Usage", Align::Min), ("", Align::Min)]);
        for (key, &budget) in &views.saved.quotas {
            if budget == 0 {
                continue;
            }
            let stats = apps.get(key);
            let label = stats.map_or(key.as_str(), |a| &a.name);
            table_row(ui, &ws, false, |ui, i, hov| match i {
                0 => txt(ui, label, theme::TEXT),
                1 => match stats {
                    Some(a) => {
                        let used = a.total_in.saturating_add(a.total_out);
                        let reached = used >= budget;
                        let (r, _) = ui.allocate_exact_size(vec2(140.0, 4.0), Sense::hover());
                        ui.painter().rect_filled(r, 2.0, theme::BG_INPUT);
                        let frac = (used as f64 / budget as f64).min(1.0) as f32;
                        let fill = Rect::from_min_size(r.min, vec2(r.width() * frac, 4.0));
                        ui.painter().rect_filled(fill, 2.0, if reached { theme::DANGER } else { theme::ACCENT });
                        kit::mono_cell(
                            ui,
                            &format!(
                                "{} / {}",
                                units::format_bytes(used as f64, bits),
                                units::format_bytes(budget as f64, bits)
                            ),
                            false,
                        );
                        if reached {
                            kit::chip(ui, "Budget reached", Tone::Danger);
                        }
                    }
                    None => txt(ui, "No measurements for this application", theme::TEXT_3),
                },
                _ if hov && row_action(ui, icon::TRASH, "Remove quota") => remove = Some(key.clone()),
                _ => {}
            });
        }
    });
    if let Some(key) = remove {
        views.saved.quotas.remove(&key);
        views.save(app.engine.config_dir());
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
