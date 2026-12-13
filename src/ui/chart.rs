//! Traffic chart in the original's style: download as a green line on the left scale,
//! upload as a red line on the right scale, totals for the shown span in the legend, time
//! marks along the bottom. One point per 2-second history bucket (see meter.rs).

use super::theme;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Sense, Shape, Stroke};
use netcore::meter::{History, HISTORY_BUCKETS, HISTORY_BUCKET_SECONDS};
use netcore::units;

/// Spans the round button cycles through, in 2-second buckets: 2, 10 and 20 minutes.
const SPANS: [usize; 3] = [60, 300, HISTORY_BUCKETS];

/// Draws the chart; returns true when the pause button was clicked. `next_span` gets the new
/// span when the span button is clicked.
pub fn draw(
    ui: &mut egui::Ui,
    hist: &History,
    shown: usize,
    name: &str,
    paused: bool,
    height: f32,
    (stream, shared): (super::settings::ChartStream, bool),
    next_span: &mut Option<usize>,
    bits: bool,
) -> bool {
    use super::settings::ChartStream;
    let download = stream != ChartStream::Upload;
    let upload = stream != ChartStream::Download;
    // Include the current bucket so measured traffic shows up on the chart as soon
    // as a poll finds it. Rates are normalized to the same two-second bucket size.
    let all = hist.rates();
    let data = &all[all.len().saturating_sub(shown)..];
    let span_secs = shown as f64 * HISTORY_BUCKET_SECONDS;
    let (tot_in, tot_out) = hist
        .buckets
        .iter()
        .rev()
        .take(shown)
        .fold((0u64, 0u64), |(i, o), &(di, dout)| {
            (i.saturating_add(di), o.saturating_add(dout))
        });
    let (tot_in, tot_out) = (tot_in as f64, tot_out as f64);

    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let p = ui.painter_at(rect);
    let small = FontId::proportional(13.5);

    // Legend
    let ly = rect.top() + 9.0;
    if download {
        p.text(
            pos2(rect.left() + 6.0, ly),
            Align2::LEFT_CENTER,
            format!("Download ({})", units::format_bytes(tot_in, bits)),
            small.clone(),
            theme::IN,
        );
    }
    p.text(
        pos2(rect.center().x - 10.0, ly),
        Align2::CENTER_CENTER,
        name,
        small.clone(),
        theme::DIM,
    );
    if upload {
        p.text(
            pos2(rect.right() - 6.0, ly),
            Align2::RIGHT_CENTER,
            format!("Upload ({})", units::format_bytes(tot_out, bits)),
            small.clone(),
            theme::OUT,
        );
    }

    let plot = Rect::from_min_max(
        pos2(rect.left() + 74.0, rect.top() + 24.0),
        pos2(rect.right() - 92.0, rect.bottom() - 26.0),
    );
    let max_in = nice_max(data.iter().map(|d| d.0).fold(0.0, f32::max).max(1024.0) * 1.1);
    let max_out = nice_max(data.iter().map(|d| d.1).fold(0.0, f32::max).max(1024.0) * 1.1);
    let shared = shared && download && upload;
    let (max_in, max_out) = if shared {
        let top = max_in.max(max_out);
        (top, top)
    } else {
        (max_in, max_out)
    };

    // Axes
    let axis = Stroke::new(1.0_f32, Color32::from_gray(120));
    p.line_segment([plot.left_bottom(), plot.right_bottom()], axis);
    if download {
        p.line_segment([plot.left_top(), plot.left_bottom()], axis);
    }
    if upload && !shared {
        p.line_segment(
            [plot.right_top(), plot.right_bottom()],
            Stroke::new(1.0_f32, theme::OUT),
        );
    }
    for f in [0.0f32, 0.5, 1.0] {
        let y = plot.bottom() - f * plot.height();
        if download {
            p.text(
                pos2(plot.left() - 6.0, y),
                Align2::RIGHT_CENTER,
                axis_label(max_in * f, bits),
                small.clone(),
                theme::DIM,
            );
        }
        if upload && !shared {
            p.text(
                pos2(plot.right() + 6.0, y),
                Align2::LEFT_CENTER,
                axis_label(max_out * f, bits),
                small.clone(),
                theme::OUT,
            );
        }
    }
    for i in 0..=6 {
        let f = i as f32 / 6.0;
        let x = plot.left() + f * plot.width();
        p.line_segment([pos2(x, plot.bottom()), pos2(x, plot.bottom() + 4.0)], axis);
        p.text(
            pos2(x, plot.bottom() + 6.0),
            Align2::CENTER_TOP,
            time_label(span_secs * f as f64),
            small.clone(),
            theme::DIM,
        );
    }

    // Lines: oldest at the left.
    let step = plot.width() / (shown.max(2) - 1) as f32;
    let start = shown.saturating_sub(data.len());
    let line = |sel: fn(&(f32, f32)) -> f32, top: f32| -> Vec<egui::Pos2> {
        data.iter()
            .enumerate()
            .map(|(i, d)| {
                pos2(
                    plot.left() + (start + i) as f32 * step,
                    plot.bottom() - (sel(d) / top).clamp(0.0, 1.0) * plot.height(),
                )
            })
            .collect()
    };
    let pin = line(|d| d.0, max_in);
    let pout = line(|d| d.1, max_out);
    for (visible, points, color) in [(upload, pout, theme::OUT), (download, pin, theme::IN)] {
        if !visible {
            continue;
        }
        match points.as_slice() {
            [] => {}
            [point] if point.y < plot.bottom() => {
                p.circle_filled(*point, 2.0, color);
            }
            [_] => {}
            _ => {
                p.add(Shape::line(points, Stroke::new(1.2_f32, color)));
            }
        }
    }

    // Round buttons: pause, and span.
    let b1 = Rect::from_center_size(
        pos2(rect.right() - 22.0, rect.top() + 48.0),
        vec2(28.0, 28.0),
    );
    let b2 = Rect::from_center_size(
        pos2(rect.right() - 22.0, rect.bottom() - 20.0),
        vec2(28.0, 28.0),
    );
    let r1 = ui
        .interact(b1, ui.scope_id().with("pause"), Sense::click())
        .on_hover_text(if paused { "Resume" } else { "Pause" });
    let r2 = ui
        .interact(b2, ui.scope_id().with("span"), Sense::click())
        .on_hover_text(format!(
            "Showing {} — click for another span",
            time_label(span_secs)
        ));
    let p = ui.painter();
    for (b, r, glyph) in [(b1, &r1, if paused { "⏵" } else { "⏸" }), (b2, &r2, "⟲")] {
        let fill = if r.hovered() {
            Color32::from_rgb(0x3a, 0xb0, 0xf0)
        } else {
            theme::ACCENT
        };
        p.circle_filled(b.center(), 14.0, fill);
        p.text(
            b.center(),
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(14.0),
            Color32::WHITE,
        );
    }
    if r2.clicked() {
        let i = SPANS
            .iter()
            .position(|s| *s == shown)
            .map_or(0, |i| (i + 1) % SPANS.len());
        *next_span = Some(SPANS[i]);
    }
    r1.clicked()
}

fn axis_label(bytes_per_sec: f32, bits: bool) -> String {
    if bytes_per_sec <= 0.0 {
        return "0".into();
    }
    units::format_bytes(bytes_per_sec as f64, bits)
}

/// "1m 40s", "5m", "40s".
fn time_label(secs: f64) -> String {
    let s = secs.round() as u64;
    match (s / 60, s % 60) {
        (0, 0) => "0".into(),
        (0, s) => format!("{s}s"),
        (m, 0) => format!("{m}m"),
        (m, s) => format!("{m}m {s}s"),
    }
}

/// Rounds up to a tidy scale top (1, 2, 5 × a power of 1024).
fn nice_max(v: f32) -> f32 {
    let base = 1024f32.powf((v.max(1.0).log(1024.0)).floor());
    let n = v / base;
    let m = [
        1.0, 2.0, 4.0, 5.0, 10.0, 20.0, 40.0, 50.0, 100.0, 200.0, 400.0, 500.0, 1024.0,
    ]
    .into_iter()
    .find(|m| *m >= n)
    .unwrap_or(1024.0);
    m * base
}
