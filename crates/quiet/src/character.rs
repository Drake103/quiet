//! The reference character (`docs/specs/characters.md`): the soldier `tools/blender/character.py` makes from the
//! user's Synty pack. Driven by the keys or `--move`, its body is posed every frame by `motion` (ADR 0011); in
//! `--lineup` each of its captured clips plays on a soldier of its own, for comparing by eye.
//!
//! shortcut: the soldier moves in the client alone, over the ground's height with no collision; P1.2's walker
//! replaces it.

use std::f32::consts::PI;
use std::path::Path;

use bevy::gltf::Gltf;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions};
use bevy::world_serialization::{WorldAsset, WorldAssetRoot, WorldInstanceReady};
use clap::ValueEnum;
use serde::Deserialize;

use crate::motion::{Gait, Moving, Rig};

/// The glTF, and beside it the table of its clips, under the asset folder.
const MODEL: &str = "characters/soldier.glb";
const CLIPS: &str = "characters/soldier.ron";

/// Below this ground speed (m/s) the soldier stands and its stride holds.
const STILL: f32 = 0.05;
/// Radians a pixel of mouse movement turns the view by while the right button is held.
const LOOK_PER_PIXEL: f32 = 0.003;
/// How fast the body's speed, its gait and the camera follow what is asked of them, a second.
const EASE: f32 = 9.0;
/// The view's tilt at rest, radians: a little down on the soldier, as the reference recording's camera is.
const TILT: f32 = -0.14;
/// The camera's field of view, degrees: at rest, widened in a sprint, narrowed along the sights.
const FOV: (f32, f32, f32) = (52.0, 60.0, 38.0);

/// A captured clip, by its name in the glTF. The table also holds what the converter measured of it (its kind,
/// length and ground velocity), which nothing reads now that the driven soldier is posed, not played.
#[derive(Deserialize, Clone, Debug)]
pub struct Clip {
    pub name: String,
}

/// How a soldier holds itself.
#[derive(ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stance {
    #[default]
    Stand,
    Crouch,
    Prone,
}

/// How fast a soldier goes.
#[derive(ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pace {
    Walk,
    #[default]
    Run,
    Sprint,
}

/// The gait of a stance at a pace.
fn gait(stance: Stance, pace: Pace) -> Gait {
    match (stance, pace) {
        (Stance::Stand, Pace::Walk) => Gait::WALK,
        (Stance::Stand, Pace::Run) => Gait::RUN,
        (Stance::Stand, Pace::Sprint) => Gait::SPRINT,
        (Stance::Crouch, Pace::Walk) => Gait::SNEAK,
        (Stance::Crouch, _) => Gait::CROUCH,
        (Stance::Prone, _) => Gait::CRAWL,
    }
}

#[derive(Deserialize)]
struct ClipsFile {
    clips: Vec<Clip>,
}

/// What the window shows.
#[derive(Resource, Clone, Copy, Debug)]
pub enum Show {
    /// One soldier, driven by the keys, or for unattended runs by a fixed (right, forward) input in -1..1 in a
    /// fixed stance at a fixed pace, aiming or not, seen from `orbit` radians round it from behind.
    Drive { input: Option<Vec2>, stance: Stance, pace: Pace, aim: bool, orbit: f32 },
    /// Every captured clip on a soldier of its own.
    Lineup,
}

/// The character while its glTF loads.
#[derive(Resource)]
pub struct Loading {
    gltf: Handle<Gltf>,
    clips: Vec<Clip>,
}

/// The character, loaded.
#[derive(Resource)]
struct Character {
    scene: Handle<WorldAsset>,
    graph: Handle<AnimationGraph>,
    nodes: Vec<AnimationNodeIndex>,
}

/// A soldier: how it holds itself and moves.
#[derive(Component)]
struct Soldier {
    stance: Stance,
    pace: Pace,
    /// Its velocity over the ground (the world's x and z, m/s), and that velocity's rate of change.
    velocity: Vec2,
    push: Vec2,
    /// The way its body faces, radians about the upright: 0 faces -Z. It turns to face the way it goes.
    heading: f32,
    /// The gait its body is in, eased toward its stance's and pace's.
    gait: Gait,
    /// 0..1 through its stride.
    phase: f32,
    /// 0 with the rifle on its back, 1 aiming it.
    aim: f32,
    /// In the lineup, the one clip it plays.
    clip: Option<usize>,
}

impl Soldier {
    fn new(stance: Stance, pace: Pace, clip: Option<usize>) -> Self {
        // It begins standing, and eases into whatever stance it was asked for.
        let (velocity, push) = (Vec2::ZERO, Vec2::ZERO);
        Soldier { stance, pace, velocity, push, heading: 0.0, gait: Gait::WALK, phase: 0.0, aim: 0.0, clip }
    }
}

/// The dot at the middle of the screen while aiming.
#[derive(Component)]
struct Crosshair;

/// The view's turn and tilt, radians, and the height it looks past the soldier at.
#[derive(Resource)]
struct View {
    yaw: f32,
    pitch: f32,
}

/// The character's systems, its clips' table already read ([`read_clips`]).
pub fn plugin(app: &mut App, clips: Vec<Clip>, show: Show) {
    app.insert_resource(show)
        .insert_resource(View { yaw: 0.0, pitch: TILT })
        .add_systems(Startup, move |mut commands: Commands, server: Res<AssetServer>| {
            commands.insert_resource(Loading { gltf: server.load(MODEL), clips: clips.clone() });
        })
        .add_systems(Update, ready.run_if(resource_exists::<Loading>))
        .add_systems(Update, (look, steer, pose, follow).chain().run_if(resource_exists::<Character>));
}

/// The clips' table under the asset folder: ours and tiny, read before the app runs so a missing or bad one
/// stops it at once.
pub fn read_clips(assets: &Path) -> Result<Vec<Clip>, String> {
    let path = assets.join(CLIPS);
    let fail =
        |error: &dyn std::fmt::Display| format!("{}: {error} (made by tools/blender/character.py)", path.display());
    let text = std::fs::read_to_string(&path).map_err(|e| fail(&e))?;
    let file: ClipsFile = ron::from_str(&text).map_err(|e| fail(&e))?;
    Ok(file.clips)
}

/// Once the glTF is in: the clips' graph, then the soldiers and the camera.
fn ready(
    mut commands: Commands,
    loading: Res<Loading>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    show: Res<Show>,
) -> Result {
    let Some(gltf) = gltfs.get(&loading.gltf) else { return Ok(()) };
    let mut handles = Vec::with_capacity(loading.clips.len());
    for clip in &loading.clips {
        let handle = gltf.named_animations.get(clip.name.as_str());
        handles.push(handle.ok_or_else(|| format!("{MODEL} has no animation `{}`", clip.name))?.clone());
    }
    let scene = gltf.default_scene.clone().or_else(|| gltf.scenes.first().cloned()).ok_or("no scene")?;
    let (graph, nodes) = AnimationGraph::from_clips(handles);
    let character = Character { scene, graph: graphs.add(graph), nodes };
    match *show {
        Show::Drive { stance, pace, .. } => {
            // South of the outpost, looking north at it.
            let at = Transform::from_xyz(0.0, 0.0, 14.0);
            spawn_soldier(&mut commands, &character, at, Soldier::new(stance, pace, None));
            commands.spawn(crate::look::camera());
            // A dot where the rifle points, shown while aiming.
            commands.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    top: Val::Percent(50.0),
                    width: Val::Px(4.0),
                    height: Val::Px(4.0),
                    margin: UiRect::all(Val::Px(-2.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.85)),
                Visibility::Hidden,
                Crosshair,
            ));
        }
        Show::Lineup => {
            // Rows facing the camera on the open ground south of the outpost, in the table's order.
            for (index, clip) in loading.clips.iter().enumerate() {
                let (row, column) = (index / PER_ROW, index % PER_ROW);
                let x = (column as f32 - (PER_ROW as f32 - 1.0) / 2.0) * 1.5;
                let at = Transform::from_xyz(x, 0.0, 30.0 - 2.4 * row as f32).with_rotation(Quat::from_rotation_y(PI));
                spawn_soldier(&mut commands, &character, at, Soldier::new(Stance::Stand, Pace::Run, Some(index)));
                info!("lineup: row {} place {}: {}", row + 1, column + 1, clip.name);
            }
            commands.spawn((
                crate::look::camera(),
                Transform::from_xyz(0.0, 4.5, 38.0).looking_at(Vec3::new(0.0, 0.8, 28.0), Vec3::Y),
            ));
        }
    }
    commands.insert_resource(character);
    commands.remove_resource::<Loading>();
    Ok(())
}

/// Soldiers a row of the lineup.
const PER_ROW: usize = 6;

fn spawn_soldier(commands: &mut Commands, character: &Character, at: Transform, soldier: Soldier) {
    let clip = soldier.clip;
    let soldier = commands.spawn((at, Visibility::default(), soldier)).id();
    // The glTF faces +Z; a soldier's forward is -Z.
    let model = (
        WorldAssetRoot(character.scene.clone()),
        Transform::from_rotation(Quat::from_rotation_y(PI)),
        ChildOf(soldier),
    );
    match clip {
        Some(clip) => commands.spawn(model).observe(
            // In the lineup, once the model is spawned, its one clip is set playing.
            move |ready: On<WorldInstanceReady>,
                  mut commands: Commands,
                  character: Res<Character>,
                  children: Query<&Children>,
                  mut players: Query<&mut AnimationPlayer>| {
                for entity in children.iter_descendants(ready.entity) {
                    if let Ok(mut player) = players.get_mut(entity) {
                        player.play(character.nodes[clip]).repeat();
                        commands.entity(entity).insert(AnimationGraphHandle(character.graph.clone()));
                    }
                }
            },
        ),
        None => commands.spawn(model).observe(
            // Driven, once the model is spawned, its skeleton is read for posing.
            move |ready: On<WorldInstanceReady>,
                  mut commands: Commands,
                  children: Query<&Children>,
                  nodes: Query<(&Name, &Transform, &ChildOf)>|
                  -> Result {
                commands.entity(soldier).insert(Rig::new(ready.entity, &children, &nodes)?);
                Ok(())
            },
        ),
    };
}

/// The mouse turns the view while the window holds the cursor: a click takes it, Escape lets it go.
fn look(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut cursors: Query<&mut CursorOptions>,
    mut view: ResMut<View>,
) {
    for mut cursor in &mut cursors {
        if keys.just_pressed(KeyCode::Escape) {
            (cursor.grab_mode, cursor.visible) = (CursorGrabMode::None, true);
        } else if buttons.any_just_pressed([MouseButton::Left, MouseButton::Right]) {
            (cursor.grab_mode, cursor.visible) = (CursorGrabMode::Locked, false);
        }
        if cursor.grab_mode == CursorGrabMode::Locked {
            view.yaw -= motion.delta.x * LOOK_PER_PIXEL;
            view.pitch = (view.pitch - motion.delta.y * LOOK_PER_PIXEL).clamp(-1.2, 0.6);
        }
    }
}

/// The driven soldier, by the keys or `--move`: WASD moves it the way the view looks, C crouches and Z lies down
/// (each again stands), Shift sprints and Alt walks while held. Its body turns to face the way it goes. With the
/// right mouse button held it aims: the body faces where the view looks and steps any way without turning. Its
/// speed, its facing and its gait ease toward what is asked.
fn steer(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    show: Res<Show>,
    view: Res<View>,
    mut soldiers: Query<(&mut Transform, &mut Soldier)>,
) {
    let Show::Drive { input: fixed, aim: fixed_aim, .. } = *show else { return };
    let input = fixed.unwrap_or_else(|| {
        let axis = |plus, minus| f32::from(u8::from(keys.pressed(plus))) - f32::from(u8::from(keys.pressed(minus)));
        Vec2::new(axis(KeyCode::KeyD, KeyCode::KeyA), axis(KeyCode::KeyW, KeyCode::KeyS))
    });
    // The keys' forward is the view's: -Z turned by the view's yaw.
    let asked_way = Quat::from_rotation_y(view.yaw) * Vec3::new(input.x, 0.0, -input.y).clamp_length_max(1.0);
    let (seconds, share) = (time.delta_secs(), eased(time.delta_secs()));
    for (mut transform, mut soldier) in &mut soldiers {
        if fixed.is_none() {
            for (key, stance) in [(KeyCode::KeyC, Stance::Crouch), (KeyCode::KeyZ, Stance::Prone)] {
                if keys.just_pressed(key) {
                    soldier.stance = if soldier.stance == stance { Stance::Stand } else { stance };
                }
            }
            soldier.pace = if keys.pressed(KeyCode::ShiftLeft) {
                Pace::Sprint
            } else if keys.pressed(KeyCode::AltLeft) {
                Pace::Walk
            } else {
                Pace::Run
            };
        }
        // A body lying down does not aim.
        let aiming = soldier.stance != Stance::Prone
            && if fixed.is_some() { fixed_aim } else { buttons.pressed(MouseButton::Right) };
        soldier.aim += (f32::from(u8::from(aiming)) - soldier.aim) * share;
        let asked = match (aiming, soldier.stance) {
            (true, Stance::Crouch) => Gait::AIM_LOW,
            (true, _) => Gait::AIM,
            (false, stance) => gait(stance, soldier.pace),
        };
        soldier.gait = soldier.gait.toward(asked, share);
        let wanted = Vec2::new(asked_way.x, asked_way.z) * asked.speed;
        let before = soldier.velocity;
        soldier.velocity = before + (wanted - before) * share;
        if seconds > 0.0 {
            let push = (soldier.velocity - before) / seconds;
            soldier.push = soldier.push + (push - soldier.push) * share;
        }
        // Aiming, the body faces where the view looks; otherwise the way it is asked to go.
        if aiming {
            soldier.heading = turned(soldier.heading, view.yaw, (share * 2.0).min(1.0));
        } else if wanted.length() > STILL {
            soldier.heading = turned(soldier.heading, facing(wanted), share);
        }
        if soldier.velocity.length() > STILL {
            soldier.phase = (soldier.phase + seconds / soldier.gait.period).fract();
        }
        transform.translation += Vec3::new(soldier.velocity.x, 0.0, soldier.velocity.y) * seconds;
        transform.translation.y = crate::ground::height(transform.translation.x, transform.translation.z);
        transform.rotation = Quat::from_rotation_y(soldier.heading);
    }
}

/// The heading that faces along a ground velocity.
fn facing(velocity: Vec2) -> f32 {
    (-velocity.x).atan2(-velocity.y)
}

/// A heading a share of the way to another, the short way round.
fn turned(heading: f32, to: f32, share: f32) -> f32 {
    heading + ((to - heading + PI).rem_euclid(2.0 * PI) - PI) * share
}

/// A ground vector of the world's in the space of a body facing `heading`: x to its left, y ahead.
fn own(heading: f32, world: Vec2) -> Vec2 {
    let (sin, cos) = heading.sin_cos();
    Vec2::new(world.dot(Vec2::new(-cos, sin)), world.dot(Vec2::new(-sin, -cos)))
}

/// The driven soldier's body, posed for how it moves this frame.
fn pose(
    time: Res<Time>,
    view: Res<View>,
    soldiers: Query<(&Transform, &Soldier, &Rig)>,
    mut bones: Query<&mut Transform, Without<Soldier>>,
) {
    for (at, soldier, rig) in &soldiers {
        let moving = Moving {
            gait: soldier.gait,
            phase: soldier.phase,
            velocity: own(soldier.heading, soldier.velocity),
            push: own(soldier.heading, soldier.push),
            // Along the sights the head and the rifle look exactly where the view does; otherwise the head
            // follows it part of the way.
            look: (TILT - view.pitch) * 0.6 * (1.0 - soldier.aim) - view.pitch * soldier.aim,
            aim: soldier.aim,
            seconds: time.elapsed_secs(),
        };
        // The model is turned half round under the soldier; a foot asks how the ground under it lies.
        let ground = |point: Vec3| {
            let world = at.translation + at.rotation * (Quat::from_rotation_y(PI) * point);
            (crate::ground::height(world.x, world.z) - at.translation.y).clamp(-0.5, 0.5)
        };
        rig.apply(&rig.pose(&moving, &ground), &mut bones);
    }
}

/// What of a camera follows the soldier: where it is and how wide it sees.
type Lens = (&'static mut Transform, &'static mut Projection);

/// The camera over the driven soldier's right shoulder, as low as the soldier is, wider in a sprint; aiming, close
/// behind the shoulder and narrow, with the dot where the rifle points.
fn follow(
    time: Res<Time>,
    view: Res<View>,
    show: Res<Show>,
    soldiers: Query<(&Transform, &Soldier)>,
    mut cameras: Query<Lens, (With<Camera3d>, Without<Soldier>)>,
    mut crosshairs: Query<&mut Visibility, With<Crosshair>>,
) {
    let (Show::Drive { orbit, .. }, Some((at, soldier))) = (*show, soldiers.iter().next()) else { return };
    let gait = soldier.gait;
    // The eye is past the shoulder: lower as the hips are, on the ground with a body lying down.
    let mut shoulder = (0.25 + 1.2 * gait.hips_still).lerp(0.45, gait.down);
    let mut behind = Vec3::new(0.55, 0.55, 4.0).lerp(Vec3::new(0.4, 0.3, 2.2), gait.down);
    behind = behind.lerp(Vec3::new(0.5, 0.25, 1.9), soldier.aim);
    if orbit != 0.0 {
        // Seen from round the side, the whole body is in the middle of the frame.
        (shoulder, behind) = (0.9_f32.lerp(0.4, gait.down), Vec3::new(0.0, 0.35, 3.6));
    }
    let pivot = at.translation + Vec3::Y * shoulder;
    let look = Quat::from_rotation_y(view.yaw + orbit) * Quat::from_rotation_x(view.pitch);
    let sprinting =
        ((soldier.velocity.length() - Gait::RUN.speed) / (Gait::SPRINT.speed - Gait::RUN.speed)).clamp(0.0, 1.0);
    for (mut camera, mut projection) in &mut cameras {
        camera.translation = pivot + look * behind;
        // Never under the ground it stands over.
        let ground = crate::ground::height(camera.translation.x, camera.translation.z);
        camera.translation.y = camera.translation.y.max(ground + 0.25);
        camera.look_at(pivot + look * Vec3::new(behind.x * soldier.aim, 0.0, -10.0), Vec3::Y);
        if let Projection::Perspective(lens) = &mut *projection {
            let wanted = FOV.0.lerp(FOV.1, sprinting).lerp(FOV.2, soldier.aim).to_radians();
            lens.fov += (wanted - lens.fov) * eased(time.delta_secs());
        }
    }
    for mut crosshair in &mut crosshairs {
        *crosshair = if soldier.aim > 0.5 && orbit == 0.0 { Visibility::Visible } else { Visibility::Hidden };
    }
}

/// The share of a gap closed in `seconds` at the rate `EASE`.
fn eased(seconds: f32) -> f32 {
    1.0 - (-EASE * seconds).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_converted_soldiers_table_reads() {
        let clips = read_clips(Path::new(crate::ASSETS)).expect("assets/characters/soldier.ron");
        assert!(clips.iter().any(|c| c.name == "idle") && clips.len() >= 12);
    }

    #[test]
    fn a_body_faces_the_way_it_goes_and_turns_the_short_way() {
        // North is -Z: facing it is heading 0, and a velocity north is straight ahead of such a body.
        assert!(facing(Vec2::new(0.0, -3.0)).abs() < 1e-6);
        assert!((own(0.0, Vec2::new(0.0, -3.0)) - Vec2::new(0.0, 3.0)).length() < 1e-6);
        // East is the right of a body facing north, and ahead of one that has turned to face it.
        let east = Vec2::new(2.0, 0.0);
        assert!((own(0.0, east) - Vec2::new(-2.0, 0.0)).length() < 1e-6);
        assert!((own(facing(east), east) - Vec2::new(0.0, 2.0)).length() < 1e-5);
        // From just short of a half turn one way to just short of it the other is a small turn through the back.
        assert!(turned(3.0, -3.0, 0.5).abs() > 3.0);
    }

    #[test]
    fn every_stance_and_pace_has_a_gait_that_goes() {
        for stance in [Stance::Stand, Stance::Crouch, Stance::Prone] {
            for pace in [Pace::Walk, Pace::Run, Pace::Sprint] {
                let gait = gait(stance, pace);
                assert!(gait.speed > 0.5 && gait.period > 0.2 && gait.duty > 0.2 && gait.duty < 0.9, "{gait:?}");
            }
        }
        assert!(gait(Stance::Stand, Pace::Sprint).speed > gait(Stance::Stand, Pace::Run).speed);
        assert!(gait(Stance::Crouch, Pace::Walk).speed < gait(Stance::Crouch, Pace::Run).speed);
    }
}
