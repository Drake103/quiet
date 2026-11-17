//! How a frame looks (`docs/specs/look.md`): the sky, the sun and its shadows, the air, and what the camera does
//! to the light it gathers. Atmosphere and finish first, as k23's comparison of its own frames found and the
//! user's research doc recommends (both cited in ADR 0008): one sun, a physical sky, good shadows, depth in the
//! air, a filmic grade.

use bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening;
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::atmosphere::ScatteringMedium;
use bevy::light::{
    Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder, DirectionalLightShadowMap, FogVolume,
    ShadowFilteringMethod, SunDisk, VolumetricFog, VolumetricLight, light_consts,
};
use bevy::pbr::{AtmosphereSettings, ContactShadows, ScreenSpaceAmbientOcclusion};
use bevy::post_process::bloom::Bloom;
use bevy::post_process::effect_stack::Vignette;
use bevy::post_process::motion_blur::MotionBlur;
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};

/// Where the sun's light goes: mid-afternoon, 37° above the horizon and ahead of a camera looking north, so
/// edges are rimmed with light, shadows fall toward the eye and the air glows.
const SUNLIGHT: Vec3 = Vec3::new(-0.5, -0.6, 0.62);
/// The camera's vertical field of view, degrees.
const FOV: f32 = 52.0;
/// How far the sun's shadow maps reach, metres; contact shadows carry the detail under that.
const SHADOWS_TO: f32 = 260.0;
/// How much the sky's own light is multiplied by, for the light the ground would bounce into the shade.
const SKY_FILL: f32 = 2.6;
/// The box of haze the sun's shafts are marched through, metres a side, centred on the origin.
const HAZE: Vec3 = Vec3::new(900.0, 120.0, 900.0);

pub fn plugin(app: &mut App) {
    app.insert_resource(DirectionalLightShadowMap { size: 4096 }).add_systems(Startup, sky);
}

/// The planet's air, the sun, and the haze near the ground.
fn sky(mut commands: Commands, mut mediums: ResMut<Assets<ScatteringMedium>>) {
    commands.spawn(Atmosphere::earth(mediums.add(ScatteringMedium::earth(256, 256))));
    commands.spawn((
        DirectionalLight {
            illuminance: light_consts::lux::RAW_SUNLIGHT,
            shadow_maps_enabled: true,
            contact_shadows_enabled: true,
            ..default()
        },
        SunDisk::EARTH,
        VolumetricLight,
        CascadeShadowConfigBuilder {
            num_cascades: 4,
            first_cascade_far_bound: 9.0,
            maximum_distance: SHADOWS_TO,
            ..default()
        }
        .build(),
        Transform::default().looking_to(SUNLIGHT, Vec3::Y),
    ));
    commands.spawn((FogVolume { density_factor: 0.0016, ..default() }, Transform::from_scale(HAZE)));
}

/// What a camera that draws the world carries, besides its place.
pub fn camera() -> impl Bundle {
    (
        (
            Camera3d::default(),
            Hdr,
            Msaa::Off,
            Projection::Perspective(PerspectiveProjection { fov: FOV.to_radians(), far: 20_000.0, ..default() }),
            // The sun is 130,000 lux: expose for it, a little open so shade keeps its detail.
            Exposure { ev100: 14.6 },
        ),
        // The sky drawn, the air between the eye and what it sees, and the sky's light on everything.
        // The sky's light is raised to stand in for the sunlit ground's bounce, which nothing computes yet.
        (
            AtmosphereSettings::default(),
            AtmosphereEnvironmentMapLight { intensity: SKY_FILL, size: UVec2::splat(128), ..default() },
        ),
        // Shadows where shadow maps are too coarse, shade in creases, the sun's shafts.
        (
            ContactShadows { length: 0.6, ..default() },
            ScreenSpaceAmbientOcclusion::default(),
            ShadowFilteringMethod::Temporal,
            VolumetricFog { ambient_intensity: 0.0, step_count: 16, ..default() },
        ),
        // Edges resolved over frames, sharpened back; highlights that glow; a film's curve and grade.
        (
            TemporalAntiAliasing::default(),
            ContrastAdaptiveSharpening { sharpening_strength: 0.15, ..default() },
            Bloom::NATURAL,
            // What moves across the frame smears a little, as a shutter open a third of the frame would.
            MotionBlur { shutter_angle: 0.35, samples: 2 },
            // A lens darkens its corners a little.
            Vignette { intensity: 0.18, radius: 0.9, ..default() },
            Tonemapping::TonyMcMapface,
            grade(),
        ),
    )
}

/// Warm sun against cool shade, blacks a little down, colours held back: k23's "filmic grade", the biggest win
/// for the least work.
fn grade() -> ColorGrading {
    ColorGrading {
        global: ColorGradingGlobal { post_saturation: 1.15, temperature: 0.03, ..default() },
        shadows: ColorGradingSection { contrast: 1.08, gamma: 0.96, ..default() },
        midtones: ColorGradingSection { contrast: 1.04, ..default() },
        highlights: ColorGradingSection { saturation: 0.94, ..default() },
    }
}
