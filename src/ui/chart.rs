//! Traffic chart card content: download and upload lines with a gradient area fill, horizontal
//! grid only, totals for the shown span as legend chips, time marks along the bottom. One point per 2-second history bucket (see meter.rs).

use super::{kit, theme};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, FontId, Layout, Rect, Sense, Shape, Stroke};
use netcore::meter::{History, HISTORY_BUCKETS, HISTORY_BUCKET_SECONDS};
use netcore::units;

/// Spans the round button cycles through, in 2-second buckets: 2, 10 and 20 minutes.
const SPANS: [usize; 3] = [60, 300, HISTORY_BUCKETS];

/// Draws the card's content: header (title, span and pause buttons), legend chips and the plot.
/// Returns true when pause was clicked; `next_span` gets the new span when the span button is.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    ui: &mut egui::Ui,
    hist: &History,
    shown: usize,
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

    // Header: caption left, icon buttons right.
    let mut pause = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        kit::caption(ui, "Traffic");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            pause = ui
                .add(kit::IconButton::new(if paused { theme::icon::PLAY } else { theme::icon::PAUSE }).size(kit::Size::Sm))
                .on_hover_text(if paused { "Resume" } else { "Pause" })
                .clicked();
            let span = ui
                .add(kit::IconButton::new(theme::icon::CLOCK_COUNTDOWN).size(kit::Size::Sm))
                .on_hover_text(format!(
                    "Showing {}: click for another span",
                    time_label(span_secs)
                ));
            if span.clicked() {
                let i = SPANS
                    .iter()
                    .position(|s| *s == shown)
                    .map_or(0, |i| (i + 1) % SPANS.len());
                *next_span = Some(SPANS[i]);
            }
        });
    });
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
        if download {
            kit::chip_icon(
                ui,
                theme::icon::ARROW_DOWN,
                &format!("In {}", units::format_bytes(tot_in, bits)),
                kit::Tone::In,
            );
        }
        if upload {
            kit::chip_icon(
                ui,
                theme::icon::ARROW_UP,
                &format!("Out {}", units::format_bytes(tot_out, bits)),
                kit::Tone::Out,
            );
        }
    });
    ui.add_space(8.0);

    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let p = ui.painter_at(rect);
    let small = FontId::proportional(11.0);

    let max_in = nice_max(data.iter().map(|d| d.0).fold(0.0, f32::max).max(1024.0) * 1.1);
    let max_out = nice_max(data.iter().map(|d| d.1).fold(0.0, f32::max).max(1024.0) * 1.1);
    let shared = shared && download && upload;
    let (max_in, max_out) = if shared {
        let top = max_in.max(max_out);
        (top, top)
    } else {
        (max_in, max_out)
    };
    let right_axis = upload && !shared && download;
    let (lw, rw) = (46.0, if right_axis { 46.0 } else { 4.0 });
    let plot = Rect::from_min_max(
        pos2(rect.left() + lw, rect.top() + 6.0),
        pos2(rect.right() - rw, rect.bottom() - 18.0),
    );

    // Horizontal grid and axis labels only.
    let grid = Stroke::new(1.0_f32, theme::BORDER_SUBTLE);
    for f in [0.0f32, 0.5, 1.0] {
        let y = plot.bottom() - f * plot.height();
        p.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], grid);
        let l = if download { max_in } else { max_out };
        p.text(
            pos2(plot.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            axis_label(l * f, bits),
            small.clone(),
            theme::TEXT_3,
        );
        if right_axis {
            p.text(
                pos2(plot.right() + 6.0, y),
                Align2::LEFT_CENTER,
                axis_label(max_out * f, bits),
                small.clone(),
                theme::TEXT_3,
            );
        }
    }
    // Time labels: oldest left, "now" right.
    for (f, align) in [(0.0f32, Align2::LEFT_TOP), (0.5, Align2::CENTER_TOP), (1.0, Align2::RIGHT_TOP)] {
        let t = if f >= 1.0 { "now".to_string() } else { format!("-{}", time_label(span_secs * (1.0 - f as f64))) };
        p.text(
            pos2(plot.left() + f * plot.width(), plot.bottom() + 5.0),
            align,
            t,
            small.clone(),
            theme::TEXT_3,
        );
    }

    // Series: oldest at the left; upload drawn second (on top).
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
    for (visible, points, color) in [(download, pin, theme::IN), (upload, pout, theme::OUT)] {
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
                p.add(area(&points, plot.bottom(), color));
                p.add(Shape::line(points, Stroke::new(1.5_f32, color)));
            }
        }
    }
    pause
}

/// Area under a polyline: colour at 18% along the line fading to transparent at `base`.
fn area(points: &[egui::Pos2], base: f32, color: Color32) -> Shape {
    let top = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 46);
    let mut mesh = egui::Mesh::default();
    for pt in points {
        mesh.colored_vertex(*pt, top);
        mesh.colored_vertex(pos2(pt.x, base), Color32::TRANSPARENT);
    }
    for i in 0..points.len() as u32 - 1 {
        let k = i * 2;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    Shape::mesh(mesh)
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
