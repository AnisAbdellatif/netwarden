//! Views backed by observed connections, rule weights, and measured application totals.
use super::{theme, Action, NetWardenApp, Tab, Visibility};
use eframe::egui::{self, RichText};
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
                netcore::fsuser::write_atomic(&dir.join("views.json"), &bytes)
            })
        })();
        self.error = result.err().map(|e| format!("Could not save lists: {e}"));
    }

    pub(super) fn legacy_quotas(&self) -> BTreeMap<AppKey, u64> {
        self.saved
            .quotas
            .iter()
            .filter(|&(_, &v)| v > 0)
            .map(|(k, &v)| (k.clone(), v))
            .collect()
    }
}

pub(super) fn filters(app: &mut NetWardenApp, ui: &mut egui::Ui) {
    use egui_extras::{Column, TableBuilder};
    let v = &mut app.views;
    egui::TopBottomPanel::bottom("filter-list-actions").show_inside(ui, |ui| {
        ui.horizontal(|ui| {
            if ui.button("Add filter").clicked() {
                v.filter_selected = None;
                v.filter_name.clear();
                v.filter_query.clear();
                v.filter_editing = true;
            }
            let selected = v.filter_selected.clone();
            if let Some(name) = selected.filter(|n| v.saved.filters.contains_key(n)) {
                if ui.button("Edit filter").clicked() {
                    v.filter_name = name.clone();
                    v.filter_query = v.saved.filters[&name].clone();
                    v.filter_editing = true;
                }
                if ui.button("Delete filter").clicked() {
                    v.saved.filters.remove(&name);
                    v.filter_selected = None;
                    v.filter_editing = false;
                    v.save(app.engine.config_dir());
                }
                if ui.button("Show in Activity").clicked() {
                    if let Some(query) = v.saved.filters.get(&name) {
                        app.filter.clone_from(query);
                        app.visibility = Visibility::All;
                        app.tab = Tab::Activity;
                    }
                }
            }
        });
    });
    if v.filter_editing {
        let mut open = true;
        egui::Window::new("Activity filter")
            .collapsible(false)
            .open(&mut open)
            .show(ui.ctx(), |ui| {
                ui.add(egui::TextEdit::singleline(&mut v.filter_name).hint_text("Filter name"));
                ui.add(
                    egui::TextEdit::singleline(&mut v.filter_query)
                        .hint_text("App name or path contains…"),
                );
                let name = v.filter_name.trim();
                let query = v.filter_query.trim();
                let duplicate = v.saved.filters.contains_key(name)
                    && v.filter_selected.as_deref() != Some(name);
                if duplicate {
                    ui.weak("That name is already used.");
                }
                if ui
                    .add_enabled(
                        !name.is_empty() && !query.is_empty() && !duplicate,
                        egui::Button::new("Save filter"),
                    )
                    .clicked()
                {
                    if let Some(old) = v.filter_selected.take() {
                        v.saved.filters.remove(&old);
                    }
                    v.saved.filters.insert(name.to_owned(), query.to_owned());
                    v.filter_selected = Some(name.to_owned());
                    v.filter_editing = false;
                    v.save(app.engine.config_dir());
                }
            });
        if !open {
            v.filter_editing = false;
        }
    }
    if let Some(error) = &v.error {
        ui.colored_label(theme::DENY, error);
    }
    let search = app.filter.to_lowercase();
    TableBuilder::new(ui)
        .striped(true)
        .sense(egui::Sense::click())
        .column(Column::initial(270.0).clip(true))
        .column(Column::initial(125.0))
        .column(Column::initial(65.0))
        .column(Column::remainder().clip(true))
        .header(24.0, |mut header| {
            for title in ["Name", "Type", "Rules", "Notes"] {
                header.col(|ui| {
                    ui.strong(title);
                });
            }
        })
        .body(|mut body| {
            let builtins = [
                ("Any", "Filter", "All applications"),
                ("Internet", "Zone", "Internet traffic"),
                ("LocalNetwork", "Zone", "Local network traffic"),
            ];
            for (name, kind, query, editable) in builtins
                .into_iter()
                .map(|(n, k, q)| (n, k, q, false))
                .chain(
                    v.saved
                        .filters
                        .iter()
                        .map(|(n, q)| (n.as_str(), "Filter", q.as_str(), true)),
                )
            {
                if !name.to_lowercase().contains(&search) && !query.to_lowercase().contains(&search)
                {
                    continue;
                }
                body.row(27.0, |mut row| {
                    row.set_selected(editable && v.filter_selected.as_deref() == Some(name));
                    row.col(|ui| {
                        ui.label(name);
                    });
                    row.col(|ui| {
                        ui.label(kind);
                    });
                    row.col(|ui| {
                        ui.label("—")
                            .on_hover_text("Rules are attached to apps, not filters");
                    });
                    row.col(|ui| {
                        ui.label(query);
                    });
                    if row.response().clicked() && !v.filter_editing {
                        v.filter_selected = editable.then(|| name.to_owned());
                    }
                });
            }
        });
}

pub(super) fn networks(app: &NetWardenApp, ui: &mut egui::Ui) {
    let search = app.filter.to_lowercase();
    egui::ScrollArea::vertical()
        .id_salt("network-interfaces")
        .show(ui, |ui| {
            let interfaces = app.engine.interfaces();
            if interfaces.is_empty() {
                ui.weak("No network adapters were reported.");
            }
            for adapter in interfaces {
                if !adapter.name.to_lowercase().contains(&search)
                    && !adapter.description.to_lowercase().contains(&search)
                {
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.weak(adapter.index.to_string());
                    ui.vertical(|ui| {
                        ui.strong(adapter.name);
                        ui.weak(adapter.description);
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.colored_label(
                            if adapter.active {
                                theme::IN
                            } else {
                                theme::DIM
                            },
                            if adapter.active { "Active" } else { "Inactive" },
                        );
                    });
                });
                ui.separator();
            }
            ui.collapsing("Traffic and remote addresses", |ui| {
                network_traffic(app, ui)
            });
        });
}

fn network_traffic(app: &NetWardenApp, ui: &mut egui::Ui) {
    for (name, (rx, tx)) in [
        ("Internet", app.engine.internet_rate),
        ("Local Network", app.engine.local_rate),
    ] {
        ui.label(format!(
            "{name}: ↓ {}   ↑ {}",
            units::format_rate(rx, app.bits),
            units::format_rate(tx, app.bits)
        ));
    }
    ui.separator();
    ui.label("Remote addresses observed in current connections");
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
    if peers.is_empty() {
        ui.weak("No current remote addresses were reported.");
    }
    egui::ScrollArea::vertical()
        .id_salt("network-peers")
        .show(ui, |ui| {
            for (ip, count) in peers {
                let zone = if netcore::zones::is_local(ip) {
                    "Local Network"
                } else {
                    "Internet"
                };
                if ip.to_string().contains(&search) || zone.to_lowercase().contains(&search) {
                    ui.label(format!("{ip}  ·  {zone}  ·  {count} connections"));
                }
            }
        });
}

pub(super) fn priorities(app: &NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    use netcore::CapacityMode;
    ui.heading("Bandwidth priorities");
    ui.label("When your connection is full, apps with a higher priority keep their speed and lower ones are slowed. Set an app's priority in the Activity view (first slot of Rule Status) or with a Priority rule. Apps without one are Normal.");
    let mut p = app.engine.rules.priority;
    ui.horizontal(|ui| {
        ui.label("Connection speed:");
        for (mode, label, tip) in [
            (CapacityMode::Peak, "Measured peak", "The highest total speed seen in the last minutes. Nothing to set; can lag after your line gets faster or slower."),
            (CapacityMode::Manual, "Entered", "The speeds you enter below. Most precise when they match your plan."),
            (CapacityMode::Delay, "Delay-based", "Slows lower priorities when the delay to the internet rises, a sign your router's queue is filling. Adapts by itself; sends a small DNS query every half second."),
        ] {
            ui.selectable_value(&mut p.mode, mode, label).on_hover_text(tip);
        }
    });
    if p.mode == CapacityMode::Manual {
        ui.horizontal(|ui| {
            // Line speeds are sold in Mbit/s; stored in bytes/s.
            for (label, v) in [("Download", &mut p.down), ("Upload", &mut p.up)] {
                let mut mbit = *v as f64 / 125_000.0;
                ui.label(label);
                if ui.add(egui::DragValue::new(&mut mbit).range(0.0..=100_000.0).speed(1.0).suffix(" Mbit/s")).changed() {
                    *v = (mbit * 125_000.0) as u32;
                }
            }
        });
        if p.down == 0 || p.up == 0 {
            ui.colored_label(theme::DENY, "Enter both speeds; priority does nothing in a direction set to 0.");
        }
    }
    if p != app.engine.rules.priority {
        actions.push(Action::SetPrioritySettings(p));
    }
    let held = app.engine.priority_caps.len();
    if !app.engine.rules.limiter_on {
        ui.weak("Priority works through the Limiter; switch the Limiter on to use it.");
    } else if held > 0 {
        ui.weak(format!("{held} app(s) slowed right now for higher-priority apps."));
    }
    ui.separator();
    ui.strong("Rule weights");
    ui.label("Higher weights take precedence when an app has overlapping rules of the same type.");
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
    if rules.is_empty() {
        ui.weak("No matching rules. Add a rule in Rule List first.");
    }
    egui::ScrollArea::vertical()
        .id_salt("rule-priorities")
        .show(ui, |ui| {
            for rule in rules {
                ui.push_id(rule.id, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let mut weight = rule.weight;
                        if ui
                            .add(egui::DragValue::new(&mut weight).speed(0.1))
                            .on_hover_text("Rule weight")
                            .changed()
                        {
                            actions.push(Action::SetRuleWeight(rule.id, weight));
                        }
                        let kind = match rule.kind {
                            netcore::RuleKind::Limit { .. } => "Limit",
                            netcore::RuleKind::Firewall { action } => action.label(),
                            netcore::RuleKind::Priority { level } => level.label(),
                        };
                        ui.label(format!(
                            "{} · {} · {} · #{}",
                            rule.app_name,
                            kind,
                            rule.dir.label(),
                            rule.id
                        ))
                        .on_hover_text(&rule.app_path);
                        if !rule.enabled {
                            ui.weak("Disabled");
                        }
                    })
                });
            }
        });
}

fn mib_bytes(text: &str) -> Option<u64> {
    text.trim()
        .parse::<u64>()
        .ok()
        .filter(|n| *n > 0)?
        .checked_mul(1024 * 1024)
}

pub(super) fn quotas(app: &mut NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let editable = app.notice.is_none();
    if app.engine.rules.quotas.is_empty() && !app.views.quota_editing {
        ui.add_space((ui.available_height() * 0.40).max(0.0));
        ui.vertical_centered(|ui| {
            ui.heading("There are no Quotas");
            ui.add_space(28.0);
            if ui
                .add_enabled(editable, egui::Button::new("Create Quota"))
                .clicked()
            {
                app.views.quota_editing = true;
            }
        });
        return;
    }
    ui.heading("Quotas");
    let mut quota_on = app.engine.rules.quota_on;
    if ui
        .add_enabled(editable, egui::Checkbox::new(&mut quota_on, "Quota enforcement"))
        .changed()
    {
        actions.push(Action::SetQuotaOn(quota_on));
    }
    ui.label(if app.engine.rules.quota_on {
        "Quota enforcement is on: apps that reach their budget are blocked until totals are reset or the budget is raised."
    } else {
        "Quota enforcement is off: budgets are tracked visually and will block once Quota enforcement is turned on."
    });
    if !app.engine.status().monitor.is_ok() {
        ui.colored_label(
            theme::WARN,
            "Live per-app measurements are unavailable; showing recorded totals.",
        );
    }
    let views = &mut app.views;
    let name = views
        .quota_app
        .as_ref()
        .and_then(|key| app.engine.apps.get(key))
        .map(|a| a.name.as_str());
    ui.add_enabled_ui(editable, |ui| {
        egui::ComboBox::from_id_salt("quota-app")
            .selected_text(name.unwrap_or("Choose an application"))
            .show_ui(ui, |ui| {
                for a in app.engine.apps.values() {
                    ui.selectable_value(&mut views.quota_app, Some(a.key.clone()), &a.name)
                        .on_hover_text(&a.path);
                }
            });
        ui.horizontal_wrapped(|ui| {
            ui.label("Budget (MiB)");
            ui.add(egui::TextEdit::singleline(&mut views.quota_mib).desired_width(90.0));
            if let (Some(key), Some(bytes)) = (
                views.quota_app.as_ref().filter(|_| name.is_some()),
                mib_bytes(&views.quota_mib),
            ) {
                if ui.button("Set budget").clicked() {
                    actions.push(Action::SetQuota(key.clone(), Some(bytes)));
                }
            } else {
                ui.add_enabled(false, egui::Button::new("Set budget"))
                    .on_disabled_hover_text("Choose an app and enter a positive whole number of MiB");
            }
        });
    });
    let mut remove = None;
    egui::ScrollArea::vertical()
        .id_salt("quota-rows")
        .show(ui, |ui| {
            for (key, &budget) in &app.engine.rules.quotas {
                if budget == 0 {
                    continue;
                }
                let stats = app.engine.apps.get(key);
                let label = stats.map_or(key.as_str(), |a| &a.name);
                ui.push_id(key, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(label);
                        ui.add_enabled_ui(editable, |ui| {
                            if ui.small_button("Remove").clicked() {
                                remove = Some(key.clone());
                            }
                        });
                    });
                    if let Some(a) = stats {
                        let used = a.total_in.saturating_add(a.total_out);
                        let status = if used >= budget {
                            " · budget reached"
                        } else {
                            ""
                        };
                        ui.add(
                            egui::ProgressBar::new((used as f64 / budget as f64).min(1.0) as f32)
                                .text(format!(
                                    "{} / {}{status}",
                                    units::format_bytes(used as f64, app.bits),
                                    units::format_bytes(budget as f64, app.bits)
                                )),
                        );
                    } else {
                        ui.label(
                            RichText::new("No measurements for this application").color(theme::DIM),
                        );
                    }
                    ui.separator();
                });
            }
        });
    if let Some(key) = remove {
        actions.push(Action::SetQuota(key, None));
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
