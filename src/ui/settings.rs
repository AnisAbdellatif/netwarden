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
    pub with_chart: bool,
    pub more_columns: bool,
    pub chart_buckets: usize,
    pub chart_stream: ChartStream,
    pub chart_shared_axis: bool,
    /// Update channel: also offer beta (pre-release) versions.
    pub beta: bool,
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
            with_chart: true,
            more_columns: false,
            chart_buckets: 300,
            chart_stream: ChartStream::Both,
            chart_shared_axis: false,
            beta: false,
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
            netcore::fsuser::write_atomic(&file(dir), text.as_bytes())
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
        netcore::fsuser::write_atomic(
            &dir.join("window-size.json"),
            format!("[{},{}]", size[0], size[1]).as_bytes(),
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
    fn older_preferences_keep_their_values_and_get_new_defaults() {
        let settings: UiSettings = serde_json::from_str(
            r#"{"zoom":1.25,"bits":true,"with_chart":false,"rate_bits":false}"#,
        )
        .unwrap();
        assert_eq!(settings.zoom, 1.25);
        assert!(settings.bits);
        assert!(!settings.with_chart);
        assert!(!settings.more_columns);
        assert_eq!(settings.chart_buckets, 300);
    }

    #[test]
    fn activity_and_chart_preferences_round_trip() {
        let settings = UiSettings {
            more_columns: true,
            chart_buckets: 600,
            chart_stream: ChartStream::Download,
            chart_shared_axis: true,
            ..UiSettings::default()
        };
        let text = serde_json::to_string(&settings).unwrap();
        let restored: UiSettings = serde_json::from_str(&text).unwrap();
        assert!(restored.more_columns);
        assert_eq!(restored.chart_buckets, 600);
        assert_eq!(restored.chart_stream, ChartStream::Download);
        assert!(restored.chart_shared_axis);
    }
}
