//! Design tokens (colour, type, radius, size, elevation) and the global egui style.
//! See docs/design/ui-redesign.md. The widgets that use them live in `kit.rs`.

// Tokens not used by a page yet (the pages migrate in the next phase).
#![allow(dead_code)]

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};

pub use egui_phosphor::regular as icon;
/// A Phosphor glyph (a `&str` holding one private-use codepoint).
pub type Icon = &'static str;

// ---- Colour (dark) ----
pub const BG_APP: Color32 = Color32::from_rgb(0x11, 0x12, 0x14);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x16, 0x17, 0x1a);
pub const BG_SURFACE: Color32 = Color32::from_rgb(0x1b, 0x1c, 0x20);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(0x23, 0x24, 0x29);
pub const BG_INPUT: Color32 = Color32::from_rgb(0x14, 0x15, 0x18);
pub const BG_CONTROL: Color32 = Color32::from_rgb(0x2a, 0x2b, 0x31);
/// Switch track when off.
pub const TRACK_OFF: Color32 = Color32::from_rgb(0x3a, 0x3b, 0x41);
/// White overlays (hover 5%, pressed 8%) and the borders (6/10/18%).
pub const HOVER: Color32 = Color32::from_rgba_premultiplied(13, 13, 13, 13);
pub const PRESSED: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 20);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 15);
pub const BORDER: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);
pub const BORDER_STRONG: Color32 = Color32::from_rgba_premultiplied(46, 46, 46, 46);
pub const TEXT: Color32 = Color32::from_rgb(0xec, 0xed, 0xee);
pub const TEXT_2: Color32 = Color32::from_rgb(0xa0, 0xa1, 0xa7);
pub const TEXT_3: Color32 = Color32::from_rgb(0x6b, 0x6c, 0x72);
pub const TEXT_DISABLED: Color32 = Color32::from_rgb(0x4a, 0x4b, 0x50);
pub const ACCENT: Color32 = Color32::from_rgb(0x7c, 0x8c, 0xff);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x90, 0x9e, 0xff);
/// Download / incoming.
pub const IN: Color32 = Color32::from_rgb(0x3d, 0xd6, 0x8c);
/// Upload / outgoing.
pub const OUT: Color32 = Color32::from_rgb(0xff, 0x8a, 0x4c);
pub const SUCCESS: Color32 = Color32::from_rgb(0x46, 0xc9, 0x7a);
pub const WARNING: Color32 = Color32::from_rgb(0xf5, 0xb8, 0x41);
pub const DANGER: Color32 = Color32::from_rgb(0xf2, 0x55, 0x5a);

// ---- Radius, control heights ----
pub const R_SM: u8 = 4;
pub const R_MD: u8 = 6;
pub const R_LG: u8 = 10;
pub const R_XL: u8 = 12;
pub const H_SM: f32 = 24.0;
pub const H_MD: f32 = 28.0;
pub const H_LG: f32 = 32.0;
/// Table row and header row heights.
pub const ROW_H: f32 = 30.0;
pub const HEADER_H: f32 = 32.0;

pub const SHADOW_POPUP: egui::Shadow = egui::Shadow {
    offset: [0, 8],
    blur: 24,
    spread: 0,
    color: Color32::from_black_alpha(115),
};
pub const SHADOW_TOOLTIP: egui::Shadow = egui::Shadow {
    offset: [0, 4],
    blur: 12,
    spread: 0,
    color: Color32::from_black_alpha(89),
};

// ---- Legacy names, aliased to the nearest token. legacy: remove after page migration ----
pub const BG: Color32 = BG_APP; // legacy: remove after page migration
pub const TITLE_BG: Color32 = BG_SIDEBAR; // legacy: remove after page migration
pub const STRIP: Color32 = BG_CONTROL; // legacy: remove after page migration
pub const PANEL: Color32 = BG_APP; // legacy: remove after page migration
pub const PANEL2: Color32 = BG_SURFACE; // legacy: remove after page migration
pub const CELL: Color32 = BG_CONTROL; // legacy: remove after page migration
pub const CELL_HI: Color32 = Color32::from_rgb(0x34, 0x35, 0x3c); // legacy: remove after page migration
pub const LINE: Color32 = BORDER; // legacy: remove after page migration
pub const DIM: Color32 = TEXT_2; // legacy: remove after page migration
pub const LIME: Color32 = WARNING; // legacy: remove after page migration
pub const SELECT: Color32 = ACCENT; // legacy: remove after page migration
pub const LINK: Color32 = ACCENT_HOVER; // legacy: remove after page migration
pub const ONLINE: Color32 = SUCCESS; // legacy: remove after page migration
pub const DENY: Color32 = DANGER; // legacy: remove after page migration
pub const WARN: Color32 = WARNING; // legacy: remove after page migration

// ---- Type ----
pub fn ts_page_title() -> TextStyle {
    TextStyle::Name("page_title".into())
}
pub fn ts_title() -> TextStyle {
    TextStyle::Name("title".into())
}
pub fn ts_body_2() -> TextStyle {
    TextStyle::Name("body_2".into())
}
pub fn ts_caption() -> TextStyle {
    TextStyle::Name("caption".into())
}
pub fn ts_num() -> TextStyle {
    TextStyle::Name("num".into())
}

/// Semibold Inter (+ the proportional fallbacks); used by `page_title` and `title`.
pub fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// First readable monospace font the system has (SF Mono / Menlo, Cascadia / Consolas, DejaVu / Liberation).
fn system_mono_font() -> Option<FontData> {
    const PATHS: &[&str] = &[
        "/System/Library/Fonts/SFNSMono.ttf",
        "/System/Library/Fonts/Menlo.ttc",
        "C:\\Windows\\Fonts\\CascadiaMono.ttf",
        "C:\\Windows\\Fonts\\consola.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        "/usr/share/fonts/liberation-mono/LiberationMono-Regular.ttf",
    ];
    PATHS
        .iter()
        .find_map(|p| std::fs::read(p).ok())
        .map(FontData::from_owned)
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    // Inter on every platform. The TTFs in assets/fonts have their private-use cmap entries stripped
    // (Inter maps stylistic alternates there, which shadowed Phosphor's icon codepoints).
    for (name, bytes) in [
        ("inter", &include_bytes!("../../assets/fonts/Inter-Regular.ttf")[..]),
        ("inter-semibold", &include_bytes!("../../assets/fonts/Inter-SemiBold.ttf")[..]),
    ] {
        fonts
            .font_data
            .insert(name.into(), std::sync::Arc::new(FontData::from_static(bytes)));
    }
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".into());
    if let Some(data) = system_mono_font() {
        fonts.font_data.insert("system-mono".into(), std::sync::Arc::new(data));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "system-mono".into());
    }
    // Phosphor Regular, merged into the proportional family (after the text font, before the emoji fonts).
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    let mut bold = fonts.families[&FontFamily::Proportional].clone();
    bold.insert(0, "inter-semibold".into());
    fonts.families.insert(bold_family(), bold);
    ctx.set_fonts(fonts);
}

fn tint(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8)
}

fn lighten(c: Color32, t: f32) -> Color32 {
    c.lerp_to_gamma(Color32::WHITE, t)
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG_APP;
    v.window_fill = BG_ELEVATED;
    v.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    v.window_corner_radius = CornerRadius::same(R_XL);
    v.window_shadow = SHADOW_POPUP;
    v.popup_shadow = SHADOW_POPUP;
    v.menu_corner_radius = CornerRadius::same(R_LG);
    v.extreme_bg_color = BG_INPUT;
    v.faint_bg_color = HOVER;
    v.override_text_color = None;
    v.disabled_alpha = 0.4;
    v.selection.bg_fill = tint(ACCENT, 0.30);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.hyperlink_color = ACCENT_HOVER;
    v.text_cursor.stroke = Stroke::new(1.5_f32, TEXT);
    // Table cells carry no margin: the layout assumes none (egui_extras 0.38 adds one by default).
    v.table.cell_margin = egui::Margin::ZERO;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = BG_APP;
    w.noninteractive.weak_bg_fill = BG_APP;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    // bg_fill doubles as the scroll handle colour (see the scroll style below).
    for (s, weak) in [
        (&mut w.inactive, BG_CONTROL),
        (&mut w.hovered, lighten(BG_CONTROL, 0.06)),
        (&mut w.active, lighten(BG_CONTROL, 0.10)),
        (&mut w.open, lighten(BG_CONTROL, 0.06)),
    ] {
        s.corner_radius = CornerRadius::same(R_MD);
        s.expansion = 0.0;
        s.weak_bg_fill = weak;
        s.bg_fill = TEXT_3;
        s.fg_stroke = Stroke::new(1.0_f32, TEXT);
        s.bg_stroke = Stroke::NONE;
    }
    w.noninteractive.corner_radius = CornerRadius::same(R_MD);
    w.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    w.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    ctx.set_visuals(v);

    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.interact_size.y = H_MD;
        s.spacing.menu_margin = egui::Margin::same(4);
        s.spacing.window_margin = egui::Margin::same(16);
        s.spacing.tooltip_width = 360.0;
        let mut sc = egui::style::ScrollStyle::floating();
        sc.bar_width = 8.0;
        sc.floating_width = 4.0;
        sc.foreground_color = false;
        sc.dormant_background_opacity = 0.0;
        sc.active_background_opacity = 0.0;
        sc.interact_background_opacity = 0.0;
        sc.dormant_handle_opacity = 0.35;
        sc.active_handle_opacity = 0.5;
        sc.interact_handle_opacity = 0.8;
        s.spacing.scroll = sc;
        let t = &mut s.text_styles;
        t.insert(TextStyle::Body, FontId::proportional(13.0));
        t.insert(TextStyle::Button, FontId::proportional(13.0));
        t.insert(TextStyle::Small, FontId::proportional(12.0));
        t.insert(TextStyle::Heading, FontId::proportional(18.0));
        t.insert(TextStyle::Monospace, FontId::monospace(12.0));
        t.insert(ts_page_title(), FontId::new(18.0, bold_family()));
        t.insert(ts_title(), FontId::new(15.0, bold_family()));
        t.insert(ts_body_2(), FontId::proportional(13.0));
        t.insert(ts_caption(), FontId::proportional(11.0));
        t.insert(ts_num(), FontId::monospace(12.0));
    });
}

/// Small marks drawn as shapes (the system font lacks some of these symbols).
#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    /// Hollow circle, like a radio button ("not set" blocker).
    Radio,
    /// Square box, ticked when `true`.
    Check(bool),
    /// Circle with a bar (priority).
    Minus,
    /// Hexagon (quota).
    Hex,
    /// ✕
    Close,
    /// Tree arrow: open (pointing down-right) or closed (pointing right).
    Expand(bool),
    /// Filter funnel (the original's yellow filter icon).
    Funnel,
    /// Two tags (the original's "Tags" node).
    Tags,
}

/// The yellow of the original's filter and tag icons.
pub const FILTER_YELLOW: Color32 = LIME;

pub fn draw_mark(p: &egui::Painter, c: egui::Pos2, mark: Mark, color: Color32) {
    use egui::{pos2, vec2, Shape};
    let s = Stroke::new(1.3_f32, color);
    match mark {
        Mark::Radio => {
            p.circle_stroke(c, 7.5, s);
        }
        Mark::Check(on) => {
            let r = egui::Rect::from_center_size(c, vec2(14.0, 14.0));
            if on {
                p.rect_filled(r, 2.0, ACCENT);
                p.add(Shape::line(
                    vec![
                        pos2(c.x - 4.0, c.y),
                        pos2(c.x - 1.0, c.y + 3.5),
                        pos2(c.x + 4.5, c.y - 3.5),
                    ],
                    Stroke::new(1.8_f32, Color32::WHITE),
                ));
            } else {
                p.rect_stroke(r, 1.0, s, egui::StrokeKind::Inside);
            }
        }
        Mark::Minus => {
            p.circle_stroke(c, 7.5, s);
            p.line_segment([pos2(c.x - 4.0, c.y), pos2(c.x + 4.0, c.y)], s);
        }
        Mark::Hex => {
            let pts: Vec<_> = (0..6)
                .map(|i| {
                    let a = std::f32::consts::FRAC_PI_3 * i as f32 + std::f32::consts::FRAC_PI_6;
                    pos2(c.x + 8.0 * a.cos(), c.y + 8.0 * a.sin())
                })
                .collect();
            p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Mark::Close => {
            let d = 5.0;
            p.line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], s);
            p.line_segment([pos2(c.x - d, c.y + d), pos2(c.x + d, c.y - d)], s);
        }
        Mark::Expand(true) => {
            let pts = vec![
                pos2(c.x + 4.0, c.y - 4.0),
                pos2(c.x + 4.0, c.y + 4.0),
                pos2(c.x - 4.0, c.y + 4.0),
            ];
            p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Mark::Funnel => {
            let top = vec![
                pos2(c.x - 8.0, c.y - 7.0),
                pos2(c.x + 8.0, c.y - 7.0),
                pos2(c.x + 1.5, c.y),
                pos2(c.x - 1.5, c.y),
            ];
            p.add(Shape::convex_polygon(top, color, Stroke::NONE));
            p.rect_filled(
                egui::Rect::from_min_max(pos2(c.x - 1.5, c.y - 0.5), pos2(c.x + 1.5, c.y + 8.0)),
                0.0,
                color,
            );
        }
        Mark::Tags => {
            for (dx, dy, shade) in [(-2.0, -2.0, 0.8), (2.0, 2.0, 1.0)] {
                let o = pos2(c.x + dx, c.y + dy);
                let pts = vec![
                    pos2(o.x - 6.0, o.y - 4.0),
                    pos2(o.x + 2.0, o.y - 4.0),
                    pos2(o.x + 6.0, o.y),
                    pos2(o.x + 2.0, o.y + 4.0),
                    pos2(o.x - 6.0, o.y + 4.0),
                ];
                let col = Color32::from_rgb(
                    (color.r() as f32 * shade) as u8,
                    (color.g() as f32 * shade) as u8,
                    (color.b() as f32 * shade) as u8,
                );
                p.add(Shape::convex_polygon(
                    pts,
                    col,
                    Stroke::new(1.0_f32, Color32::from_gray(40)),
                ));
            }
        }
        Mark::Expand(false) => {
            let pts = vec![
                pos2(c.x - 3.0, c.y - 5.0),
                pos2(c.x + 3.0, c.y),
                pos2(c.x - 3.0, c.y + 5.0),
            ];
            p.add(Shape::closed_line(pts, s));
        }
    }
}

/// Allocates a small square and draws a mark in it.
pub fn mark(ui: &mut egui::Ui, mark: Mark, color: Color32, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    draw_mark(ui.painter(), rect.center(), mark, color);
    resp
}

/// A steady colour per app name, for apps without an icon.
pub fn app_color(name: &str) -> Color32 {
    let mut h: u32 = 2166136261;
    for b in name.to_lowercase().bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    let hue = (h % 360) as f32 / 360.0;
    egui::ecolor::Hsva::new(hue, 0.55, 0.75, 1.0).into()
}
