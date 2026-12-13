//! Recorded traffic, independent of the resettable counters and live rate chart.
use super::{kit, theme, NetWardenApp};
use eframe::egui::{self, Align, Layout, Sense, Ui};
use netcore::{units, AppKey, DailyLedger};
use time::{Date, OffsetDateTime};

pub(super) struct Stats {
    key: Option<AppKey>,
    days: i32,
}

impl Stats {
    pub fn new(key: Option<AppKey>) -> Self {
        Self { key, days: 7 }
    }

    fn rows(&self, ledger: &DailyLedger, today: i32, retention: i32) -> Vec<(i32, u64, u64)> {
        let count = self.days.min(retention).max(1);
        ledger.series(self.key.as_deref(), today - count + 1, today)
    }
}

fn date(day: i32) -> String {
    Date::from_julian_day(OffsetDateTime::UNIX_EPOCH.date().to_julian_day() + day)
        .unwrap()
        .to_string()
}

pub(super) fn show(app: &mut NetWardenApp, ctx: &egui::Context) {
    let Some(stats) = &mut app.traffic_stats else {
        return;
    };
    let engine = &app.engine;
    let name = stats
        .key
        .as_deref()
        .map_or_else(|| "All apps".to_owned(), |k| engine.path_name(k).1);
    let today = netcore::ledger::local_day(
        OffsetDateTime::now_utc().unix_timestamp(),
        engine.utc_offset_secs,
    );
    let fmt = |n: u64| units::format_bytes(n as f64, app.bits);
    let mut open = true;
    kit::Modal::new("traffic_stats", "Traffic stats").width(660.).height(550.).show(ctx, &mut open, |ui| {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                kit::segmented(ui, &mut stats.days, &[(1, "Today"), (7, "7 days"), (30, "30 days"), (90, "90 days")]);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(kit::rt::title(&name)).truncate()).on_hover_text(&name);
                });
            });
        });
        let rows = stats.rows(&engine.ledger, today, engine.rules.history_days);
        let (down, up) = rows.iter().fold((0u64, 0u64), |(d,u), &(_,i,o)| (d.saturating_add(i),u.saturating_add(o)));
        kit::small(ui, &format!("{} – {} UTC · Recorded traffic only", date(rows[0].0), date(today)));
        kit::card(ui, |ui| {
            ui.columns(3, |cols| {
                for (col, (label, value)) in cols.iter_mut().zip([("Downloaded", down), ("Uploaded", up), ("Total", down.saturating_add(up))]) {
                    kit::body_2(col, label);
                    kit::page_title(col, &fmt(value));
                }
            });
        });
        let peak = rows.iter().map(|(_,d,u)| d.saturating_add(*u)).max().unwrap_or(0);
        if peak == 0 {
            kit::small(ui, "No traffic recorded for this period.");
            return;
        }
        ui.add_space(6.);
        columns(ui, |i, col| { kit::caption(col, ["Day", "Download", "Upload", "Total"][i]); });
        kit::hline(ui, 0.);
        egui::ScrollArea::vertical().id_salt(("daily",stats.days)).max_height((ui.available_height() - 42.).clamp(90., 240.)).show(ui, |ui| {
            for &(day, d, u) in rows.iter().rev() {
                let total = d.saturating_add(u);
                columns(ui, |i, col| {
                    if i == 0 {
                        kit::small(col, &date(day));
                    } else {
                        let n = [0, d, u, total][i];
                        kit::num(col, &fmt(n));
                        if i == 3 {
                            let (mut bar, response) = col.allocate_exact_size(egui::vec2(col.available_width() - 10., 4.), Sense::hover());
                            response.on_hover_text(format!("{} · {} total", date(day), fmt(total)));
                            bar.set_width(bar.width() * (total as f64 / peak as f64) as f32);
                            col.painter().rect_filled(bar, 2., theme::ACCENT);
                        }
                    }
                });
            }
        });
        kit::small(ui, "Resetting totals does not erase daily history. Retention is set in Settings → Data.");
    });
    if !open {
        app.traffic_stats = None;
    }
}

fn columns(ui: &mut Ui, mut cell: impl FnMut(usize, &mut Ui)) {
    ui.columns(4, |cols| {
        for (i, col) in cols.iter_mut().enumerate() {
            col.spacing_mut().item_spacing.y = 3.;
            cell(i, col);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inclusive_window_respects_scope_and_retention() {
        let mut ledger = DailyLedger::default();
        ledger.add(1, "a", 100, 0);
        ledger.add(3, "a", 3, 5);
        ledger.add(3, "b", 1, 2);
        let mut stats = Stats::new(Some("a".into()));
        assert_eq!(stats.rows(&ledger, 3, 2), [(2, 0, 0), (3, 3, 5)]);
        stats.key = None;
        stats.days = 1;
        assert_eq!(stats.rows(&ledger, 3, 93), [(3, 4, 7)]);
        assert_eq!(date(0), "1970-01-01");
    }
}
