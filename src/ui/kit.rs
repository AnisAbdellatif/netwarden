//! Widget kit: every interactive element is painted here (allocate + painter), never by stock egui.
//! Spec: docs/design/ui-redesign.md ("Widget kit"). Disabled = the ui's 40% opacity, no hover.
//! Tooltips are added by callers with `.on_hover_text`. Icons are `theme::icon::NAME` (Phosphor Regular).

// The pages adopt the kit in the next phase; until then most of it is unused.
#![allow(dead_code)]

use super::theme::*;
use eframe::egui::{
    self, epaint::RectShape, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Layout,
    Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, UiBuilder,
    Vec2, Widget, WidgetInfo, Role,
};
use std::sync::Arc;

// ---------------------------------------------------------------- helpers

/// Dev aid for the gallery: pretend a widget is hovered or keyboard-focused (a screenshot has no pointer).
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Force {
    #[default]
    None,
    Hover,
    Focus,
}

/// Sets the forced state for the widgets drawn next (until set to `Force::None`).
pub fn force(ctx: &egui::Context, f: Force) {
    ctx.data_mut(|d| d.insert_temp(Id::NULL.with("kit_force"), f));
}

fn forced(ui: &Ui) -> Force {
    if ui.is_enabled() {
        ui.data(|d| d.get_temp(Id::NULL.with("kit_force")))
            .unwrap_or_default()
    } else {
        Force::None
    }
}

/// Last input was the keyboard (so a focus ring is worth showing).
fn keyboard_mode(ctx: &egui::Context) -> bool {
    let seen = ctx.input(|i| {
        i.events.iter().rev().find_map(|e| match e {
            egui::Event::Key { pressed: true, .. } => Some(true),
            egui::Event::PointerButton { pressed: true, .. } => Some(false),
            _ => None,
        })
    });
    ctx.data_mut(|d| {
        let k = d.get_temp_mut_or(Id::NULL.with("kit_kb"), false);
        if let Some(s) = seen {
            *k = s;
        }
        *k
    })
}

fn cr(r: u8) -> CornerRadius {
    CornerRadius::same(r)
}

fn tint(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8)
}

fn lighten(c: Color32, t: f32) -> Color32 {
    c.lerp_to_gamma(Color32::WHITE, t)
}

/// Hover/press/focus of one control, with the 0.12 s hover animation.
struct St {
    hover: bool,
    press: bool,
    focus: bool,
    t: f32,
}

fn state(ui: &Ui, resp: &Response) -> St {
    let f = forced(ui);
    let hover = resp.hovered() || f == Force::Hover;
    let focus =
        f == Force::Focus || (resp.has_focus() && ui.is_enabled() && keyboard_mode(ui.ctx()));
    St {
        hover,
        press: resp.is_pointer_button_down_on(),
        focus,
        t: ui
            .ctx()
            .animate_bool_with_time(resp.id.with("hv"), hover, 0.12),
    }
}

fn focus_ring(ui: &Ui, rect: Rect, radius: u8) {
    ui.painter().rect_stroke(
        rect.expand(2.0),
        cr(radius + 2),
        Stroke::new(2.0, tint(ACCENT, 0.6)),
        StrokeKind::Inside,
    );
}

fn galley(ui: &Ui, text: &str, font: FontId) -> Arc<egui::Galley> {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
}

/// Paints `g` with its left edge at `x`, vertically centred on `cy`.
fn put(ui: &Ui, g: &Arc<egui::Galley>, x: f32, cy: f32, color: Color32) {
    ui.painter()
        .galley(Pos2::new(x, cy - g.size().y / 2.0), g.clone(), color);
}

fn icon_font(size: f32) -> FontId {
    FontId::proportional(size)
}

fn clickable(resp: Response) -> Response {
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

// ---------------------------------------------------------------- type helpers

/// `RichText` builders for the type styles, for use inside other widgets.
pub mod rt {
    use super::*;
    pub fn page_title(s: impl Into<String>) -> RichText {
        RichText::new(s).text_style(ts_page_title()).color(TEXT)
    }
    pub fn title(s: impl Into<String>) -> RichText {
        RichText::new(s).text_style(ts_title()).color(TEXT)
    }
    pub fn body_2(s: impl Into<String>) -> RichText {
        RichText::new(s).text_style(ts_body_2()).color(TEXT_2)
    }
    pub fn small(s: impl Into<String>) -> RichText {
        RichText::new(s).text_style(TextStyle::Small).color(TEXT_2)
    }
    /// 11 px, uppercase, +0.6 letter spacing, TEXT_3.
    pub fn caption(s: impl AsRef<str>) -> RichText {
        RichText::new(s.as_ref().to_uppercase())
            .text_style(ts_caption())
            .extra_letter_spacing(0.6)
            .color(TEXT_3)
    }
    /// Monospace 12 for numbers.
    pub fn num(s: impl Into<String>) -> RichText {
        RichText::new(s).text_style(ts_num()).color(TEXT)
    }
}

fn label(ui: &mut Ui, text: RichText) -> Response {
    ui.add(egui::Label::new(text).selectable(false))
}
/// Page title (18, TEXT).
pub fn page_title(ui: &mut Ui, s: &str) -> Response {
    label(ui, rt::page_title(s))
}
/// Dialog / inspector title (15, TEXT).
pub fn title(ui: &mut Ui, s: &str) -> Response {
    label(ui, rt::title(s))
}
/// Secondary body text (13, TEXT_2).
pub fn body_2(ui: &mut Ui, s: &str) -> Response {
    label(ui, rt::body_2(s))
}
/// Descriptions and tooltips (12, TEXT_2).
pub fn small(ui: &mut Ui, s: &str) -> Response {
    label(ui, rt::small(s))
}
/// Column headers and section labels (11, uppercase, TEXT_3).
pub fn caption(ui: &mut Ui, s: &str) -> Response {
    label(ui, rt::caption(s))
}
/// Monospace number text (12, TEXT).
pub fn num(ui: &mut Ui, s: &str) -> Response {
    label(ui, rt::num(s))
}

// ---------------------------------------------------------------- button

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Secondary,
    Ghost,
    Danger,
    /// Ghost that turns red (inspector "Delete rules", "Kill connections").
    DangerGhost,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Size {
    Sm,
    Md,
    Lg,
}

impl Size {
    fn h(self) -> f32 {
        match self {
            Size::Sm => H_SM,
            Size::Md => H_MD,
            Size::Lg => H_LG,
        }
    }
}

/// Text button with optional leading icon; build with `Button::new(..)`, or use `button`/`button_icon`.
pub struct Button<'a> {
    label: &'a str,
    icon: Option<Icon>,
    kind: Kind,
    size: Size,
    min_w: f32,
}

impl<'a> Button<'a> {
    pub fn new(label: &'a str, kind: Kind) -> Self {
        Self {
            label,
            icon: None,
            kind,
            size: Size::Md,
            min_w: 0.0,
        }
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }
    pub fn min_width(mut self, w: f32) -> Self {
        self.min_w = w;
        self
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let sm = self.size == Size::Sm;
        let font = FontId::proportional(if sm { 12.0 } else { 13.0 });
        let lg = (!self.label.is_empty()).then(|| galley(ui, self.label, font));
        let ig = self.icon.map(|i| galley(ui, i, icon_font(16.0)));
        let pad = if sm { 10.0 } else { 12.0 };
        let gap = if lg.is_some() && ig.is_some() {
            6.0
        } else {
            0.0
        };
        let content =
            lg.as_ref().map_or(0.0, |g| g.size().x) + ig.as_ref().map_or(0.0, |g| g.size().x) + gap;
        let size = Vec2::new((content + 2.0 * pad).max(self.min_w), self.size.h());
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let resp = clickable(resp);
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), self.label));
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let s = state(ui, &resp);
        let p = ui.painter();
        let (fill, stroke, fg) = match self.kind {
            Kind::Primary => (
                ACCENT.lerp_to_gamma(ACCENT_HOVER, s.t),
                Stroke::NONE,
                Color32::WHITE,
            ),
            Kind::Secondary => (
                BG_CONTROL.lerp_to_gamma(lighten(BG_CONTROL, 0.06), s.t),
                Stroke::new(1.0, BORDER),
                TEXT,
            ),
            Kind::Ghost => (
                HOVER.gamma_multiply(s.t),
                Stroke::NONE,
                TEXT_2.lerp_to_gamma(TEXT, s.t),
            ),
            Kind::Danger => (tint(DANGER, 0.14 + 0.08 * s.t), Stroke::NONE, DANGER),
            Kind::DangerGhost => (tint(DANGER, 0.14 * s.t), Stroke::NONE, DANGER),
        };
        p.rect_filled(rect, cr(R_MD), fill);
        if s.press {
            p.rect_filled(rect, cr(R_MD), PRESSED);
        }
        if stroke != Stroke::NONE {
            p.rect_stroke(rect, cr(R_MD), stroke, StrokeKind::Inside);
        }
        let mut x = rect.center().x - content / 2.0;
        if let Some(g) = &ig {
            put(ui, g, x, rect.center().y, fg);
            x += g.size().x + gap;
        }
        if let Some(g) = &lg {
            put(ui, g, x, rect.center().y, fg);
        }
        if s.focus {
            focus_ring(ui, rect, R_MD);
        }
        resp
    }
}

/// Text button, height H_MD.
pub fn button(ui: &mut Ui, label: &str, kind: Kind) -> Response {
    ui.add(Button::new(label, kind))
}

/// Text button with a leading icon.
pub fn button_icon(ui: &mut Ui, icon: Icon, label: &str, kind: Kind) -> Response {
    ui.add(Button::new(label, kind).icon(icon))
}

/// Square ghost icon button; `.selected(true)` = PRESSED fill + ACCENT icon, `.danger()` = red fill on hover (window close).
pub struct IconButton {
    icon: Icon,
    size: Size,
    selected: bool,
    danger: bool,
}

impl IconButton {
    pub fn new(icon: Icon) -> Self {
        Self {
            icon,
            size: Size::Md,
            selected: false,
            danger: false,
        }
    }
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

impl Widget for IconButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(self.size.h()), Sense::click());
        let resp = clickable(resp);
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), self.icon));
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let s = state(ui, &resp);
        let p = ui.painter();
        if self.selected {
            p.rect_filled(rect, cr(R_MD), PRESSED);
        }
        let (fg, hover_fill) = if self.danger {
            (
                TEXT_2.lerp_to_gamma(Color32::WHITE, s.t),
                DANGER.gamma_multiply(s.t),
            )
        } else if self.selected {
            (ACCENT, HOVER.gamma_multiply(s.t))
        } else {
            (TEXT_2.lerp_to_gamma(TEXT, s.t), HOVER.gamma_multiply(s.t))
        };
        p.rect_filled(rect, cr(R_MD), hover_fill);
        if s.press && !self.danger {
            p.rect_filled(rect, cr(R_MD), PRESSED);
        }
        let g = galley(ui, self.icon, icon_font(16.0));
        put(
            ui,
            &g,
            rect.center().x - g.size().x / 2.0,
            rect.center().y,
            fg,
        );
        if s.focus {
            focus_ring(ui, rect, R_MD);
        }
        resp
    }
}

/// Ghost icon button, H_MD square.
pub fn icon_button(ui: &mut Ui, icon: Icon) -> Response {
    ui.add(IconButton::new(icon))
}

// ---------------------------------------------------------------- switch, checkbox

fn switch_inner(ui: &mut Ui, on: &mut bool, text: Option<(&str, bool)>) -> Response {
    let lg = text.map(|(t, _)| galley(ui, t, FontId::proportional(13.0)));
    let lw = lg.as_ref().map_or(0.0, |g| g.size().x + 10.0);
    let (rect, mut resp) =
        ui.allocate_exact_size(Vec2::new(32.0 + lw, 18.0_f32.max(H_MD)), Sense::click());
    let resp_c = clickable(resp.clone());
    if resp_c.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp.widget_info(|| {
        WidgetInfo::selected(
            Role::CheckBox,
            ui.is_enabled(),
            *on,
            text.map_or("", |t| t.0),
        )
    });
    let left = text.is_some_and(|t| t.1);
    let track = Rect::from_min_size(
        Pos2::new(
            if left {
                rect.right() - 32.0
            } else {
                rect.left()
            },
            rect.center().y - 9.0,
        ),
        Vec2::new(32.0, 18.0),
    );
    if ui.is_rect_visible(rect) {
        let s = state(ui, &resp_c);
        let t_on = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("on"), *on, 0.12);
        let p = ui.painter();
        let col = TRACK_OFF.lerp_to_gamma(ACCENT, t_on);
        p.rect_filled(track, cr(9), col.lerp_to_gamma(Color32::WHITE, 0.08 * s.t));
        let kx = egui::lerp((track.left() + 9.0)..=(track.right() - 9.0), t_on);
        p.circle_filled(Pos2::new(kx, track.center().y), 7.0, Color32::WHITE);
        if let Some(g) = &lg {
            let x = if left {
                rect.left()
            } else {
                track.right() + 10.0
            };
            put(ui, g, x, rect.center().y, TEXT);
        }
        if s.focus {
            focus_ring(ui, track, 9);
        }
    }
    resp
}

/// 32x18 toggle; the setting-row control.
pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    switch_inner(ui, on, None)
}

/// Switch with a label, to its left (`label_left`, settings rows) or right.
pub fn switch_labeled(ui: &mut Ui, on: &mut bool, label: &str, label_left: bool) -> Response {
    switch_inner(ui, on, Some((label, label_left)))
}

/// 16x16 checkbox with optional label (empty = table row toggle). `mixed` draws the indeterminate dash.
pub fn checkbox_mixed(ui: &mut Ui, on: &mut bool, mixed: bool, text: &str) -> Response {
    let lg = (!text.is_empty()).then(|| galley(ui, text, FontId::proportional(13.0)));
    let lw = lg.as_ref().map_or(0.0, |g| g.size().x + 8.0);
    let (rect, mut resp) =
        ui.allocate_exact_size(Vec2::new(16.0 + lw, 16.0_f32.max(H_SM)), Sense::click());
    let resp_c = clickable(resp.clone());
    if resp_c.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *on, text));
    if ui.is_rect_visible(rect) {
        let s = state(ui, &resp_c);
        let b = Rect::from_min_size(
            Pos2::new(rect.left(), rect.center().y - 8.0),
            Vec2::splat(16.0),
        );
        let p = ui.painter();
        let t_on = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("on"), *on || mixed, 0.12);
        if *on || mixed {
            p.rect_filled(b, cr(R_SM), ACCENT.lerp_to_gamma(ACCENT_HOVER, s.t));
            let c = b.center();
            let ck = if mixed {
                vec![Pos2::new(c.x - 4.0, c.y), Pos2::new(c.x + 4.0, c.y)]
            } else {
                vec![
                    Pos2::new(c.x - 3.8, c.y + 0.2),
                    Pos2::new(c.x - 1.0, c.y + 3.0),
                    Pos2::new(c.x + 4.0, c.y - 3.2),
                ]
            };
            p.add(Shape::line(
                ck,
                Stroke::new(2.0, Color32::WHITE.gamma_multiply(t_on)),
            ));
        } else {
            p.rect_filled(b, cr(R_SM), BG_INPUT);
            let sc = BORDER_STRONG.lerp_to_gamma(Color32::from_white_alpha(90), s.t);
            p.rect_stroke(b, cr(R_SM), Stroke::new(1.5, sc), StrokeKind::Inside);
        }
        if let Some(g) = &lg {
            put(ui, g, b.right() + 8.0, rect.center().y, TEXT);
        }
        if s.focus {
            focus_ring(ui, b, R_SM);
        }
    }
    resp
}

/// Checkbox for multi-select lists and table row toggles (settings use `switch`).
pub fn checkbox(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    checkbox_mixed(ui, on, false, text)
}

// ---------------------------------------------------------------- segmented, tabs

/// Segmented control (replaces radio groups and `selectable_label` rows). `changed()` when the value changes.
pub fn segmented<T: PartialEq + Clone>(
    ui: &mut Ui,
    value: &mut T,
    items: &[(T, &str)],
) -> Response {
    let gs: Vec<_> = items
        .iter()
        .map(|(_, l)| galley(ui, l, FontId::proportional(13.0)))
        .collect();
    let ws: Vec<f32> = gs.iter().map(|g| g.size().x + 24.0).collect();
    let total = ws.iter().sum::<f32>() + 4.0;
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(total, H_MD), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, cr(R_MD), BG_INPUT);
    }
    let f = forced(ui);
    let mut x = rect.left() + 2.0;
    for (i, ((v, l), g)) in items.iter().zip(&gs).enumerate() {
        let seg = Rect::from_min_size(Pos2::new(x, rect.top() + 2.0), Vec2::new(ws[i], H_MD - 4.0));
        x += ws[i];
        let r = clickable(ui.interact(seg, resp.id.with(i), Sense::click()));
        r.widget_info(|| {
            WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), *v == *value, *l)
        });
        if r.clicked() && *v != *value {
            *value = v.clone();
            resp.mark_changed();
        }
        if ui.is_rect_visible(rect) {
            let sel = *v == *value;
            let s = state(ui, &r);
            let p = ui.painter();
            if sel {
                p.rect_filled(seg, cr(R_SM), BG_CONTROL);
            }
            let fg = if sel {
                TEXT
            } else {
                TEXT_2.lerp_to_gamma(TEXT, s.t)
            };
            put(ui, g, seg.center().x - g.size().x / 2.0, seg.center().y, fg);
            if s.focus && (f != Force::Focus || sel) {
                focus_ring(ui, seg, R_SM);
            }
        }
    }
    resp
}

/// Underline tabs for in-page sub-views. `changed()` when the value changes.
pub fn tabs<T: PartialEq + Clone>(ui: &mut Ui, value: &mut T, items: &[(T, &str)]) -> Response {
    let mut changed = false;
    let mut out = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (v, l) in items {
                let g = galley(ui, l, FontId::proportional(13.0));
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(g.size().x + 24.0, H_LG), Sense::click());
                let resp = clickable(resp);
                resp.widget_info(|| {
                    WidgetInfo::selected(
                        Role::Tab,
                        ui.is_enabled(),
                        *v == *value,
                        *l,
                    )
                });
                if resp.clicked() && *v != *value {
                    *value = v.clone();
                    changed = true;
                }
                if ui.is_rect_visible(rect) {
                    let sel = *v == *value;
                    let s = state(ui, &resp);
                    let fg = if sel {
                        TEXT
                    } else {
                        TEXT_2.lerp_to_gamma(TEXT, s.t)
                    };
                    put(
                        ui,
                        &g,
                        rect.center().x - g.size().x / 2.0,
                        rect.center().y,
                        fg,
                    );
                    if sel {
                        let u = Rect::from_min_max(
                            Pos2::new(rect.left() + 8.0, rect.bottom() - 2.0),
                            Pos2::new(rect.right() - 8.0, rect.bottom()),
                        );
                        ui.painter().rect_filled(u, cr(1), ACCENT);
                    }
                    if s.focus {
                        focus_ring(ui, rect.shrink2(Vec2::new(4.0, 2.0)), R_SM);
                    }
                }
            }
        })
        .response;
    if changed {
        out.mark_changed();
    }
    out
}

// ---------------------------------------------------------------- list items, select, menu

/// One popup/menu row: leading icon or swatch, label, then a shortcut or check at the right.
fn list_item(
    ui: &mut Ui,
    icon: Option<Icon>,
    swatch: Option<Color32>,
    text: &str,
    right: Option<&str>,
    checked: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(120.0), H_MD),
        Sense::click(),
    );
    let resp = clickable(resp);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    if ui.is_rect_visible(rect) {
        let s = state(ui, &resp);
        ui.painter()
            .rect_filled(rect, cr(R_SM), HOVER.gamma_multiply(s.t));
        let cy = rect.center().y;
        let mut x = rect.left() + 8.0;
        if let Some(i) = icon {
            let g = galley(ui, i, icon_font(16.0));
            put(ui, &g, x, cy, TEXT_2);
            x += 16.0 + 8.0;
        }
        if let Some(c) = swatch {
            let r = Rect::from_center_size(Pos2::new(x + 6.0, cy), Vec2::splat(12.0));
            ui.painter().rect_filled(r, cr(3), c);
            x += 12.0 + 8.0;
        }
        put(
            ui,
            &galley(ui, text, FontId::proportional(13.0)),
            x,
            cy,
            TEXT,
        );
        if let Some(r) = right {
            let g = galley(ui, r, FontId::proportional(12.0));
            put(ui, &g, rect.right() - 8.0 - g.size().x, cy, TEXT_3);
        } else if checked {
            let g = galley(ui, icon::CHECK, icon_font(16.0));
            put(ui, &g, rect.right() - 8.0 - g.size().x, cy, ACCENT);
        }
        if s.focus {
            focus_ring(ui, rect, R_SM);
        }
    }
    resp
}

/// Row for egui menus/popups: icon, label, right-aligned shortcut.
pub fn menu_item(ui: &mut Ui, icon: Option<Icon>, label: &str, shortcut: Option<&str>) -> Response {
    list_item(ui, icon, None, label, shortcut, false)
}

/// Frame for popups/menus built with `Popup`: BG_ELEVATED, R_LG, padding 4, shadow.
pub fn popup_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_ELEVATED)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(cr(R_LG))
        .inner_margin(egui::Margin::same(4))
        .shadow(SHADOW_POPUP)
}

type SwatchFn<'a, T> = Box<dyn Fn(&T) -> Option<Color32> + 'a>;
type FooterFn<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// Drop-down: `ui.add(Select::new(id, &mut v, &options, |o| name).width(180.0))`. `changed()` on pick.
pub struct Select<'a, T, F: Fn(&T) -> String> {
    id: Id,
    value: &'a mut T,
    options: &'a [T],
    fmt: F,
    width: f32,
    swatch: Option<SwatchFn<'a, T>>,
}

impl<'a, T: PartialEq + Clone, F: Fn(&T) -> String> Select<'a, T, F> {
    pub fn new(id: impl egui::AsIdSalt, value: &'a mut T, options: &'a [T], fmt: F) -> Self {
        Self {
            id: Id::NULL.with(id),
            value,
            options,
            fmt,
            width: 160.0,
            swatch: None,
        }
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    /// Leading colour swatch for each option (Theme settings).
    pub fn swatch(mut self, f: impl Fn(&T) -> Option<Color32> + 'a) -> Self {
        self.swatch = Some(Box::new(f));
        self
    }
}

impl<T: PartialEq + Clone, F: Fn(&T) -> String> Widget for Select<'_, T, F> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(self.width, H_MD), Sense::click());
        let id = ui.scope_id().with(self.id);
        let resp_c = clickable(resp.clone());
        let open = egui::Popup::is_id_open(ui.ctx(), id);
        if resp_c.clicked() {
            egui::Popup::toggle_id(ui.ctx(), id);
        }
        let cur = (self.fmt)(self.value);
        resp.widget_info(|| WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), &cur));
        if ui.is_rect_visible(rect) {
            let s = state(ui, &resp_c);
            let p = ui.painter();
            p.rect_filled(rect, cr(R_MD), BG_INPUT);
            let sc = if open {
                ACCENT
            } else {
                BORDER.lerp_to_gamma(BORDER_STRONG, s.t)
            };
            p.rect_stroke(rect, cr(R_MD), Stroke::new(1.0, sc), StrokeKind::Inside);
            let cy = rect.center().y;
            let mut x = rect.left() + 10.0;
            if let Some(c) = self.swatch.as_ref().and_then(|f| f(self.value)) {
                p.rect_filled(
                    Rect::from_center_size(Pos2::new(x + 6.0, cy), Vec2::splat(12.0)),
                    cr(3),
                    c,
                );
                x += 20.0;
            }
            let g = galley(ui, &cur, FontId::proportional(13.0));
            ui.painter_at(Rect::from_min_max(
                Pos2::new(x, rect.top()),
                Pos2::new(rect.right() - 28.0, rect.bottom()),
            ))
            .galley(Pos2::new(x, cy - g.size().y / 2.0), g, TEXT);
            let cg = galley(ui, icon::CARET_DOWN, icon_font(14.0));
            put(ui, &cg, rect.right() - 10.0 - cg.size().x, cy, TEXT_3);
            if s.focus {
                focus_ring(ui, rect, R_MD);
            }
        }
        let w = self.width;
        let mut picked = None;
        egui::Popup::new(id, ui.ctx().clone(), rect, ui.layer_id())
            .open_memory(None)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
            .frame(popup_frame())
            .width(w)
            .show(|ui| {
                ui.set_min_width(w - 8.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                // long option lists (the app chooser) scroll instead of running off screen.
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for o in self.options {
                        let sw = self.swatch.as_ref().and_then(|f| f(o));
                        if list_item(ui, None, sw, &(self.fmt)(o), None, *o == *self.value).clicked() {
                            picked = Some(o.clone());
                        }
                    }
                });
            });
        if let Some(v) = picked {
            if v != *self.value {
                *self.value = v;
                resp.mark_changed();
            }
        }
        resp
    }
}

/// Drop-down with defaults (160 wide); use `Select` for width or swatches.
pub fn select<T: PartialEq + Clone>(
    ui: &mut Ui,
    id: impl egui::AsIdSalt,
    value: &mut T,
    options: &[T],
    fmt: impl Fn(&T) -> String,
) -> Response {
    ui.add(Select::new(id, value, options, fmt))
}

// ---------------------------------------------------------------- text fields

/// Single-line text input: `ui.add(TextField::new(&mut s).hint("Name").width(200.0))`.
pub struct TextField<'a> {
    text: &'a mut String,
    width: Option<f32>,
    hint: &'a str,
    icon: Option<Icon>,
    suffix: &'a str,
    error: bool,
    mono: bool,
    password: bool,
    clearable: bool,
    id_salt: Option<Id>,
}

impl<'a> TextField<'a> {
    pub fn new(text: &'a mut String) -> Self {
        Self {
            text,
            width: None,
            hint: "",
            icon: None,
            suffix: "",
            error: false,
            mono: false,
            password: false,
            clearable: false,
            id_salt: None,
        }
    }
    /// Default is the available width.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn hint(mut self, h: &'a str) -> Self {
        self.hint = h;
        self
    }
    pub fn leading_icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Unit text at the right ("KB/s"), TEXT_3.
    pub fn suffix(mut self, s: &'a str) -> Self {
        self.suffix = s;
        self
    }
    /// DANGER border.
    pub fn error(mut self, e: bool) -> Self {
        self.error = e;
        self
    }
    /// Monospace text (ports, IPs, numbers).
    pub fn mono(mut self, m: bool) -> Self {
        self.mono = m;
        self
    }
    pub fn password(mut self, p: bool) -> Self {
        self.password = p;
        self
    }
    /// Show an X button while non-empty.
    pub fn clearable(mut self, c: bool) -> Self {
        self.clearable = c;
        self
    }
    /// Needed only when two fields would otherwise share an id.
    pub fn id_salt(mut self, s: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(Id::NULL.with(s));
        self
    }
}

impl Widget for TextField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let eid = self
            .id_salt
            .map_or_else(|| ui.next_auto_id(), |s| ui.scope_id().with(s))
            .with("edit");
        let w = self.width.unwrap_or_else(|| ui.available_width());
        let (outer, _) = ui.allocate_exact_size(Vec2::new(w, H_MD), Sense::hover());
        let sfx =
            (!self.suffix.is_empty()).then(|| galley(ui, self.suffix, FontId::proportional(12.0)));
        let show_clear = self.clearable && !self.text.is_empty();
        let mut l = outer.left() + 10.0;
        if self.icon.is_some() {
            l += 22.0;
        }
        let mut r = outer.right() - 10.0;
        if let Some(g) = &sfx {
            r -= g.size().x + 6.0;
        }
        if show_clear {
            r -= 22.0;
        }
        let inner = Rect::from_min_max(
            Pos2::new(l, outer.top()),
            Pos2::new(r.max(l + 20.0), outer.bottom()),
        );
        let bg = ui.painter().add(Shape::Noop);
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let font = if self.mono { ts_num() } else { TextStyle::Body };
        let mut edit = egui::TextEdit::singleline(&mut *self.text)
            .id(eid)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .font(font)
            .text_color(TEXT)
            .hint_text(RichText::new(self.hint).color(TEXT_3))
            .password(self.password)
            .desired_width(inner.width())
            .align(Align2::LEFT_CENTER)
            .min_size(inner.size());
        if !ui.is_enabled() {
            edit = edit.interactive(false);
        }
        let mut resp = child.add(edit);
        let f = forced(ui);
        let focus = resp.has_focus() || f == Force::Focus;
        let hover = ui.rect_contains_pointer(outer) && ui.is_enabled() || f == Force::Hover;
        let col = if self.error { DANGER } else { ACCENT };
        let border = if self.error {
            DANGER
        } else if focus {
            ACCENT
        } else if hover {
            BORDER_STRONG
        } else {
            BORDER
        };
        let mut shapes = Vec::new();
        if focus {
            shapes.push(Shape::Rect(RectShape::stroke(
                outer.expand(1.5),
                cr(R_MD + 2),
                Stroke::new(3.0, tint(col, 0.2)),
                StrokeKind::Middle,
            )));
        }
        shapes.push(Shape::Rect(RectShape::new(
            outer,
            cr(R_MD),
            BG_INPUT,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        )));
        ui.painter().set(bg, Shape::Vec(shapes));
        if let Some(i) = self.icon {
            let g = galley(ui, i, icon_font(16.0));
            put(ui, &g, outer.left() + 10.0, outer.center().y, TEXT_3);
        }
        let mut rx = outer.right() - 10.0;
        if show_clear {
            let xr =
                Rect::from_center_size(Pos2::new(rx - 8.0, outer.center().y), Vec2::splat(20.0));
            let xr_resp = clickable(ui.interact(xr, eid.with("clear"), Sense::click()));
            let g = galley(ui, icon::X, icon_font(14.0));
            let c = if xr_resp.hovered() { TEXT } else { TEXT_3 };
            put(ui, &g, xr.center().x - g.size().x / 2.0, xr.center().y, c);
            if xr_resp.clicked() {
                self.text.clear();
                resp.mark_changed();
                ui.memory_mut(|m| m.request_focus(eid));
            }
            rx -= 22.0;
        }
        if let Some(g) = &sfx {
            put(ui, g, rx - g.size().x, outer.center().y, TEXT_3);
        }
        resp
    }
}

/// Search box: magnifier, "Search" placeholder, clear button, Esc clears. Default 240 wide.
pub fn search_field(ui: &mut Ui, text: &mut String) -> Response {
    let was = !text.is_empty();
    let mut resp = ui.add(
        TextField::new(text)
            .hint("Search")
            .leading_icon(icon::MAGNIFYING_GLASS)
            .clearable(true)
            .width(240.0),
    );
    let esc = was
        && (resp.has_focus() || resp.lost_focus())
        && ui.input(|i| i.key_pressed(egui::Key::Escape));
    if esc {
        text.clear();
        resp.mark_changed();
    }
    resp
}

// ---------------------------------------------------------------- chips, dots

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
    In,
    Out,
}

impl Tone {
    pub fn color(self) -> Color32 {
        match self {
            Tone::Neutral => TEXT_2,
            Tone::Accent => ACCENT,
            Tone::Success => SUCCESS,
            Tone::Warning => WARNING,
            Tone::Danger => DANGER,
            Tone::In => IN,
            Tone::Out => OUT,
        }
    }
    fn fill(self, extra: f32) -> Color32 {
        match self {
            Tone::Neutral => Color32::from_white_alpha(((0.08 + extra) * 255.0) as u8),
            t => tint(t.color(), 0.14 + extra),
        }
    }
}

fn chip_impl(ui: &mut Ui, icon: Option<Icon>, text: &str, tone: Tone, click: bool) -> Response {
    let tg = (!text.is_empty()).then(|| galley(ui, text, FontId::proportional(11.0)));
    let ig = icon.map(|i| galley(ui, i, icon_font(12.0)));
    let gap = if tg.is_some() && ig.is_some() {
        4.0
    } else {
        0.0
    };
    let w = 16.0
        + tg.as_ref().map_or(0.0, |g| g.size().x)
        + ig.as_ref().map_or(0.0, |g| g.size().x)
        + gap;
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(w, 20.0),
        if click {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let resp = if click { clickable(resp) } else { resp };
    if click {
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    }
    if ui.is_rect_visible(rect) {
        let s = if click {
            state(ui, &resp)
        } else {
            St {
                hover: false,
                press: false,
                focus: false,
                t: 0.0,
            }
        };
        ui.painter()
            .rect_filled(rect, cr(10), tone.fill(0.06 * s.t));
        let fg = tone.color();
        let mut x = rect.left() + 8.0;
        if let Some(g) = &ig {
            put(ui, g, x, rect.center().y, fg);
            x += g.size().x + gap;
        }
        if let Some(g) = &tg {
            put(ui, g, x, rect.center().y, fg);
        }
        if s.focus {
            focus_ring(ui, rect, 10);
        }
    }
    resp
}

/// Pill label, 20 high; colour carries meaning.
pub fn chip(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    chip_impl(ui, None, text, tone, false)
}

/// Chip with a leading 12 px icon.
pub fn chip_icon(ui: &mut Ui, icon: Icon, text: &str, tone: Tone) -> Response {
    chip_impl(ui, Some(icon), text, tone, false)
}

/// Clickable chip (hover +6% alpha); icon optional.
pub fn chip_button(ui: &mut Ui, icon: Option<Icon>, text: &str, tone: Tone) -> Response {
    chip_impl(ui, icon, text, tone, true)
}

/// 6 px status dot.
pub fn dot(ui: &mut Ui, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.0, color);
    resp
}

// ---------------------------------------------------------------- cards, rows

fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(cr(R_LG))
        .inner_margin(egui::Margin::same(16))
}

fn reset_rows(ui: &Ui) {
    ui.data_mut(|d| d.insert_temp(ui.scope_id().with("kit_rows"), 0u32));
}

/// Card: BG_SURFACE, 1 px BORDER_SUBTLE, R_LG, margin 16, full width.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    card_frame()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            reset_rows(ui);
            add(ui)
        })
        .inner
}

/// Card with a `caption` header and a 12 px gap.
pub fn card_titled<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        caption(ui, title);
        ui.add_space(12.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        reset_rows(ui);
        add(ui)
    })
}

/// Settings row inside a card: label + description left, control right; dividers between rows.
pub fn setting_row(
    ui: &mut Ui,
    text: &str,
    description: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    let key = ui.scope_id().with("kit_rows");
    let n: u32 = ui.data(|d| d.get_temp(key)).unwrap_or(0);
    ui.data_mut(|d| d.insert_temp(key, n + 1));
    let w = ui.available_width();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if n > 0 {
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
            ui.painter().rect_filled(r, 0.0, BORDER_SUBTLE);
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let left = ui.vertical(|ui| {
                ui.set_max_width(w * 0.62);
                ui.spacing_mut().item_spacing.y = 2.0;
                label(
                    ui,
                    RichText::new(text).text_style(TextStyle::Body).color(TEXT),
                );
                if let Some(d) = description {
                    ui.add(egui::Label::new(rt::small(d)).selectable(false));
                }
            });
            let h = left.response.rect.height().max(H_MD);
            let rem = ui.available_width();
            ui.allocate_ui_with_layout(
                Vec2::new(rem, h),
                Layout::right_to_left(Align::Center),
                control,
            );
        });
        ui.add_space(10.0);
    });
}

/// `caption` section label with 16 px above and 8 px below.
pub fn section_label(ui: &mut Ui, text: &str) {
    let sp = ui.spacing().item_spacing.y;
    ui.add_space((16.0 - sp).max(0.0));
    caption(ui, text);
}

// ---------------------------------------------------------------- navigation

#[derive(Clone, Copy, PartialEq)]
pub enum Badge {
    None,
    Count(usize),
    Dot(Color32),
}

fn nav_impl(
    ui: &mut Ui,
    icon: Icon,
    text: &str,
    selected: bool,
    badge: Badge,
    collapsed: bool,
) -> Response {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), H_LG), Sense::click());
    let resp = clickable(resp);
    resp.widget_info(|| {
        WidgetInfo::selected(Role::Tab, ui.is_enabled(), selected, text)
    });
    if ui.is_rect_visible(rect) {
        let s = state(ui, &resp);
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, cr(R_MD), PRESSED);
        }
        p.rect_filled(
            rect,
            cr(R_MD),
            HOVER.gamma_multiply(s.t * if selected { 0.5 } else { 1.0 }),
        );
        if s.press && !selected {
            p.rect_filled(rect, cr(R_MD), PRESSED);
        }
        let fg = if selected {
            TEXT
        } else {
            TEXT_2.lerp_to_gamma(TEXT, s.t)
        };
        let ic = if selected { ACCENT } else { fg };
        let g = galley(ui, icon, icon_font(18.0));
        let cy = rect.center().y;
        if collapsed {
            put(ui, &g, rect.center().x - g.size().x / 2.0, cy, ic);
        } else {
            put(ui, &g, rect.left() + 10.0, cy, ic);
            put(
                ui,
                &galley(ui, text, FontId::proportional(13.0)),
                rect.left() + 10.0 + 18.0 + 10.0,
                cy,
                fg,
            );
        }
        match badge {
            Badge::None => {}
            Badge::Dot(c) => {
                let c0 = if collapsed {
                    Pos2::new(rect.center().x + 8.0, rect.center().y - 8.0)
                } else {
                    Pos2::new(rect.right() - 14.0, cy)
                };
                ui.painter().circle_filled(c0, 3.5, c);
            }
            Badge::Count(n) => {
                let g = galley(ui, &n.to_string(), FontId::proportional(11.0));
                let w = g.size().x + 12.0;
                let r = if collapsed {
                    Rect::from_center_size(
                        Pos2::new(rect.center().x + 10.0, rect.top() + 8.0),
                        Vec2::new(w, 16.0),
                    )
                } else {
                    Rect::from_center_size(
                        Pos2::new(rect.right() - 8.0 - w / 2.0, cy),
                        Vec2::new(w, 18.0),
                    )
                };
                ui.painter().rect_filled(r, cr(9), Tone::Neutral.fill(0.0));
                put(
                    ui,
                    &g,
                    r.center().x - g.size().x / 2.0,
                    r.center().y,
                    TEXT_2,
                );
            }
        }
        if s.focus {
            focus_ring(ui, rect, R_MD);
        }
    }
    resp
}

/// Sidebar item: icon 18 + label, selected = PRESSED fill + ACCENT icon, optional trailing badge.
pub fn nav_item(ui: &mut Ui, icon: Icon, label: &str, selected: bool, badge: Badge) -> Response {
    nav_impl(ui, icon, label, selected, badge, false)
}

/// Icon-rail variant of `nav_item` (60 px sidebar): icon centred, tooltip = label.
pub fn nav_item_collapsed(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    badge: Badge,
) -> Response {
    nav_impl(ui, icon, label, selected, badge, true).on_hover_text(label)
}

// ---------------------------------------------------------------- modal, empty state

/// Modal dialog: `Modal::new("id", "Title").width(480.0).footer(|ui| ..).show(ctx, &mut open, |ui| ..)`.
/// The footer closure runs right-to-left: add the rightmost (primary) button first.
pub struct Modal<'a> {
    id: Id,
    title: &'a str,
    width: f32,
    height: Option<f32>,
    padding: f32,
    busy: bool,
    footer: Option<FooterFn<'a>>,
}

impl<'a> Modal<'a> {
    pub fn new(id: impl egui::AsIdSalt, title: &'a str) -> Self {
        Self {
            id: Id::NULL.with(id),
            title,
            width: 480.0,
            height: None,
            padding: 24.0,
            busy: false,
            footer: None,
        }
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    /// Fixed total height (body scrolls); default is content height.
    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }
    /// Body padding (24 default; 0 for dialogs that lay out their own panes).
    pub fn padding(mut self, p: f32) -> Self {
        self.padding = p;
        self
    }
    /// While busy, Esc, scrim click and the close button do nothing.
    pub fn busy(mut self, b: bool) -> Self {
        self.busy = b;
        self
    }
    pub fn footer(mut self, f: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.footer = Some(Box::new(f));
        self
    }

    /// Shows the modal while `*open`; sets it false on close.
    pub fn show(self, ctx: &egui::Context, open: &mut bool, body: impl FnOnce(&mut Ui)) {
        if !*open {
            return;
        }
        let screen = ctx.content_rect();
        let scrim = egui::Area::new(self.id.with("scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(r, 0.0, Color32::from_black_alpha(128));
                resp
            });
        let mut close = false;
        let frame = egui::Frame::new()
            .fill(BG_ELEVATED)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(cr(R_XL))
            .shadow(SHADOW_POPUP);
        let h = self.height.map(|h| h.min(screen.height() - 32.0));
        let w = self.width.min(screen.width() - 32.0);
        egui::Area::new(self.id)
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(w);
                    if let Some(h) = h {
                        ui.set_height(h);
                    }
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let footer_h = if self.footer.is_some() { 65.0 } else { 0.0 };
                    // Header
                    ui.allocate_ui_with_layout(
                        Vec2::new(w, 52.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add_space(20.0);
                            title(ui, self.title);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add_space(12.0);
                                if ui
                                    .add_enabled(!self.busy, IconButton::new(icon::X))
                                    .on_hover_text("Close")
                                    .clicked()
                                {
                                    close = true;
                                }
                            });
                        },
                    );
                    divider(ui, w);
                    // Body
                    let body_h = h.map(|h| h - 52.0 - 1.0 - footer_h);
                    let mut sa = egui::ScrollArea::vertical()
                        .auto_shrink([false, true])
                        .id_salt("kit_modal_body");
                    sa = match body_h {
                        Some(bh) => sa.max_height(bh).min_scrolled_height(bh),
                        None => sa.max_height(screen.height() - 32.0 - 52.0 - 1.0 - footer_h),
                    };
                    sa.show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(egui::Margin::same(self.padding as i8))
                            .show(ui, |ui| {
                                ui.set_width(w - 2.0 * self.padding);
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                body(ui);
                            });
                    });
                    // Footer
                    if let Some(f) = self.footer {
                        divider(ui, w);
                        egui::Frame::new()
                            .inner_margin(egui::Margin::same(16))
                            .show(ui, |ui| {
                                ui.set_width(w - 32.0);
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.set_min_height(H_LG);
                                    f(ui);
                                });
                            });
                    }
                });
            });
        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ctx);
        if (close || esc || scrim.inner.clicked()) && !self.busy {
            *open = false;
        }
    }
}

fn divider(ui: &mut Ui, w: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, BORDER_SUBTLE);
}

/// Shorthand for `Modal::new(id, title).footer(footer).show(ctx, open, body)`.
pub fn modal(
    ctx: &egui::Context,
    id: impl egui::AsIdSalt,
    title: &str,
    open: &mut bool,
    body: impl FnOnce(&mut Ui),
    footer: impl FnOnce(&mut Ui),
) {
    Modal::new(id, title).footer(footer).show(ctx, open, body);
}

/// Centred empty state: icon 32, title, small body, optional primary button (returns true when clicked).
pub fn empty_state(
    ui: &mut Ui,
    icon: Icon,
    title_text: &str,
    body: &str,
    action: Option<&str>,
) -> bool {
    let mut clicked = false;
    let top = ((ui.available_height() - 120.0) / 2.0).clamp(16.0, 200.0);
    ui.vertical_centered(|ui| {
        ui.add_space(top);
        ui.add(egui::Label::new(RichText::new(icon).size(32.0).color(TEXT_3)).selectable(false));
        ui.add_space(4.0);
        title(ui, title_text);
        small(ui, body);
        if let Some(a) = action {
            ui.add_space(4.0);
            clicked = button(ui, a, Kind::Primary).clicked();
        }
    });
    clicked
}

// ---------------------------------------------------------------- table helpers

/// Level indent of group/child rows in tables.
pub const ROW_INDENT: f32 = 20.0;

/// Column header: caption text, sort arrow when sorted (`Some(true)` = ascending). Header row is `HEADER_H` high.
pub fn table_header_cell(ui: &mut Ui, text: &str, sort: Option<bool>, align: Align) -> Response {
    let g = ui.painter().layout_no_wrap(
        text.to_uppercase(),
        ts_caption().resolve(ui.style()),
        Color32::PLACEHOLDER,
    );
    let g = {
        let mut job = egui::text::LayoutJob::simple_singleline(
            text.to_uppercase(),
            ts_caption().resolve(ui.style()),
            Color32::PLACEHOLDER,
        );
        job.sections[0].format.extra_letter_spacing = 0.6;
        let _ = g;
        ui.painter().layout_job(job)
    };
    let ag = sort.map(|asc| {
        galley(
            ui,
            if asc {
                icon::CARET_UP
            } else {
                icon::CARET_DOWN
            },
            icon_font(12.0),
        )
    });
    let aw = ag.as_ref().map_or(0.0, |a| a.size().x + 2.0);
    let rect = Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), HEADER_H));
    let resp = clickable(ui.interact(rect, ui.next_auto_id(), Sense::click()));
    ui.advance_cursor_after_rect(rect);
    if ui.is_rect_visible(rect) {
        let s = state(ui, &resp);
        let fg = if sort.is_some() {
            TEXT_2
        } else {
            TEXT_3.lerp_to_gamma(TEXT_2, s.t)
        };
        let cy = rect.center().y;
        let tw = g.size().x + aw;
        let mut x = if align == Align::Max {
            rect.right() - tw
        } else {
            rect.left()
        };
        put(ui, &g, x, cy, fg);
        x += g.size().x + 2.0;
        if let Some(a) = &ag {
            put(ui, a, x, cy, ACCENT);
        }
    }
    resp
}

/// Row background: HOVER fill when hovered; ACCENT 14% fill + 2 px left bar when selected.
pub fn row_bg(painter: &egui::Painter, rect: Rect, hovered: bool, selected: bool) {
    if selected {
        painter.rect_filled(rect, 0.0, tint(ACCENT, 0.14));
        painter.rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(2.0, rect.height())),
            0.0,
            ACCENT,
        );
    } else if hovered {
        painter.rect_filled(rect, 0.0, HOVER);
    }
}

/// Plain monospace cell text, TEXT_3 `—` when empty. Right-aligned for numbers.
pub fn mono_cell(ui: &mut Ui, text: &str, align_right: bool) -> Response {
    let rtext = if text.is_empty() {
        rt::num("—").color(TEXT_3)
    } else {
        rt::num(text)
    };
    let add = |ui: &mut Ui| ui.add(egui::Label::new(rtext).selectable(false).truncate());
    if align_right {
        ui.with_layout(Layout::right_to_left(Align::Center), add)
            .inner
    } else {
        ui.with_layout(Layout::left_to_right(Align::Center), add)
            .inner
    }
}

/// Numeric cell: monospace; a zero `value` shows `—` in TEXT_3.
pub fn num_cell(ui: &mut Ui, value: u64, text: &str, align_right: bool) -> Response {
    mono_cell(ui, if value == 0 { "" } else { text }, align_right)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Dir {
    In,
    Out,
}

/// Rate cell: `num_cell` plus a 2 px bar at the cell bottom, width ∝ sqrt(bps/max), IN/OUT at 60%.
pub fn rate_cell(
    ui: &mut Ui,
    bps: f64,
    max_bps: f64,
    dir: Dir,
    text: &str,
    align_right: bool,
) -> Response {
    let cell = ui.max_rect();
    if bps > 0.0 && max_bps > 0.0 {
        let frac = (bps / max_bps).clamp(0.0, 1.0).sqrt() as f32;
        let c = if dir == Dir::In { IN } else { OUT };
        let bar = Rect::from_min_size(
            Pos2::new(cell.left(), cell.bottom() - 2.0),
            Vec2::new(cell.width() * frac, 2.0),
        );
        ui.painter().rect_filled(bar, 0.0, tint(c, 0.6));
    }
    num_cell(ui, bps as u64, text, align_right)
}

/// Option row as shown in a `select` popup (static preview in the gallery): optional swatch, label, check when `checked`.
pub fn option_item(ui: &mut Ui, swatch: Option<Color32>, text: &str, checked: bool) -> Response {
    list_item(ui, None, swatch, text, None, checked)
}

// --- tables additions ---

/// Call once on the ui that holds a `TableBuilder`: rows touch, egui_extras' own row fills are
/// switched off (we paint ours with `table_cell_bg`), and no vertical grid lines.
pub fn table_style(ui: &mut Ui) {
    let sp = ui.spacing_mut();
    sp.item_spacing = Vec2::ZERO;
    let v = ui.visuals_mut();
    v.table.hovered_row_fill = Some(Color32::TRANSPARENT);
    v.table.selected_row_fill = Some(Color32::TRANSPARENT);
    v.table.header_fill = BG_APP;
    v.table.stripe_fill = Some(Color32::TRANSPARENT);
    v.table.resize_stroke = Some(Stroke::NONE);
    v.table.outer_stroke = Stroke::NONE;
}

/// Cell content with 8 px horizontal padding, left-to-right, vertically centred.
/// Use inside `row.col`; numeric cells (`num_cell`) right-align themselves within it.
pub fn table_cell<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let r = ui.max_rect();
    let inner = Rect::from_min_max(
        Pos2::new(r.left() + 8.0, r.top()),
        Pos2::new((r.right() - 8.0).max(r.left() + 8.0), r.bottom()),
    );
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            add(ui)
        },
    )
    .inner
}

/// Is the pointer over the row this cell belongs to? `x` is the table's x range (the cell only knows its column).
pub fn table_row_hovered(ui: &Ui, x: egui::Rangef) -> bool {
    let y = ui.max_rect().y_range();
    let y = egui::Rangef::new(y.min.max(ui.clip_rect().top()), y.max.min(ui.clip_rect().bottom()));
    ui.is_enabled()
        && y.min < y.max
        && ui.ctx().rect_contains_pointer(ui.layer_id(), Rect::from_x_y_ranges(x, y))
}

/// Background of one cell of a row: HOVER or selected fill; the selected 2 px bar only on the `first` cell.
/// Paint before the cell's content.
pub fn table_cell_bg(ui: &Ui, hovered: bool, selected: bool, first: bool) {
    let r = ui.max_rect();
    if selected {
        ui.painter().rect_filled(r, 0.0, tint(ACCENT, 0.14));
        if first {
            ui.painter().rect_filled(
                Rect::from_min_size(r.min, Vec2::new(2.0, r.height())),
                0.0,
                ACCENT,
            );
        }
    } else if hovered {
        ui.painter().rect_filled(r, 0.0, HOVER);
    }
}

/// Header cell content: `caption` text, ACCENT sort caret, 1 px bottom border, no interaction
/// (the caller reads click/drag from the `h.col` response). Use inside `h.col`.
pub fn table_header_label(ui: &mut Ui, text: &str, sort: Option<bool>, align: Align) {
    let cell = ui.max_rect();
    let hovered = ui.rect_contains_pointer(cell);
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(cell.left(), cell.bottom() - 1.0), Vec2::new(cell.width(), 1.0)),
        0.0,
        BORDER_SUBTLE,
    );
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_uppercase(),
        ts_caption().resolve(ui.style()),
        Color32::PLACEHOLDER,
    );
    job.sections[0].format.extra_letter_spacing = 0.6;
    let g = ui.painter().layout_job(job);
    let ag = sort.map(|asc| {
        galley(ui, if asc { icon::CARET_UP } else { icon::CARET_DOWN }, icon_font(12.0))
    });
    let aw = ag.as_ref().map_or(0.0, |a| a.size().x + 2.0);
    let fg = if sort.is_some() || hovered { TEXT_2 } else { TEXT_3 };
    let cy = cell.center().y;
    let tw = g.size().x + aw;
    let mut x = if align == Align::Max { cell.right() - 8.0 - tw } else { cell.left() + 8.0 };
    put(ui, &g, x, cy, fg);
    x += g.size().x + 2.0;
    if let Some(a) = &ag {
        put(ui, a, x, cy, ACCENT);
    }
}

/// Compact rule-status chip: 18 high, `tone` at 14% with the icon in full colour; `dir` adds a small
/// down (`Some(true)`) / up arrow. `dim` draws it as a faint, unset placeholder (outline, TEXT_3).
pub fn icon_chip(ui: &mut Ui, icon: Icon, tone: Tone, dir: Option<bool>, dim: bool) -> Response {
    let w = if dir.is_some() { 30.0 } else { 20.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 18.0), Sense::click());
    let resp = clickable(resp);
    if ui.is_rect_visible(rect) {
        let s = state(ui, &resp);
        let (fg, fill) = if dim {
            (TEXT_3, HOVER.gamma_multiply(0.4 + 0.6 * s.t))
        } else {
            (tone.color(), tone.fill(0.06 * s.t))
        };
        ui.painter().rect_filled(rect, cr(R_SM), fill);
        if dim {
            ui.painter().rect_stroke(rect, cr(R_SM), Stroke::new(1.0, BORDER_SUBTLE), StrokeKind::Inside);
        }
        let cy = rect.center().y;
        let g = galley(ui, icon, icon_font(12.0));
        match dir {
            Some(down) => {
                put(ui, &g, rect.left() + 6.0, cy, fg);
                let a = galley(ui, if down { icon::ARROW_DOWN } else { icon::ARROW_UP }, icon_font(10.0));
                put(ui, &a, rect.right() - 6.0 - a.size().x, cy, fg);
            }
            None => put(ui, &g, rect.center().x - g.size().x / 2.0, cy, fg),
        }
        if s.focus {
            focus_ring(ui, rect, R_SM);
        }
    }
    resp
}

/// App icon (texture) or letter avatar at `size` with R_SM clip; avatar: desaturated `app_color` at 20% + letter in full colour.
pub fn app_avatar(ui: &mut Ui, tex: Option<&egui::TextureHandle>, name: &str, size: f32) {
    let sz = Vec2::splat(size);
    match tex {
        Some(t) => {
            ui.add(egui::Image::new((t.id(), sz)).corner_radius(cr(R_SM)));
        }
        None => {
            let (rect, _) = ui.allocate_exact_size(sz, Sense::hover());
            let c = app_color(name);
            let hsva = egui::ecolor::Hsva::from(c);
            let c: Color32 = egui::ecolor::Hsva::new(hsva.h, hsva.s * 0.75, hsva.v, 1.0).into();
            ui.painter().rect_filled(rect, cr(R_SM), tint(c, 0.20));
            let letter = name.chars().next().map_or('?', |c| c.to_ascii_uppercase());
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                letter,
                FontId::proportional(size * 0.55),
                c,
            );
        }
    }
}

/// Paints this cell's share of the row background (`table_row_hovered` + `table_cell_bg`); returns hovered.
pub fn table_row_bg(ui: &Ui, x: egui::Rangef, selected: bool, first: bool) -> bool {
    let h = table_row_hovered(ui, x);
    table_cell_bg(ui, h, selected, first);
    h
}

// --- shell additions ---

/// Full-width 1 px BORDER_SUBTLE rule with `gap` px above and below (sidebar footer, menu groups).
pub fn hline(ui: &mut Ui, gap: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0 + 2.0 * gap), Sense::hover());
    ui.painter()
        .rect_filled(Rect::from_center_size(r.center(), Vec2::new(r.width(), 1.0)), 0.0, BORDER_SUBTLE);
}

/// `menu_item` with a trailing check when `checked` (toggles and the current choice in a list).
pub fn menu_item_checked(ui: &mut Ui, icon: Option<Icon>, label: &str, checked: bool) -> Response {
    list_item(ui, icon, None, label, None, checked)
}

/// Inspector toggle: a panel glyph with the right pane marked; PRESSED fill + ACCENT when `selected`.
pub fn inspector_toggle(ui: &mut Ui, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(H_MD), Sense::click());
    let resp = clickable(resp);
    resp.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, "Inspector"));
    if ui.is_rect_visible(rect) {
        let s = state(ui, &resp);
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, cr(R_MD), PRESSED);
        }
        p.rect_filled(rect, cr(R_MD), HOVER.gamma_multiply(s.t));
        let fg = if selected { ACCENT } else { TEXT_2.lerp_to_gamma(TEXT, s.t) };
        let g = Rect::from_center_size(rect.center(), Vec2::new(16.0, 13.0));
        let split = g.right() - 5.5;
        if selected {
            let pane = Rect::from_min_max(Pos2::new(split, g.top()), g.max);
            p.rect_filled(pane, CornerRadius { nw: 0, sw: 0, ne: 3, se: 3 }, tint(fg, 0.35));
        }
        p.rect_stroke(g, cr(3), Stroke::new(1.5, fg), StrokeKind::Inside);
        p.line_segment([Pos2::new(split, g.top()), Pos2::new(split, g.bottom())], Stroke::new(1.5, fg));
        if s.focus {
            focus_ring(ui, rect, R_MD);
        }
    }
    resp
}
