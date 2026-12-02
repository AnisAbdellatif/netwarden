//! Speed-limit scheduler, the same rule as the original driver's limiter: a virtual clock per limit. Pure logic; the caller supplies the clock in
//! seconds.
//!
//! - each packet costs `bytes / rate` seconds and moves the limit's next-free time forward;
//! - if that time is ahead of now, the packet is held for the difference, but only when the
//!   difference is at least [`MIN_DELAY`] (smaller lags pass at once);
//! - a packet arriving while the next-free time is more than [`MAX_BACKLOG`] ahead is dropped
//!   and not charged (the original pulled the time back instead, which let held packets out in
//!   a burst above the rate);
//! - after a quiet spell the limit keeps at most [`MAX_CREDIT`] of unused time (a burst);

/// Packets due less than this far ahead go at once (driver: `199999 < lag`, 100 ns units).
pub const MIN_DELAY: f64 = 0.02;
/// How far ahead the next-free time may run before arrivals are dropped (driver: `10000000 < lag`).
pub const MAX_BACKLOG: f64 = 1.0;
/// Unused time kept after a quiet spell (driver: `now - next > 10000000`).
pub const MAX_CREDIT: f64 = 1.0;
/// Safety cap on packets waiting per limit, so memory can't grow without bound. Not in the
/// original (a kernel driver holds them in pooled buffers); ours.
pub const MAX_QUEUED_PACKETS: usize = 8192;

#[derive(Clone, Debug)]
pub struct VirtualClock {
    rate: f64,
    next: Option<f64>,
}

impl VirtualClock {
    /// `rate` in bytes per second.
    pub fn new(rate: u32) -> Self {
        VirtualClock { rate: rate.max(1) as f64, next: None }
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    pub fn set_rate(&mut self, rate: u32) {
        self.rate = rate.max(1) as f64;
    }

    /// Accounts one packet sent at `now` and returns how long to hold it (0 = send now), or
    /// None to drop it (the backlog is full).
    pub fn schedule(&mut self, bytes: usize, now: f64) -> Option<f64> {
        let cost = bytes as f64 / self.rate;
        let base = self.next.unwrap_or(now);
        if base - now > MAX_BACKLOG {
            return None;
        }
        let next = base + cost;
        self.next = Some(next);
        if now < next {
            let lag = next - now;
            if lag >= MIN_DELAY {
                return Some(lag);
            }
        } else if now - next > MAX_CREDIT {
            self.next = Some(now - MAX_CREDIT);
        }
        Some(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds packets as fast as they're allowed out and measures the throughput.
    #[test]
    fn holds_the_rate() {
        let mut c = VirtualClock::new(10_000);
        let mut t = 0.0;
        let mut sent = 0usize;
        while t < 20.0 {
            let d = c.schedule(1000, t).unwrap();
            sent += 1000;
            t += d.max(0.001);
        }
        // 20 s at 10 kB/s, plus at most 1 s of credit at the start
        let rate = sent as f64 / 20.0;
        assert!(rate > 9_500.0 && rate < 11_000.0, "rate {rate}");
    }

    #[test]
    fn overload_drops_instead_of_bursting() {
        let mut c = VirtualClock::new(1_000);
        // 1 s per packet: due at 1 s and 2 s, then the backlog is full
        assert_eq!(c.schedule(1_000, 0.0), Some(1.0));
        assert_eq!(c.schedule(1_000, 0.0), Some(2.0));
        assert_eq!(c.schedule(1_000, 0.0), None);
        // dropped packets aren't charged: once the backlog drains, the spacing goes on
        assert_eq!(c.schedule(1_000, 1.0), Some(2.0));
        // a packet that costs more than the backlog still gets through on an idle limit
        let mut slow = VirtualClock::new(100);
        assert_eq!(slow.schedule(1_000, 0.0), Some(10.0));
    }

    #[test]
    fn small_lag_passes_and_credit_is_capped() {
        let mut c = VirtualClock::new(100_000);
        assert_eq!(c.schedule(1000, 0.0), Some(0.0)); // 10 ms lag < 20 ms
        // after a long pause only 1 s of credit is kept: 100 kB pass at once, then holds
        let mut held = 0.0;
        let mut n = 0;
        while held == 0.0 {
            held = c.schedule(1000, 100.0).unwrap();
            n += 1;
        }
        assert!((100..=125).contains(&n), "{n}");
    }
}
