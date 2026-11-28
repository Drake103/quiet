//! Grass (`docs/specs/look.md#grass`): tufts of thin blades generated here, dark at the root and straw at the
//! tip, planted from a seed where the ground is grassy, and leaning with the wind near the eye.
//!
//! shortcut: every tuft is an entity and the wind turns transforms on the CPU within `SWAY_WITHIN`; grass built
//! and blown on the GPU, with a far field, is roadmap P4.3.

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use quiet_world::{self as ground, Random};

/// Tufts planted, within `REACH` metres of the origin; beyond it the ground's colour carries the grass.
const TUFTS: u32 = 34_000;
const REACH: f32 = 150.0;
/// Tufts nearer the eye than this lean with the wind, less the farther they are.
const SWAY_WITHIN: f32 = 42.0;
/// The shapes of tuft: blades, the least and most a blade's height (m), the tuft's radius (m), how far a blade
/// leans out as a share of its height.
const KINDS: [(u32, f32, f32, f32, f32); 4] = [
    (22, 0.16, 0.34, 0.20, 0.35),
    (20, 0.30, 0.55, 0.24, 0.45),
    (12, 0.55, 0.95, 0.18, 0.3),
    (26, 0.10, 0.22, 0.38, 0.7),
];
/// A blade's width at its root, metres.
const BLADE: f32 = 0.028;

/// A tuft: how it is turned about the upright, radians, under whatever the wind adds.
#[derive(Component)]
struct Tuft {
    turn: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, plant).add_systems(Update, sway);
}

fn plant(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut random = Random(0x6A_55);
    let material = materials.add(StandardMaterial {
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: 0.9,
        reflectance: 0.15,
        ..default()
    });
    let kinds = KINDS.map(|kind| meshes.add(tuft(&mut random, kind)));
    let mut planted = 0;
    for _ in 0..TUFTS {
        // Thicker near the outpost, where the eye is, than at the reach.
        let at = Vec2::from_angle(random.unit() * std::f32::consts::TAU) * REACH * random.unit().powf(0.75);
        // More where the ground is grassy, none on the road, little on the yard's packed earth.
        let wanted = 0.12 + 0.88 * ground::grassy(at.x, at.y);
        let trodden = ground::road(at.x, at.y) > 0.0 || (at.length() < 30.0 && at.y < 0.0 && random.unit() < 0.85);
        if trodden || random.unit() > wanted {
            continue;
        }
        let turn = random.unit() * std::f32::consts::TAU;
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a draw of 0..1 times four")]
        let kind = ((random.unit() * 4.0) as usize).min(3);
        let size = 0.75 + 0.6 * random.unit();
        commands.spawn((
            Mesh3d(kinds[kind].clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(at.x, ground::height(at.x, at.y), at.y)
                .with_rotation(Quat::from_rotation_y(turn))
                .with_scale(Vec3::splat(size)),
            NotShadowCaster,
            Tuft { turn },
        ));
        planted += 1;
    }
    info!("planted {planted} tufts of grass");
}

/// One tuft's mesh: blades standing in a disc, each a tapering strip bent outward, coloured from root to tip.
fn tuft(random: &mut Random, (blades, shortest, tallest, radius, lean): (u32, f32, f32, f32, f32)) -> Mesh {
    let (mut positions, mut normals, mut colours, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let root = Vec3::new(0.11, 0.10, 0.045);
    for _ in 0..blades {
        let from = Vec2::from_angle(random.unit() * std::f32::consts::TAU) * radius * random.unit().sqrt();
        let facing = random.unit() * std::f32::consts::TAU;
        let (across, out) = (Vec3::new(facing.cos(), 0.0, facing.sin()), Vec3::new(-facing.sin(), 0.0, facing.cos()));
        let tall = shortest + (tallest - shortest) * random.unit();
        // Straw, some blades greener, some bleached.
        let tip = Vec3::new(0.58, 0.48, 0.22).lerp(Vec3::new(0.42, 0.44, 0.18), random.unit() * 0.7)
            * (0.8 + 0.45 * random.unit());
        // Lit as the ground is, a little toward where the blade faces, so a field shades softly.
        let normal = (Vec3::Y + out * 0.35).normalize().to_array();
        let first = u32::try_from(positions.len()).unwrap_or(0);
        for (share, width) in [(0.0_f32, 1.0), (0.45, 0.7), (0.8, 0.4)] {
            let centre = Vec3::new(from.x, 0.0, from.y) + Vec3::Y * tall * share + out * tall * lean * share * share;
            for side in [-0.5, 0.5] {
                positions.push((centre + across * BLADE * width * side).to_array());
                normals.push(normal);
                colours.push(root.lerp(tip, share.powf(0.7)).extend(1.0).to_array());
            }
        }
        positions.push((Vec3::new(from.x, tall, from.y) + out * tall * lean).to_array());
        normals.push(normal);
        colours.push(tip.extend(1.0).to_array());
        let strip = [0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5, 4, 5, 6];
        indices.extend(strip.map(|corner| first + corner));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(indices))
}

/// The wind: gusts cross the ground as waves, and each tuft near the eye leans with them.
fn sway(time: Res<Time>, cameras: Query<&GlobalTransform, With<Camera3d>>, mut tufts: Query<(&Tuft, &mut Transform)>) {
    let Some(eye) = cameras.iter().next().map(GlobalTransform::translation) else { return };
    let now = time.elapsed_secs();
    for (tuft, mut transform) in &mut tufts {
        let at = transform.translation;
        let away = at.distance(eye);
        if away > SWAY_WITHIN {
            continue;
        }
        let lean = lean(now, at.x, at.z) * (1.0 - away / SWAY_WITHIN);
        transform.rotation = Quat::from_rotation_z(lean) * Quat::from_rotation_y(tuft.turn);
    }
}

/// How far the wind leans grass at a place and time, radians: a steady lean, a slow gust and a quick flutter.
fn lean(seconds: f32, x: f32, z: f32) -> f32 {
    0.05 + 0.07 * (seconds * 1.3 + x * 0.21 + z * 0.17).sin() + 0.025 * (seconds * 3.7 + x * 0.9 - z * 0.6).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tuft_has_its_blades_and_nothing_below_the_ground() {
        let mesh = tuft(&mut Random(1), KINDS[1]);
        assert_eq!(mesh.count_vertices(), 20 * 7);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("a tuft without positions");
        };
        assert!(positions.iter().all(|p| p[1] >= 0.0 && p[1] <= 0.55));
    }

    #[test]
    fn the_wind_leans_grass_one_way_and_never_flat() {
        for step in 0..200 {
            let lean = lean(step as f32 * 0.1, step as f32 * 1.7, -(step as f32) * 0.4);
            assert!((-0.05..0.15).contains(&lean), "{lean}");
        }
    }
}
