//! Colours, font and egui style, matched to the original's dark theme.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};

// Palette measured from the reference picture (Material colours on a #222222 background).

pub const BG: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
/// The light Windows title bar of the reference picture.
pub const TITLE_BG: Color32 = Color32::from_rgb(0xf3, 0xf3, 0xf3);
/// Tab strip, pane title bars, the bottom strip and the Info View's rule cells.
pub const STRIP: Color32 = Color32::from_rgb(0x37, 0x37, 0x37);
pub const PANEL: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
pub const PANEL2: Color32 = Color32::from_rgb(0x2d, 0x2d, 0x2d);
/// Background of a busy rate cell.
pub const CELL: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
/// The Rule Status pill.
pub const PILL: Color32 = Color32::from_rgb(0x27, 0x27, 0x27);
pub const CELL_HI: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
/// Column separators and frames.
pub const LINE: Color32 = Color32::from_rgb(0x4e, 0x4e, 0x4e);
/// Border between the left and right panes.
pub const PANE_BORDER: Color32 = Color32::from_rgb(0x32, 0x32, 0x32);
pub const TEXT: Color32 = Color32::from_rgb(0xf9, 0xf9, 0xf9);
pub const DIM: Color32 = Color32::from_rgb(0xa2, 0xa2, 0xa2);
/// The lime of the computer name, the active tab and the filter icons.
pub const LIME: Color32 = Color32::from_rgb(0xcd, 0xdc, 0x39);
/// Selected row.
pub const SELECT: Color32 = Color32::from_rgb(0x03, 0xa9, 0xf4);
pub const LINK: Color32 = Color32::from_rgb(0x29, 0xb6, 0xf6);
pub const ACCENT: Color32 = Color32::from_rgb(0x03, 0xa9, 0xf4);
pub const ONLINE: Color32 = Color32::from_rgb(0xc6, 0xff, 0x00);
/// Download / incoming.
pub const IN: Color32 = Color32::from_rgb(0x9c, 0xcc, 0x65);
/// Upload / outgoing.
pub const OUT: Color32 = Color32::from_rgb(0xf4, 0x43, 0x36);
pub const DENY: Color32 = Color32::from_rgb(0xe5, 0x45, 0x3b);
pub const WARN: Color32 = Color32::from_rgb(0xe0, 0xa8, 0x2a);

pub fn apply(ctx: &egui::Context) {
    if let Some(bytes) = netplatform::system_ui_font() {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert(
            "system-ui".into(),
            std::sync::Arc::new(FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "system-ui".into());
        ctx.set_fonts(fonts);
    }
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL2;
    v.extreme_bg_color = Color32::from_rgb(0x1c, 0x1c, 0x1c);
    v.faint_bg_color = Color32::from_rgb(0x28, 0x28, 0x28);
    // Scroll bars: the original's solid grey bar.
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = SELECT;
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.hyperlink_color = LINK;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.noninteractive.bg_fill = BG;
    v.widgets.inactive.bg_fill = PANEL2;
    v.widgets.inactive.weak_bg_fill = PANEL2;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0x55, 0x55, 0x55));
    v.widgets.hovered.weak_bg_fill = CELL_HI;
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(2);
    }
    v.window_corner_radius = CornerRadius::same(4);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        s.spacing.interact_size.y = 24.0;
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = 12.0;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.0));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(15.0));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(12.0));
        s.text_styles
            .insert(TextStyle::Heading, FontId::proportional(20.0));
        s.text_styles
            .insert(TextStyle::Monospace, FontId::monospace(13.5));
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
    /// "Collapse all": two arrows pointing back to a bar.
    Collapse,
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
        Mark::Collapse => {
            let s = Stroke::new(1.8_f32, color);
            for dy in [-3.0, 3.0] {
                let y = c.y + dy;
                p.line_segment([pos2(c.x - 6.0, y), pos2(c.x + 7.0, y)], s);
                p.line_segment(
                    [
                        pos2(c.x - 6.0, y),
                        pos2(c.x - 2.5, y - 3.0 * dy.signum() * -1.0),
                    ],
                    s,
                );
            }
            p.line_segment([pos2(c.x - 8.0, c.y - 7.0), pos2(c.x - 8.0, c.y + 7.0)], s);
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
