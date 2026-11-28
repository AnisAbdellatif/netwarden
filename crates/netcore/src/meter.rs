//! Rate and history keeping, the same rules as the original driver.

use std::collections::VecDeque;

/// Slots in the rate meter ring (driver `% 9`).
pub const METER_SLOTS: usize = 9;
/// A slot closes once it has covered more than this many seconds (driver `10000000 <`).
pub const METER_SLOT_SECONDS: f64 = 1.0;
/// Seconds per history bucket (driver `* 20000000`, 100 ns units).
pub const HISTORY_BUCKET_SECONDS: f64 = 2.0;
/// History buckets kept (driver `% 600`): 20 minutes.
pub const HISTORY_BUCKETS: usize = 600;

/// Moving-average rate: a ring of 9 slots of
/// (bytes, time); the rate is the bytes of the 8 closed slots divided by their time.
#[derive(Clone, Debug, Default)]
pub struct RateMeter {
    cur: usize,
    bytes: [u64; METER_SLOTS],
    time: [f64; METER_SLOTS],
    sum_bytes: u64,
    sum_time: f64,
}

impl RateMeter {
    /// Adds `bytes` moved over `dt` seconds.
    pub fn add(&mut self, bytes: u64, dt: f64) {
        self.bytes[self.cur] += bytes;
        self.time[self.cur] += dt;
        if self.time[self.cur] > METER_SLOT_SECONDS {
            self.sum_bytes += self.bytes[self.cur];
            self.sum_time += self.time[self.cur];
            self.cur = (self.cur + 1) % METER_SLOTS;
            self.sum_bytes -= self.bytes[self.cur];
            self.sum_time -= self.time[self.cur];
            self.bytes[self.cur] = 0;
            self.time[self.cur] = 0.0;
        }
    }

    /// Bytes per second over the closed slots (about the last 8 seconds).
    pub fn rate(&self) -> f64 {
        if self.sum_time > 1e-9 {
            self.sum_bytes as f64 / self.sum_time
        } else {
            0.0
        }
    }
}

/// Traffic history: bytes per 2-second bucket, aligned to 2-second
/// boundaries of the clock, 600 buckets. Saved with the totals, so the chart keeps the last
/// 20 minutes across restarts (the gap while closed fills with empty buckets).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct History {
    /// (bytes in, bytes out) per bucket, oldest first; the last is the bucket being filled.
    pub buckets: VecDeque<(u64, u64)>,
    bucket_start: Option<f64>,
}

impl History {
    /// Adds bytes seen at clock time `now` (seconds).
    pub fn add(&mut self, now: f64, bytes_in: u64, bytes_out: u64) {
        let aligned = (now / HISTORY_BUCKET_SECONDS).floor() * HISTORY_BUCKET_SECONDS;
        match self.bucket_start {
            None => {
                self.bucket_start = Some(aligned);
                self.buckets.push_back((0, 0));
            }
            Some(start) if now - start >= HISTORY_BUCKET_SECONDS => {
                let steps = (((now - start) / HISTORY_BUCKET_SECONDS).floor() as usize).min(HISTORY_BUCKETS);
                for _ in 0..steps {
                    self.buckets.push_back((0, 0));
                }
                self.bucket_start = Some(aligned);
            }
            _ => {}
        }
        while self.buckets.len() > HISTORY_BUCKETS {
            self.buckets.pop_front();
        }
        if let Some(b) = self.buckets.back_mut() {
            b.0 += bytes_in;
            b.1 += bytes_out;
        }
    }

    /// Bytes per second of each bucket, oldest first.
    pub fn rates(&self) -> Vec<(f32, f32)> {
        self.buckets
            .iter()
            .map(|(i, o)| ((*i as f64 / HISTORY_BUCKET_SECONDS) as f32, (*o as f64 / HISTORY_BUCKET_SECONDS) as f32))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.buckets.iter().all(|b| *b == (0, 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_averages_closed_slots() {
        let mut m = RateMeter::default();
        for _ in 0..20 {
            m.add(10_500, 1.05);
        }
        assert!((m.rate() - 10_000.0).abs() < 1.0, "{}", m.rate());
        // a burst only shows once its slot closes
        m.add(1_000_000, 0.5);
        assert!((m.rate() - 10_000.0).abs() < 1.0);
    }

    #[test]
    fn history_buckets_are_two_seconds() {
        let mut h = History::default();
        h.add(0.5, 100, 0);
        h.add(1.5, 100, 0);
        h.add(2.1, 50, 0);
        assert_eq!(h.buckets.len(), 2);
        assert_eq!(h.buckets[0].0, 200);
        assert_eq!(h.rates()[0].0, 100.0);
    }
}
