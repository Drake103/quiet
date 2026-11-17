//! The body's motion (`docs/specs/characters.md#motion`): a soldier's pose computed every frame from how it
//! holds itself and how it moves, not played from clips (ADR 0011). A gait is a handful of numbers; the feet are
//! planted and swung on its schedule and the legs solved from hip to ankle, so a planted foot does not slide at
//! any speed, a change of stance is the numbers easing, and the feet find the ground on a slope.
//!
//! Space: the model's, as the glTF has it: +Z forward, +X the soldier's left, +Y up.

use std::f32::consts::{PI, TAU};

use bevy::ecs::query::QueryFilter;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

const FORWARD: Vec3 = Vec3::Z;
const LEFT: Vec3 = Vec3::X;
const UP: Vec3 = Vec3::Y;

/// The rifle's node, by its name in the character's file; half its length, metres; and, as it hangs on the back
/// at rest (`tools/blender/character.py`, `sling`), which way its muzzle points and which way is up for it.
const RIFLE: &str = "rifle";
const RIFLE_HALF: f32 = 0.5;
const RIFLE_MUZZLE: Vec3 = Vec3::new(0.422_885_7, -0.906_183_6, 0.0);
const RIFLE_TOP: Vec3 = Vec3::new(0.906_183_6, 0.422_885_7, 0.0);

/// The bones a pose turns, by Synty's names. The rest follow their parents.
const BONES: [&str; 20] = [
    "Hips",
    "Spine_01",
    "Spine_03",
    "Head",
    "UpperLeg_L",
    "LowerLeg_L",
    "Ankle_L",
    "Ball_L",
    "UpperLeg_R",
    "LowerLeg_R",
    "Ankle_R",
    "Ball_R",
    "Shoulder_L",
    "Elbow_L",
    "Hand_L",
    "Shoulder_R",
    "Elbow_R",
    "Hand_R",
    "Neck",
    "Spine_02",
];

/// A gait: the numbers a way of moving is made of. Fitted by eye to the reference recording
/// (`/home2/quiet-research/notes/reference-video.md`); stand-ins for play to tune.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gait {
    /// Metres a second at full input.
    pub speed: f32,
    /// Seconds a stride, both steps.
    pub period: f32,
    /// The share of a stride a foot is planted. Under a half, the body flies between steps.
    pub duty: f32,
    /// Metres a swinging foot rises.
    pub lift: f32,
    /// The hips' height as a share of standing, moving and still.
    pub hips: f32,
    pub hips_still: f32,
    /// Metres the hips rise and fall.
    pub bob: f32,
    /// Radians the trunk leans the way it goes, moving, and forward, still.
    pub lean: f32,
    pub lean_still: f32,
    /// Radians the arms swing either way, the elbows' bend, and how far forward the arms are carried.
    pub arm: f32,
    pub elbow: f32,
    pub reach: f32,
    /// Radians the hips turn with the stride, the shoulders against them.
    pub twist: f32,
    /// Metres the left foot stands ahead and the right behind when still: a crouch kneels.
    pub stagger: f32,
    /// How far ahead of the hips a foot's time on the ground is centred, as a share of the stride: a crouched
    /// run reaches forward and lifts its feet before they trail, or its knees would scrape.
    pub ahead: f32,
    /// 0 upright, 1 lying face down.
    pub down: f32,
}

impl Gait {
    pub const WALK: Gait = Gait {
        speed: 1.5,
        period: 1.0,
        duty: 0.62,
        lift: 0.09,
        hips: 0.97,
        hips_still: 0.985,
        bob: 0.016,
        lean: 0.05,
        lean_still: 0.02,
        arm: 0.32,
        elbow: 0.35,
        reach: 0.0,
        twist: 0.08,
        stagger: 0.04,
        ahead: 0.0,
        down: 0.0,
    };
    /// The recording's run: quick short strides (0.45 s), the trunk forward, elbows square and flaring.
    pub const RUN: Gait = Gait {
        speed: 4.2,
        period: 0.46,
        duty: 0.38,
        lift: 0.24,
        hips: 0.93,
        bob: 0.03,
        lean: 0.26,
        arm: 0.62,
        elbow: 1.45,
        twist: 0.15,
        ..Gait::WALK
    };
    /// Its sprint: the trunk well forward, heels kicking up behind, arms pumping.
    pub const SPRINT: Gait = Gait {
        speed: 6.5,
        period: 0.4,
        duty: 0.32,
        lift: 0.4,
        hips: 0.9,
        bob: 0.035,
        lean: 0.55,
        arm: 1.0,
        elbow: 1.6,
        twist: 0.2,
        ahead: 0.1,
        ..Gait::WALK
    };
    /// Its crouched run: the back pitched some 45°, the head up, hips low, arms carried in front; still, it
    /// kneels.
    pub const CROUCH: Gait = Gait {
        speed: 3.2,
        period: 0.7,
        duty: 0.36,
        lift: 0.28,
        hips: 0.7,
        hips_still: 0.52,
        bob: 0.014,
        lean: 0.78,
        lean_still: 0.35,
        arm: 0.1,
        elbow: 1.35,
        reach: 0.3,
        twist: 0.08,
        stagger: 0.3,
        ahead: 0.32,
        ..Gait::WALK
    };
    /// A crouch at a walk, for stealing up on someone.
    pub const SNEAK: Gait = Gait { speed: 1.3, period: 0.95, duty: 0.62, lift: 0.1, ..Gait::CROUCH };
    /// Aiming: a short even step any way, the trunk upright behind the rifle, feet apart.
    pub const AIM: Gait = Gait {
        speed: 1.8,
        period: 0.5,
        duty: 0.6,
        lift: 0.07,
        hips: 0.95,
        hips_still: 0.96,
        bob: 0.01,
        lean: 0.03,
        lean_still: 0.06,
        twist: 0.03,
        stagger: 0.14,
        ..Gait::WALK
    };
    /// Aiming from a crouch: the sneak, the back straighter so the rifle is level.
    pub const AIM_LOW: Gait = Gait { lean: 0.28, lean_still: 0.2, ..Gait::SNEAK };
    /// Its crawl: 0.8 s a stride, a knee drawn up beside the body as the other arm reaches, the shoulders
    /// rocking.
    pub const CRAWL: Gait = Gait { speed: 1.2, period: 0.8, duty: 0.6, down: 1.0, ..Gait::WALK };

    /// This gait a share of the way to another.
    #[must_use]
    pub fn toward(self, to: Gait, share: f32) -> Gait {
        let mix = |from: f32, to: f32| from + (to - from) * share;
        Gait {
            speed: mix(self.speed, to.speed),
            period: mix(self.period, to.period),
            duty: mix(self.duty, to.duty),
            lift: mix(self.lift, to.lift),
            hips: mix(self.hips, to.hips),
            hips_still: mix(self.hips_still, to.hips_still),
            bob: mix(self.bob, to.bob),
            lean: mix(self.lean, to.lean),
            lean_still: mix(self.lean_still, to.lean_still),
            arm: mix(self.arm, to.arm),
            elbow: mix(self.elbow, to.elbow),
            reach: mix(self.reach, to.reach),
            twist: mix(self.twist, to.twist),
            stagger: mix(self.stagger, to.stagger),
            ahead: mix(self.ahead, to.ahead),
            down: mix(self.down, to.down),
        }
    }
}

/// How a body is moving at one moment.
pub struct Moving {
    pub gait: Gait,
    /// 0..1 through the stride.
    pub phase: f32,
    /// Ground velocity in the body's own space: x to its left, y ahead, m/s.
    pub velocity: Vec2,
    /// Its acceleration, the same way, m/s²: the body leans into it.
    pub push: Vec2,
    /// Radians the head looks down by.
    pub look: f32,
    /// 0 with the rifle on the back, 1 with it at the shoulder, pointed where the head looks.
    pub aim: f32,
    /// Seconds, for breath.
    pub seconds: f32,
}

/// A skeleton as spawned: every node under the model, parents first, and where the posed bones are in it.
#[derive(Component)]
pub struct Rig {
    nodes: Vec<Node>,
    bones: HashMap<&'static str, usize>,
    thigh: f32,
    shin: f32,
    upper_arm: f32,
    forearm: f32,
    /// The rifle's node, if the model carries one, and which nodes a pose may move.
    rifle: Option<usize>,
    posed: Vec<bool>,
}

struct Node {
    entity: Entity,
    parent: Option<usize>,
    /// At rest: in its parent's space, and in the model's.
    local: Transform,
    at: Vec3,
    turn: Quat,
}

/// A pose: the model-space rotation of each posed bone, by its node; where the hips are; and where the rifle is
/// held and how it is turned, when it is not on the back.
pub struct Pose {
    turns: Vec<(usize, Quat)>,
    hips: Vec3,
    held: Option<(Vec3, Quat)>,
}

impl Rig {
    /// The skeleton under a model's root, read from its spawned nodes at rest.
    pub fn new(
        root: Entity,
        children: &Query<&Children>,
        nodes: &Query<(&Name, &Transform, &ChildOf)>,
    ) -> Result<Rig, String> {
        let mut rig = Rig {
            nodes: Vec::new(),
            bones: HashMap::default(),
            thigh: 0.0,
            shin: 0.0,
            upper_arm: 0.0,
            forearm: 0.0,
            rifle: None,
            posed: Vec::new(),
        };
        let mut index = HashMap::<Entity, usize>::default();
        for entity in children.iter_descendants(root) {
            let Ok((name, local, parent)) = nodes.get(entity) else { continue };
            let parent = index.get(&parent.parent()).copied();
            let (at, turn) = match parent {
                Some(p) => {
                    (rig.nodes[p].at + rig.nodes[p].turn * local.translation, rig.nodes[p].turn * local.rotation)
                }
                None => (local.translation, local.rotation),
            };
            if let Some(&bone) = BONES.iter().find(|bone| **bone == name.as_str()) {
                if (local.scale - Vec3::ONE).abs().max_element() > 1e-3 {
                    return Err(format!("the bone {bone} is scaled {}: bones are posed unscaled", local.scale));
                }
                rig.bones.insert(bone, rig.nodes.len());
            }
            if name.as_str() == RIFLE {
                rig.rifle = Some(rig.nodes.len());
            }
            rig.posed
                .push(rig.bones.values().any(|&bone| bone == rig.nodes.len()) || rig.rifle == Some(rig.nodes.len()));
            index.insert(entity, rig.nodes.len());
            rig.nodes.push(Node { entity, parent, local: *local, at, turn });
        }
        if let Some(missing) = BONES.iter().find(|bone| !rig.bones.contains_key(**bone)) {
            return Err(format!("the model has no bone named {missing}"));
        }
        rig.thigh = rig.at("UpperLeg_L").distance(rig.at("LowerLeg_L"));
        rig.shin = rig.at("LowerLeg_L").distance(rig.at("Ankle_L"));
        rig.upper_arm = rig.at("Shoulder_L").distance(rig.at("Elbow_L"));
        rig.forearm = rig.at("Elbow_L").distance(rig.at("Hand_L"));
        Ok(rig)
    }

    fn node(&self, bone: &str) -> usize {
        self.bones[bone]
    }

    /// Where a bone's joint is at rest, in the model's space.
    fn at(&self, bone: &str) -> Vec3 {
        self.nodes[self.node(bone)].at
    }

    /// A bone's rotation when the line from its joint to its child's points along `direction`.
    fn aim(&self, bone: &str, child: &str, direction: Vec3) -> (usize, Quat) {
        let rest = (self.at(child) - self.at(bone)).normalize();
        (self.node(bone), Quat::from_rotation_arc(rest, direction.normalize()) * self.nodes[self.node(bone)].turn)
    }

    /// A bone's rotation when the body part it carries is turned by `turn` from rest.
    fn turned(&self, bone: &str, turn: Quat) -> (usize, Quat) {
        (self.node(bone), turn * self.nodes[self.node(bone)].turn)
    }

    /// The pose of a body moving so. `ground` is how far the ground at a point of the model's space is above the
    /// ground under its origin.
    pub fn pose(&self, moving: &Moving, ground: &dyn Fn(Vec3) -> f32) -> Pose {
        let down = moving.gait.down;
        if down <= 0.001 {
            return self.upright(moving, ground);
        }
        if down >= 0.999 {
            return self.prone(moving);
        }
        // Between standing and lying, every bone is part of the way from one to the other.
        let (up, lying) = (self.upright(moving, ground), self.prone(moving));
        let share = down * down * (3.0 - 2.0 * down);
        let turns = up.turns.iter().zip(&lying.turns).map(|(&(bone, a), &(_, b))| (bone, a.slerp(b, share))).collect();
        Pose { turns, hips: up.hips.lerp(lying.hips, share), held: up.held }
    }

    fn upright(&self, moving: &Moving, ground: &dyn Fn(Vec3) -> f32) -> Pose {
        let gait = moving.gait;
        let speed = moving.velocity.length();
        // How much of the gait is in the body: none standing still, all of it at the gait's own speed.
        let amount = (speed / gait.speed.max(0.01)).min(1.0);
        let travel = if speed > 0.01 { Vec3::new(moving.velocity.x, 0.0, moving.velocity.y) / speed } else { FORWARD };
        // What a planted foot travels back in its time on the ground, so that it stays where it was put.
        let stride = speed * gait.duty * gait.period;
        let turn = TAU * moving.phase;
        let breath = (moving.seconds * 1.7).sin() * (1.0 - amount);

        let ankles = [(1.0_f32, "L", 0.0_f32), (-1.0, "R", 0.5)].map(|(side, name, offset)| {
            let step = foot((moving.phase + offset).fract(), gait.duty);
            let rest = self.at(if side > 0.0 { "Ankle_L" } else { "Ankle_R" });
            let standing = FORWARD * gait.stagger * side * (1.0 - amount);
            let reach = step.along + gait.ahead * amount;
            // Going sideways the feet step apart and together, never across each other.
            let apart = LEFT * side * 0.2 * travel.x.abs() * stride;
            let mut ankle = Vec3::new(rest.x * 0.8, 0.0, 0.0) + travel * stride * reach + standing + apart;
            let under = ground(ankle);
            ankle.y = rest.y + under + gait.lift * amount * step.height;
            (name, ankle, under, step.toe * (gait.lift * amount * 3.0).min(1.0))
        });

        // A walk is lowest as a foot lands, a run in the middle of a foot's time on the ground.
        let settle = if gait.duty >= 0.5 { 0.0 } else { gait.duty / 2.0 };
        let height = self.at("Hips").y * (gait.hips_still + (gait.hips - gait.hips_still) * amount);
        let hips = Vec3::new(
            0.018 * amount * (turn - PI * gait.duty).cos(),
            // The hips follow the lower foot down a slope; the other knee bends.
            height + ankles[0].2.min(ankles[1].2) - gait.bob * amount * (2.0 * (turn - TAU * settle)).cos()
                + 0.004 * breath,
            0.0,
        );
        let push = moving.push.length();
        let pushed = if push > 0.01 { Vec3::new(moving.push.x, 0.0, moving.push.y) / push } else { FORWARD };
        let lean = tip(travel, gait.lean * amount)
            * tip(pushed, (push * 0.012).min(0.16))
            * tip(FORWARD, gait.lean_still * (1.0 - amount) + 0.012 * breath);
        let pelvis = Quat::from_rotation_y(-gait.twist * amount * turn.cos()) * Quat::IDENTITY.slerp(lean, 0.35);
        // The rifle comes up only on a body that is upright; behind it the trunk follows the eyes a little.
        let aim = moving.aim * (1.0 - (gait.down * 4.0).min(1.0));
        let aim = aim * aim * (3.0 - 2.0 * aim);
        let trunk = Quat::from_rotation_x(moving.look * 0.4 * aim)
            * Quat::from_rotation_y(gait.twist * 1.2 * amount * turn.cos())
            * lean;
        let spine = hips + pelvis * (self.at("Spine_01") - self.at("Hips"));
        // Carried by the trunk: where a point of the upper body at rest is now.
        let carried = |rest: Vec3| spine + trunk * (rest - self.at("Spine_01"));
        let rifle = self.rifle.map(|node| self.shouldered(node, moving.look, &carried));

        let mut turns = vec![
            self.turned("Hips", pelvis),
            self.turned("Spine_01", trunk),
            self.turned("Spine_03", trunk),
            // The head looks where the eyes do, whatever the trunk leans.
            self.turned("Head", Quat::from_rotation_x(moving.look)),
        ];
        for (name, ankle, _, toe) in ankles {
            let [upper, lower, foot] = leg_bones(name);
            let hip = hips + pelvis * (self.at(upper) - self.at("Hips"));
            let (knee, ankle) = knee(hip, ankle, self.thigh, self.shin, FORWARD);
            turns.push(self.aim(upper, lower, knee - hip));
            turns.push(self.aim(lower, foot, ankle - knee));
            // Level while planted; the toe points down as the foot swings.
            turns.push(self.turned(foot, Quat::from_rotation_x(toe * 0.9)));
        }
        for (side, name) in [(1.0_f32, "L"), (-1.0, "R")] {
            // An arm swings with the other side's leg; the elbow flares out as it comes back.
            // A running arm swings about a point behind the hip, so the hand comes up no higher than the chest.
            let swing = -side * gait.arm * amount * turn.cos() + gait.reach - 0.4 * gait.arm * amount;
            let flare = 0.12 + 0.3 * amount * (-swing).max(0.0);
            let elbow = gait.elbow * (0.3 + 0.7 * amount.max(gait.reach.min(1.0))) + swing.max(0.0) * 0.4;
            let hang = trunk * (-UP + LEFT * side * flare).normalize();
            let front = trunk * FORWARD;
            let [shoulder, forearm, hand] = arm_bones(name);
            let mut upper = hang * swing.cos() + front * swing.sin();
            // Arms carried in front come together, as round a weapon held low.
            let inward = 0.2 + 1.2 * gait.reach;
            let mut fore = hang * (swing + elbow).cos() + front * (swing + elbow).sin() - trunk * LEFT * side * inward;
            if let Some(rifle) = &rifle
                && aim > 0.0
            {
                // Each hand goes to its place on the rifle, the elbow down and out.
                let joint = carried(self.at(shoulder));
                let grip = if side > 0.0 { rifle.fore_grip } else { rifle.grip };
                let (elbow, hand) = knee(joint, grip, self.upper_arm, self.forearm, -UP + LEFT * side * 0.6);
                upper = upper.normalize().lerp((elbow - joint).normalize(), aim);
                fore = fore.normalize().lerp((hand - elbow).normalize(), aim);
            }
            turns.push(self.aim(shoulder, forearm, upper));
            turns.push(self.aim(forearm, hand, fore));
        }
        let held = rifle.filter(|_| aim > 0.0).map(|rifle| {
            let node = &self.nodes[rifle.node];
            let slung = (carried(node.at), trunk * node.turn);
            (slung.0.lerp(rifle.at, aim), slung.1.slerp(rifle.turn, aim))
        });
        Pose { turns, hips, held }
    }

    /// The rifle at the right shoulder, pointed where the head looks: where it is, how it is turned, and where
    /// the hands hold it.
    fn shouldered(&self, node: usize, look: f32, carried: &dyn Fn(Vec3) -> Vec3) -> Shouldered {
        let pitch = Quat::from_rotation_x(look);
        let (sight, top) = (pitch * FORWARD, pitch * UP);
        // The butt sits in the shoulder's pocket; the rifle's middle is half its length ahead.
        let butt = carried(self.at("Shoulder_R") + LEFT * 0.05 + FORWARD * 0.05 + UP * 0.05);
        let at = butt + sight * RIFLE_HALF;
        Shouldered {
            node,
            at,
            turn: rifle_turn(sight, top) * self.nodes[node].turn,
            grip: at - sight * 0.14 - top * 0.1,
            fore_grip: at + sight * 0.2 - top * 0.06,
        }
    }

    /// Lying face down on the elbows; a crawl draws a knee up beside the body as the other arm reaches, and
    /// rocks the shoulders.
    fn prone(&self, moving: &Moving) -> Pose {
        let gait = moving.gait;
        let amount = (moving.velocity.length() / gait.speed.max(0.01)).min(1.0);
        let turn = TAU * moving.phase;
        let rock = Quat::from_rotation_z(0.2 * amount * turn.sin());
        let sway = Quat::from_rotation_y(0.12 * amount * turn.sin());
        let pitch = |degrees: f32| Quat::from_rotation_x(degrees.to_radians());
        let mut turns = vec![
            self.turned("Hips", rock.slerp(Quat::IDENTITY, 0.5) * sway * pitch(86.0)),
            self.turned("Spine_01", rock * sway.inverse() * pitch(78.0)),
            self.turned("Spine_03", rock * sway.inverse() * pitch(64.0)),
            self.turned("Head", Quat::from_rotation_x(12.0_f32.to_radians() + moving.look)),
        ];
        let back = -FORWARD;
        let mut arms = Vec::new();
        for (side, name, offset) in [(1.0_f32, "L", 0.0_f32), (-1.0, "R", PI)] {
            let out = LEFT * side;
            // 0 with the leg straight behind, 1 with the knee drawn up to the side.
            let drawn = amount * (0.5 + 0.5 * (turn + offset).sin());
            let splay = (12.0 + 62.0 * drawn).to_radians();
            let fold = (splay - (95.0 * drawn).to_radians(), 0.3 * drawn);
            let [upper, lower, foot] = leg_bones(name);
            let shin = back * fold.0.cos() + out * fold.0.sin() + UP * fold.1;
            turns.push(self.aim(upper, lower, back * splay.cos() + out * splay.sin() - UP * 0.04));
            turns.push(self.aim(lower, foot, shin));
            turns.push(self.aim(foot, if side > 0.0 { "Ball_L" } else { "Ball_R" }, shin - UP * 0.25));
            // The arm reaches forward as its own side's leg straightens.
            let reach = (72.0 - 34.0 * (1.0 - drawn) * amount).to_radians();
            let [shoulder, forearm, hand] = arm_bones(name);
            arms.push(self.aim(shoulder, forearm, FORWARD * reach.cos() + out * reach.sin() - UP * 0.55));
            arms.push(self.aim(forearm, hand, FORWARD * 0.9 - out * 0.45 - UP * 0.05));
        }
        turns.extend(arms);
        let hips = Vec3::new(0.03 * amount * turn.sin(), 0.17 + 0.006 * (turn * 2.0).sin() * amount, 0.0);
        Pose { turns, hips, held: None }
    }

    /// Put a pose on the skeleton: each posed bone's rotation in its parent's space, the hips' place and the
    /// rifle's too; what the pose leaves alone goes back to rest.
    pub fn apply<F: QueryFilter>(&self, pose: &Pose, transforms: &mut Query<&mut Transform, F>) {
        let hips = self.node("Hips");
        let mut posed: Vec<(Vec3, Quat)> = Vec::with_capacity(self.nodes.len());
        for (index, node) in self.nodes.iter().enumerate() {
            let (parent_at, parent_turn) = node.parent.map_or((Vec3::ZERO, Quat::IDENTITY), |parent| posed[parent]);
            let held = pose.held.filter(|_| self.rifle == Some(index));
            let turn = held
                .map(|(_, turn)| turn)
                .or_else(|| pose.turns.iter().find(|(bone, _)| *bone == index).map(|&(_, turn)| turn));
            let at = held.map(|(at, _)| at).or_else(|| (index == hips).then_some(pose.hips));
            let local_turn = turn.map_or(node.local.rotation, |turn| parent_turn.inverse() * turn);
            let local_at = at.map_or(node.local.translation, |at| parent_turn.inverse() * (at - parent_at));
            posed.push((parent_at + parent_turn * local_at, parent_turn * local_turn));
            if self.posed[index]
                && let Ok(mut transform) = transforms.get_mut(node.entity)
            {
                transform.rotation = local_turn;
                transform.translation = local_at;
            }
        }
    }
}

/// The rifle at the shoulder.
struct Shouldered {
    node: usize,
    at: Vec3,
    turn: Quat,
    /// Where the right hand holds it, and the left.
    grip: Vec3,
    fore_grip: Vec3,
}

fn leg_bones(side: &str) -> [&'static str; 3] {
    if side == "L" { ["UpperLeg_L", "LowerLeg_L", "Ankle_L"] } else { ["UpperLeg_R", "LowerLeg_R", "Ankle_R"] }
}

fn arm_bones(side: &str) -> [&'static str; 3] {
    if side == "L" { ["Shoulder_L", "Elbow_L", "Hand_L"] } else { ["Shoulder_R", "Elbow_R", "Hand_R"] }
}

/// The rotation that takes the rifle from how it hangs on the back at rest to pointing along `sight` with `top`
/// up for it.
fn rifle_turn(sight: Vec3, top: Vec3) -> Quat {
    let slung = Mat3::from_cols(RIFLE_MUZZLE, RIFLE_TOP, RIFLE_MUZZLE.cross(RIFLE_TOP));
    let aimed = Mat3::from_cols(sight, top, sight.cross(top));
    Quat::from_mat3(&(aimed * slung.transpose()))
}

/// The rotation that tips what stands up toward a level direction by an angle.
fn tip(toward: Vec3, radians: f32) -> Quat {
    Quat::from_axis_angle(UP.cross(toward).try_normalize().unwrap_or(LEFT), radians)
}

/// Where a foot is in its step.
struct Step {
    /// From 0.5 (a half stride ahead) to -0.5 (a half behind).
    along: f32,
    /// 0 on the ground to 1 at the top of its swing.
    height: f32,
    /// How far its toe points down, 0 to 1.
    toe: f32,
}

/// A foot's place at a phase of the stride: planted for `duty` of it, carried back under the body at an even
/// pace; then swung forward, lifted, rising early as a heel kicks up behind.
fn foot(phase: f32, duty: f32) -> Step {
    if phase < duty {
        return Step { along: 0.5 - phase / duty, height: 0.0, toe: 0.0 };
    }
    let swing = (phase - duty) / (1.0 - duty);
    let eased = swing * swing * (3.0 - 2.0 * swing);
    Step { along: eased - 0.5, height: (PI * swing.powf(0.75)).sin(), toe: (PI * swing.powf(0.6)).sin() }
}

/// A leg of two bones from a hip to an ankle: where the knee is, bent toward `bend`, and where the ankle ends up
/// (short of where it was asked if that is out of the leg's reach).
fn knee(hip: Vec3, ankle: Vec3, thigh: f32, shin: f32, bend: Vec3) -> (Vec3, Vec3) {
    let reach = ankle - hip;
    let length = reach.length().clamp((thigh - shin).abs() + 1e-3, (thigh + shin) * 0.999);
    let toward = reach.normalize();
    let along = (thigh * thigh + length * length - shin * shin) / (2.0 * thigh * length);
    let out = (bend - toward * bend.dot(toward)).try_normalize().unwrap_or(FORWARD);
    (hip + (toward * along + out * (1.0 - along * along).max(0.0).sqrt()) * thigh, hip + toward * length)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_planted_foot_stays_where_it_was_put() {
        for gait in [Gait::WALK, Gait::RUN, Gait::SPRINT, Gait::CROUCH] {
            let stride = gait.speed * gait.duty * gait.period;
            // Over the ground, a planted foot is where the body has got to plus where the foot is under it.
            let over_ground = |phase: f32| gait.speed * phase * gait.period + stride * foot(phase, gait.duty).along;
            let planted = over_ground(0.0);
            for step in 1..20 {
                let phase = gait.duty * step as f32 / 20.0;
                assert!((over_ground(phase) - planted).abs() < 1e-4, "{gait:?} slides at {phase}");
            }
        }
    }

    #[test]
    fn a_step_ends_where_the_next_begins() {
        let (end, start) = (foot(0.9999, 0.6), foot(0.0, 0.6));
        assert!((end.along - start.along).abs() < 1e-2 && end.height < 1e-2);
        assert!((foot(0.8, 0.6).height - 1.0).abs() < 0.2, "a foot is lifted in the middle of its swing");
    }

    #[test]
    fn a_leg_keeps_its_bones_lengths_and_bends_forward() {
        let (hip, ankle) = (Vec3::new(0.1, 0.8, 0.0), Vec3::new(0.1, 0.08, 0.3));
        let (knee, reached) = knee(hip, ankle, 0.4, 0.4, FORWARD);
        assert!((knee.distance(hip) - 0.4).abs() < 1e-4 && (knee.distance(reached) - 0.4).abs() < 1e-4);
        assert!(reached.distance(ankle) < 1e-4);
        assert!(knee.z > hip.z.min(ankle.z), "the knee is in front: {knee}");
        // Out of reach, the leg is straight toward where it was asked.
        let (_, short) = super::knee(hip, hip - UP * 2.0, 0.4, 0.4, FORWARD);
        assert!((short.distance(hip) - 0.8).abs() < 2e-3);
    }

    #[test]
    fn a_shouldered_rifle_points_along_the_sight_with_its_top_up() {
        let down = Quat::from_rotation_x(0.3);
        for (sight, top) in [(FORWARD, UP), (down * FORWARD, down * UP)] {
            let turn = rifle_turn(sight, top);
            assert!((turn * RIFLE_MUZZLE - sight).length() < 1e-4 && (turn * RIFLE_TOP - top).length() < 1e-4);
        }
        // Looking down by an angle points the sight below the level.
        assert!((down * FORWARD).y < 0.0);
    }

    #[test]
    fn a_gait_eases_into_another() {
        let half = Gait::WALK.toward(Gait::CRAWL, 0.5);
        assert!((half.down - 0.5).abs() < 1e-6 && (half.speed - 1.35).abs() < 1e-6);
        assert_eq!(Gait::RUN.toward(Gait::SPRINT, 1.0), Gait::SPRINT);
    }
}
