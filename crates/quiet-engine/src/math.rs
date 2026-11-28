//! Small sums the engine, its games and its windows share.
//!
//! From k23, `crates/engine/src/math.rs`, commit 285263c, unchanged: an angle's sign does not matter to either.

use std::f32::consts::{PI, TAU};

/// `t` eased in and out: 0 at or below 0, 1 at or above 1, a smoothstep between.
pub fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The turn from angle `from` to angle `to` the shorter way round, in radians: −π to π.
pub fn shortest_turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_holds_its_ends_and_meets_the_middle() {
        assert_eq!(eased(-1.0), 0.0);
        assert_eq!(eased(0.5), 0.5);
        assert_eq!(eased(2.0), 1.0);
    }

    #[test]
    fn a_turn_goes_the_shorter_way_round() {
        assert!((shortest_turn(0.1, TAU - 0.1) + 0.2).abs() < 1e-5);
        assert!((shortest_turn(TAU - 0.1, 0.1) - 0.2).abs() < 1e-5);
        assert_eq!(shortest_turn(1.0, 1.0), 0.0);
    }
}
