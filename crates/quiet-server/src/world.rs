//! The world both ends make ([`valley`]): the engine with everything a tick reads registered in one order, and the
//! valley's ground as what walkers collide with. A server runs it; a client predicts its own walker in its copy.
//! Made by one function so that the two cannot differ: the registry's layout and what [`valley`] says it loaded go
//! into the build a hello carries (`quiet_net::build`), and a client that made another world is turned away.
//!
//! New in Quiet: k23's server was handed a raid made from a map's cache, which is not copied (ADR 0002).

use glam::Vec3;
use quiet_engine::{CollisionWorld, Engine, Fnv, Level};
use quiet_world::{CELL, PLAYABLE};

use crate::dummies;

/// The most players a host lets in: four squads of four (`docs/plans/game-design.md`).
pub const MOST_PLAYERS: usize = 16;
/// The wall round the playable square: how thick and how tall, metres. Its inner face is half its thickness
/// inside the ground's edge, so no walker's body overhangs the edge; no jump clears it.
const WALL: Vec3 = Vec3::new(2.0, 400.0, 2.0);
/// Where the first player comes in, south of the outpost's gate on the road, and how far apart the next ones are
/// from it, metres: four in a row, the rows going south.
const SPAWN: (f32, f32) = (-3.0, 14.0);
const SPAWN_APART: f32 = 2.0;
/// How far above the ground a walker is put, metres: it lands in its first ticks.
const DROP: f32 = 0.05;

/// The world a server and each client start from, and a number for what it loaded besides the code, which
/// `Server::new` and `Client::new` take: the engine's own components (the walker's among them, sent as the engine
/// says), the dummies' kept after them, and the valley's ground to collide with. Nothing is on it yet.
pub fn valley() -> (Engine, u64) {
    let mut engine = Engine::new();
    dummies::register(&mut engine);
    let level = level();
    let content = content(&level);
    let ground = CollisionWorld::new(&level).expect("the valley's triangles name its own corners");
    engine.world.insert_resource(ground);
    (engine, content)
}

/// What walkers collide with: the ground over the playable square, on the grid the client draws it on, and a wall
/// along each edge.
// shortcut: no props, so walkers pass through the outpost; their collision is baked with them (roadmap P2.5).
pub fn level() -> Level {
    let half = PLAYABLE / 2.0;
    let mut level = Level::default();
    level.add_heightfield((-half, -half), CELL, (cells(), cells()), quiet_world::height);
    let long = PLAYABLE + WALL.x;
    for side in [-half, half] {
        level.add_box(Vec3::new(side, 0.0, 0.0), Vec3::new(WALL.x, WALL.y, long));
        level.add_box(Vec3::new(0.0, 0.0, side), Vec3::new(long, WALL.y, WALL.z));
    }
    level
}

/// How many squares of the grid the playable square is across.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a positive constant ratio")]
fn cells() -> u32 {
    (PLAYABLE / CELL) as u32
}

/// What a level is, as one number: FNV-1a over every corner, triangle and box, bit for bit. Two ends whose ground
/// differs anywhere give different numbers.
fn content(level: &Level) -> u64 {
    let mut hash = Fnv::default();
    for corner in &level.vertices {
        for part in corner.to_array() {
            hash.add(&part.to_bits().to_le_bytes());
        }
    }
    for index in level.triangles.iter().flatten() {
        hash.add(&index.to_le_bytes());
    }
    for part in level.boxes.iter().flat_map(|placed| placed.to_cols_array()) {
        hash.add(&part.to_bits().to_le_bytes());
    }
    hash.0
}

/// Where the player in `seat` (from 0, below [`MOST_PLAYERS`]) comes in: its feet, just above the ground.
pub fn spawn(seat: usize) -> Vec3 {
    let (x, z) = (SPAWN.0 + (seat % 4) as f32 * SPAWN_APART, SPAWN.1 + (seat / 4) as f32 * SPAWN_APART);
    Vec3::new(x, quiet_world::height(x, z) + DROP, z)
}

#[cfg(test)]
mod tests {
    use quiet_engine::{Position, View, Walker};

    use super::*;

    #[test]
    fn both_ends_make_the_same_world() {
        let ((server, loaded), (client, too)) = (valley(), valley());
        assert_eq!(server.layout(), client.layout());
        assert_eq!(loaded, too);
        assert_eq!(server.unregistered(), Vec::<String>::new());
        // Ground that differs at one corner is another world.
        let mut other = level();
        other.vertices[777].y += 0.001;
        assert_ne!(content(&other), loaded);
    }

    #[test]
    fn players_come_in_apart_south_of_the_gate_and_land_on_the_ground() {
        let (mut engine, _) = valley();
        let walkers: Vec<_> =
            (0..MOST_PLAYERS).map(|seat| engine.enter(spawn(seat), View::default(), Walker::STAND_IN)).collect();
        for _ in 0..30 {
            engine.step();
        }
        let feet: Vec<Vec3> = walkers.iter().map(|&w| engine.world.get::<Position>(w).expect("placed").0).collect();
        for (seat, at) in feet.iter().enumerate() {
            assert!((at.y - quiet_world::height(at.x, at.z)).abs() < 0.02, "seat {seat} stands at {at}");
            assert!(at.x.abs() <= 4.0 && (13.0..=21.0).contains(&at.z), "seat {seat} is at {at}");
            let nearest = feet.iter().filter(|other| *other != at).map(|other| other.distance(*at));
            assert!(nearest.fold(f32::INFINITY, f32::min) > 1.5, "seat {seat} has room");
        }
    }

    /// The height of the surface the client draws at a place: the square of the grid it is in, cut into the two
    /// triangles the mesh is (`crates/quiet/src/ground.rs`, `Surface::mesh`), from the corner at its least x and z
    /// across to the far one.
    fn drawn(x: f32, z: f32) -> f32 {
        let (x0, z0) = ((x / CELL).floor() * CELL, (z / CELL).floor() * CELL);
        let (u, v) = ((x - x0) / CELL, (z - z0) / CELL);
        let corner = |i: f32, j: f32| quiet_world::height(x0 + i * CELL, z0 + j * CELL);
        match u + v <= 1.0 {
            true => {
                corner(0.0, 0.0) + u * (corner(1.0, 0.0) - corner(0.0, 0.0)) + v * (corner(0.0, 1.0) - corner(0.0, 0.0))
            }
            false => {
                let far = corner(1.0, 1.0);
                far + (1.0 - u) * (corner(0.0, 1.0) - far) + (1.0 - v) * (corner(1.0, 0.0) - far)
            }
        }
    }

    #[test]
    fn a_walker_stands_on_the_ground_as_it_is_drawn_and_the_wall_keeps_it_in() {
        let (mut engine, _) = valley();
        // Dropped about the rolling ground, off the grid's corners.
        let spots = [(121.3, -75.4), (60.7, 90.2), (-130.5, 40.9), (-80.1, -150.6), (150.8, 160.3), (95.6, -20.5)];
        let dropped: Vec<_> = (spots.iter())
            .map(|&(x, z)| engine.enter(Vec3::new(x, drawn(x, z) + 1.0, z), View::default(), Walker::STAND_IN))
            .collect();
        // Running east at the wall from 10 m off it.
        let east = View { yaw: -std::f32::consts::FRAC_PI_2, pitch: 0.0 };
        let edge = PLAYABLE / 2.0;
        let from = Vec3::new(edge - 10.0, quiet_world::height(edge - 10.0, 0.0) + 0.3, 0.0);
        let runner = engine.enter(from, east, Walker::STAND_IN);
        let run = quiet_engine::UserCommand { view: east, movement: glam::Vec2::Y, ..Default::default() };
        for _ in 0..300 {
            engine.command(runner, run);
            engine.step();
        }
        for walker in dropped {
            let at = engine.world.get::<Position>(walker).expect("placed").0;
            // Its feet are its skin above the surface, and on a slope what its round bottom stands off it.
            let above = at.y - drawn(at.x, at.z);
            assert!((0.0..0.06).contains(&above), "at {at} it stands {above} m above the drawn ground");
        }
        let at = engine.world.get::<Position>(runner).expect("placed").0;
        assert!((edge - 2.0..edge - 1.0).contains(&at.x), "the wall did not stop it: {at}");
        assert!((at.y - quiet_world::height(at.x, at.z)).abs() < 0.5, "it fell: {at}");
    }
}
