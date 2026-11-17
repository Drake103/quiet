//! The ground (`docs/specs/look.md#the-ground`): a dry valley generated from a height function, flat where the
//! outpost stands and ringed by hills, a dirt road up to it, a surface of generated grain and stones, and the
//! Synty props placed on it (`tools/blender/props.py`).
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

/// The ground's side, metres, centred on the origin, and its grid's step.
const SIZE: f32 = 1400.0;
const CELL: f32 = 2.0;
/// Within this of the origin the ground is level, for the outpost; it rises to the hills over `PAD_EDGE` more.
const PAD: f32 = 46.0;
const PAD_EDGE: f32 = 40.0;
/// The props' library, under the asset folder.
const PROPS: &str = "props/outpost.glb";
/// The surface's grain repeats every `GRAIN` metres, drawn from a texture `GRAIN_PIXELS` a side.
const GRAIN: f32 = 3.0;
const GRAIN_PIXELS: usize = 512;
/// The road runs south from the outpost's gate this far, and is this wide.
const ROAD_LENGTH: f32 = 520.0;
const ROAD_HALF: f32 = 2.2;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, (terrain, load_props)).add_systems(Update, place_props.run_if(resource_exists::<Loading>));
}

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
fn road_centre(z: f32) -> f32 {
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
fn smooth(from: f32, to: f32, v: f32) -> f32 {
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
fn noise(x: f32, z: f32, period: i32) -> f32 {
    let (cx, cz) = (x.floor(), z.floor());
    let (fx, fz) = (smooth(0.0, 1.0, x - cx), smooth(0.0, 1.0, z - cz));
    let (ix, iz) = (lattice(cx), lattice(cz));
    let at = |x: i32, z: i32| lattice_value(x.rem_euclid(period), z.rem_euclid(period));
    let near = at(ix, iz).lerp(at(ix + 1, iz), fx);
    let far = at(ix, iz + 1).lerp(at(ix + 1, iz + 1), fx);
    near.lerp(far, fz)
}

#[expect(clippy::cast_possible_truncation, reason = "a floored coordinate within the ground is far inside i32")]
fn lattice(floored: f32) -> i32 {
    floored as i32
}

/// A lattice point's value, 0 to 1, from an integer hash.
fn lattice_value(x: i32, z: i32) -> f32 {
    let mut n = x.cast_unsigned().wrapping_mul(374_761_393).wrapping_add(z.cast_unsigned().wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    f32::from(u16::try_from((n ^ (n >> 16)) & 0xffff).unwrap_or(0)) / 65_535.0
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

    #[test]
    fn the_scatter_is_the_same_every_run() {
        let (mut a, mut b) = (Random(7), Random(7));
        let draws: Vec<f32> = (0..100).map(|_| a.unit()).collect();
        assert!(draws.iter().all(|v| (0.0..1.0).contains(v)));
        assert_eq!(draws, (0..100).map(|_| b.unit()).collect::<Vec<_>>());
    }
}
