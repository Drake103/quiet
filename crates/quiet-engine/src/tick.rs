//! The fixed simulation tick ([ADR 0003](../../../docs/adr/0003-the-server-owns-the-world-on-k23s-netcode.md)): 30 a
//! second, whatever the frame rate. A [`Clock`] turns the real time between frames into whole ticks, keeping what is
//! left over for the next frame, and says how far the next tick is, so that drawing can interpolate between the last
//! two. Time is kept in whole nanoseconds, so the same frames always make the same ticks.
//!
//! From k23, `crates/engine/src/tick.rs`, commit 285263c. Changed: 30 ticks a second for k23's 64, so a tick is no
//! longer a whole number of nanoseconds, and [`MAX_TICKS_PER_FRAME`] is 4 for 8, the same eighth of a second.

use std::time::Duration;

use bevy_ecs::prelude::Resource;
use serde::Serialize;

/// Ticks a second: the server's tick, the snapshot rate and the step a client predicts with (ADR 0003 §3).
pub const TICK_RATE: u32 = 30;
/// One tick: 33,333,333 ns, a third of a nanosecond short of a thirtieth of a second.
pub const TICK: Duration = Duration::from_nanos(1_000_000_000 / TICK_RATE as u64);
/// The most ticks one frame runs: 133 ms of them (k23's 8 at 64 Hz were 125 ms). Time owed beyond them (a hitch, a
/// window being dragged) is dropped rather than caught up, which would make the next frame later still.
pub const MAX_TICKS_PER_FRAME: u32 = 4;

/// The whole ticks `seconds` take, rounded; none for no time or less.
pub fn ticks(seconds: impl Into<f64>) -> u64 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "never below none, and no game time near 2^64 ticks"
    )]
    let whole = (seconds.into().max(0.0) * f64::from(TICK_RATE)).round() as u64;
    whole
}

/// How many ticks have run: 0 before the first.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Tick(pub u64);

/// Real time not yet simulated.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    owed: Duration,
}

impl Clock {
    /// Adds a frame's time and returns how many ticks are due, at most [`MAX_TICKS_PER_FRAME`]. What is left, less
    /// than a tick unless time was dropped, is owed to the next frame.
    pub fn advance(&mut self, frame: Duration) -> u32 {
        self.owed = self.owed.saturating_add(frame);
        let due = self.owed.as_nanos() / TICK.as_nanos();
        let ticks = u32::try_from(due).map_or(MAX_TICKS_PER_FRAME, |due| due.min(MAX_TICKS_PER_FRAME));
        self.owed -= TICK * ticks;
        if self.owed >= TICK {
            self.owed = Duration::ZERO;
        }
        ticks
    }

    /// How far time is from the last tick towards the next: 0 just after a tick, nearly 1 just before one. Drawing
    /// interpolates between the last two ticks by it.
    pub fn alpha(&self) -> f32 {
        (self.owed.as_secs_f32() / TICK.as_secs_f32()).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_is_a_thirtieth_of_a_second_to_the_nanosecond() {
        assert_eq!(TICK.as_nanos(), 33_333_333);
        assert_eq!((ticks(1.0), ticks(0.2_f32), ticks(-3.0)), (30, 6, 0));
    }

    #[test]
    fn time_left_over_is_owed_to_the_next_frame() {
        let mut clock = Clock::default();
        assert_eq!(clock.advance(Duration::from_millis(20)), 0);
        assert!((clock.alpha() - 0.6).abs() < 1e-6);
        assert_eq!(clock.advance(Duration::from_millis(20)), 1, "40 ms owed");
        assert!((clock.alpha() - 0.2).abs() < 1e-6, "6.67 ms left");
        assert_eq!(clock.advance(Duration::from_millis(61)), 2);
    }

    #[test]
    fn a_hitch_runs_a_few_ticks_and_drops_the_rest() {
        let mut clock = Clock::default();
        assert_eq!(clock.advance(Duration::from_secs(1)), MAX_TICKS_PER_FRAME);
        assert_eq!(clock.alpha(), 0.0);
        assert_eq!(clock.advance(TICK), 1, "back to one tick per tick");
        assert_eq!(clock.advance(Duration::MAX), MAX_TICKS_PER_FRAME);
    }
}
