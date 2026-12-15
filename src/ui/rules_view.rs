//! Rules page: engine rules and quotas in one table (type filter, weight steppers), plus the add / edit form.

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
    Quota,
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
    pub filter: RuleFilter,
    sort: RuleSort,
    sort_desc: bool,
    selected_quota: Option<AppKey>,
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
            filter: RuleFilter::All,
            sort: RuleSort::App,
            sort_desc: false,
            selected_quota: None,
        }
    }
}

/// The Rules page's type filter.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum RuleFilter {
    #[default]
    All,
    Block,
    Limit,
    Priority,
    Quota,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum RuleSort {
    #[default]
    App,
    Type,
    Weight,
}

/// A table line: an engine rule, or an app's quota (kept in views.json, not in the engine).
enum Item {
    Rule(netcore::Rule),
    Quota(AppKey, u64),
}

impl Item {
    /// Order of the Type column.
    fn rank(&self) -> u8 {
        match self {
            Item::Rule(r) => match r.kind {
                RuleKind::Limit { .. } => 0,
                RuleKind::Firewall { action: FwAction::Allow } => 1,
                RuleKind::Firewall { action: FwAction::Deny } => 2,
                RuleKind::Priority { .. } => 3,
            },
            Item::Quota(..) => 4,
        }
    }
}

fn rule_type(r: &netcore::Rule) -> (&'static str, Tone) {
    match r.kind {
        RuleKind::Limit { .. } => ("Speed limit", Tone::Accent),
        RuleKind::Firewall { action: FwAction::Allow } => ("Allow", Tone::Success),
        RuleKind::Firewall { action: FwAction::Deny } => ("Block", Tone::Danger),
        RuleKind::Priority { .. } => ("Priority", Tone::Warning),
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
    let quota_selected = app
        .new_rule
        .selected_quota
        .clone()
        .filter(|k| app.views.quotas().contains_key(k));
    let on = selected.is_some() || quota_selected.is_some();
    let search = app.filter.to_lowercase();
    let apps = &app.engine.apps;
    let quota_name = |k: &AppKey| apps.get(k).map_or_else(|| k.clone(), |a| a.name.clone());

    // Every line, then the ones the filter and search keep.
    let mut all: Vec<Item> = app.engine.rules.rules.iter().cloned().map(Item::Rule).collect();
    all.extend(app.views.quotas().iter().filter(|(_, b)| **b > 0).map(|(k, b)| Item::Quota(k.clone(), *b)));
    let matches = |it: &Item| match it {
        Item::Rule(r) => r.app_name.to_lowercase().contains(&search) || r.app_path.to_lowercase().contains(&search),
        Item::Quota(k, _) => quota_name(k).to_lowercase().contains(&search) || k.to_lowercase().contains(&search),
    };
    let in_filter = |f: RuleFilter, it: &Item| match (f, it) {
        (RuleFilter::All, _) => true,
        (RuleFilter::Block, Item::Rule(r)) => r.is_fw(),
        (RuleFilter::Limit, Item::Rule(r)) => r.is_limit(),
        (RuleFilter::Priority, Item::Rule(r)) => r.is_priority(),
        (RuleFilter::Quota, Item::Quota(..)) => true,
        _ => false,
    };
    let total = all.len();
    let filters = [RuleFilter::All, RuleFilter::Block, RuleFilter::Limit, RuleFilter::Priority, RuleFilter::Quota];
    let names = ["All", "Block", "Limit", "Priority", "Quota"];
    let labels: Vec<String> = filters
        .iter()
        .zip(names)
        .map(|(f, n)| format!("{n} {}", all.iter().filter(|it| in_filter(*f, it)).count()))
        .collect();
    let filter = app.new_rule.filter;
    let (sort, desc) = (app.new_rule.sort, app.new_rule.sort_desc);
    let mut items: Vec<Item> = all.into_iter().filter(|it| in_filter(filter, it) && matches(it)).collect();
    let name_of = |it: &Item| match it {
        Item::Rule(r) => r.app_name.to_lowercase(),
        Item::Quota(k, _) => quota_name(k).to_lowercase(),
    };
    let id_of = |it: &Item| if let Item::Rule(r) = it { r.id } else { u64::MAX };
    items.sort_by(|a, b| {
        let o = match sort {
            RuleSort::App => name_of(a).cmp(&name_of(b)),
            RuleSort::Type => a.rank().cmp(&b.rank()),
            RuleSort::Weight => weight(a).cmp(&weight(b)),
        };
        (if desc { o.reverse() } else { o })
            .then_with(|| name_of(a).cmp(&name_of(b)))
            .then_with(|| id_of(a).cmp(&id_of(b)))
    });

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_space(theme::PAGE_INSET);
        let mut f = filter;
        let opts: Vec<(RuleFilter, &str)> = filters.iter().copied().zip(labels.iter().map(String::as_str)).collect();
        if kit::segmented(ui, &mut f, &opts).changed() {
            app.new_rule.filter = f;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(theme::PAGE_INSET);
            let key_delete = !ui.ctx().egui_wants_keyboard_input()
                && ui.input(|i| i.key_pressed(egui::Key::Delete) || (i.modifiers.command && i.key_pressed(egui::Key::Backspace)));
            if ui.add_enabled(on, kit::Button::new("Delete rule", Kind::Ghost).icon(icon::TRASH)).clicked() || (key_delete && on) {
                if let Some(r) = &selected {
                    actions.push(Action::RemoveRule(r.id));
                }
                if let Some(k) = &quota_selected {
                    let dir = app.engine.config_dir().to_path_buf();
                    app.views.remove_quota(k, &dir);
                }
                app.new_rule.selected = None;
                app.new_rule.selected_quota = None;
            }
            if ui.add_enabled(on, kit::Button::new("Edit rule", Kind::Ghost).icon(icon::PENCIL_SIMPLE)).clicked() {
                if let Some(r) = &selected {
                    start_edit(app, r);
                }
                if let Some(k) = &quota_selected {
                    app.views.open_quota(Some(k.clone()));
                }
            }
            if ui.add(kit::Button::new("Add rule", Kind::Primary).icon(icon::PLUS)).clicked() {
                app.new_rule.editor = true;
                app.new_rule.editing = None;
                app.new_rule.error = None;
            }
        });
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
                netcore::FeatureState::NeedsAdmin => Some("restart as administrator to apply rules"),
                netcore::FeatureState::Unavailable(reason) => Some(reason.as_str()),
                _ => None,
            }
        };
        if let Some(reason) = reason {
            notes.push((Tone::Warning, format!("{feature}: {reason}")));
        }
    }
    if filter == RuleFilter::Priority && !app.engine.rules.limiter_on {
        notes.push((Tone::Warning, "Priority works through the Limiter; switch the Limiter on to use it.".into()));
    }
    if let Some(error) = &app.engine.last_error {
        notes.push((Tone::Danger, error.clone()));
    }
    if let Some(error) = app.views.error() {
        notes.push((Tone::Danger, error.to_string()));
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
    match filter {
        RuleFilter::Block => blocker_strip(app, ui, actions),
        RuleFilter::Priority => {
            ui.horizontal(|ui| {
                ui.add_space(theme::PAGE_INSET);
                let held = app.engine.priority_caps.len();
                if app.engine.rules.limiter_on && held > 0 {
                    kit::small(ui, &format!("{held} app(s) slowed right now for higher-priority apps."));
                }
                if kit::button_icon(ui, icon::GEAR_SIX, "Connection speed…", Kind::Ghost).clicked() {
                    let mut dialog = super::settings_dialog::SettingsDialog::new(app);
                    dialog.page = super::settings_dialog::PRIORITIES_PAGE;
                    app.settings_dialog = Some(dialog);
                }
            });
            ui.add_space(8.0);
        }
        RuleFilter::Quota => {
            ui.horizontal(|ui| {
                ui.add_space(theme::PAGE_INSET);
                kit::small(ui, "Usage only: quotas do not block traffic or reset on a schedule.");
            });
            ui.add_space(8.0);
        }
        _ => {}
    }

    if items.is_empty() {
        let (ic, title, body) = if !search.is_empty() {
            (icon::MAGNIFYING_GLASS, "No results", "No rule matches your search.")
        } else if total == 0 {
            (icon::LIST_CHECKS, "No rules yet", "Add one, or use the limit and block columns in Activity.")
        } else {
            (icon::LIST_CHECKS, "Nothing here", "No rules of this type yet.")
        };
        if kit::empty_state(ui, ic, title, body, (total == 0 && search.is_empty()).then_some("Add rule")) {
            app.new_rule.editor = true;
            app.new_rule.editing = None;
            app.new_rule.error = None;
        }
        return;
    }
    let (mut edit, mut edit_quota, mut del_quota) = (None, None, None);
    let mut resort = None;
    let bits = app.bits;
    kit::table_style(ui);
    let xr = ui.clip_rect().x_range();
    TableBuilder::new(ui)
        .striped(false)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .resizable(true)
        .column(Column::initial(110.0).clip(true))
        .column(Column::initial(170.0).clip(true))
        .column(Column::initial(200.0).clip(true))
        .column(Column::initial(160.0).clip(true))
        .column(Column::initial(200.0).clip(true))
        .column(Column::initial(112.0).at_least(104.0))
        .column(Column::remainder().at_least(76.0))
        .min_scrolled_height(0.0)
        .header(theme::HEADER_H, |mut h| {
            for (t, by) in [
                ("Type", Some(RuleSort::Type)),
                ("Applies to", None),
                ("For", Some(RuleSort::App)),
                ("Value", None),
                ("State", None),
                ("Weight", Some(RuleSort::Weight)),
                ("", None),
            ] {
                let dir = by.filter(|b| *b == sort).map(|_| !desc);
                let (_, resp) = h.col(|ui| kit::table_header_label(ui, t, dir, Align::Min));
                if let (Some(by), true) = (by, resp.on_hover_text("Click to sort; click again to reverse").clicked()) {
                    resort = Some(by);
                }
            }
        })
        .body(|mut body| {
            for it in &items {
                let sel = match it {
                    Item::Rule(r) => app.new_rule.selected == Some(r.id),
                    Item::Quota(k, _) => app.new_rule.selected_quota.as_ref() == Some(k),
                };
                body.row(theme::ROW_H, |mut row| {
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, true);
                        kit::table_cell(ui, |ui| {
                            let (t, tone) = match it {
                                Item::Rule(r) => rule_type(r),
                                Item::Quota(..) => ("Quota", Tone::Neutral),
                            };
                            kit::chip(ui, t, tone);
                        });
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| {
                            let t = match it {
                                Item::Rule(r) => match r.kind {
                                    RuleKind::Limit { .. } => r.dir.data_label().to_string(),
                                    RuleKind::Firewall { action } => action.rule_label(r.dir),
                                    RuleKind::Priority { .. } => "Download and upload".to_string(),
                                },
                                Item::Quota(..) => "Total data".to_string(),
                            };
                            ui.add(egui::Label::new(egui::RichText::new(t).color(theme::TEXT_2)).truncate());
                        });
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| {
                            let (name, path) = match it {
                                Item::Rule(r) => (r.app_name.clone(), r.app_path.clone()),
                                Item::Quota(k, _) => (app.engine.apps.get(k).map_or_else(|| k.clone(), |a| a.name.clone()), k.clone()),
                            };
                            ui.add(egui::Label::new(egui::RichText::new(name).color(theme::TEXT)).truncate())
                                .on_hover_text(path);
                        });
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| match it {
                            Item::Rule(r) => match r.kind {
                                RuleKind::Priority { level } => {
                                    ui.label(level.label());
                                }
                                RuleKind::Limit { bytes_per_sec } => {
                                    let u = units::auto_unit(bytes_per_sec as f64, bits);
                                    kit::mono_cell(ui, &format!("{} {}/s", units::limit_in_unit(bytes_per_sec, u), u.label()), false);
                                }
                                _ => {
                                    kit::mono_cell(ui, "", false);
                                }
                            },
                            Item::Quota(k, budget) => match app.engine.apps.get(k) {
                                Some(a) => {
                                    let used = a.total_in.saturating_add(a.total_out);
                                    let text = format!("{} / {}", units::format_bytes(used as f64, bits), units::format_bytes(*budget as f64, bits));
                                    kit::mono_cell(ui, &text, false);
                                }
                                None => {
                                    kit::mono_cell(ui, &units::format_bytes(*budget as f64, bits), false);
                                }
                            },
                        });
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| match it {
                            Item::Rule(r) => {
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
                                // A heavier rule decides the same traffic differently.
                                if let (true, RuleKind::Firewall { action }) = (r.enabled, r.kind) {
                                    let dirs = if r.dir == Dir::Both { vec![Dir::In, Dir::Out] } else { vec![r.dir] };
                                    let key = r.key();
                                    if dirs.into_iter().any(|d| app.engine.rules.effective_fw(&key, d) != Some(action)) {
                                        kit::chip(ui, "Overridden", Tone::Warning)
                                            .on_hover_text("A rule with a higher weight decides this traffic");
                                    }
                                }
                            }
                            Item::Quota(k, budget) => {
                                let reached = app
                                    .engine
                                    .apps
                                    .get(k)
                                    .is_some_and(|a| a.total_in.saturating_add(a.total_out) >= *budget);
                                if reached {
                                    kit::chip(ui, "Budget reached", Tone::Danger);
                                } else {
                                    kit::mono_cell(ui, "", false);
                                }
                            }
                        });
                    });
                    row.col(|ui| {
                        kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| match it {
                            Item::Rule(r) => {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                let mut w = r.weight;
                                if ui.add(kit::IconButton::new(icon::MINUS).size(Size::Sm)).on_hover_text("Lower weight").clicked() {
                                    w = w.saturating_sub(1);
                                }
                                ui.add_sized([28.0, 20.0], egui::Label::new(rt::num(r.weight.to_string())).selectable(false))
                                    .on_hover_text("Rule weight: higher weights take precedence when an app has overlapping rules of the same type");
                                if ui.add(kit::IconButton::new(icon::PLUS).size(Size::Sm)).on_hover_text("Raise weight").clicked() {
                                    w = w.saturating_add(1);
                                }
                                if w != r.weight {
                                    actions.push(Action::SetRuleWeight(r.id, w));
                                }
                            }
                            Item::Quota(..) => {
                                kit::mono_cell(ui, "", false);
                            }
                        });
                    });
                    row.col(|ui| {
                        let hovered = kit::table_row_bg(ui, xr, sel, false);
                        kit::table_cell(ui, |ui| {
                            if hovered || sel {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                if ui.add(kit::IconButton::new(icon::PENCIL_SIMPLE).size(Size::Sm)).on_hover_text("Edit this rule").clicked() {
                                    match it {
                                        Item::Rule(r) => edit = Some(r.id),
                                        Item::Quota(k, _) => edit_quota = Some(k.clone()),
                                    }
                                }
                                if ui.add(kit::IconButton::new(icon::TRASH).size(Size::Sm).danger()).on_hover_text("Delete this rule").clicked() {
                                    match it {
                                        Item::Rule(r) => actions.push(Action::RemoveRule(r.id)),
                                        Item::Quota(k, _) => del_quota = Some(k.clone()),
                                    }
                                }
                            }
                        });
                    });
                    let resp = row.response();
                    if resp.clicked() {
                        match it {
                            Item::Rule(r) => {
                                app.new_rule.selected = Some(r.id);
                                app.new_rule.selected_quota = None;
                            }
                            Item::Quota(k, _) => {
                                app.new_rule.selected = None;
                                app.new_rule.selected_quota = Some(k.clone());
                            }
                        }
                    }
                    resp.context_menu(|ui| {
                        ui.set_min_width(180.0);
                        if kit::menu_item(ui, Some(icon::PENCIL_SIMPLE), "Edit rule", None).clicked() {
                            match it {
                                Item::Rule(r) => edit = Some(r.id),
                                Item::Quota(k, _) => edit_quota = Some(k.clone()),
                            }
                            ui.close();
                        }
                        if kit::menu_item(ui, Some(icon::TRASH), "Delete rule", None).clicked() {
                            match it {
                                Item::Rule(r) => actions.push(Action::RemoveRule(r.id)),
                                Item::Quota(k, _) => del_quota = Some(k.clone()),
                            }
                            ui.close();
                        }
                    });
                });
            }
        });
    if let Some(by) = resort {
        let f = &mut app.new_rule;
        if f.sort == by {
            f.sort_desc = !f.sort_desc;
        } else {
            (f.sort, f.sort_desc) = (by, by == RuleSort::Weight);
        }
    }
    if let Some(r) = edit.and_then(|id| app.engine.rules.rules.iter().find(|r| r.id == id).cloned()) {
        start_edit(app, &r);
    }
    if let Some(k) = edit_quota {
        app.views.open_quota(Some(k));
    }
    if let Some(k) = del_quota {
        let dir = app.engine.config_dir().to_path_buf();
        app.views.remove_quota(&k, &dir);
    }
}

fn weight(it: &Item) -> i32 {
    if let Item::Rule(r) = it { r.weight } else { 0 }
}

/// Block filter: Blocker status and its on/off switch (also in the sidebar), plus what this version can do.
fn blocker_strip(app: &NetWardenApp, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let on = app.engine.rules.blocker_on;
    let ready = app.engine.status().firewall.is_ok();
    let (tone, status) = match (on, ready) {
        (true, true) => (Tone::Success, "Blocker is on: block rules are enforced."),
        (true, false) => (Tone::Warning, "Blocker is on, but enforcement is unavailable. See Status."),
        (false, _) => (Tone::Neutral, "Blocker is off: block rules are kept but not enforced."),
    };
    ui.horizontal(|ui| {
        ui.add_space(theme::PAGE_INSET);
        kit::chip(ui, if on { "On" } else { "Off" }, tone);
        ui.label(rt::body_2(status));
        let kind = if on { Kind::Secondary } else { Kind::Primary };
        if kit::button(ui, if on { "Turn off" } else { "Turn on" }, kind).clicked() {
            actions.push(Action::SetBlocker(!on));
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(theme::PAGE_INSET);
        ui.label(
            rt::small("This version blocks by application; zone blocking and prompt requests are unavailable. Higher rule weights take precedence.")
                .color(theme::TEXT_3),
        );
    });
    ui.add_space(8.0);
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
            let mut kinds = vec![
                (NewKind::Limit, "Speed limit"),
                (NewKind::Allow, "Allow"),
                (NewKind::Deny, "Block"),
                (NewKind::Priority, "Priority"),
            ];
            if !editing {
                kinds.push((NewKind::Quota, "Quota"));
            }
            kit::segmented(ui, &mut f.kind, &kinds);
            // Limits act on data (download/upload); allow/block on connections, which carry
            // data both ways: "internet access" = connections the app opens.
            let kind = f.kind;
            let dir_label = move |d: &Dir| match kind {
                NewKind::Limit => d.data_label().to_string(),
                NewKind::Allow => FwAction::Allow.rule_label(*d),
                NewKind::Deny => FwAction::Deny.rule_label(*d),
                NewKind::Priority | NewKind::Quota => String::new(),
            };
            if f.kind == NewKind::Quota {
                f.dir = Dir::Both;
                ui.add_space(4.0);
                ui.label(rt::small("A usage budget for this app; you set it in the next step. Quotas do not block traffic.").color(theme::TEXT_3));
            } else if f.kind == NewKind::Priority {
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
    let mut route_quota = None;
    if submit.get() {
        f.error = None;
        match &f.app {
            None => f.error = Some("Choose an app first".into()),
            Some(key) if f.kind == NewKind::Quota => {
                route_quota = Some(key.clone());
                f.editor = false;
            }
            Some(key) => {
                let kind = match f.kind {
                    NewKind::Allow => Some(RuleKind::Firewall {
                        action: FwAction::Allow,
                    }),
                    NewKind::Deny => Some(RuleKind::Firewall {
                        action: FwAction::Deny,
                    }),
                    NewKind::Quota => None,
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
    if let Some(key) = route_quota {
        app.views.open_quota(Some(key));
    }
}
