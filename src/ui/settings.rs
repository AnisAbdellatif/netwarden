//! The window's own settings (zoom, units, layout), kept in ui.json next to the rules.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Zoom choices offered in Window ▸ Zoom, as screen pixels per point. 1.0 is the size of the
/// original's reference picture: one point per screen pixel, whatever Windows' scaling is.
pub const ZOOMS: [f32; 7] = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSettings {
    /// Screen pixels per point (1.0 = like the reference picture).
    pub zoom: f32,
    /// Toolbar "Units": autoByte (false) or autoBit (true) for Activity rates and totals.
    pub bits: bool,
    /// Unit base: 1024 (KiB) when true, 1000 (KB) when false.
    pub binary_units: bool,
    pub with_chart: bool,
    pub cols: Columns,
    /// Activity View: keep repainting every 250 ms (off: only on input).
    pub auto_refresh: bool,
    pub chart_buckets: usize,
    pub chart_stream: ChartStream,
    pub chart_shared_axis: bool,
    /// Update channel: also offer beta (pre-release) versions.
    pub beta: bool,
    /// Sidebar shown as a 60 px icon rail.
    pub sidebar_collapsed: bool,
    /// Right-hand inspector panel shown.
    pub inspector_open: bool,
    // notifications
    pub notify_new_apps: bool,
    pub notify_quotas: bool,
    // tray
    pub tray_icon: bool,
    pub tray_rates: bool,
    pub tray_keep_running: bool,
}

/// Which Activity columns, and which Rule Status slots, are shown.
/// A movable Activity column (the name always comes first).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Col {
    RateIn,
    RateOut,
    RuleStatus,
    TotalIn,
    TotalOut,
    Conns,
    LimitIn,
    LimitOut,
    Priority,
    FwIn,
    FwOut,
    Path,
}

impl Col {
    pub const ALL: [Col; 12] = [
        Col::RateIn,
        Col::RateOut,
        Col::RuleStatus,
        Col::TotalIn,
        Col::TotalOut,
        Col::Conns,
        Col::LimitIn,
        Col::LimitOut,
        Col::Priority,
        Col::FwIn,
        Col::FwOut,
        Col::Path,
    ];

    pub fn header(self) -> (&'static str, super::SortCol) {
        use super::SortCol as S;
        match self {
            Col::RateIn => ("DL Rate", S::RateIn),
            Col::RateOut => ("UL Rate", S::RateOut),
            Col::RuleStatus => ("Rule Status", S::RuleStatus),
            Col::TotalIn => ("Total in", S::TotalIn),
            Col::TotalOut => ("Total out", S::TotalOut),
            Col::Conns => ("Conns", S::Conns),
            Col::LimitIn => ("DL Limit", S::LimitIn),
            Col::LimitOut => ("UL Limit", S::LimitOut),
            Col::Priority => ("Priority", S::Priority),
            Col::FwIn => ("In Blocker", S::FwIn),
            Col::FwOut => ("Out Blocker", S::FwOut),
            Col::Path => ("Path", S::Path),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Columns {
    /// Left-to-right order of the movable columns (repaired if a file repeats or drops one).
    #[serde(deserialize_with = "de_order")]
    pub order: [Col; 12],
    pub rate_in: bool,
    pub rate_out: bool,
    pub total_in: bool,
    pub total_out: bool,
    pub rule_status: bool,
    pub priority: bool,
    pub limit_in: bool,
    pub limit_out: bool,
    pub fw_in: bool,
    pub fw_out: bool,
    pub path: bool,
}

/// Older files list 11 columns (no Path); repair them to the full order.
fn de_order<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[Col; 12], D::Error> {
    let mut v: Vec<Col> = Vec::new();
    for c in Vec::<Col>::deserialize(d)?.into_iter().chain(Col::ALL) {
        if !v.contains(&c) {
            v.push(c);
        }
    }
    v.try_into().map_err(|_| serde::de::Error::custom("column order"))
}

impl Columns {
    fn full_order(&self) -> Vec<Col> {
        let mut v: Vec<Col> = Vec::new();
        for c in self.order.into_iter().chain(Col::ALL) {
            if !v.contains(&c) {
                v.push(c);
            }
        }
        v
    }

    /// The on/off flag of a column; None for Conns, which follows the totals.
    pub fn flag_mut(&mut self, c: Col) -> Option<&mut bool> {
        Some(match c {
            Col::RateIn => &mut self.rate_in,
            Col::RateOut => &mut self.rate_out,
            Col::RuleStatus => &mut self.rule_status,
            Col::TotalIn => &mut self.total_in,
            Col::TotalOut => &mut self.total_out,
            Col::Conns => return None,
            Col::LimitIn => &mut self.limit_in,
            Col::LimitOut => &mut self.limit_out,
            Col::Priority => &mut self.priority,
            Col::FwIn => &mut self.fw_in,
            Col::FwOut => &mut self.fw_out,
            Col::Path => &mut self.path,
        })
    }

    /// The shown columns in order; Conns follows the two totals.
    pub fn visible(&self) -> Vec<Col> {
        self.full_order()
            .into_iter()
            .filter(|c| match c {
                Col::RateIn => self.rate_in,
                Col::RateOut => self.rate_out,
                Col::RuleStatus => self.rule_status,
                Col::TotalIn => self.total_in,
                Col::TotalOut => self.total_out,
                Col::Conns => self.total_in || self.total_out,
                Col::LimitIn => self.limit_in,
                Col::LimitOut => self.limit_out,
                Col::Priority => self.priority,
                Col::FwIn => self.fw_in,
                Col::FwOut => self.fw_out,
                Col::Path => self.path,
            })
            .collect()
    }

    /// Move `from` to where `to` is.
    pub fn move_col(&mut self, from: Col, to: Col) {
        let mut v = self.full_order();
        v.retain(|c| *c != from);
        let at = v.iter().position(|c| *c == to).unwrap_or(v.len());
        v.insert(
            if from_before(&self.full_order(), from, to) {
                at + 1
            } else {
                at
            },
            from,
        );
        self.order.copy_from_slice(&v);
    }
}

fn from_before(order: &[Col], from: Col, to: Col) -> bool {
    order.iter().position(|c| *c == from) < order.iter().position(|c| *c == to)
}

impl Default for Columns {
    fn default() -> Self {
        Columns {
            order: Col::ALL,
            rate_in: true,
            rate_out: true,
            total_in: false,
            total_out: false,
            rule_status: true,
            priority: false,
            limit_in: false,
            limit_out: false,
            fw_in: false,
            fw_out: false,
            path: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartStream {
    #[default]
    Both,
    Download,
    Upload,
}

impl ChartStream {
    pub fn label(self) -> &'static str {
        match self {
            Self::Both => "Upload and Download",
            Self::Download => "Download",
            Self::Upload => "Upload",
        }
    }
}

impl Default for UiSettings {
    fn default() -> Self {
        UiSettings {
            zoom: 1.0,
            bits: false,
            binary_units: false,
            with_chart: true,
            cols: Columns::default(),
            auto_refresh: true,
            chart_buckets: 300,
            chart_stream: ChartStream::Both,
            chart_shared_axis: false,
            beta: false,
            sidebar_collapsed: false,
            inspector_open: true,
            // notifications
            notify_new_apps: true,
            notify_quotas: true,
            // tray
            tray_icon: true,
            tray_rates: false,
            tray_keep_running: false,
        }
    }
}

fn file(dir: &Path) -> PathBuf {
    dir.join("ui.json")
}

impl UiSettings {
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(file(dir))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) {
        let _ = self.try_save(dir);
    }

    pub fn try_save(&self, dir: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        netcore::fsuser::as_user(dir, || {
            std::fs::create_dir_all(dir)?;
            std::fs::write(file(dir), text)
        })
    }
}

/// Screen pixels per point that zoom 100% means: one pixel on Windows (its display scaling is
/// offered as a separate choice), the display's own scale on macOS (2 on Retina).
pub(crate) fn unit_scale(native: f32) -> f32 {
    if cfg!(target_os = "macos") {
        native
    } else {
        1.0
    }
}

// Native logical pixels, independent of NetWarden's content zoom.
pub(super) fn valid_size([w, h]: [f32; 2]) -> Option<[f32; 2]> {
    ((900.0..=16384.0).contains(&w) && (560.0..=16384.0).contains(&h)).then_some([w, h])
}

pub(crate) fn load_window_size(dir: &Path) -> Option<[f32; 2]> {
    let text = std::fs::read_to_string(dir.join("window-size.json")).ok()?;
    valid_size(serde_json::from_str(&text).ok()?)
}

pub(crate) fn save_window_size(dir: &Path, size: [f32; 2]) {
    let Some(size) = valid_size(size) else { return };
    let _ = netcore::fsuser::as_user(dir, || {
        std::fs::create_dir_all(dir)?;
        std::fs::write(
            dir.join("window-size.json"),
            format!("[{},{}]", size[0], size[1]),
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered_size_rejects_invalid_window_dimensions() {
        assert_eq!(valid_size([1100.0, 760.0]), Some([1100.0, 760.0]));
        assert_eq!(valid_size([0.0, 760.0]), None);
        assert_eq!(valid_size([1100.0, f32::NAN]), None);
    }

    #[test]
    fn columns_move_and_repair() {
        let mut c = Columns::default();
        c.move_col(Col::RateIn, Col::RuleStatus);
        assert_eq!(&c.order[..3], [Col::RateOut, Col::RuleStatus, Col::RateIn]);
        c.move_col(Col::Conns, Col::RateOut);
        assert_eq!(c.order[0], Col::Conns);
        let broken = Columns {
            order: [Col::Conns; 12],
            ..Columns::default()
        };
        assert_eq!(broken.full_order().len(), 12);
    }

    #[test]
    fn eleven_column_order_from_older_files_gains_path() {
        let c: Columns = serde_json::from_str(r#"{"order":["Conns","RateIn","RateOut","RuleStatus","TotalIn","TotalOut","LimitIn","LimitOut","Priority","FwIn","FwOut"]}"#).unwrap();
        assert_eq!((c.order[0], c.order[11], c.path), (Col::Conns, Col::Path, false));
    }

    #[test]
    fn older_preferences_keep_their_values_and_get_new_defaults() {
        let settings: UiSettings = serde_json::from_str(
            r#"{"zoom":1.25,"bits":true,"with_chart":false,"rate_bits":false}"#,
        )
        .unwrap();
        assert_eq!(settings.zoom, 1.25);
        assert!(settings.bits);
        assert!(!settings.with_chart);
        assert!(!settings.cols.total_in && settings.auto_refresh);
        assert_eq!(settings.chart_buckets, 300);
        assert!(settings.tray_icon && !settings.tray_rates && !settings.tray_keep_running);
    }

    #[test]
    fn activity_and_chart_preferences_round_trip() {
        let settings = UiSettings {
            cols: Columns {
                total_in: true,
                rate_out: false,
                ..Columns::default()
            },
            tray_rates: true,
            tray_keep_running: true,
            auto_refresh: false,
            chart_buckets: 600,
            chart_stream: ChartStream::Download,
            chart_shared_axis: true,
            ..UiSettings::default()
        };
        let text = serde_json::to_string(&settings).unwrap();
        let restored: UiSettings = serde_json::from_str(&text).unwrap();
        assert!(restored.cols.total_in && !restored.cols.rate_out && !restored.auto_refresh);
        assert_eq!(restored.chart_buckets, 600);
        assert_eq!(restored.chart_stream, ChartStream::Download);
        assert!(restored.chart_shared_axis);
        assert!(restored.tray_rates && restored.tray_keep_running);
    }
}
