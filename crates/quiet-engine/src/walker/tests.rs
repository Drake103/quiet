//! The walker's tests, k23's (`crates/engine/src/walker.rs`, commit 285263c) carried over: every place mirrored in
//! z, so ahead is −Z; every yaw turned the other way; every count of ticks the same seconds at 30 a second; speeds
//! and heights Quiet's.

use std::time::Duration;

use glam::{Affine3A, Quat};

use super::*;
use crate::collision::Level;
use crate::engine::Engine;
use crate::tick::{TICK, TICK_RATE};

const WALKER: Walker = Walker::STAND_IN;
/// Where most tests drop it: half a metre above the floor's middle.
const DROPPED: Vec3 = Vec3::new(0.0, 0.5, 0.0);

/// A box `size` across, centred at `centre`, tilted `tilt` radians about +X (its end towards −Z up).
fn block(centre: Vec3, size: Vec3, tilt: f32) -> Affine3A {
    Affine3A::from_scale_rotation_translation(size, Quat::from_rotation_x(tilt), centre)
}

/// A box across the whole floor's width from `near` to `far` metres ahead, its top `height` above the floor.
fn shelf(near: f32, far: f32, height: f32) -> Affine3A {
    let centre = Vec3::new(0.0, height / 2.0, -(near + far) / 2.0);
    block(centre, Vec3::new(40.0, height, far - near), 0.0)
}

/// A ramp across the floor's width, rising `slope` radians from the floor 3 m ahead, 10 m long.
fn ramp(slope: f32) -> Affine3A {
    let (up, along) = slope.sin_cos();
    let top_middle = Vec3::new(0.0, 5.0 * up, -(3.0 + 5.0 * along));
    let normal = Vec3::new(0.0, along, up);
    block(top_middle - normal * 0.1, Vec3::new(40.0, 0.2, 10.0), slope)
}

/// A floor 40 m square, its top at y = 0, and `more`.
fn world(more: &[Affine3A]) -> CollisionWorld {
    let floor = block(Vec3::new(0.0, -0.5, 0.0), Vec3::new(40.0, 1.0, 40.0), 0.0);
    let level = Level { boxes: [&[floor], more].concat(), ..Level::default() };
    CollisionWorld::new(&level).expect("the sample builds")
}

/// Moving along `yaw` radians, forward, holding jump or not.
fn ahead(yaw: f32, jump: bool) -> UserCommand {
    UserCommand {
        view: View { yaw, pitch: 0.0 },
        movement: Vec2::Y,
        buttons: if jump { Buttons::JUMP } else { Buttons::default() },
        ..UserCommand::default()
    }
}

/// How far ahead of the floor's middle `feet` are: along −Z.
fn gone(feet: Vec3) -> f32 {
    -feet.z
}

/// A walker dropped at `feet` in `world`, given a second to land, then `command`: where it is and how it moves
/// after each of `ticks` ticks.
fn walk(world: CollisionWorld, feet: Vec3, command: UserCommand, ticks: u32) -> Vec<(Vec3, Motion)> {
    walk_as(WALKER, world, feet, command, ticks)
}

/// [`walk`], as `walker`.
fn walk_as(walker: Walker, world: CollisionWorld, feet: Vec3, command: UserCommand, ticks: u32) -> Vec<(Vec3, Motion)> {
    let mut engine = Engine::new();
    engine.world.insert_resource(world);
    let walker = engine.spawn_walker(feet, command.view, walker);
    for _ in 0..TICK_RATE {
        engine.step();
    }
    engine.world.entity_mut(walker).insert(command);
    (0..ticks)
        .map(|_| {
            engine.step();
            let walker = engine.world.entity(walker);
            let feet = walker.get::<Position>().expect("a position").0;
            (feet, *walker.get::<Motion>().expect("motion"))
        })
        .collect()
}

fn last(path: &[(Vec3, Motion)]) -> (Vec3, Motion) {
    *path.last().expect("ticks ran")
}

fn close(a: f32, b: f32, within: f32) -> bool {
    (a - b).abs() < within
}

/// Whether a walker `ahead` metres on, going ahead, stopped short of a wall whose face is `face` metres on by its
/// radius and a margin to a skin: it closes on the wall by less than the difference a tick at times. And up to
/// 5 mm more: parry's sweep stops that early at times over the 0.13 m a tick moves it here (4.6 mm measured along a
/// wall; over k23's 0.05 m a tick, 0.1 mm).
fn stopped_at(ahead: f32, face: f32) -> bool {
    let gap = face - WALKER.body.radius - ahead;
    (MARGIN - 1e-4..=SKIN + 5e-3).contains(&gap)
}

#[test]
fn it_lands_stands_and_goes_at_its_speeds() {
    // Standing still after landing: on the floor, a skin above it, and going nowhere.
    let idle = UserCommand::default();
    let path = walk(world(&[]), Vec3::new(0.0, 1.0, 0.0), idle, TICK_RATE);
    for (feet, motion) in &path {
        assert!(motion.grounded && motion.velocity == Vec3::ZERO, "{motion:?}");
        assert!((*feet - Vec3::new(0.0, SKIN, 0.0)).length() < 1e-4, "{feet}");
    }
    // Two seconds forward, looking down: level, along −Z, up to its speed at its acceleration.
    let mut looking_down = ahead(0.0, false);
    looking_down.view.pitch = -1.2;
    let (feet, motion) = last(&walk(world(&[]), DROPPED, looking_down, 2 * TICK_RATE));
    assert!(motion.grounded, "{motion:?}");
    assert!((motion.velocity - Vec3::NEG_Z * WALKER.run_speed).length() < 1e-4);
    // 4 m/s for 2 s, less what getting there in 0.2 s cost, to within what a tick's rounding of that makes.
    let speed = WALKER.run_speed;
    let expected = speed * 2.0 - speed * speed / (2.0 * WALKER.acceleration);
    assert!(close(gone(feet), expected, 0.1), "{feet} against {expected}");
    assert!(close(feet.y, SKIN, 1e-4) && feet.x.abs() < 1e-4, "{feet}");
    // Holding sprint, walk, and both: sprinting wins.
    let pace = |buttons: Buttons| {
        let command = UserCommand { buttons, ..ahead(0.0, false) };
        last(&walk(world(&[]), DROPPED, command, TICK_RATE)).1.velocity.length()
    };
    assert!(close(pace(Buttons::SPRINT), WALKER.sprint_speed, 1e-4));
    assert!(close(pace(Buttons::WALK), WALKER.walk_speed, 1e-4));
    assert!(close(pace(Buttons::WALK.with(Buttons::SPRINT)), WALKER.sprint_speed, 1e-4));
    // To the right of where it looks is +X, looking along −Z.
    let aside = UserCommand { movement: Vec2::X, ..UserCommand::default() };
    let (feet, _) = last(&walk(world(&[]), DROPPED, aside, TICK_RATE));
    assert!(feet.x > 3.0 && feet.z.abs() < 1e-4, "{feet}");
}

#[test]
fn a_sprint_turned_about_by_the_view_keeps_its_speed_and_a_reversed_input_brakes() {
    let mut engine = Engine::new();
    engine.world.insert_resource(world(&[]));
    let walker = engine.spawn_walker(DROPPED, View::default(), WALKER);
    for _ in 0..TICK_RATE {
        engine.step();
    }
    let mut sprint = UserCommand { buttons: Buttons::SPRINT, ..ahead(0.0, false) };
    let mut run = |command: UserCommand| {
        engine.world.entity_mut(walker).insert(command);
        engine.step();
        *engine.world.get::<Motion>(walker).expect("motion")
    };
    for _ in 0..TICK_RATE {
        run(sprint);
    }
    // Half a turn in a quarter of a second: at full speed all the way, along the view.
    for tick in 1..=8u8 {
        sprint.view.yaw = std::f32::consts::PI * f32::from(tick) / 8.0;
        let motion = run(sprint);
        assert!(close(motion.velocity.length(), WALKER.sprint_speed, 1e-3));
    }
    let along = View::default().forward() * -WALKER.sprint_speed;
    let motion = run(sprint);
    assert!((motion.velocity - along).length() < 1e-3, "{motion:?}");
    // Backwards instead, the view held: it slows through a stop first.
    sprint.movement.y = -1.0;
    let motion = run(sprint);
    let slowed = WALKER.sprint_speed - WALKER.acceleration * TICK.as_secs_f32();
    assert!(close(motion.velocity.length(), slowed, 1e-3), "{motion:?}");
}

#[test]
fn a_wall_stops_it_and_it_slides_along() {
    let wall = block(Vec3::new(0.0, 1.5, -3.5), Vec3::new(40.0, 3.0, 1.0), 0.0);
    // An eighth of a turn to the right of ahead: a negative yaw.
    let towards = std::f32::consts::FRAC_PI_4;
    let path = walk(world(&[wall]), DROPPED, ahead(-towards, false), 2 * TICK_RATE);
    let (feet, motion) = last(&path);
    assert!(stopped_at(gone(feet), 3.0), "{feet}");
    assert!(close(feet.y, SKIN, 1e-3) && motion.grounded, "{feet} {motion:?}");
    // Along the wall, towards +X, at what of its speed goes along it, to within what the sweep's early stops cost it
    // (0.015 m/s measured, at any tick rate).
    let along = WALKER.run_speed * towards.sin();
    assert!(close(motion.velocity.x, along, 0.02), "{motion:?}");
    assert!(feet.x > 1.5 * along, "{feet}");
}

#[test]
fn it_steps_up_an_edge_no_higher_than_its_step() {
    let path = walk(world(&[shelf(3.0, 20.0, 0.2)]), DROPPED, ahead(0.0, false), 3 * TICK_RATE);
    let (feet, motion) = last(&path);
    assert!(gone(feet) > 6.0 && close(feet.y, 0.2 + SKIN, 1e-3), "{feet}");
    assert!(motion.grounded);
    // It went up without leaving the ground.
    assert!(path.iter().all(|(_, m)| m.grounded));

    let path = walk(world(&[shelf(3.0, 20.0, 0.5)]), DROPPED, ahead(0.0, false), 3 * TICK_RATE);
    let (feet, motion) = last(&path);
    assert!(stopped_at(gone(feet), 3.0), "{feet}");
    assert!(close(feet.y, SKIN, 1e-3) && motion.grounded, "{feet}");
}

#[test]
fn it_keeps_to_the_ground_down_a_step_and_falls_off_more() {
    // Off a kerb: down 0.2 m without leaving the ground.
    let start = Vec3::new(0.0, 0.5, 0.0);
    let kerb = shelf(-20.0, 3.0, 0.2);
    let path = walk(world(&[kerb]), start, ahead(0.0, false), 3 * TICK_RATE);
    assert!(path.iter().all(|(_, m)| m.grounded), "it left the ground");
    let (feet, _) = last(&path);
    assert!(gone(feet) > 5.0 && close(feet.y, SKIN, 1e-3), "{feet}");

    // Off a 1 m ledge: it falls, keeps going and lands.
    let start = Vec3::new(0.0, 1.5, 0.0);
    let ledge = shelf(-20.0, 3.0, 1.0);
    let path = walk(world(&[ledge]), start, ahead(0.0, false), 3 * TICK_RATE);
    assert!(path.iter().any(|(_, m)| !m.grounded), "it never fell");
    let (feet, motion) = last(&path);
    assert!(gone(feet) > 5.0 && close(feet.y, SKIN, 1e-3), "{feet}");
    assert!(motion.grounded);
}

#[test]
fn it_walks_up_a_gentle_slope_but_not_a_steep_one() {
    let gentle = 30f32.to_radians();
    let path = walk(world(&[ramp(gentle)]), DROPPED, ahead(0.0, false), 3 * TICK_RATE);
    let (feet, motion) = last(&path);
    assert!(feet.y > 2.0 && motion.grounded, "{feet} {motion:?}");
    // Standing on the slope where the ramp's top is under it.
    let ramp_top = (gone(feet) - 3.0) * gentle.tan();
    assert!(feet.y > ramp_top && feet.y < ramp_top + 0.2, "{feet}");

    // Up the foot of a steep one no further than a step: it rests on it, as on a kerb's edge, while level ground
    // under it is no more than a step below where it touches.
    let steep = 60f32.to_radians();
    let path = walk(world(&[ramp(steep)]), DROPPED, ahead(0.0, false), 3 * TICK_RATE);
    let highest = path.iter().map(|(f, _)| f.y).fold(f32::MIN, f32::max);
    assert!(highest < WALKER.step_height, "climbed to {highest}");
    let (feet, _) = last(&path);
    assert!(gone(feet) < 3.0, "{feet}");
}

/// Ground made from a height function is walked as it lies: over a rise and down its far side, the feet a skin
/// above it all the way, never leaving it.
#[test]
fn it_walks_over_ground_made_from_a_height_function() {
    let height = |_: f32, z: f32| 1.0 - (z / 4.0).cos();
    let mut level = Level::default();
    level.add_heightfield((-20.0, -30.0), 0.5, (80, 80), height);
    let world = CollisionWorld::new(&level).expect("the ground builds");
    let path = walk(world, DROPPED, ahead(0.3, false), 5 * TICK_RATE);
    let highest = path.iter().map(|(f, _)| f.y).fold(f32::MIN, f32::max);
    assert!(highest > 1.9, "over the top, 2 m up: {highest}");
    let (feet, _) = last(&path);
    assert!(gone(feet) > 15.0 && feet.x < -4.0, "ahead and, by its yaw, to the left: {feet}");
    for (feet, motion) in &path {
        let above = feet.y - height(feet.x, feet.z);
        assert!(motion.grounded && (0.0..0.05).contains(&above), "{feet}: {above} above the ground");
    }
}

/// A walker standing still on a slope stays where it stood, to the bit, through every look for its ground: a server
/// sends what changed, and as ported each look moved it by a hair, under 0.1 mm (ADR 0016). New in Quiet.
#[test]
fn a_walker_standing_on_a_slope_stays_where_it_stood_to_the_bit() {
    let height = |x: f32, z: f32| 1.0 - (z / 4.0).cos() + 0.3 * (x / 3.0).sin();
    let mut level = Level::default();
    level.add_heightfield((-20.0, -30.0), 0.5, (80, 80), height);
    let world = CollisionWorld::new(&level).expect("the ground builds");
    // Dropped on the side of the rise, where the ground slopes both ways; landed after `walk`'s first second.
    let path = walk(world, Vec3::new(1.3, 1.5, -3.7), UserCommand::default(), 10 * TICK_RATE);
    let (stood, motion) = path[0];
    assert!(motion.grounded && (0.0..0.05).contains(&(stood.y - height(stood.x, stood.z))), "it landed: {stood}");
    assert!(path.iter().all(|&(feet, motion)| feet == stood && motion.grounded), "it moved: {:?}", last(&path));
}

/// Drawn at 144 frames a second, the eye goes down as the walker crouches on every frame, not only those a tick
/// ran in, setting off and stopping gently (the user, of k23, 2026-10-28: crouching and standing "was not smooth
/// enough").
#[test]
fn the_eye_drawn_between_ticks_goes_down_smoothly_as_it_crouches() {
    let mut engine = Engine::new();
    engine.world.insert_resource(world(&[]));
    let walker = engine.spawn_walker(DROPPED, View::default(), WALKER);
    for _ in 0..TICK_RATE {
        engine.advance(TICK);
    }
    let crouching = UserCommand { buttons: Buttons::CROUCH, ..UserCommand::default() };
    engine.world.entity_mut(walker).insert(crouching);
    let frame = Duration::from_nanos(6_944_444);
    let eyes: Vec<f32> = (0..120)
        .map(|_| {
            engine.advance(frame);
            engine.drawn_eye(walker).expect("an eye").y
        })
        .collect();
    let steps: Vec<f32> = eyes.windows(2).map(|w| w[0] - w[1]).collect();
    let first = steps.iter().position(|&s| s > 1e-6).expect("it went down");
    let last = steps.iter().rposition(|&s| s > 1e-6).expect("it went down");
    let most = steps.iter().copied().fold(0.0, f32::max);
    assert!(steps[first..=last].iter().all(|&s| s > 0.0), "{steps:?}");
    assert!(steps[first] < most / 4.0 && steps[last] < most / 4.0, "{steps:?}");
    let jolt = (steps[first..=last].windows(2)).fold(0.0_f32, |j, w| j.max((w[0] - w[1]).abs()));
    assert!(jolt < most / 4.0, "{jolt} between frames: {steps:?}");
    let down = eyes[0] - eyes[eyes.len() - 1];
    assert!(close(down, WALKER.eye_height - WALKER.crouched.eye_height, 1e-4));
}

#[test]
fn the_same_commands_walk_it_to_the_same_place_at_any_frame_rate() {
    // Sprinting up a kerb and into a wall, a little under 2 s at 64, 30 and 144 frames a second: 59 ticks each.
    let run = |frame: Duration, frames: u32| {
        let wall = block(Vec3::new(0.0, 1.5, -9.5), Vec3::new(40.0, 3.0, 1.0), 0.0);
        let mut engine = Engine::new();
        engine.world.insert_resource(world(&[shelf(3.0, 6.0, 0.2), wall]));
        let walker = engine.spawn_walker(DROPPED, View::default(), WALKER);
        let command = UserCommand { buttons: Buttons::SPRINT, ..ahead(0.4, false) };
        engine.world.entity_mut(walker).insert(command);
        for _ in 0..frames {
            engine.advance(frame);
        }
        let walker = engine.world.entity(walker);
        let motion = *walker.get::<Motion>().expect("motion");
        (engine.tick(), walker.get::<Position>().expect("a position").0, motion)
    };
    let [a, b, c] =
        [run(Duration::from_nanos(15_625_000), 127), run(TICK, 59), run(Duration::from_nanos(6_944_444), 288)];
    assert_eq!(a.0, 59);
    assert!(a == b && b == c, "{a:?} {b:?} {c:?}: not bit for bit the same");
    assert!(gone(a.1) > 6.0, "it went over the kerb: {a:?}");
}

/// A body other than the stand-in's: narrower, its capsule's bottom 0.1 m above its feet, a 0.25 m step and a 50°
/// slope.
const FLOATING: Walker = Walker {
    body: UprightCapsule { radius: 0.3, half_height: 0.5 },
    centre: Vec3::new(0.0, 0.9, 0.0),
    step_height: 0.25,
    max_slope: 0.872_664_6,
    ..Walker::STAND_IN
};

#[test]
fn in_another_body_it_floats_its_gap_and_climbs_as_it_says() {
    // The capsule's bottom, 0.1 m above the feet, rests a skin above the floor.
    let (feet, motion) = last(&walk_as(FLOATING, world(&[]), DROPPED, UserCommand::default(), 1));
    assert!(motion.grounded && close(feet.y, SKIN - 0.1, 1e-4), "{feet}");
    let on = |more: &[Affine3A], yaw: f32| last(&walk_as(FLOATING, world(more), DROPPED, ahead(yaw, false), 90)).0;
    // Up an edge as high as it climbs, its step and as far again as its round bottom rides up an edge it meets at
    // its 50°, 0.357 m in all, but not one higher; met at a slant, it walks onto it rather than sliding along it.
    assert!(close(FLOATING.climb(), 0.3572, 1e-4));
    assert!(gone(on(&[shelf(3.0, 20.0, 0.24)], 0.0)) > 6.0);
    assert!(gone(on(&[shelf(3.0, 20.0, 0.34)], 0.0)) > 6.0);
    assert!(gone(on(&[shelf(3.0, 20.0, 0.39)], 0.0)) < 3.0);
    let slanted = on(&[shelf(3.0, 20.0, 0.3)], -0.8);
    assert!(gone(slanted) > 4.0 && close(slanted.y, 0.3 + SKIN - 0.1, 1e-3), "{slanted}");
    // Up a 47° slope, which the stand-in's 45° does not climb, but not a 53° one.
    let climbed = |walker, slope: f32| {
        let path = walk_as(walker, world(&[ramp(slope.to_radians())]), DROPPED, ahead(0.0, false), 90);
        path.iter().map(|(f, _)| f.y).fold(f32::MIN, f32::max) > 1.0
    };
    assert!(climbed(FLOATING, 47.0) && !climbed(WALKER, 47.0));
    assert!(!climbed(FLOATING, 53.0));
    // Through a gap 0.7 m wide, a skin clear on each side of its 0.6 m, but not one 0.6 m wide.
    let gap = |width: f32| {
        let side = |x: f32| block(Vec3::new(x, 1.5, -3.5), Vec3::new(10.0, 3.0, 1.0), 0.0);
        let half = width / 2.0 + 5.0;
        gone(on(&[side(-half), side(half)], 0.0))
    };
    assert!(gap(0.7) > 6.0 && gap(0.6) < 3.0);
}

/// Crouched, a walker goes at its crouched speeds, jumps no more, and its eye goes down to its crouched eye in its
/// time. Under a ceiling 1.4 m up, asked to stand, it stays crouched until it is out.
#[test]
fn it_crouches_and_stands_up_only_where_it_fits() {
    let lowered = |more: Buttons| UserCommand { buttons: Buttons::CROUCH.with(more), ..ahead(0.0, false) };
    let (feet, crouched) = last(&walk(world(&[]), DROPPED, lowered(Buttons::JUMP), TICK_RATE));
    assert_eq!(crouched.stance, Stance::Crouch);
    assert!(close(-crouched.velocity.z, WALKER.crouched.run_speed, 1e-4) && crouched.grounded);
    assert!(close(feet.y, SKIN, 1e-3), "{feet}: no jump");
    assert!(close(WALKER.eye(Some(&crouched)), WALKER.crouched.eye_height, 1e-5));
    let (_, sneaking) = last(&walk(world(&[]), DROPPED, lowered(Buttons::WALK), TICK_RATE));
    assert!(close(-sneaking.velocity.z, WALKER.crouched.walk_speed, 1e-4));
    // Sprinting is standing's: crouched, it runs.
    let (_, hurried) = last(&walk(world(&[]), DROPPED, lowered(Buttons::SPRINT), TICK_RATE));
    assert!(close(-hurried.velocity.z, WALKER.crouched.run_speed, 1e-4));
    // 0.7 m down at 1.25 m/s: there after 0.56 s, 17 ticks, and not at 13.
    let path = walk(world(&[]), DROPPED, lowered(Buttons::default()), 17);
    assert!(close(WALKER.eye(Some(&path[16].1)), WALKER.crouched.eye_height, 1e-5));
    assert!(WALKER.eye(Some(&path[12].1)) > WALKER.crouched.eye_height + 0.05);

    // A ceiling `low` above the floor, from 3 m to 6 m ahead.
    let ceiling = |low: f32| block(Vec3::new(0.0, low + 0.5, -4.5), Vec3::new(40.0, 1.0, 3.0), 0.0);
    let mut engine = Engine::new();
    engine.world.insert_resource(world(&[ceiling(1.4)]));
    let walker = engine.spawn_walker(DROPPED, View::default(), WALKER);
    let ask = |engine: &mut Engine, buttons: Buttons, forward: f32| {
        let command = UserCommand { buttons, movement: Vec2::Y * forward, ..UserCommand::default() };
        engine.command(walker, command);
        engine.step();
        let walker = engine.world.entity(walker);
        (walker.get::<Position>().expect("a position").0, *walker.get::<Motion>().expect("motion"))
    };
    for _ in 0..TICK_RATE {
        ask(&mut engine, Buttons::CROUCH, 0.0);
    }
    // In under the ceiling crouched; asked to stand there, it stays crouched.
    while gone(ask(&mut engine, Buttons::CROUCH, 1.0).0) < 4.5 {}
    let mut held = Vec::new();
    for _ in 0..3 * TICK_RATE {
        let (feet, motion) = ask(&mut engine, Buttons::default(), 1.0);
        held.push((gone(feet), motion.stance));
    }
    for &(ahead, stance) in &held {
        let under = ahead < 6.0 + WALKER.body.radius;
        assert!(!under || stance == Stance::Crouch, "{ahead}: {stance:?}");
    }
    assert_eq!(held.last().map(|h| h.1), Some(Stance::Stand), "{held:?}");

    // Crouched from its first tick under the ceiling, it never stood there, and asked to, does not.
    let mut engine = Engine::new();
    engine.world.insert_resource(world(&[ceiling(1.4)]));
    let walker = engine.spawn_walker(Vec3::new(0.0, 0.5, -4.5), View::default(), WALKER);
    engine.command(walker, UserCommand { buttons: Buttons::CROUCH, ..UserCommand::default() });
    engine.world.entity_mut(walker).insert(Motion { stance: Stance::Crouch, ..Motion::default() });
    for _ in 0..TICK_RATE {
        engine.step();
    }
    engine.command(walker, UserCommand::default());
    for _ in 0..TICK_RATE {
        engine.step();
    }
    let motion = engine.world.get::<Motion>(walker).expect("motion");
    assert_eq!(motion.stance, Stance::Crouch, "under a ceiling 1.4 m up");
}

/// A walker walking into another stops short of its body, not pushing it, and slides round it going a little
/// aside; two that came in in one place walk apart; one of a crowd is walked through by another of it.
#[test]
fn walkers_block_each_other() {
    let mut engine = Engine::new();
    engine.world.insert_resource(world(&[]));
    let mover = engine.spawn_walker(DROPPED, View::default(), WALKER);
    let standing = engine.spawn_walker(DROPPED + Vec3::NEG_Z * 2.0, View::default(), WALKER);
    for _ in 0..TICK_RATE {
        engine.step();
    }
    let at = |engine: &Engine, e| engine.world.get::<Position>(e).expect("placed").0;
    engine.world.entity_mut(mover).insert(ahead(0.0, false));
    for _ in 0..2 * TICK_RATE {
        engine.step();
    }
    let (a, b) = (at(&engine, mover), at(&engine, standing));
    let room = 2.0 * WALKER.body.radius;
    let between = gone(b) - gone(a);
    assert!(between >= room && between <= room + SKIN + 1e-3, "{a} {b}");
    assert!(close(gone(b), 2.0, 1e-4), "the one standing is not pushed: {b}");

    // A little aside, it slides round it.
    engine.world.entity_mut(mover).insert(UserCommand { movement: Vec2::new(0.3, 1.0), ..ahead(0.0, false) });
    for _ in 0..2 * TICK_RATE {
        engine.step();
    }
    assert!(gone(at(&engine, mover)) > 3.0, "round it: {}", at(&engine, mover));

    // Into each other, they walk apart.
    let one = engine.spawn_walker(Vec3::new(10.0, 0.5, 0.0), View::default(), WALKER);
    let two = engine.spawn_walker(Vec3::new(10.2, 0.5, 0.0), View::default(), WALKER);
    for _ in 0..TICK_RATE {
        engine.step();
    }
    engine.world.entity_mut(two).insert(UserCommand { movement: Vec2::X, ..UserCommand::default() });
    for _ in 0..TICK_RATE {
        engine.step();
    }
    assert!(at(&engine, two).x - at(&engine, one).x > room, "apart");

    // Two of a crowd walk through each other; one of a crowd and one not, never.
    let crowd = [Vec3::new(20.0, 0.5, 0.0), Vec3::new(20.0, 0.5, -2.0)]
        .map(|feet| engine.spawn_walker(feet, View::default(), WALKER));
    let walking = crowd[0];
    for c in crowd {
        engine.world.entity_mut(c).insert(Crowded);
    }
    engine.world.entity_mut(walking).insert(ahead(0.0, false));
    for _ in 0..2 * TICK_RATE {
        engine.step();
    }
    assert!(gone(at(&engine, walking)) > 3.0, "through: {}", at(&engine, walking));
    engine.world.entity_mut(crowd[1]).remove::<Crowded>();
    engine.world.entity_mut(walking).insert(ahead(std::f32::consts::PI, false));
    for _ in 0..2 * TICK_RATE {
        engine.step();
    }
    let (back, other) = (at(&engine, walking), at(&engine, crowd[1]));
    assert!(gone(back) - gone(other) >= room, "blocked: {back} {other}");
}

#[test]
fn it_jumps_its_height_and_lands() {
    let jump = UserCommand { buttons: Buttons::JUMP, ..UserCommand::default() };
    let path = walk(world(&[]), DROPPED, jump, TICK_RATE);
    let highest = path.iter().map(|(f, _)| f.y).fold(f32::MIN, f32::max) - SKIN;
    // Each tick moves at the velocity it ends with, so the peak is a little over: by 0.06 m at 30 ticks a second.
    let height = WALKER.jump_height;
    assert!((height..height + 0.07).contains(&highest), "{highest}");
    assert!(!path[0].1.grounded);
    // Up and down in 2v/g, 0.70 s: down on the 22nd tick, 2v/(g dt) = 20.98.
    let landed = path.iter().position(|(_, m)| m.grounded);
    assert_eq!(landed, Some(21), "{path:?}");
    assert!(close(path[21].0.y, SKIN, 1e-3));
}

/// Jumping forwards from beside a ledge, it gets onto every ledge from a step high to higher than its jump,
/// stepping up onto the low ones as it comes down on their edges and standing on the edges of the high ones; one
/// higher than its jump and a step it never gets onto.
#[test]
fn it_jumps_onto_a_ledge_its_jump_nearly_reaches() {
    for height in [0.3, 0.4, 0.5, 0.6, 0.7] {
        assert!(jumped_onto(WALKER, height), "not onto {height} m");
    }
    let jump = WALKER.jump_height;
    assert!(jumped_onto(WALKER, jump + 0.15), "not onto {} m", jump + 0.15);
    let beyond = jump + WALKER.step_height + 0.1;
    assert!(!jumped_onto(WALKER, beyond), "onto {beyond} m");
}

/// Whether `walker`, jumping forwards from 0.15 m short of a ledge `height` high, gets onto it.
fn jumped_onto(walker: Walker, height: f32) -> bool {
    let world = world(&[shelf(0.5, 3.0, height)]);
    let path = walk_as(walker, world, DROPPED, ahead(0.0, true), 2 * TICK_RATE);
    (path.iter()).any(|(feet, m)| m.grounded && close(feet.y, height, 0.05))
}
