//! The ground (`docs/specs/look.md#the-ground`): a dry valley generated from a height function, flat where the
//! outpost stands and ringed by hills, a dirt road up to it, a surface of generated grain and stones, and the
//! Synty props placed on it (`tools/blender/props.py`). The height function itself, the road and the noise are
//! `quiet-world`'s, which the server walks on too.
//!
//! shortcut: one mesh and no collision; the region's tiles, levels of detail and files are roadmap Phase 4.

use bevy::asset::RenderAssetUsages;
use bevy::gltf::{Gltf, GltfMaterial, GltfMesh};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use quiet_world::{
    CELL, ROAD_LENGTH, Random, grassy, height, lattice, lattice_value, noise, road, road_centre, smooth,
};

/// The ground's side, metres, centred on the origin; its grid's step is the valley's (`CELL`).
const SIZE: f32 = 1400.0;
/// The props' library, under the asset folder.
const PROPS: &str = "props/outpost.glb";
/// The surface's grain repeats every `GRAIN` metres, drawn from a texture `GRAIN_PIXELS` a side.
const GRAIN: f32 = 3.0;
const GRAIN_PIXELS: usize = 512;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, (terrain, load_props)).add_systems(Update, place_props.run_if(resource_exists::<Loading>));
}

/// The ground's surface normal at a place, from its height either side.
fn normal(x: f32, z: f32) -> Vec3 {
    let (dx, dz) = (height(x + 0.5, z) - height(x - 0.5, z), height(x, z + 0.5) - height(x, z - 0.5));
    Vec3::new(-dx, 1.0, -dz).normalize()
}

/// The ground's colour at a place: sand on the level, dry grass in patches, bare rock where it is steep.
fn colour(x: f32, z: f32, normal: Vec3) -> Vec3 {
    let sand = Vec3::new(0.50, 0.40, 0.28);
    let grass = Vec3::new(0.40, 0.35, 0.18);
    let rock = Vec3::new(0.36, 0.33, 0.30);
    let steep = smooth(0.72, 0.9, 1.0 - normal.y + 0.62);
    let shade = 0.9 + 0.2 * noise(x * 0.9, z * 0.9, i32::MAX);
    sand.lerp(grass, grassy(x, z)).lerp(rock, steep) * shade
}

/// The road's colour a distance from its centre: packed earth, paler than the sand, darker in its two ruts.
fn road_colour(off_centre: f32, z: f32) -> Vec3 {
    let rut = 1.0 - smooth(0.2, 0.5, (off_centre.abs() - 0.85).abs());
    let wear = 0.9 + 0.2 * noise(off_centre * 1.3 + 31.0, z * 0.45, i32::MAX);
    Vec3::new(0.50, 0.43, 0.33) * (1.0 - 0.22 * rut) * wear
}

/// A vertex of the ground's surface: where, lit how, textured where, coloured what.
struct Surface {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    tangents: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
    colours: Vec<[f32; 4]>,
}

impl Surface {
    fn new() -> Self {
        Surface { positions: vec![], normals: vec![], tangents: vec![], uvs: vec![], colours: vec![] }
    }

    /// A vertex on the ground at a place, lifted a little, in a colour.
    fn push(&mut self, x: f32, z: f32, lift: f32, colour: Vec3) {
        let n = normal(x, z);
        // The grain's u runs east: the tangent is east, laid into the surface.
        let east = (Vec3::X - n * n.x).normalize();
        self.positions.push([x, height(x, z) + lift, z]);
        self.normals.push(n.to_array());
        self.tangents.push([east.x, east.y, east.z, -1.0]);
        self.uvs.push([x / GRAIN, z / GRAIN]);
        self.colours.push(colour.extend(1.0).to_array());
    }

    /// A mesh of the vertices as a grid `columns` wide, row after row.
    fn mesh(self, columns: u32) -> Mesh {
        let rows = u32::try_from(self.positions.len()).unwrap_or(0) / columns;
        let mut indices = Vec::new();
        for row in 0..rows - 1 {
            for column in 0..columns - 1 {
                let at = row * columns + column;
                indices.extend([at, at + columns, at + 1, at + 1, at + columns, at + columns + 1]);
            }
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tangents)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colours)
            .with_inserted_indices(Indices::U32(indices))
    }
}

/// The ground and the road on it, both drawn with the surface's grain.
fn terrain(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (albedo, normals) = grain();
    let material = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(albedo)),
        normal_map_texture: Some(images.add(normals)),
        perceptual_roughness: 0.93,
        reflectance: 0.15,
        ..default()
    });
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a positive constant ratio")]
    let side = (SIZE / CELL) as u32;
    let mut ground = Surface::new();
    for row in 0..=side {
        for column in 0..=side {
            let (x, z) = (column as f32 * CELL - SIZE / 2.0, row as f32 * CELL - SIZE / 2.0);
            ground.push(x, z, 0.0, colour(x, z, normal(x, z)));
        }
    }
    commands.spawn((Mesh3d(meshes.add(ground.mesh(side + 1))), MeshMaterial3d(material.clone())));

    // The road is a ribbon just over the ground, finer than the ground's grid, its edges the ground's colour.
    let across = [-3.4_f32, -2.4, -1.5, -0.85, -0.3, 0.3, 0.85, 1.5, 2.4, 3.4];
    let mut ribbon = Surface::new();
    let mut z = -16.0;
    while z <= ROAD_LENGTH {
        for off_centre in across {
            let x = road_centre(z) + off_centre;
            let on_road = road(x, z);
            let tint = colour(x, z, normal(x, z)).lerp(road_colour(off_centre, z), on_road);
            ribbon.push(x, z, 0.02 * on_road + 0.004, tint);
        }
        z += 1.0;
    }
    commands.spawn((Mesh3d(meshes.add(ribbon.mesh(10))), MeshMaterial3d(material), NotShadowCaster));
}

/// The surface's grain: a colour map (fine sand, darker and paler specks) and a normal map (ripples and small
/// stones), both tiling, each with every smaller size of itself so that it does not shimmer far away.
fn grain() -> (Image, Image) {
    let n = GRAIN_PIXELS;
    let relief = |px: usize, py: usize| -> f32 {
        let (u, v) = (px as f32 / n as f32, py as f32 / n as f32);
        let ripples = noise(u * 6.0, v * 6.0, 6) * 0.5 + noise(u * 14.0, v * 14.0, 14) * 0.3;
        let grit = noise(u * 64.0, v * 64.0, 64) * 0.12;
        ripples + grit + pebble(u, v) * 0.5
    };
    let (mut colour, mut bumps) = (Vec::with_capacity(n * n * 4), Vec::with_capacity(n * n * 4));
    for py in 0..n {
        for px in 0..n {
            let here = relief(px, py);
            let (u, v) = (px as f32 / n as f32, py as f32 / n as f32);
            let speck = noise(u * 96.0 + 3.0, v * 96.0, 96);
            let stone = smooth(0.0, 0.25, pebble(u, v));
            let shade = (0.80 + 0.14 * here + 0.12 * (speck - 0.5)).lerp(0.62 + 0.3 * speck, stone);
            colour.extend([byte(shade), byte(shade * 0.985), byte(shade * 0.96), 255]);
            let slope_x = relief((px + 1) % n, py) - relief((px + n - 1) % n, py);
            let slope_y = relief(px, (py + 1) % n) - relief(px, (py + n - 1) % n);
            let bump = Vec3::new(-slope_x * 6.0, -slope_y * 6.0, 1.0).normalize() * 0.5 + 0.5;
            bumps.extend([byte(bump.x), byte(bump.y), byte(bump.z), 255]);
        }
    }
    (image(colour, TextureFormat::Rgba8UnormSrgb), image(bumps, TextureFormat::Rgba8Unorm))
}

/// Small stones lying on the surface: how high one stands at a place of the tile, 0 where there is none. Half
/// the cells of a grid hold a stone, a dome somewhere inside its cell.
fn pebble(u: f32, v: f32) -> f32 {
    const CELLS: i32 = 26;
    let (x, y) = (u * CELLS as f32, v * CELLS as f32);
    let mut tallest = 0.0_f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (lattice(x.floor()) + dx, lattice(y.floor()) + dy);
            let draw = |salt: i32| lattice_value(cx.rem_euclid(CELLS) + salt * 131, cy.rem_euclid(CELLS) + salt * 71);
            if draw(1) < 0.5 {
                continue;
            }
            let centre = Vec2::new(cx as f32 + 0.25 + 0.5 * draw(2), cy as f32 + 0.25 + 0.5 * draw(3));
            let radius = 0.1 + 0.2 * draw(4);
            let away = centre.distance(Vec2::new(x, y)) / radius;
            if away < 1.0 {
                tallest = tallest.max((1.0 - away * away).sqrt() * radius * 3.0);
            }
        }
    }
    tallest
}

/// 0..1 as a byte.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to 0..=255 first")]
fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A square tiling texture from its largest size's pixels, with each smaller size averaged from the one above.
fn image(pixels: Vec<u8>, format: TextureFormat) -> Image {
    let side = u32::try_from(GRAIN_PIXELS).unwrap_or(0);
    let size = Extent3d { width: side, height: side, depth_or_array_layers: 1 };
    let mut image = Image::new(size, TextureDimension::D2, pixels.clone(), format, RenderAssetUsages::RENDER_WORLD);
    let (mut all, mut level, mut width, mut levels) = (pixels.clone(), pixels, GRAIN_PIXELS, 1);
    while width > 1 {
        let half = width / 2;
        let mut smaller = Vec::with_capacity(half * half * 4);
        for y in 0..half {
            for x in 0..half {
                for channel in 0..4 {
                    let at = |x: usize, y: usize| u32::from(level[(y * width + x) * 4 + channel]);
                    let sum = at(x * 2, y * 2) + at(x * 2 + 1, y * 2) + at(x * 2, y * 2 + 1) + at(x * 2 + 1, y * 2 + 1);
                    smaller.push(u8::try_from(sum / 4).unwrap_or(255));
                }
            }
        }
        all.extend(&smaller);
        (level, width, levels) = (smaller, half, levels + 1);
    }
    image.data = Some(all);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// The props' library while it loads.
#[derive(Resource)]
struct Loading(Handle<Gltf>);

fn load_props(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(Loading(server.load(PROPS)));
}

/// A prop to stand on the ground: its name in the library, where, turned how (degrees), how big, and whether
/// it throws a shadow (grass does not: thousands of blades in every cascade buy nothing the eye sees).
struct Place {
    name: &'static str,
    at: Vec2,
    /// Metres above the ground: only clouds are.
    up: f32,
    turn: f32,
    size: f32,
    shadow: bool,
}

const fn place(name: &'static str, x: f32, z: f32, turn: f32) -> Place {
    Place { name, at: Vec2::new(x, z), up: 0.0, turn, size: 1.0, shadow: true }
}

/// The outpost, laid out by hand on the pad: a walled yard, a tower at two corners, tents, stores, a truck.
const OUTPOST: &[Place] = &[
    place("guard_tower", -24.0, -30.0, 30.0),
    place("guard_tower", 26.0, -8.0, 200.0),
    place("radio_tower", 14.0, -34.0, 0.0),
    place("small_building", 4.0, -30.0, 180.0),
    place("shack", -12.0, -34.0, 170.0),
    place("tent", -20.0, -14.0, 80.0),
    place("tent", 18.0, -22.0, 265.0),
    place("container", 24.0, -32.0, 12.0),
    place("truck", 9.0, -15.0, 205.0),
    place("spotlight", -6.0, -8.0, 150.0),
    place("barrier", -3.0, -6.0, 4.0),
    place("barrier", 5.5, -6.6, -8.0),
    place("sandbag_wall", -10.0, -7.0, 10.0),
    place("sandbag_wall", 13.0, -7.5, -12.0),
    place("sandbag_curved", 20.0, -4.0, 60.0),
    place("sandbag_curved", -18.0, -5.0, 200.0),
    place("sandbag_wall", -27.0, -22.0, 95.0),
    place("sandbag_wall", 30.0, -20.0, 85.0),
    place("crate", -8.0, -24.0, 20.0),
    place("crate", -7.0, -25.2, 65.0),
    place("crate_long", -9.4, -25.4, 110.0),
    place("barrel", -5.6, -23.4, 0.0),
    place("barrel", -5.0, -24.2, 40.0),
    place("barrel", 15.0, -27.0, 0.0),
    place("crate_long", 16.0, -28.0, 30.0),
    place("sandbag_wall", -7.5, 9.0, 0.0),
];

/// A kind of thing scattered round the outpost: its name, how many, the least and most distance from the
/// origin, its size's range, and whether it throws a shadow.
type Scatter = (&'static str, u32, (f32, f32), (f32, f32), bool);

/// What is scattered: round the outpost, then over the hills, where shadow maps do not reach.
const SCATTERED: &[Scatter] = &[
    ("bush", 320, (30.0, 170.0), (0.7, 1.5), true),
    ("rock", 180, (36.0, 170.0), (0.6, 2.2), true),
    ("rock_tall", 60, (60.0, 170.0), (0.8, 2.4), true),
    ("pebbles", 900, (6.0, 120.0), (0.6, 1.6), false),
    ("tree_dead", 46, (40.0, 170.0), (0.8, 1.3), true),
    ("tree", 70, (48.0, 170.0), (0.9, 1.7), true),
    ("tree", 520, (170.0, 660.0), (1.2, 2.6), false),
    ("bush", 700, (170.0, 560.0), (1.0, 2.4), false),
    ("rock_tall", 360, (170.0, 680.0), (1.5, 4.5), false),
    ("rock", 300, (170.0, 680.0), (1.5, 5.0), false),
];

/// Clouds: how many, drifting how far out and how high, metres.
const CLOUDS: u32 = 46;
const CLOUDS_OUT: (f32, f32) = (1800.0, 9000.0);
const CLOUDS_UP: (f32, f32) = (700.0, 1500.0);

/// Once the library is in: every prop of the outpost and everything scattered, each a mesh on the ground.
fn place_props(
    mut commands: Commands,
    loading: Res<Loading>,
    gltfs: Res<Assets<Gltf>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    gltf_materials: Res<Assets<GltfMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) -> Result {
    let Some(gltf) = gltfs.get(&loading.0) else { return Ok(()) };
    let mut made: HashMap<AssetId<GltfMaterial>, Handle<StandardMaterial>> = HashMap::default();
    let mut random = Random(0x51_1E_47);
    let mut places: Vec<Place> = OUTPOST.iter().map(|p| Place { ..*p }).collect();
    for &(name, count, (least, most), (smallest, biggest), shadow) in SCATTERED {
        for _ in 0..count {
            // More near than far: the square root of an even draw would spread them evenly.
            let at = Vec2::from_angle(random.unit() * std::f32::consts::TAU)
                * (least + (most - least) * random.unit().powf(0.8));
            let size = smallest + (biggest - smallest) * random.unit();
            if road(at.x, at.y) == 0.0 {
                places.push(Place { name, at, up: 0.0, turn: random.unit() * 360.0, size, shadow });
            }
        }
    }
    for cloud in 0..CLOUDS {
        let name = ["cloud_1", "cloud_2", "cloud_3"][cloud as usize % 3];
        let out = CLOUDS_OUT.0 + (CLOUDS_OUT.1 - CLOUDS_OUT.0) * random.unit();
        let at = Vec2::from_angle(random.unit() * std::f32::consts::TAU) * out;
        let up = CLOUDS_UP.0 + (CLOUDS_UP.1 - CLOUDS_UP.0) * random.unit();
        places.push(Place {
            name,
            at,
            up,
            turn: random.unit() * 360.0,
            size: 45.0 + 80.0 * random.unit(),
            shadow: false,
        });
    }
    for place in &places {
        let mesh = gltf.named_meshes.get(place.name).and_then(|handle| gltf_meshes.get(handle));
        let mesh = mesh.ok_or_else(|| format!("{PROPS} has no mesh `{}`", place.name))?;
        let ground = height(place.at.x, place.at.y);
        let transform = Transform::from_xyz(place.at.x, ground + place.up, place.at.y)
            .with_rotation(Quat::from_rotation_y(place.turn.to_radians()))
            .with_scale(Vec3::splat(place.size));
        for primitive in &mesh.primitives {
            let Some(source) = &primitive.material else { continue };
            let material = made.entry(source.id()).or_insert_with(|| {
                let (tint, texture) = match gltf_materials.get(source) {
                    Some(m) => (m.base_color, m.base_color_texture.clone()),
                    None => (Color::WHITE, None),
                };
                materials.add(StandardMaterial {
                    base_color: tint,
                    base_color_texture: texture,
                    perceptual_roughness: 0.85,
                    reflectance: 0.3,
                    ..default()
                })
            });
            let mut prop =
                commands.spawn((Mesh3d(primitive.mesh.clone()), MeshMaterial3d(material.clone()), transform));
            if !place.shadow {
                prop.insert(NotShadowCaster);
            }
        }
    }
    info!("placed {} props", places.len());
    commands.remove_resource::<Loading>();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grain_tiles_and_has_every_size() {
        let (colour, _) = grain();
        let n = GRAIN_PIXELS;
        let data = colour.data.expect("pixels");
        assert_eq!(colour.texture_descriptor.mip_level_count, 10);
        assert_eq!(data.len(), (0..10).map(|level| (n >> level) * (n >> level) * 4).sum::<usize>());
        // The last column runs into the first without a seam: neighbours across the edge differ no more than
        // neighbours inside.
        let at = |x: usize, y: usize| i32::from(data[(y * n + x) * 4]);
        let seam = (0..n).map(|y| (at(n - 1, y) - at(0, y)).abs()).max().unwrap_or(0);
        let inside = (0..n).map(|y| (at(200, y) - at(201, y)).abs()).max().unwrap_or(0);
        assert!(seam <= inside + 12, "seam {seam}, inside {inside}");
    }
}
