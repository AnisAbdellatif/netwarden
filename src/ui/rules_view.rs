//! Rules view: every rule with an on/off switch, plus a form to add one.

use super::{theme, Action, NetWardenApp};
use eframe::egui::{self, Align, Layout, RichText};
use egui_extras::{Column, TableBuilder};
use netcore::units::{self, ByteUnit};
use netcore::{AppKey, Dir, FwAction, RuleKind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NewKind {
    Limit,
    Allow,
    Deny,
}

pub struct NewRuleForm {
    app: Option<AppKey>,
    kind: NewKind,
    dir: Dir,
    value: String,
    unit: ByteUnit,
    error: Option<String>,
    selected: Option<u64>,
    editor: bool,
    editing: Option<u64>,
}

impl NewRuleForm {
    /// Preselects an app (from the Info View's "Add rule").
    pub fn choose(&mut self, key: AppKey) {
        self.app = Some(key);
        self.error = None;
        self.editor = true;
        self.editing = None;
    }
}

impl Default for NewRuleForm {
    fn default() -> Self {
        NewRuleForm { app: None, kind: NewKind::Limit, dir: Dir::In, value: "5".into(), unit: ByteUnit::Kilobyte, error: None, selected: None, editor: false, editing: None }
    }
}

pub fn show(app: &mut NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    egui::TopBottomPanel::bottom("rule-list-actions").show_inside(ui, |ui| {
        ui.horizontal(|ui| {
            if ui.button("Add rule").clicked() {
                app.new_rule.editor = true;
                app.new_rule.editing = None;
                app.new_rule.error = None;
            }
            let selected = app.engine.rules.rules.iter().find(|r| Some(r.id) == app.new_rule.selected);
            if ui.add_enabled(selected.is_some(), egui::Button::new("Edit rule")).clicked() {
                if let Some(r) = selected {
                    let f = &mut app.new_rule;
                    f.app = Some(r.key());
                    f.dir = r.dir;
                    f.kind = match r.kind {
                        RuleKind::Limit { bytes_per_sec } => {
                            f.unit = ByteUnit::Byte;
                            f.value = bytes_per_sec.to_string();
                            NewKind::Limit
                        }
                        RuleKind::Firewall { action: FwAction::Allow } => NewKind::Allow,
                        RuleKind::Firewall { action: FwAction::Deny } => NewKind::Deny,
                    };
                    f.editor = true;
                    f.editing = Some(r.id);
                    f.error = None;
                }
            }
            if ui.add_enabled(selected.is_some(), egui::Button::new("Delete rule")).clicked() {
                if let Some(r) = selected { actions.push(Action::RemoveRule(r.id)); }
                app.new_rule.selected = None;
            }
        });
    });
    if app.new_rule.editor {
        let mut open = true;
        egui::Window::new(if app.new_rule.editing.is_some() { "Edit rule" } else { "Add rule" })
            .open(&mut open).collapsible(false).show(ui.ctx(), |ui| add_form(app, ui, actions));
        if !open { app.new_rule.editor = false; }
    }
    let status = app.engine.status();
    for (feature, state, on) in [
        ("Blocking", &status.firewall, app.engine.rules.blocker_on),
        ("Speed limits", &status.limiter, app.engine.rules.limiter_on),
    ] {
        let reason = if !on {
            Some("turned off in the toolbar")
        } else {
            match state {
                netcore::FeatureState::NeedsAdmin => Some("restart as administrator to apply rules"),
                netcore::FeatureState::Unavailable(reason) => Some(reason.as_str()),
                _ => None,
            }
        };
        if let Some(reason) = reason {
            ui.colored_label(theme::WARN, format!("{feature}: {reason}"));
        }
    }
    if let Some(error) = &app.engine.last_error {
        ui.colored_label(theme::DENY, error);
    }
    ui.add_space(4.0);

    let mut rules = app.engine.rules.rules.clone();
    rules.sort_by(|a, b| a.app_name.to_lowercase().cmp(&b.app_name.to_lowercase()).then(a.id.cmp(&b.id)));
    if rules.is_empty() {
        ui.label(RichText::new("No rules yet. Add one above, or use the limit and allow columns in Activity.").color(theme::DIM));
        return;
    }
    let search = app.filter.to_lowercase();
    rules.retain(|r| r.app_name.to_lowercase().contains(&search) || r.app_path.to_lowercase().contains(&search));
    if rules.is_empty() {
        ui.weak("No rules match the search.");
        return;
    }
    TableBuilder::new(ui)
        .striped(true)
        .sense(egui::Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .resizable(true)
        .column(Column::initial(70.0).clip(true))
        .column(Column::initial(42.0))
        .column(Column::initial(220.0).clip(true))
        .column(Column::initial(96.0))
        .column(Column::initial(85.0))
        .column(Column::initial(64.0))
        .column(Column::initial(105.0))
        .column(Column::remainder())
        .header(24.0, |mut h| {
            for t in ["Type", "Dir", "For", "Value", "State", "Weight", "Notes", "HotKey"] {
                h.col(|ui| {
                    ui.label(RichText::new(t).strong().color(theme::DIM));
                });
            }
        })
        .body(|mut body| {
            for r in &rules {
                body.row(26.0, |mut row| {
                    row.set_selected(app.new_rule.selected == Some(r.id));
                    row.col(|ui| {
                        let (t, c) = match r.kind {
                            RuleKind::Limit { .. } => ("Speed limit", theme::ACCENT),
                            RuleKind::Firewall { action: FwAction::Allow } => ("Allow", theme::IN),
                            RuleKind::Firewall { action: FwAction::Deny } => ("Deny", theme::DENY),
                        };
                        ui.label(RichText::new(t).color(c));
                    });
                    row.col(|ui| { ui.label(r.dir.label()); });
                    row.col(|ui| { ui.add(egui::Label::new(&r.app_name).truncate()).on_hover_text(&r.app_path); });
                    row.col(|ui| {
                        if let RuleKind::Limit { bytes_per_sec } = r.kind {
                            let u = units::auto_unit(bytes_per_sec as f64, app.bits);
                            ui.label(format!("{} {}/s", units::limit_in_unit(bytes_per_sec, u), u.label()));
                        }
                    });
                    row.col(|ui| {
                        let mut on = r.enabled;
                        let ready = if r.is_limit() {
                            app.engine.rules.limiter_on && app.engine.status().limiter.is_ok()
                        } else {
                            app.engine.rules.blocker_on && app.engine.status().firewall.is_ok()
                        };
                        let state = if !on { "Disabled" } else if !ready { "Inactive" } else { "Enabled" };
                        if ui.checkbox(&mut on, state).changed() {
                            actions.push(Action::EnableRule(r.id, on));
                        }
                    });
                    row.col(|ui| { ui.label(r.weight.to_string()); });
                    row.col(|_| {});
                    row.col(|_| {});
                    if row.response().clicked() { app.new_rule.selected = Some(r.id); }
                });
            }
        });
}

fn add_form(app: &mut NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let mut choices: Vec<(AppKey, String)> =
        app.engine.apps.values().map(|a| (a.key.clone(), a.name.clone())).collect();
    choices.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    let f = &mut app.new_rule;
    egui::Frame::new().fill(theme::PANEL2).corner_radius(6.0).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("App");
            let sel = f.app.as_ref().and_then(|k| choices.iter().find(|c| &c.0 == k)).map(|c| c.1.clone());
            egui::ComboBox::from_id_salt("new-rule-app")
                .width(200.0)
                .selected_text(sel.unwrap_or_else(|| "Choose an app…".into()))
                .height(320.0)
                .show_ui(ui, |ui| {
                    for (k, n) in &choices {
                        ui.selectable_value(&mut f.app, Some(k.clone()), n);
                    }
                });
            ui.label("Rule");
            ui.selectable_value(&mut f.kind, NewKind::Limit, "Speed limit");
            ui.selectable_value(&mut f.kind, NewKind::Allow, "Allow");
            ui.selectable_value(&mut f.kind, NewKind::Deny, "Deny");
            ui.label("Direction");
            egui::ComboBox::from_id_salt("new-rule-dir")
                .width(80.0)
                .selected_text(f.dir.label())
                .show_ui(ui, |ui| {
                    for d in [Dir::In, Dir::Out, Dir::Both] {
                        ui.selectable_value(&mut f.dir, d, d.label());
                    }
                });
            if f.kind == NewKind::Limit {
                ui.add(egui::TextEdit::singleline(&mut f.value).desired_width(70.0));
                egui::ComboBox::from_id_salt("new-rule-unit")
                    .width(70.0)
                    .selected_text(format!("{}/s", f.unit.label()))
                    .show_ui(ui, |ui| {
                        for u in ByteUnit::ALL {
                            ui.selectable_value(&mut f.unit, u, format!("{}/s", u.label()));
                        }
                    });
            }
            if ui.button(RichText::new(if f.editing.is_some() { "Save changes" } else { "Add rule" }).strong()).clicked() {
                f.error = None;
                match &f.app {
                    None => f.error = Some("Choose an app first".into()),
                    Some(key) => {
                        let kind = match f.kind {
                            NewKind::Allow => Some(RuleKind::Firewall { action: FwAction::Allow }),
                            NewKind::Deny => Some(RuleKind::Firewall { action: FwAction::Deny }),
                            NewKind::Limit => match units::parse_limit(&f.value, f.unit) {
                                Ok(v) => Some(RuleKind::Limit { bytes_per_sec: v }),
                                Err(e) => {
                                    f.error = Some(e.to_string());
                                    None
                                }
                            },
                        };
                        if let Some(kind) = kind {
                            if let Some(id) = f.editing {
                                actions.push(Action::EditRule { id, key: key.clone(), dir: f.dir, kind });
                            } else {
                                actions.push(Action::AddRule { key: key.clone(), dir: f.dir, kind });
                            }
                            f.editor = false;
                        }
                    }
                }
            }
            if let Some(e) = &f.error {
                ui.colored_label(theme::DENY, e);
            }
        });
    });
}
