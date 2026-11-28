//! A walker: a body that stands on the world and walks where its command says, moved as a kinematic character
//! controller ([ADR 0004](../../../docs/adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md) §3). Each
//! tick turns its command into a velocity, then moves the body by capsule sweeps against the [`CollisionWorld`]: it
//! slides along what it meets, steps up onto edges no higher than its step, or than it climbs where an edge's top is
//! ground, and keeps to the ground it walks down. It crouches as its command asks, a shorter body, a lower eye and
//! slower, standing up again only where the taller body fits. Its numbers are the design's stand-ins.
//!
//! From k23, `crates/engine/src/walker.rs`, commit 285263c. Changed: forward is the view's in Bevy's axes; the
//! command's movement is two axes and its jump, sprint, walk and crouch are buttons; a walker runs unless it holds
//! walk or sprint, where k23's walked unless it sprinted, and a crouched one has two paces; the ticks between a
//! still walker's looks for its ground are 4 for 8, the same eighth of a second, and one that finds its ground where it
//! stood stays there to the bit (`SETTLED`), where k23's, as ported, changed its place by a hair at
//! each look on sloping ground. Left behind: lying prone, vaults
//! and climbs (`walker/vault.rs`), noclip, the dead (which only fell, and blocked no one), ragdolls, the body
//! another game's install gave it, and the skeleton a new walker was posed by.

use bevy_ecs::prelude::{Component, Entity, Has, Query, Res, Resource, World};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::collision::{CollisionWorld, Hit, UprightCapsule};
use crate::command::{Buttons, UserCommand, View};
use crate::math::eased;
use crate::spectator::{Position, PreviousPosition, Spectator};
use crate::tick::{TICK, Tick};

/// How far a walker keeps from what it touches, in metres. A walker on the ground stands this far above it.
pub const SKIN: f32 = 0.01;
/// Sweeps stop this far short of what they meet, and the body is then put back out to a skin away, so that a sweep
/// along what the body rests against starts clear of it by the difference. A sweep along a surface at exactly its
/// margin meets it or not by rounding.
const MARGIN: f32 = SKIN / 2.0;
/// How fast a walker's eye goes down and up as it crouches and stands, metres a second **[stand-in]**: crouching in
/// a little over half a second.
const DUCK_SPEED: f32 = 1.25;
/// How many surfaces one move slides along before the rest of it is dropped.
const MAX_SLIDES: usize = 4;
/// How far past an edge the body touches, and above it, the surface beyond it is looked for.
const PAST_EDGE: f32 = SKIN;
/// A slide turns motion this much past parallel to the surface, so that the next sweep leaves the surface rather
/// than grazing it (Quake's overbounce).
const OVERBOUNCE: f32 = 1.001;
/// How many ticks a walker standing still on the ground goes between looking for its ground again: 133 ms of them
/// (k23's 8 at 64 Hz were 125 ms).
const STILL_PROBE: u64 = 4;
/// How near where it stood a walker standing still must find its ground to stay exactly where it stood, metres: a
/// millimetre, a tenth of the [`SKIN`] it keeps from the ground. Of 250 walkers standing in the valley 172 found
/// theirs under 0.1 mm off at each look, and one went up and down 0.2 mm between two resting places.
const SETTLED: f32 = 1e-3;

/// Acceleration due to gravity, metres per second squared in world space: the level's, or the Earth's. Walkers
/// stand upright, so it should point down.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Gravity(pub Vec3);

impl Default for Gravity {
    fn default() -> Self {
        Gravity(Vec3::new(0.0, -9.81, 0.0))
    }
}

/// How a walker holds its body: standing or crouched, the lower last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
pub enum Stance {
    #[default]
    Stand,
    Crouch,
}

/// Walks, rather than flies: an upright body, centred `centre` from its [`Position`], which is its feet, and how it
/// moves.
#[derive(Component, Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Walker {
    pub body: UprightCapsule,
    /// From its feet to its body's centre, in metres.
    pub centre: Vec3,
    /// Its eye, above its feet, in metres.
    pub eye_height: f32,
    /// Metres per second on the ground, standing: holding walk, holding neither, and holding sprint.
    pub walk_speed: f32,
    pub run_speed: f32,
    pub sprint_speed: f32,
    /// How quickly it gets to the speed it wants on the ground, in metres per second squared; it stops as quickly.
    /// In the air it keeps the velocity it left the ground with.
    pub acceleration: f32,
    /// How far a jump lifts it, in metres.
    pub jump_height: f32,
    /// The highest edge it walks up onto, or coming down from a jump steps up onto, and the furthest drop it keeps
    /// to the ground down, in metres.
    pub step_height: f32,
    /// The steepest ground it stands on, in radians from level. Up a steeper slope it goes no further than a step up
    /// its foot; on one, it slides down.
    pub max_slope: f32,
    /// Its body crouched.
    pub crouched: Lowered,
}

/// A walker's body lowered: how tall it is from its feet, its radius kept (no shorter than across), its eye above
/// its feet, and how fast it goes holding walk and not, metres and metres a second.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Lowered {
    pub height: f32,
    pub eye_height: f32,
    pub walk_speed: f32,
    pub run_speed: f32,
}

impl Walker {
    /// Adds a walker in this body to `world` with its feet at `feet`, looking along `view`: what
    /// [`Engine::spawn_walker`](crate::Engine::spawn_walker) adds, for a tick that brings walkers in.
    pub fn spawn(self, world: &mut World, feet: Vec3, view: View) -> Entity {
        let entity = world.spawn_empty().id();
        self.put_on(world, entity, feet, view);
        entity
    }

    /// Makes `entity` a walker in this body, as [`Walker::spawn`] makes a new one: what a tick that brings a
    /// spectator in as a body does, its entity kept. A [`Spectator`] it was flies no more.
    pub fn put_on(self, world: &mut World, entity: Entity, feet: Vec3, view: View) {
        let command = UserCommand { view, ..UserCommand::default() };
        let mut walker = world.entity_mut(entity);
        walker.remove::<Spectator>();
        walker.insert((Position(feet), PreviousPosition(feet), self, Motion::default(), command));
    }

    /// The design's numbers, every one a **[stand-in]** until play tunes it (`docs/plans/game-design.md`): a body
    /// 1.8 m tall and 0.7 m across, standing on its feet, its eye at 1.6 m; 1.8 m/s walking, 4 m/s running and
    /// 6 m/s sprinting, reached at 20 m/s²; crouched, 1.1 m tall, the eye at 0.9 m, 1.4 m/s walking and 3 m/s
    /// running. The jump (0.6 m), the step (0.3 m) and the slope (45°) are k23's.
    pub const STAND_IN: Walker = Walker {
        body: UprightCapsule { radius: 0.35, half_height: 0.55 },
        centre: Vec3::new(0.0, 0.9, 0.0),
        eye_height: 1.6,
        walk_speed: 1.8,
        run_speed: 4.0,
        sprint_speed: 6.0,
        acceleration: 20.0,
        jump_height: 0.6,
        step_height: 0.3,
        max_slope: std::f32::consts::FRAC_PI_4,
        crouched: Lowered { height: 1.1, eye_height: 0.9, walk_speed: 1.4, run_speed: 3.0 },
    };

    /// Its body holding `stance`: its capsule and that capsule's centre from its feet. A lowered body is its
    /// standing one's radius, as tall as it says or as wide, its feet where they were.
    pub fn shaped(&self, stance: Stance) -> (UprightCapsule, Vec3) {
        let lowered = match stance {
            Stance::Stand => return (self.body, self.centre),
            Stance::Crouch => self.crouched,
        };
        let r = self.body.radius;
        let height = lowered.height.max(2.0 * r);
        let capsule = UprightCapsule { radius: r, half_height: height / 2.0 - r };
        (capsule, Vec3::Y * (height / 2.0 + self.ground_gap()))
    }

    /// How far above its feet its standing capsule's bottom is: its body's centre less its half height, which a
    /// lowered body keeps.
    fn ground_gap(&self) -> f32 {
        (self.centre.y - self.body.half_height - self.body.radius).max(0.0)
    }

    /// Its eye above its feet holding `stance`.
    pub fn eye_for(&self, stance: Stance) -> f32 {
        match stance {
            Stance::Stand => self.eye_height,
            Stance::Crouch => self.crouched.eye_height,
        }
    }

    /// Its eye above its feet now: as low as `motion` has ducked it from standing, or standing without one.
    pub fn eye(&self, motion: Option<&Motion>) -> f32 {
        self.eye_ducked(motion.map_or(0.0, |m| m.ducked))
    }

    /// Its eye above its feet, ducked `ducked` metres of the way from standing's: eased in and out from standing's
    /// eye to crouching's **[stand-in]**, so that the eye sets off and stops gently, however fast it goes between.
    pub fn eye_ducked(&self, ducked: f32) -> f32 {
        let crouched = self.eye_height - self.crouched.eye_height;
        let down = if crouched > 0.0 { crouched * eased(ducked / crouched) } else { ducked };
        self.eye_height - down
    }

    /// The highest edge it walks up onto, above the ground: its step, and as much more as its round bottom rides up
    /// an edge it meets at a slope it can stand on.
    pub fn climb(&self) -> f32 {
        self.step_height + self.body.radius * (1.0 - self.max_slope.cos())
    }

    /// How fast it goes on the ground holding `stance` and `buttons`: sprinting only standing, and rather than
    /// walking when it holds both.
    fn speed(&self, stance: Stance, buttons: Buttons) -> f32 {
        let walking = buttons.has(Buttons::WALK);
        match stance {
            Stance::Stand if buttons.has(Buttons::SPRINT) => self.sprint_speed,
            Stance::Stand if walking => self.walk_speed,
            Stance::Stand => self.run_speed,
            Stance::Crouch if walking => self.crouched.walk_speed,
            Stance::Crouch => self.crouched.run_speed,
        }
    }
}

/// What a walker carries from one tick to the next.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Motion {
    /// Metres per second.
    pub velocity: Vec3,
    /// Whether it stood on ground it can stand on when the last tick ended.
    pub grounded: bool,
    /// The stance it holds, and how far below its standing eye its eye is: going towards its stance's at
    /// [`DUCK_SPEED`] ([`Walker::eye_ducked`]); and how far it was as the tick began, which drawing goes on from
    /// towards it.
    pub stance: Stance,
    pub ducked: f32,
    pub was_ducked: f32,
    /// Whether it jumped and has not stood on ground since but on an edge it came down on: until then, falling, it
    /// steps up, and an edge whose top is ground stands it.
    pub jumped: bool,
    /// The yaw its command faced last tick: on the ground its velocity turns with the view, so inertia is the
    /// input's, and a sprint turned about by the mouse keeps going.
    pub yaw: f32,
}

/// A walker of a crowd: two crowded walkers walk through each other, and every other two block each other. A game's
/// characters that jam where they come in packed and go the same way, and which it parts once they overlap.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Crowded;

/// Another walker's body, which a walker's sweeps meet: its entity, its body's centre and its shape, and whether it
/// is [`Crowded`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Blocker {
    pub entity: Entity,
    pub centre: Vec3,
    pub capsule: UprightCapsule,
    pub crowded: bool,
}

impl Blocker {
    /// The body of `walker`, its feet at `feet` and moving by `motion`.
    fn of((entity, crowded): (Entity, bool), (feet, motion): (Vec3, &Motion), walker: &Walker) -> Blocker {
        let (capsule, centre) = walker.shaped(motion.stance);
        Blocker { entity, centre: feet + centre, capsule, crowded }
    }
}

/// The bodies of `world`'s walkers: what a client predicts its own walker among.
pub(crate) fn blockers(world: &World) -> Vec<Blocker> {
    let mut walkers = world.try_query::<((Entity, Has<Crowded>), &Position, &Motion, &Walker)>();
    (walkers.iter_mut())
        .flat_map(|q| q.iter(world))
        .map(|(entity, position, motion, walker)| Blocker::of(entity, (position.0, motion), walker))
        .collect()
}

/// The walkers that walk.
type Walking<'w, 's> = Query<
    'w,
    's,
    ((Entity, Has<Crowded>), &'static mut Position, &'static mut Motion, &'static Walker, &'static UserCommand),
>;

/// Moves each walker one tick along its command, in turn, each meeting the others' bodies where they stand by then.
pub(crate) fn walk(tick: Res<Tick>, world: Res<CollisionWorld>, gravity: Res<Gravity>, mut walkers: Walking) {
    let mut blockers: Vec<Blocker> = (walkers.iter())
        .map(|(entity, position, motion, walker, _)| Blocker::of(entity, (position.0, motion), walker))
        .collect();
    for ((entity, _), mut position, mut motion, walker, command) in &mut walkers {
        let (feet, moving) = (position.0, *motion);
        let among = (world.as_ref(), (blockers.as_slice(), entity));
        (position.0, *motion) = step(among, gravity.0, walker, (feet, moving), (command, tick.0));
        if let Some(blocker) = blockers.iter_mut().find(|b| b.entity == entity) {
            let (capsule, centre) = walker.shaped(motion.stance);
            (blocker.centre, blocker.capsule) = (position.0 + centre, capsule);
        }
    }
}

/// Where one tick leaves a walker with its feet at `feet` and its `motion`, walking along `command` at tick `now`
/// under `gravity` among the bodies of `others` but its own (`me`), and its motion then: what [`walk`] does to each
/// walker, and a client predicts of its own (`Engine::predict`). Standing still on the ground, it looks for its
/// ground again only every [`STILL_PROBE`] ticks, staggered by where it stands: never by `me`, whose index a
/// client's world gives another.
pub(crate) fn step(
    (world, (others, me)): (&CollisionWorld, (&[Blocker], Entity)),
    gravity: Vec3,
    walker: &Walker,
    (feet, motion): (Vec3, Motion),
    (command, now): (&UserCommand, u64),
) -> (Vec3, Motion) {
    let command = command.sanitized();
    let asked = if command.buttons.has(Buttons::CROUCH) { Stance::Crouch } else { Stance::Stand };
    let stance = held(world, walker, feet, motion.stance, asked);
    let (capsule, centre) = walker.shaped(stance);
    let body = Body {
        world,
        others,
        me,
        capsule,
        floor: walker.max_slope.cos(),
        step: walker.step_height,
        climb: walker.climb(),
    };
    let walking = Motion { stance, ..motion };
    let stagger = u64::from(feet.x.to_bits() ^ feet.z.to_bits());
    let probes = now.wrapping_add(stagger).is_multiple_of(STILL_PROBE);
    let (at, moved) = body.walk(walker, gravity, feet + centre, walking, (command, probes));
    let wanted = walker.eye_height - walker.eye_for(stance);
    let step = DUCK_SPEED * TICK.as_secs_f32();
    let ducked = motion.ducked + (wanted - motion.ducked).clamp(-step, step);
    (at - centre, Motion { stance, ducked, was_ducked: motion.ducked, yaw: command.view.yaw, ..moved })
}

/// The stance a walker holding `from` takes when its command asks for `to`: one as low or lower at once; a taller
/// one only if its taller body fits where it stands, or else the one it holds.
fn held(world: &CollisionWorld, walker: &Walker, feet: Vec3, from: Stance, to: Stance) -> Stance {
    if to >= from || fits(world, walker, feet, (from, to)) { to } else { from }
}

/// Whether a walker's body, holding `from` with its feet at `feet`, rises to its height holding `to` without
/// meeting anything.
fn fits(world: &CollisionWorld, walker: &Walker, feet: Vec3, (from, to): (Stance, Stance)) -> bool {
    let (low, low_centre) = walker.shaped(from);
    let (high, high_centre) = walker.shaped(to);
    let top = |capsule: UprightCapsule, centre: Vec3| centre.y + capsule.half_height + capsule.radius;
    let rise = top(high, high_centre) - top(low, low_centre);
    (world.cast_capsule(low, feet + low_centre, Vec3::Y * rise, MARGIN)).is_none_or(|hit| hit.distance >= rise)
}

/// Where a move left a body, and its velocity after what it met.
struct Moved {
    centre: Vec3,
    velocity: Vec3,
    /// Whether anything stopped or turned it.
    blocked: bool,
}

/// One walker's body in the world, among the others' bodies, its own (`me`) left out.
struct Body<'a> {
    world: &'a CollisionWorld,
    others: &'a [Blocker],
    me: Entity,
    capsule: UprightCapsule,
    /// The least upward component a surface's normal has for the body to stand on it.
    floor: f32,
    /// The walker's step height, and the highest edge whose top is ground it walks onto ([`Walker::climb`]).
    step: f32,
    climb: f32,
}

impl Body<'_> {
    /// One tick of a walker whose body is centred at `centre`: its command turned into a velocity, the move, and
    /// the ground it ends on. One standing still on the ground, asked to go nowhere, stays as it is unless it
    /// `probes` this tick: what it stands on does not move, and finding it again under every resting walker each
    /// tick was most of what walking cost.
    fn walk(
        &self,
        walker: &Walker,
        gravity: Vec3,
        centre: Vec3,
        motion: Motion,
        (command, probes): (UserCommand, bool),
    ) -> (Vec3, Motion) {
        let dt = TICK.as_secs_f32();
        let mut velocity = motion.velocity;
        let (mut grounded, mut jumped) = (motion.grounded, motion.jumped);
        let mut still = false;
        if grounded {
            // On the ground, towards the speed it wants, level whatever the view's pitch.
            let level = View { yaw: command.view.yaw, pitch: 0.0 };
            let wish = level.right() * command.movement.x + level.forward() * command.movement.y;
            let speed = walker.speed(motion.stance, command.buttons);
            let wanted = wish / wish.length().max(1.0) * speed;
            // Turned with the view since the last tick: the same way across and ahead of the body.
            let was = View { yaw: motion.yaw, pitch: 0.0 };
            let level_velocity =
                level.right() * velocity.dot(was.right()) + level.forward() * velocity.dot(was.forward());
            velocity = level_velocity + (wanted - level_velocity).clamp_length_max(walker.acceleration * dt);
            let jumps = command.buttons.has(Buttons::JUMP);
            still = wish == Vec3::ZERO && !jumps && velocity == Vec3::ZERO;
            if still && !probes {
                let resting = Motion { velocity, grounded: true, jumped: false, ..motion };
                return (centre, resting);
            }
            if jumps && motion.stance == Stance::Stand {
                velocity.y = (2.0 * gravity.length() * walker.jump_height).sqrt();
                (grounded, jumped) = (false, true);
            }
        } else {
            velocity += gravity * dt;
        }
        let falling = velocity.y <= 0.0;
        // Coming down from a jump, it steps up onto what stops it as walking does: on a low ledge's edge, its
        // round bottom would glance off it backwards. Rising, it only slides, or it would climb walls; and falling
        // off what it walked onto, or a walker beside a block a little higher than its step would get onto it from
        // where its round side rests on the block's edge.
        let moved = match (grounded, falling && jumped) {
            (true, _) => self.step_slide(centre, velocity * dt, velocity, (true, jumped)),
            (false, true) => self.step_slide(centre, velocity * dt, velocity, (false, true)),
            (false, false) => self.slide(centre, velocity * dt, velocity, false),
        };
        // Walking keeps to the ground a step below; falling lands on the ground it reaches. Rising, it stands on
        // nothing. Come down from a jump, it stands on an edge whose top is ground too, and is still jumped while
        // it does.
        let reach = if grounded { self.step } else { SKIN };
        let ground = falling.then(|| self.ground(moved.centre, reach, false)).flatten();
        let edge = (jumped && falling && ground.is_none()).then(|| self.ground(moved.centre, reach, true)).flatten();
        let jumped = jumped && ground.is_none();
        let ground = ground.or(edge);
        let mut velocity = moved.velocity;
        if ground.is_some() {
            velocity.y = 0.0;
        }
        let mut at = moved.centre - Vec3::Y * ground.unwrap_or(0.0);
        // Standing still, and its ground found where it stood: it stays there, to the bit. A probe's sweep ends
        // a hair off on sloping ground (under 0.1 mm), each time: nothing anyone sees, but its place changed at
        // every probe, and a server sent every walker standing on a slope again and again (ADR 0016).
        if still && ground.is_some() && at.distance(centre) <= SETTLED {
            at = centre;
        }
        (at, Motion { velocity, grounded: ground.is_some(), jumped, ..motion })
    }

    /// A sweep of the body along `motion`, stopping a margin short of what it meets: the world, or another walker's
    /// body ([`Body::meet_others`]), whichever comes first.
    fn cast(&self, centre: Vec3, motion: Vec3) -> Option<Hit> {
        let world = (self.world).cast_capsule(self.capsule, centre, motion, MARGIN);
        match (world, self.meet_others(centre, motion)) {
            (Some(level), Some(body)) if body.distance < level.distance => Some(body),
            (level, body) => level.or(body),
        }
    }

    /// The first other walker's body a sweep of the body from `centre` along `motion` meets, a margin short of it:
    /// across alone, each body an upright cylinder as wide as its capsule, met if their heights overlap where the
    /// sweep starts, so that nothing stands on another's head. A body it is already in stops it only going further
    /// in, so two that came in in one place walk apart; two [`Crowded`] bodies never meet.
    fn meet_others(&self, centre: Vec3, motion: Vec3) -> Option<Hit> {
        let across = Vec2::new(motion.x, motion.z);
        let along = across.length_squared();
        if along <= f32::EPSILON {
            return None;
        }
        let height = |c: Vec3, k: UprightCapsule| {
            let half = k.half_height + k.radius;
            (c.y - half, c.y + half)
        };
        let (bottom, top) = height(centre, self.capsule);
        let crowded = (self.others.iter()).any(|o| o.entity == self.me && o.crowded);
        let mut nearest: Option<Hit> = None;
        let others = (self.others.iter()).filter(|o| o.entity != self.me && !(crowded && o.crowded));
        for other in others {
            let (low, high) = height(other.centre, other.capsule);
            if low >= top || bottom >= high {
                continue;
            }
            let reach = self.capsule.radius + other.capsule.radius + MARGIN;
            let from = Vec2::new(centre.x - other.centre.x, centre.z - other.centre.z);
            // The first `s` from 0 to 1 where `from + across * s` is `reach` from it, going in.
            let (b, c) = (from.dot(across), from.length_squared() - reach * reach);
            if b >= 0.0 {
                continue;
            }
            let s = if c <= 0.0 {
                0.0
            } else {
                let d = b * b - along * c;
                let s = (-b - d.max(0.0).sqrt()) / along;
                if d < 0.0 || s > 1.0 {
                    continue;
                }
                s
            };
            let out = (from + across * s).normalize_or(-across.normalize());
            let normal = Vec3::new(out.x, 0.0, out.y);
            let hit = Hit {
                distance: s * motion.length(),
                point: other.centre.with_y(centre.y) + normal * other.capsule.radius,
                normal,
            };
            if nearest.is_none_or(|n| hit.distance < n.distance) {
                nearest = Some(hit);
            }
        }
        nearest
    }

    /// How far to go along a straight-up or straight-down sweep that met something `distance` along it, to stop a
    /// skin from it (less than none if the body is nearer).
    fn to_skin(distance: f32) -> f32 {
        distance - (SKIN - MARGIN)
    }

    /// Whether the body stands on a surface with this normal.
    fn walkable(&self, normal: Vec3) -> bool {
        normal.y >= self.floor
    }

    /// How far below `centre`, within `reach`, the body comes to stand a skin above what it meets (less than none:
    /// up, to a skin above it); `None` when it meets nothing within reach, or nothing it stands on, an edge whose
    /// top is ground only if `edges`.
    fn ground(&self, centre: Vec3, reach: f32, edges: bool) -> Option<f32> {
        let hit = self.cast(centre, Vec3::NEG_Y * reach)?;
        let down = Self::to_skin(hit.distance);
        self.stands_on(centre - Vec3::Y * down, hit, edges && down >= 0.0).then_some(down)
    }

    /// Whether the body, centred at `centre` on what `hit` met coming down, stands there: on ground level enough;
    /// on what it touches no more than a step above such ground under its centre (a kerb it steps onto or off), or
    /// as far as it climbs where that is an edge whose top just past it is such ground (a box it walks onto); or,
    /// if `edges`, on any edge whose top is such ground (a ledge a jump comes down on). A round bottom touches an
    /// edge with a normal leaning out from it, however level the ground on either side. Lifted onto an edge, never:
    /// a walker pressed against a corner beside its round bottom would creep up it a few millimetres a tick.
    fn stands_on(&self, centre: Vec3, hit: Hit, edges: bool) -> bool {
        if self.walkable(hit.normal) {
            return true;
        }
        if hit.normal.y <= 0.0 {
            return false;
        }
        let past = hit.point - hit.normal.with_y(0.0).normalize_or_zero() * PAST_EDGE;
        let topped = (self.world)
            .cast_ray(past + Vec3::Y * PAST_EDGE, Vec3::NEG_Y, 2.0 * PAST_EDGE)
            .is_some_and(|top| self.walkable(top.normal));
        let below = if topped { self.climb } else { self.step };
        let lowest = hit.point.y - below - SKIN;
        (edges && topped)
            || (self.world.cast_ray(centre, Vec3::NEG_Y, centre.y - lowest))
                .is_some_and(|under| self.walkable(under.normal))
    }

    /// Moves the body from `centre` along `motion`, sliding along what it meets, and turns `velocity` with it. On
    /// the ground (`walking`), a slope too steep to stand on stops it as a wall would, rather than lifting it, and
    /// ground it can stand on turns its motion but not its velocity.
    fn slide(&self, mut centre: Vec3, motion: Vec3, mut velocity: Vec3, walking: bool) -> Moved {
        let mut remaining = motion;
        let mut planes = [Vec3::ZERO; MAX_SLIDES];
        for i in 0..MAX_SLIDES {
            let Some(hit) = self.cast(centre, remaining) else {
                return Moved { centre: centre + remaining, velocity, blocked: i > 0 };
            };
            // Up to it, then out to a skin from it.
            let travelled = hit.distance / remaining.length();
            centre += remaining * travelled + hit.normal * (SKIN - MARGIN);
            remaining *= 1.0 - travelled;
            let walkable = self.walkable(hit.normal);
            let normal = match walking && !walkable && hit.normal.y > 0.0 {
                true => hit.normal.with_y(0.0).normalize_or(hit.normal),
                false => hit.normal,
            };
            remaining = clip(remaining, normal);
            if !(walking && walkable) {
                velocity = clip(velocity, normal);
            }
            // Into a surface met before as well: along the crease between the two, and in a corner of three,
            // nowhere. The crease is a line, so which way round the cross product goes does not matter.
            let mut into = (planes[..i].iter()).filter(|p| remaining.dot(**p) < 0.0);
            match (into.next().copied(), into.next().is_some()) {
                (None, _) => {}
                (Some(earlier), false) => {
                    let crease = normal.cross(earlier).normalize_or_zero();
                    remaining = crease * crease.dot(remaining);
                    velocity = crease * crease.dot(velocity);
                }
                (Some(_), true) => {
                    remaining = Vec3::ZERO;
                    velocity = Vec3::ZERO;
                }
            }
            planes[i] = normal;
            if remaining == Vec3::ZERO {
                break;
            }
        }
        Moved { centre, velocity, blocked: true }
    }

    /// A walking move, or a falling one: the slide along `motion`, or, when something stops it, the same slide from
    /// as high as it climbs and back down onto ground it can stand on, whichever goes further (Quake's step move);
    /// onto an edge whose top is ground too if `edges` (it jumped), no more than a step above where it began.
    fn step_slide(&self, centre: Vec3, motion: Vec3, velocity: Vec3, (walking, edges): (bool, bool)) -> Moved {
        let flat = self.slide(centre, motion, velocity, walking);
        if !flat.blocked {
            return flat;
        }
        let up =
            (self.cast(centre, Vec3::Y * self.climb)).map_or(self.climb, |hit| Self::to_skin(hit.distance).max(0.0));
        let raised = self.slide(centre + Vec3::Y * up, motion, velocity, walking);
        // Onto an edge, no more than a step above its bottom before the step: an edge beside its round bottom
        // stands it, and stepping on from there would climb an edge of any height.
        let bottom = centre.y - self.capsule.half_height - self.capsule.radius;
        let landed = match self.cast(raised.centre, Vec3::NEG_Y * up) {
            Some(hit) => {
                let down = Self::to_skin(hit.distance);
                let landed = raised.centre - Vec3::Y * down;
                let edges = edges && down >= 0.0 && hit.point.y <= bottom + self.step;
                match self.stands_on(landed, hit, edges) {
                    true => landed,
                    false => return flat,
                }
            }
            None => raised.centre - Vec3::Y * up,
        };
        // Falling, how far along the way it was going: a glance off an edge throws it back further than the step
        // takes it on.
        let ahead = motion.with_y(0.0);
        let along = |c: Vec3| match walking {
            true => (c - centre).with_y(0.0).length_squared(),
            false => (c - centre).dot(ahead),
        };
        match along(landed) > along(flat.centre) {
            true => Moved { centre: landed, ..raised },
            false => flat,
        }
    }
}

/// `v` with what goes into a surface of unit `normal` taken out, and a little more.
fn clip(v: Vec3, normal: Vec3) -> Vec3 {
    let into = v.dot(normal);
    match into < 0.0 {
        true => v - normal * into * OVERBOUNCE,
        false => v,
    }
}

#[cfg(test)]
mod tests;
