//! `quiet-world`: the valley's ground as a function of place (`docs/specs/look.md#the-ground`): level where the
//! outpost stands, rolling beyond, ringed by hills, a dirt road cut south from the gate. The server walks on
//! [`height`] and the client draws it, so both must compute the very same function: it lives here, apart from both.
//!
//! It knows nothing of Bevy, the engine or the network, and depends on glam alone. Moved, as they were, out of the
//! client's `crates/quiet/src/ground.rs`
//! ([ADR 0016](../../../docs/adr/0016-one-valley-for-both-ends-hosted-by-k23s-host.md)).
//!
//! shortcut: one function for the whole valley; the region's tiles and files are roadmap Phase 4.

// A library returns what it found; only the binaries print.
#![warn(clippy::print_stdout, clippy::print_stderr)]

use glam::{FloatExt, Vec2};

/// The step of the grid the ground is drawn on and collided with, metres: the client's mesh and the server's level
/// put their corners at the same places and cut each square the same way, so a walker stands on what is drawn.
pub const CELL: f32 = 2.0;
/// The side of the square a walker can be in, metres, centred on the origin: out to where the rim's hills begin to
/// rise. The server's level is the ground over it; the client draws further.
pub const PLAYABLE: f32 = 480.0;
/// Within this of the origin the ground is level, for the outpost; it rises to the hills over `PAD_EDGE` more.
const PAD: f32 = 46.0;
const PAD_EDGE: f32 = 40.0;
/// The road runs south from the outpost's gate this far, and is this wide.
pub const ROAD_LENGTH: f32 = 520.0;
const ROAD_HALF: f32 = 2.2;

/// The ground's height at a place, metres.
pub fn height(x: f32, z: f32) -> f32 {
    let wild = wild(x, z);
    // The road is as high across its width as at its centre, so it is level from side to side.
    let on_road = road(x, z);
    if on_road > 0.0 { wild.lerp(self::wild(road_centre(z), z), on_road) } else { wild }
}

/// The ground's height before the road is cut.
fn wild(x: f32, z: f32) -> f32 {
    let from_centre = Vec2::new(x, z).length();
    let hills = fbm(x * 0.011, z * 0.011) * 16.0 + fbm(x * 0.06 + 40.0, z * 0.06) * 1.2;
    // The rim's hills are broken by crags where a ridged noise peaks.
    let crags = (1.0 - fbm(x * 0.017 + 5.0, z * 0.017).abs() * 2.2).max(0.0).powi(2);
    let rim = smooth(240.0, 640.0, from_centre).powi(2)
        * 150.0
        * (0.55 + 0.9 * fbm(x * 0.004 + 9.0, z * 0.004).abs() + 0.28 * crags);
    smooth(PAD, PAD + PAD_EDGE, from_centre) * hills + rim
}

/// The road's centre line: how far east it is at a northing. It leaves the gate straight and wanders after.
pub fn road_centre(z: f32) -> f32 {
    1.2 + (26.0 * (z * 0.011).sin() + 8.0 * (z * 0.034).sin()) * smooth(30.0, 140.0, z)
}

/// How much a place is on the road, 0 to 1: it runs from inside the gate south to its length.
pub fn road(x: f32, z: f32) -> f32 {
    let along = smooth(-16.0, -8.0, z) * (1.0 - smooth(ROAD_LENGTH - 40.0, ROAD_LENGTH, z));
    (1.0 - smooth(ROAD_HALF - 0.6, ROAD_HALF + 1.2, (x - road_centre(z)).abs())) * along
}

/// How grassy the ground is at a place, 0 to 1: grass grows in patches.
pub fn grassy(x: f32, z: f32) -> f32 {
    smooth(-0.15, 0.35, fbm(x * 0.03 + 3.0, z * 0.03 + 7.0))
}

/// 0 below `from`, 1 above `to`, eased between.
pub fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Four octaves of value noise, about -1 to 1.
fn fbm(x: f32, z: f32) -> f32 {
    let (mut sum, mut scale, mut amplitude) = (0.0, 1.0, 0.5);
    for octave in 0..4 {
        sum += (noise(x * scale + 17.0 * octave as f32, z * scale, i32::MAX) * 2.0 - 1.0) * amplitude;
        scale *= 2.03;
        amplitude *= 0.5;
    }
    sum
}

/// Value noise, 0 to 1: lattice values eased between. The lattice repeats every `period` points, for a
/// texture that tiles.
pub fn noise(x: f32, z: f32, period: i32) -> f32 {
    let (cx, cz) = (x.floor(), z.floor());
    let (fx, fz) = (smooth(0.0, 1.0, x - cx), smooth(0.0, 1.0, z - cz));
    let (ix, iz) = (lattice(cx), lattice(cz));
    let at = |x: i32, z: i32| lattice_value(x.rem_euclid(period), z.rem_euclid(period));
    let near = at(ix, iz).lerp(at(ix + 1, iz), fx);
    let far = at(ix, iz + 1).lerp(at(ix + 1, iz + 1), fx);
    near.lerp(far, fz)
}

/// The lattice point at a floored coordinate.
#[expect(clippy::cast_possible_truncation, reason = "a floored coordinate within the ground is far inside i32")]
pub fn lattice(floored: f32) -> i32 {
    floored as i32
}

/// A lattice point's value, 0 to 1, from an integer hash.
pub fn lattice_value(x: i32, z: i32) -> f32 {
    let mut n = x.cast_unsigned().wrapping_mul(374_761_393).wrapping_add(z.cast_unsigned().wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    f32::from(u16::try_from((n ^ (n >> 16)) & 0xffff).unwrap_or(0)) / 65_535.0
}

/// SplitMix64: the same scatter every run.
pub struct Random(pub u64);

impl Random {
    /// An even draw, 0 to 1.
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        f32::from(u16::try_from((z ^ (z >> 31)) & 0xffff).unwrap_or(0)) / 65_536.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_outposts_pad_is_level_and_the_hills_rise_round_it() {
        assert_eq!(height(0.0, 0.0), 0.0);
        assert_eq!(height(PAD * 0.7, -PAD * 0.6), 0.0);
        let rim = (0..16).map(|i| Vec2::from_angle(i as f32 * 0.39) * 600.0).map(|p| height(p.x, p.y));
        assert!(rim.clone().all(|h| h > 20.0), "the rim: {:?}", rim.collect::<Vec<_>>());
    }

    #[test]
    fn the_road_is_level_across_and_leaves_by_the_gate() {
        for z in [20.0, 150.0, 400.0] {
            let centre = road_centre(z);
            assert_eq!(road(centre, z), 1.0);
            assert!((height(centre - 1.5, z) - height(centre + 1.5, z)).abs() < 0.01, "across the road at {z}");
            assert_eq!(road(centre + 12.0, z), 0.0);
        }
        assert!((road_centre(0.0) - 1.2).abs() < 1e-6);
    }

    #[test]
    fn the_scatter_is_the_same_every_run() {
        let (mut a, mut b) = (Random(7), Random(7));
        let draws: Vec<f32> = (0..100).map(|_| a.unit()).collect();
        assert!(draws.iter().all(|v| (0.0..1.0).contains(v)));
        assert_eq!(draws, (0..100).map(|_| b.unit()).collect::<Vec<_>>());
    }

    #[test]
    fn inside_the_playable_square_the_ground_rolls_and_no_rim_rises() {
        let rolling = (0..40).map(|i| height(i as f32 * 11.0 - 220.0, i as f32 * -7.0 + 140.0));
        assert!(rolling.clone().any(|h| h > 2.0) && rolling.clone().any(|h| h < -2.0), "the ground rolls");
        assert!(rolling.into_iter().all(|h| h.abs() < 40.0), "inside the playable square no hill is a rim's");
    }
}
