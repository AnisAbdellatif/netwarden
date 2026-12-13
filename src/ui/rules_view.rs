//! Rules view: every rule with an on/off switch, plus a form to add one.

use super::kit::{self, rt, Kind, Size, Tone};
use super::theme::{self, icon};
use super::{Action, NetWardenApp};
use eframe::egui::{self, Align, Layout, Sense};
use egui_extras::{Column, TableBuilder};
use std::cell::Cell;
use netcore::units::{self, ByteUnit};
use netcore::{AppKey, Dir, FwAction, Priority, RuleKind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NewKind {
    Limit,
    Allow,
    Deny,
    Priority,
}

pub struct NewRuleForm {
    app: Option<AppKey>,
    kind: NewKind,
    level: Priority,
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
        NewRuleForm {
            app: None,
            kind: NewKind::Limit,
            level: Priority::High,
            dir: Dir::In,
            value: "5".into(),
            unit: ByteUnit::Kilobyte,
            error: None,
            selected: None,
            editor: false,
            editing: None,
        }
    }
}

pub fn show(app: &mut NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let selected = app
        .engine
        .rules
        .rules
        .iter()
        .find(|r| Some(r.id) == app.new_rule.selected)
        .cloned();
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_space(theme::PAGE_INSET);
        if ui
            .add(kit::Button::new("Add rule", Kind::Primary).icon(icon::PLUS))
            .clicked()
        {
            app.new_rule.editor = true;
            app.new_rule.editing = None;
            app.new_rule.error = None;
        }
        let on = selected.is_some();
        if ui
            .add_enabled(on, kit::Button::new("Edit rule", Kind::Ghost).icon(icon::PENCIL_SIMPLE))
            .clicked()
        {
            if let Some(r) = &selected {
                start_edit(app, r);
            }
        }
        let key_delete = !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Delete) || (i.modifiers.command && i.key_pressed(egui::Key::Backspace)));
        if ui
            .add_enabled(on, kit::Button::new("Delete rule", Kind::Ghost).icon(icon::TRASH))
            .clicked()
            || (key_delete && on)
        {
            if let Some(r) = &selected {
                actions.push(Action::RemoveRule(r.id));
            }
            app.new_rule.selected = None;
        }
    });
    ui.add_space(8.0);
    if app.new_rule.editor {
        let ctx = ui.ctx().clone();
        add_form(app, &ctx, actions);
    }
    let status = app.engine.status();
    let mut notes: Vec<(Tone, String)> = Vec::new();
    for (feature, state, on) in [
        ("Blocking", &status.firewall, app.engine.rules.blocker_on),
        ("Speed limits", &status.limiter, app.engine.rules.limiter_on),
    ] {
        let reason = if !on {
            Some("turned off")
        } else {
            match state {
                netcore::FeatureState::NeedsAdmin => {
                    Some("restart as administrator to apply rules")
                }
                netcore::FeatureState::Unavailable(reason) => Some(reason.as_str()),
                _ => None,
            }
        };
        if let Some(reason) = reason {
            notes.push((Tone::Warning, format!("{feature}: {reason}")));
        }
    }
    if let Some(error) = &app.engine.last_error {
        notes.push((Tone::Danger, error.clone()));
    }
    if !notes.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(theme::PAGE_INSET);
            for (tone, text) in notes {
                kit::chip_icon(ui, icon::WARNING, &text, tone);
            }
        });
        ui.add_space(8.0);
    }

    let mut rules = app.engine.rules.rules.clone();
    rules.sort_by(|a, b| {
        a.app_name
            .to_lowercase()
            .cmp(&b.app_name.to_lowercase())
            .then(a.id.cmp(&b.id))
    });
    if rules.is_empty() {
        if kit::empty_state(
            ui,
            icon::LIST_CHECKS,
            "No rules yet",
            "Add one, or use the limit and block columns in Activity.",
            Some("Add rule"),
        ) {
            app.new_rule.editor = true;
            app.new_rule.editing = None;
            app.new_rule.error = None;
        }
        return;
    }
    let search = app.filter.to_lowercase();
    rules.retain(|r| {
        r.app_name.to_lowercase().contains(&search) || r.app_path.to_lowercase().contains(&search)
    });
    if rules.is_empty() {
        kit::empty_state(
            ui,
            icon::MAGNIFYING_GLASS,
            "No results",
            "No rule matches your search.",
            None,
        );
        return;
    }
    let mut edit = None;
    kit::table_style(ui);
    let xr = ui.clip_rect().x_range();
    TableBuilder::new(ui)
        .striped(false)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .resizable(true)
        .column(Column::initial(110.0).clip(true))
        .column(Column::initial(170.0).clip(true))
        .column(Column::initial(220.0).clip(true))
        .column(Column::initial(150.0))
        .column(Column::initial(120.0))
        .column(Column::initial(72.0))
        .column(Column::remainder().at_least(76.0))
        .min_scrolled_height(0.0)
        .header(theme::HEADER_H, |mut h| {
            for (t, a) in [
                ("Type", Align::Min),
                ("Applies to", Align::Min),
                ("For", Align::Min),
                ("Value", Align::Min),
                ("State", Align::Min),
                ("Weight", Align::Max),
                ("", Align::Min),
            ] {
                h.col(|ui| kit::table_header_label(ui, t, None, a));
            }
        })
        .body(|mut body| {
            for r in &rules {
                let sel = app.new_rule.selected == Some(r.id);
                body.row(theme::ROW_H, |mut row| {
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, true);
                        kit::table_cell(ui, |ui| {
                            let (t, tone) = match r.kind {
                                RuleKind::Limit { .. } => ("Speed limit", Tone::Accent),
                                RuleKind::Firewall {
                                    action: FwAction::Allow,
                                } => ("Allow", Tone::Success),
                                RuleKind::Firewall {
                                    action: FwAction::Deny,
                                } => ("Block", Tone::Danger),
                                RuleKind::Priority { .. } => ("Priority", Tone::Warning),
                            };
                            kit::chip(ui, t, tone);
                        });
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| {
                            let t = match r.kind {
                                RuleKind::Limit { .. } => r.dir.data_label().to_string(),
                                RuleKind::Firewall { action } => action.rule_label(r.dir),
                                RuleKind::Priority { .. } => "Download and upload".to_string(),
                            };
                            ui.add(egui::Label::new(egui::RichText::new(t).color(theme::TEXT_2)).truncate());
                        });
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| {
                            ui.add(egui::Label::new(egui::RichText::new(&r.app_name).color(theme::TEXT)).truncate())
                                .on_hover_text(&r.app_path);
                        });
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| match r.kind {
                            RuleKind::Priority { level } => {
                                ui.label(level.label());
                            }
                            RuleKind::Limit { bytes_per_sec } => {
                                let u = units::auto_unit(bytes_per_sec as f64, app.bits);
                                kit::mono_cell(
                                    ui,
                                    &format!("{} {}/s", units::limit_in_unit(bytes_per_sec, u), u.label()),
                                    false,
                                );
                            }
                            _ => {
                                kit::mono_cell(ui, "", false);
                            }
                        });
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| {
                            let mut on = r.enabled;
                            let ready = if r.is_limit() {
                                app.engine.rules.limiter_on && app.engine.status().limiter.is_ok()
                            } else {
                                app.engine.rules.blocker_on && app.engine.status().firewall.is_ok()
                            };
                            let state = if !on {
                                "Disabled"
                            } else if !ready {
                                "Inactive"
                            } else {
                                "Enabled"
                            };
                            if kit::checkbox(ui, &mut on, state).changed() {
                                actions.push(Action::EnableRule(r.id, on));
                            }
                        });
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| {
                            kit::num_cell(ui, r.weight.unsigned_abs() as u64, &r.weight.to_string(), true);
                        });
                    });
                    row.col(|ui| {
                        let hovered = kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| {
                            if hovered || sel {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                if ui
                                    .add(kit::IconButton::new(icon::PENCIL_SIMPLE).size(Size::Sm))
                                    .on_hover_text("Edit this rule")
                                    .clicked()
                                {
                                    edit = Some(r.id);
                                }
                                if ui
                                    .add(kit::IconButton::new(icon::TRASH).size(Size::Sm).danger())
                                    .on_hover_text("Delete this rule")
                                    .clicked()
                                {
                                    actions.push(Action::RemoveRule(r.id));
                                }
                            }
                        });
                    });
                    let resp = row.response();
                    if resp.clicked() {
                        app.new_rule.selected = Some(r.id);
                    }
                    resp.context_menu(|ui| {
                        ui.set_min_width(180.0);
                        if kit::menu_item(ui, Some(icon::PENCIL_SIMPLE), "Edit rule", None).clicked() {
                            edit = Some(r.id);
                            ui.close();
                        }
                        if kit::menu_item(ui, Some(icon::TRASH), "Delete rule", None).clicked() {
                            actions.push(Action::RemoveRule(r.id));
                            ui.close();
                        }
                    });
                });
            }
        });
    if let Some(r) = edit.and_then(|id| app.engine.rules.rules.iter().find(|r| r.id == id).cloned()) {
        start_edit(app, &r);
    }
}

/// Opens the rule window on an existing rule.
fn start_edit(app: &mut NetWardenApp, r: &netcore::Rule) {
    let f = &mut app.new_rule;
    f.app = Some(r.key());
    f.dir = r.dir;
    f.kind = match r.kind {
        RuleKind::Limit { bytes_per_sec } => {
            f.unit = units::auto_unit(bytes_per_sec as f64, app.bits);
            f.value = units::limit_in_unit(bytes_per_sec, f.unit);
            NewKind::Limit
        }
        RuleKind::Firewall {
            action: FwAction::Allow,
        } => NewKind::Allow,
        RuleKind::Firewall {
            action: FwAction::Deny,
        } => NewKind::Deny,
        RuleKind::Priority { level } => {
            f.level = level;
            NewKind::Priority
        }
    };
    f.selected = Some(r.id);
    f.editor = true;
    f.editing = Some(r.id);
    f.error = None;
}

/// Add / edit dialog. The footer only records the click; the validation and the Actions run after the modal.
fn add_form(app: &mut NetWardenApp, ctx: &egui::Context, actions: &mut Vec<Action>) {
    let mut choices: Vec<(AppKey, String)> = app
        .engine
        .apps
        .values()
        .map(|a| (a.key.clone(), a.name.clone()))
        .collect();
    choices.sort_by_key(|a| a.1.to_lowercase());
    let options: Vec<Option<AppKey>> = choices.iter().map(|c| Some(c.0.clone())).collect();
    let names: std::collections::HashMap<&AppKey, &String> = choices.iter().map(|c| (&c.0, &c.1)).collect();
    let f = &mut app.new_rule;
    let editing = f.editing.is_some();
    let submit = Cell::new(false);
    let cancel = Cell::new(false);
    let mut open = true;
    kit::Modal::new("rule-form", if editing { "Edit rule" } else { "Add rule" })
        .width(480.0)
        .footer(|ui| {
            if kit::button(ui, if editing { "Save changes" } else { "Add rule" }, Kind::Primary).clicked() {
                submit.set(true);
            }
            if kit::button(ui, "Cancel", Kind::Ghost).clicked() {
                cancel.set(true);
            }
        })
        .show(ctx, &mut open, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let field = |ui: &mut egui::Ui, label: &str| {
                ui.add_space(6.0);
                ui.label(rt::small(label).color(theme::TEXT_2));
            };
            field(ui, "Application");
            ui.add(kit::Select::new("new-rule-app", &mut f.app, &options, |o| match o {
                Some(k) => names.get(k).map_or_else(|| k.clone(), |n| (*n).clone()),
                None => "Choose an app…".to_string(),
            })
            .width(432.0));
            field(ui, "Rule");
            let kinds = [
                (NewKind::Limit, "Speed limit"),
                (NewKind::Allow, "Allow"),
                (NewKind::Deny, "Block"),
                (NewKind::Priority, "Priority"),
            ];
            kit::segmented(ui, &mut f.kind, &kinds);
            // Limits act on data (download/upload); allow/block on connections, which carry
            // data both ways: "internet access" = connections the app opens.
            let kind = f.kind;
            let dir_label = move |d: &Dir| match kind {
                NewKind::Limit => d.data_label().to_string(),
                NewKind::Allow => FwAction::Allow.rule_label(*d),
                NewKind::Deny => FwAction::Deny.rule_label(*d),
                NewKind::Priority => String::new(),
            };
            if f.kind == NewKind::Priority {
                f.dir = Dir::Both;
                field(ui, "Level");
                ui.add(kit::Select::new("new-rule-level", &mut f.level, &Priority::ALL, |l| l.label().to_string())
                    .width(432.0));
            } else {
                field(ui, "Applies to");
                ui.add(kit::Select::new("new-rule-dir", &mut f.dir, &[Dir::Out, Dir::In, Dir::Both], dir_label)
                    .width(432.0));
            }
            if f.kind == NewKind::Limit {
                field(ui, "Limit");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add(
                        kit::TextField::new(&mut f.value)
                            .width(120.0)
                            .mono(true)
                            .error(f.error.is_some()),
                    );
                    ui.add(kit::Select::new("new-rule-unit", &mut f.unit, &ByteUnit::ALL, |u| format!("{}/s", u.label()))
                        .width(100.0));
                });
            }
            if let Some(e) = &f.error {
                ui.add_space(4.0);
                ui.label(rt::small(e).color(theme::DANGER));
            }
        });
    if !open || cancel.get() {
        f.editor = false;
        return;
    }
    if submit.get() {
        f.error = None;
        match &f.app {
            None => f.error = Some("Choose an app first".into()),
            Some(key) => {
                let kind = match f.kind {
                    NewKind::Allow => Some(RuleKind::Firewall {
                        action: FwAction::Allow,
                    }),
                    NewKind::Deny => Some(RuleKind::Firewall {
                        action: FwAction::Deny,
                    }),
                    NewKind::Priority => Some(RuleKind::Priority { level: f.level }),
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
                        actions.push(Action::EditRule {
                            id,
                            key: key.clone(),
                            dir: f.dir,
                            kind,
                        });
                    } else {
                        actions.push(Action::AddRule {
                            key: key.clone(),
                            dir: f.dir,
                            kind,
                        });
                    }
                    f.editor = false;
                }
            }
        }
    }
}
