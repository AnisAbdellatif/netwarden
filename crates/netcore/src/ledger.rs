use crate::AppKey;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Default days of history kept; the user's choice is `RuleSet::history_days`.
pub const RETENTION_DAYS: i32 = 93;

pub fn local_day(unix_secs: i64, utc_offset_secs: i64) -> i32 {
    unix_secs
        .saturating_add(utc_offset_secs)
        .div_euclid(86_400)
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct DailyLedger {
    #[serde(default)]
    pub days: BTreeMap<i32, BTreeMap<AppKey, (u64, u64)>>,
}

impl DailyLedger {
    pub fn add(&mut self, day: i32, key: &str, din: u64, dout: u64) {
        let total = self
            .days
            .entry(day)
            .or_default()
            .entry(key.into())
            .or_default();
        total.0 = total.0.saturating_add(din);
        total.1 = total.1.saturating_add(dout);
    }

    pub fn prune(&mut self, keep_days: i32) {
        if let Some((&latest, _)) = self.days.last_key_value() {
            self.prune_at(latest, keep_days);
        }
    }

    pub(crate) fn prune_at(&mut self, today: i32, keep_days: i32) {
        if keep_days <= 0 {
            self.days.clear();
        } else {
            self.days
                .retain(|&day, _| day >= today.saturating_sub(keep_days - 1));
        }
    }

    pub fn sum(&self, key: Option<&str>, from_day: i32, to_day: i32) -> (u64, u64) {
        if from_day > to_day {
            return (0, 0);
        }
        self.days
            .range(from_day..=to_day)
            .fold((0u64, 0u64), |(down, up), (_, apps)| {
                let add = |(d, u): (u64, u64), &(din, dout): &(u64, u64)| {
                    (d.saturating_add(din), u.saturating_add(dout))
                };
                match key {
                    Some(key) => apps
                        .get(key)
                        .map_or((down, up), |total| add((down, up), total)),
                    None => apps.values().fold((down, up), add),
                }
            })
    }

    pub fn series(&self, key: Option<&str>, from_day: i32, to_day: i32) -> Vec<(i32, u64, u64)> {
        (from_day..=to_day)
            .map(|day| {
                let (down, up) = self.sum(key, day, day);
                (day, down, up)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_by_app_and_fills_empty_days() {
        let mut ledger = DailyLedger::default();
        ledger.add(10, "a", 3, 5);
        ledger.add(10, "a", 7, 1);
        ledger.add(12, "b", 2, 4);
        assert_eq!(
            ledger.series(None, 10, 12),
            [(10, 10, 6), (11, 0, 0), (12, 2, 4)]
        );
        assert_eq!(ledger.sum(Some("a"), 10, 12), (10, 6));
        assert_eq!(ledger.sum(None, 10, 12), (12, 10));
        assert_eq!(ledger.sum(None, 12, 10), (0, 0));
    }

    #[test]
    fn retention_counts_calendar_days_and_offset_handles_epoch() {
        let mut ledger = DailyLedger::default();
        for day in [0, 1, 93] {
            ledger.add(day, "a", 1, 0);
        }
        ledger.prune(RETENTION_DAYS);
        assert_eq!(ledger.days.keys().copied().collect::<Vec<_>>(), [1, 93]);
        ledger.prune(i32::MAX);
        assert_eq!(ledger.days.len(), 2);
        ledger.prune(30);
        assert_eq!(ledger.days.keys().copied().collect::<Vec<_>>(), [93]);
        assert_eq!(local_day(0, -60), -1);
        assert_eq!(local_day(86_399, 60), 1);
    }
}
