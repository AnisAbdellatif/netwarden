//! Byte/bit units, formatting and limit parsing.
//!
//! Mirrors the unit list of the original (Byte, KB, MB, GB, bit, Kbit, Mbit, Gbit) with a
//! 1024 base.

use serde::{Deserialize, Serialize};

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
        const K: f64 = 1024.0;
        match self {
            ByteUnit::Byte => 1.0,
            ByteUnit::Kilobyte => K,
            ByteUnit::Megabyte => K * K,
            ByteUnit::Gigabyte => K * K * K,
            ByteUnit::Bit => 1.0 / 8.0,
            ByteUnit::Kbit => K / 8.0,
            ByteUnit::Mbit => K * K / 8.0,
            ByteUnit::Gbit => K * K * K / 8.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ByteUnit::Byte => "B",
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
        "kb" => ByteUnit::Kilobyte,
        "mb" => ByteUnit::Megabyte,
        "gb" => ByteUnit::Gigabyte,
        "bit" => ByteUnit::Bit,
        "kbit" => ByteUnit::Kbit,
        "mbit" => ByteUnit::Mbit,
        "gbit" => ByteUnit::Gbit,
        _ => return Err(LimitError::Invalid),
    };
    parse_limit(num, unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rate_units() {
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
}
