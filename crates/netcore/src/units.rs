//! Byte/bit units, formatting and limit parsing.
//!
//! Mirrors the unit list of the original (Byte, KB, MB, GB, bit, Kbit, Mbit, Gbit).
//! The base (1000 or 1024) is a process-wide setting, see [`set_base`].

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

/// What "a kilobyte" is. Process-wide (an atomic) so every formatter and parser agrees without
/// threading a parameter through the UI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnitBase {
    /// 1024 with the plain KB/MB labels: what the CLI and Android always did. The default.
    #[default]
    Classic,
    /// 1000, labelled KB/MB (macOS Finder, ISPs).
    Decimal,
    /// 1024, labelled KiB/MiB.
    Binary,
}

static BASE: AtomicU8 = AtomicU8::new(0);

/// Sets the base for the whole process (the desktop app does this from its setting).
pub fn set_base(base: UnitBase) {
    BASE.store(base as u8, Ordering::Relaxed);
}

pub fn base() -> UnitBase {
    match BASE.load(Ordering::Relaxed) {
        1 => UnitBase::Decimal,
        2 => UnitBase::Binary,
        _ => UnitBase::Classic,
    }
}

impl UnitBase {
    fn k(self) -> f64 {
        if self == UnitBase::Decimal {
            1000.0
        } else {
            1024.0
        }
    }
}

/// Largest limit a rule can hold, in bytes per second (a 32-bit unsigned value).
pub const MAX_LIMIT_BPS: f64 = 4_294_967_295.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ByteUnit {
    Byte,
    Kilobyte,
    Megabyte,
    Gigabyte,
    Bit,
    Kbit,
    Mbit,
    Gbit,
}

impl ByteUnit {
    pub const BYTES: [ByteUnit; 4] = [
        ByteUnit::Byte,
        ByteUnit::Kilobyte,
        ByteUnit::Megabyte,
        ByteUnit::Gigabyte,
    ];
    pub const BITS: [ByteUnit; 4] = [
        ByteUnit::Bit,
        ByteUnit::Kbit,
        ByteUnit::Mbit,
        ByteUnit::Gbit,
    ];
    pub const ALL: [ByteUnit; 8] = [
        ByteUnit::Byte,
        ByteUnit::Kilobyte,
        ByteUnit::Megabyte,
        ByteUnit::Gigabyte,
        ByteUnit::Bit,
        ByteUnit::Kbit,
        ByteUnit::Mbit,
        ByteUnit::Gbit,
    ];

    /// How many bytes one of this unit is.
    pub fn bytes(self) -> f64 {
        self.bytes_in(base())
    }

    pub fn bytes_in(self, base: UnitBase) -> f64 {
        let k = base.k();
        match self {
            ByteUnit::Byte => 1.0,
            ByteUnit::Kilobyte => k,
            ByteUnit::Megabyte => k * k,
            ByteUnit::Gigabyte => k * k * k,
            ByteUnit::Bit => 1.0 / 8.0,
            ByteUnit::Kbit => k / 8.0,
            ByteUnit::Mbit => k * k / 8.0,
            ByteUnit::Gbit => k * k * k / 8.0,
        }
    }

    pub fn label(self) -> &'static str {
        self.label_in(base())
    }

    pub fn label_in(self, base: UnitBase) -> &'static str {
        let bin = base == UnitBase::Binary;
        match self {
            ByteUnit::Byte => "B",
            ByteUnit::Kilobyte if bin => "KiB",
            ByteUnit::Megabyte if bin => "MiB",
            ByteUnit::Gigabyte if bin => "GiB",
            ByteUnit::Kbit if bin => "Kibit",
            ByteUnit::Mbit if bin => "Mibit",
            ByteUnit::Gbit if bin => "Gibit",
            ByteUnit::Kilobyte => "KB",
            ByteUnit::Megabyte => "MB",
            ByteUnit::Gigabyte => "GB",
            ByteUnit::Bit => "bit",
            ByteUnit::Kbit => "kbit",
            ByteUnit::Mbit => "Mbit",
            ByteUnit::Gbit => "Gbit",
        }
    }

    pub fn is_bits(self) -> bool {
        matches!(
            self,
            ByteUnit::Bit | ByteUnit::Kbit | ByteUnit::Mbit | ByteUnit::Gbit
        )
    }

    /// The same family (bytes or bits) as `self`.
    pub fn family(self) -> [ByteUnit; 4] {
        if self.is_bits() {
            Self::BITS
        } else {
            Self::BYTES
        }
    }
}

/// Converts bytes to a value in `unit`.
pub fn to_unit(bytes: f64, unit: ByteUnit) -> f64 {
    bytes / unit.bytes()
}

/// Converts a value in `unit` to bytes.
pub fn from_unit(value: f64, unit: ByteUnit) -> f64 {
    value * unit.bytes()
}

/// The largest unit of the family in which `bytes` is at least 1.
pub fn auto_unit(bytes: f64, bits: bool) -> ByteUnit {
    let family = if bits {
        ByteUnit::BITS
    } else {
        ByteUnit::BYTES
    };
    let mut chosen = family[0];
    for u in family {
        if bytes.abs() >= u.bytes() {
            chosen = u;
        }
    }
    chosen
}

fn fmt_value(v: f64) -> String {
    if v >= 100.0 || v == v.trunc() {
        format!("{:.0}", v)
    } else if v >= 10.0 {
        format!("{:.1}", v)
    } else {
        format!("{:.2}", v)
    }
}

/// "12.3 MB"
pub fn format_bytes(bytes: f64, bits: bool) -> String {
    let u = auto_unit(bytes, bits);
    format!("{} {}", fmt_value(to_unit(bytes, u)), u.label())
}

/// "12.3 KB/s"; an empty string for zero so quiet rows stay calm.
pub fn format_rate(bytes_per_sec: f64, bits: bool) -> String {
    if bytes_per_sec < 0.5 {
        return String::new();
    }
    format!("{}/s", format_bytes(bytes_per_sec, bits))
}

/// A limit shown in `unit`, rounded to 4 decimals like the original inline editor.
pub fn limit_in_unit(limit_bps: u32, unit: ByteUnit) -> String {
    let v = to_unit(limit_bps as f64, unit);
    let r = (v * 10_000.0).round() / 10_000.0;
    let s = format!("{:.4}", r);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[derive(Clone, Debug, PartialEq)]
pub enum LimitError {
    NotANumber,
    /// Zero or negative.
    Invalid,
    /// Above [`MAX_LIMIT_BPS`].
    TooLarge,
}

impl std::fmt::Display for LimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LimitError::NotANumber => write!(f, "Type a number"),
            LimitError::Invalid => write!(f, "Invalid value"),
            LimitError::TooLarge => write!(
                f,
                "The limit can't be more than {}/s",
                format_bytes(MAX_LIMIT_BPS, false)
            ),
        }
    }
}

/// Parses a limit typed in `unit` into bytes per second, with the original's bounds:
/// the value must be above 0 and at most 4294967295 B/s.
pub fn parse_limit(text: &str, unit: ByteUnit) -> Result<u32, LimitError> {
    let t = text.trim().replace(',', ".");
    let v: f64 = t.parse().map_err(|_| LimitError::NotANumber)?;
    let bytes = from_unit(v, unit);
    if !(bytes > 0.0) {
        return Err(LimitError::Invalid);
    }
    if bytes > MAX_LIMIT_BPS {
        return Err(LimitError::TooLarge);
    }
    Ok(bytes.round().max(1.0) as u32)
}

/// Parses a rate like `500KB/s`, `10Mbit` or `1.5MB`: a number and an optional unit
/// (case-insensitive, `/s` optional, bytes when missing), bounds as [`parse_limit`].
pub fn parse_rate(text: &str) -> Result<u32, LimitError> {
    let t = text.trim();
    let t = t
        .strip_suffix("/s")
        .or_else(|| t.strip_suffix("/S"))
        .unwrap_or(t);
    let split = t
        .find(|c: char| !(c.is_ascii_digit() || "+-.,".contains(c)))
        .unwrap_or(t.len());
    let (num, unit) = t.split_at(split);
    let unit = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => ByteUnit::Byte,
        "kb" | "kib" => ByteUnit::Kilobyte,
        "mb" | "mib" => ByteUnit::Megabyte,
        "gb" | "gib" => ByteUnit::Gigabyte,
        "bit" => ByteUnit::Bit,
        "kbit" | "kibit" => ByteUnit::Kbit,
        "mbit" | "mibit" => ByteUnit::Mbit,
        "gbit" | "gibit" => ByteUnit::Gbit,
        _ => return Err(LimitError::Invalid),
    };
    parse_limit(num, unit)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The base is global: tests that read it run one at a time.
    static BASE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn lock() -> std::sync::MutexGuard<'static, ()> {
        BASE_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn parse_rate_units() {
        let _g = lock();
        assert_eq!(parse_rate("500"), Ok(500));
        assert_eq!(parse_rate("500B/s"), Ok(500));
        assert_eq!(parse_rate("500KB/s"), Ok(512_000));
        assert_eq!(parse_rate("1.5MB"), Ok(1_572_864));
        assert_eq!(parse_rate("1gb"), Ok(1 << 30));
        assert_eq!(parse_rate("8bit"), Ok(1));
        assert_eq!(parse_rate("10kbit"), Ok(1280));
        assert_eq!(parse_rate("10Mbit/s"), Ok(1_310_720));
        assert_eq!(parse_rate(" 1 Gbit "), Ok(134_217_728));
        assert_eq!(parse_rate(""), Err(LimitError::NotANumber));
        assert_eq!(parse_rate("KB"), Err(LimitError::NotANumber));
        assert_eq!(parse_rate("fast"), Err(LimitError::Invalid));
        assert_eq!(parse_rate("5furlongs"), Err(LimitError::Invalid));
        assert_eq!(parse_rate("0KB"), Err(LimitError::Invalid));
        assert_eq!(parse_rate("-5KB"), Err(LimitError::Invalid));
        assert_eq!(parse_rate("5GB"), Err(LimitError::TooLarge));
    }

    #[test]
    fn units_use_1024() {
        let _g = lock();
        assert_eq!(ByteUnit::Kilobyte.bytes(), 1024.0);
        assert_eq!(ByteUnit::Kbit.bytes(), 128.0);
        assert_eq!(parse_limit("100", ByteUnit::Kilobyte), Ok(102_400));
        assert_eq!(
            parse_limit("0", ByteUnit::Kilobyte),
            Err(LimitError::Invalid)
        );
        assert_eq!(
            parse_limit("5", ByteUnit::Gigabyte),
            Err(LimitError::TooLarge)
        );
        assert_eq!(limit_in_unit(102_400, ByteUnit::Kilobyte), "100");
        assert_eq!(auto_unit(2048.0, false), ByteUnit::Kilobyte);
    }

    #[test]
    fn base_changes_sizes_labels_and_formatting() {
        let _g = lock();
        set_base(UnitBase::Decimal);
        assert_eq!(ByteUnit::Kilobyte.bytes(), 1000.0);
        assert_eq!(ByteUnit::Mbit.bytes(), 125_000.0);
        assert_eq!(format_bytes(1_500_000.0, false), "1.50 MB");
        assert_eq!(format_rate(125_000.0, true), "1 Mbit/s");
        assert_eq!(parse_rate("10Mbit"), Ok(1_250_000));
        set_base(UnitBase::Binary);
        assert_eq!(format_bytes(1_572_864.0, false), "1.50 MiB");
        assert_eq!(format_bytes(128.0, true), "1 Kibit");
        assert_eq!(parse_rate("1KiB"), Ok(1024));
        assert_eq!(ByteUnit::Gbit.label_in(UnitBase::Decimal), "Gbit");
        set_base(UnitBase::Classic);
        assert_eq!(format_bytes(1024.0, false), "1 KB");
    }
}
