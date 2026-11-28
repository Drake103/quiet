//! [`TickTimes`]: how long a host's ticks took, kept in a fixed room however long it serves, for the mean, the
//! worst and a share's bound (the 99th percentile the soak judges by).
//!
//! New in Quiet: k23's server reported its ticks' mean alone.

use std::time::Duration;

/// How long a slot of the tally is: a tenth of a millisecond.
const SLOT: Duration = Duration::from_micros(100);
/// How many slots: up to 100 ms, three ticks' time. The last holds every tick longer.
const SLOTS: usize = 1000;

/// How long each tick took, tallied: how many, their sum, the worst, and how many fell in each [`SLOT`].
#[derive(Clone, Debug)]
pub struct TickTimes {
    count: u64,
    total: Duration,
    worst: Duration,
    slots: Vec<u64>,
}

impl Default for TickTimes {
    fn default() -> TickTimes {
        TickTimes { count: 0, total: Duration::ZERO, worst: Duration::ZERO, slots: vec![0; SLOTS] }
    }
}

impl TickTimes {
    /// Tallies a tick that took `took`.
    pub fn record(&mut self, took: Duration) {
        self.count += 1;
        self.total += took;
        self.worst = self.worst.max(took);
        let slot = usize::try_from(took.as_micros() / SLOT.as_micros()).unwrap_or(SLOTS);
        self.slots[slot.min(SLOTS - 1)] += 1;
    }

    /// How many ticks were tallied.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// The mean tick; nothing with none tallied.
    pub fn mean(&self) -> Duration {
        self.total.checked_div(u32::try_from(self.count).unwrap_or(u32::MAX)).unwrap_or_default()
    }

    /// The longest tick.
    pub fn worst(&self) -> Duration {
        self.worst
    }

    /// A time that `share` (0 to 1) of the ticks took no longer than: the end of the slot the last of them fell in,
    /// so up to a tenth of a millisecond over; the worst, for a share that reaches the ticks past the last slot.
    pub fn within(&self, share: f64) -> Duration {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a share of a count, 0 to 1 of it")]
        let wanted = (self.count as f64 * share.clamp(0.0, 1.0)).ceil() as u64;
        let mut seen = 0;
        for (slot, &ticks) in self.slots.iter().enumerate().take(SLOTS - 1) {
            seen += ticks;
            if seen >= wanted {
                return (SLOT * u32::try_from(slot + 1).unwrap_or(u32::MAX)).min(self.worst);
            }
        }
        self.worst
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tally_gives_the_mean_the_worst_and_a_shares_bound() {
        let mut times = TickTimes::default();
        assert_eq!((times.mean(), times.worst(), times.within(0.99)), (Duration::ZERO, Duration::ZERO, Duration::ZERO));
        // 98 ticks of 1.02 ms, one of 7.3 ms and one of 250 ms, past the last slot.
        for _ in 0..98 {
            times.record(Duration::from_micros(1020));
        }
        times.record(Duration::from_micros(7300));
        times.record(Duration::from_millis(250));
        assert_eq!(times.count(), 100);
        assert_eq!(times.worst(), Duration::from_millis(250));
        assert_eq!(times.mean(), Duration::from_nanos(3_572_600));
        assert_eq!(times.within(0.5), Duration::from_micros(1100));
        assert_eq!(times.within(0.98), Duration::from_micros(1100));
        assert_eq!(times.within(0.99), Duration::from_micros(7400));
        assert_eq!(times.within(1.0), Duration::from_millis(250));
    }
}
