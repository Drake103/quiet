//! Dummies: walkers no client controls, which the server moves by a seed. They load its tick and its snapshots as
//! guards will, before there are guards: each has a post, and those that roam turn every two seconds, each at its
//! own tick, and walk, run or stand, coming back when they stray. Their commands are made in the tick, so a world
//! of them is the same from the same seed.
//!
//! After the dummies of `crates/quiet-net/tests/capacity.rs` (whose crowd stood in for k23's bots). Changed: a
//! dummy has a post it keeps to, so a long run stays on the ground; some may stand for good, as most guards will;
//! its draws come from the run's seed, not from its entity's number.

use std::f32::consts::TAU;

use bevy_ecs::prelude::{Component, Entity, Query, Res};
use glam::{Vec2, Vec3};
use quiet_engine::{Buttons, Engine, Position, Stage, TICK_RATE, Tick, UserCommand, View, Walker};
use quiet_net::Random;
use serde::{Deserialize, Serialize};

/// How many ticks apart a roaming dummy chooses again: two seconds'.
const TURNS: u64 = 2 * TICK_RATE as u64;
/// How far from its post a roaming dummy goes before it turns back, metres.
const LEASH: f32 = 25.0;
/// The side of the square in the middle of the valley the posts are spread over, metres: inside the playable
/// square by more than a leash and what a dummy runs before it next chooses.
const POSTS_ACROSS: f32 = 360.0;
/// How far above the ground a dummy is put, metres: it lands in its first ticks.
const DROP: f32 = 0.3;

/// A walker the server moves: where its post is (x and z), the seed its choices are drawn from, and whether it
/// roams or stands at its post for good.
#[derive(Component, Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Dummy {
    pub post: Vec2,
    pub seed: u64,
    pub roams: bool,
}

/// Makes dummies part of `engine`'s world: kept, not sent (a client is sent the walker a dummy is), and moved
/// before walkers walk.
pub(crate) fn register(engine: &mut Engine) {
    engine.keep::<Dummy>();
    engine.add_systems(Stage::Decide, wander);
}

/// Adds `count` dummies to `engine`'s world, standing on a square grid of posts over the middle of the valley,
/// `still` of them (spread evenly among the rest) standing for good; their choices drawn from `seed`.
pub fn spawn(engine: &mut Engine, count: usize, still: usize, seed: u64) -> Vec<Entity> {
    let side = (1..).find(|side| side * side >= count).unwrap_or(1);
    let step = POSTS_ACROSS / side as f32;
    let roaming = count.saturating_sub(still);
    let mut random = Random::new(seed);
    let mut dummies = Vec::with_capacity(count);
    for k in 0..count {
        let post = Vec2::new((k % side) as f32, (k / side) as f32) * step + (step - POSTS_ACROSS) / 2.0;
        let feet = Vec3::new(post.x, quiet_world::height(post.x, post.y) + DROP, post.y);
        // As many of the first `k + 1` roam as their share of all that do.
        let roams = (k + 1) * roaming / count > k * roaming / count;
        let dummy = engine.spawn_walker(feet, View::default(), Walker::STAND_IN);
        engine.world.entity_mut(dummy).insert(Dummy { post, seed: random.next_u64(), roams });
        dummies.push(dummy);
    }
    dummies
}

/// Every [`TURNS`] ticks, each dummy at its own tick, a roaming dummy chooses again: back toward its post at a run
/// if it has strayed past its [`LEASH`]; or else some way at random, standing one time in four, walking one,
/// running two.
fn wander(tick: Res<Tick>, mut dummies: Query<(&Dummy, &Position, &mut UserCommand)>) {
    for (dummy, at, mut command) in &mut dummies {
        if !dummy.roams || !(tick.0 + dummy.seed % TURNS).is_multiple_of(TURNS) {
            continue;
        }
        let mut random = Random::new(dummy.seed.wrapping_add(tick.0));
        let home = dummy.post - Vec2::new(at.0.x, at.0.z);
        let (yaw, movement, buttons) = if home.length() > LEASH {
            (heading(home), Vec2::Y, Buttons::default())
        } else {
            let yaw = random.below(628) as f32 / 100.0;
            match random.below(4) {
                0 => (yaw, Vec2::ZERO, Buttons::default()),
                1 => (yaw, Vec2::Y, Buttons::WALK),
                _ => (yaw, Vec2::Y, Buttons::default()),
            }
        };
        *command = UserCommand { view: View { yaw, pitch: 0.0 }, movement, buttons, seen: None };
    }
}

/// The yaw that looks along `toward` (x and z): forward is −Z and a positive yaw turns left
/// (`docs/specs/engine.md#space`).
pub(crate) fn heading(toward: Vec2) -> f32 {
    (-toward.x).atan2(-toward.y).rem_euclid(TAU)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::valley;

    /// A valley of 40 dummies, 10 of them standing for good, run for `ticks`.
    fn run(seed: u64, ticks: u32) -> (Engine, Vec<Entity>) {
        let (mut engine, _) = valley();
        let dummies = spawn(&mut engine, 40, 10, seed);
        for _ in 0..ticks {
            engine.step();
        }
        (engine, dummies)
    }

    #[test]
    fn a_heading_looks_where_it_is_asked_to() {
        for toward in [Vec2::new(0.0, -1.0), Vec2::new(1.0, 0.0), Vec2::new(-3.0, 4.0), Vec2::new(0.2, 0.9)] {
            let forward = View { yaw: heading(toward), pitch: 0.0 }.forward();
            assert!(Vec2::new(forward.x, forward.z).distance(toward.normalize()) < 1e-5, "{toward}: {forward}");
        }
    }

    #[test]
    fn dummies_roam_about_their_posts_on_the_ground_and_the_still_ones_stand() {
        let (mut engine, dummies) = run(5, 2 * TICK_RATE);
        let feet = |engine: &Engine, dummy| engine.world.get::<Position>(dummy).expect("placed").0;
        let landed: Vec<Vec3> = dummies.iter().map(|&dummy| feet(&engine, dummy)).collect();
        // Two minutes: long enough to stray a leash from a post many times over.
        for _ in 0..120 * TICK_RATE {
            engine.step();
        }
        let (mut roamed, mut still) = (0, 0);
        for (&dummy, landed) in dummies.iter().zip(landed) {
            let (at, is) = (feet(&engine, dummy), engine.world.get::<Dummy>(dummy).expect("a dummy"));
            let from_post = Vec2::new(at.x, at.z).distance(is.post);
            assert!((at.y - quiet_world::height(at.x, at.z)).abs() < 0.3, "off the ground at {at}");
            // A leash, and the eight metres of two seconds' run before it chooses again.
            assert!(from_post < LEASH + 8.5, "{from_post} m from its post");
            match is.roams {
                true => roamed += u32::from(from_post > 1.0),
                false => {
                    still += 1;
                    // Where it landed, to the bit: a dummy that stands costs a snapshot nothing.
                    assert_eq!(at, landed, "a still dummy moved");
                    assert!(from_post < 0.05, "it landed {from_post} m from its post");
                }
            }
        }
        assert_eq!(still, 10);
        assert!(roamed >= 25, "only {roamed} of 30 are away from their posts");
    }

    #[test]
    fn the_same_seed_gives_the_same_world_and_another_seed_another() {
        let fingerprint = |seed| run(seed, 10 * TICK_RATE).0.fingerprint();
        assert_eq!(fingerprint(5), fingerprint(5));
        assert_ne!(fingerprint(5), fingerprint(6));
    }
}
