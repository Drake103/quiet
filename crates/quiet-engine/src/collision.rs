//! The world a mover collides with: a [`Level`]'s static triangles, boxes and height fields as one triangle mesh,
//! for ray casts and capsule sweeps
//! ([ADR 0004](../../../docs/adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md) §3). `parry3d` does
//! the geometry, in a tree over the triangles, and computes in the glam the rest of Quiet uses, so vectors pass to
//! it as they are.
//!
//! From k23, `crates/engine/src/collision.rs`, commit 285263c: the casts, their hits and the box baked as twelve
//! triangles. Changed: the constructor reads Quiet's own [`Level`], not k23's map cache, and the triangles are
//! wound anticlockwise seen from outside, for right-handed axes (k23's were clockwise, for Unity's). Left behind
//! with the cache: meshes shared between placements and their tree, convex hulls, spheres and capsules, collision
//! layers, doors' parts, the collider a ray names, and a body's hit boxes.

use bevy_ecs::prelude::Resource;
use glam::{Affine3A, Vec3};
use parry3d::math::Pose;
use parry3d::query::{self, Ray, RayCast, ShapeCastOptions};
use parry3d::shape::{Capsule, TriMesh};
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// The unit cube's corners, −0.5 to 0.5 on each axis: corner `i` has bit 0 for X, 1 for Y, 2 for Z.
const CUBE_CORNERS: [Vec3; 8] = [
    Vec3::new(-0.5, -0.5, -0.5),
    Vec3::new(0.5, -0.5, -0.5),
    Vec3::new(-0.5, 0.5, -0.5),
    Vec3::new(0.5, 0.5, -0.5),
    Vec3::new(-0.5, -0.5, 0.5),
    Vec3::new(0.5, -0.5, 0.5),
    Vec3::new(-0.5, 0.5, 0.5),
    Vec3::new(0.5, 0.5, 0.5),
];
/// The unit cube's faces, two triangles each, anticlockwise seen from outside.
const CUBE_TRIANGLES: [[u32; 3]; 12] = [
    [0, 6, 2],
    [0, 4, 6],
    [1, 7, 5],
    [1, 3, 7],
    [0, 5, 4],
    [0, 1, 5],
    [2, 7, 3],
    [2, 6, 7],
    [0, 3, 1],
    [0, 2, 3],
    [4, 7, 6],
    [4, 5, 7],
];

/// What a level is made of, as far as a mover collides with it: static geometry in world space, metres, Y up. Both
/// sides of every triangle collide.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Level {
    /// The corners of its triangles.
    pub vertices: Vec<Vec3>,
    /// Its triangles, three of `vertices` each, anticlockwise seen from outside.
    pub triangles: Vec<[u32; 3]>,
    /// Its boxes: each the unit cube, −0.5 to 0.5 along each axis, where its transform puts it.
    pub boxes: Vec<Affine3A>,
}

impl Level {
    /// Adds a box `size` across, centred at `centre`, its sides along the axes.
    pub fn add_box(&mut self, centre: Vec3, size: Vec3) {
        self.boxes.push(Affine3A::from_scale_rotation_translation(size, glam::Quat::IDENTITY, centre));
    }

    /// Adds ground as high as `height` says at each x and z: a grid of `cells` squares along x and z, each
    /// `spacing` metres across, from `corner` (its least x and z) on, two triangles a square. More than 2³²
    /// corners adds nothing.
    // shortcut: baked into the level's triangles, 24 bytes a square of them; a valley of tiles wants parry3d's
    // `HeightField` a tile (P2.5).
    pub fn add_heightfield(
        &mut self,
        corner: (f32, f32),
        spacing: f32,
        cells: (u32, u32),
        height: impl Fn(f32, f32) -> f32,
    ) {
        let (across, along) = (u64::from(cells.0) + 1, u64::from(cells.1) + 1);
        let Some(base) = u32::try_from(self.vertices.len())
            .ok()
            .filter(|&base| u64::from(base).checked_add(across * along).is_some_and(|all| all <= u64::from(u32::MAX)))
        else {
            return;
        };
        for j in 0..=cells.1 {
            for i in 0..=cells.0 {
                // Exact for a grid of fewer than 2²⁴ squares a side.
                let (x, z) = (corner.0 + i as f32 * spacing, corner.1 + j as f32 * spacing);
                self.vertices.push(Vec3::new(x, height(x, z), z));
            }
        }
        let row = cells.0 + 1;
        for j in 0..cells.1 {
            for i in 0..cells.0 {
                // A square's corners: `a` at its least x and z, `b` along x, `c` along z, `d` across.
                let a = base + j * row + i;
                let (b, c, d) = (a + 1, a + row, a + row + 1);
                self.triangles.extend([[a, c, b], [b, c, d]]);
            }
        }
    }
}

/// A mover's shape: a capsule standing upright, the centres of its hemispheres `half_height` above and below its
/// centre.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct UprightCapsule {
    pub radius: f32,
    pub half_height: f32,
}

/// Where a cast first meets the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// Metres along the cast: along a ray, or along a sweep's motion.
    pub distance: f32,
    /// Where on the world's surface.
    pub point: Vec3,
    /// The surface's unit normal there, facing the caster.
    pub normal: Vec3,
}

/// What a mover collides with, ready for casts. A resource of the engine's world, which walkers collide with; empty
/// by default.
#[derive(Resource, Default)]
pub struct CollisionWorld {
    /// Every triangle of the level; `None` for a level with none.
    mesh: Option<TriMesh>,
}

impl CollisionWorld {
    /// `level`'s triangles and its boxes, each box as its six faces, in one tree.
    pub fn new(level: &Level) -> Result<CollisionWorld> {
        let too_many = || Error::Collision("more than 2³² collision vertices".into());
        let mut vertices = level.vertices.clone();
        let mut triangles = level.triangles.clone();
        if let Some(stray) = triangles.iter().flatten().find(|&&i| i as usize >= vertices.len()) {
            return Err(Error::Collision(format!("a triangle names vertex {stray}, which the level has not")));
        }
        for placed in &level.boxes {
            let base = u32::try_from(vertices.len()).map_err(|_| too_many())?;
            base.checked_add(8).ok_or_else(too_many)?;
            vertices.extend(CUBE_CORNERS.map(|corner| placed.transform_point3(corner)));
            triangles.extend(CUBE_TRIANGLES.map(|triangle| triangle.map(|i| base + i)));
        }
        if triangles.is_empty() {
            return Ok(CollisionWorld::default());
        }
        let mesh =
            TriMesh::new(vertices, triangles).map_err(|e| Error::Collision(format!("the triangle mesh: {e:?}")))?;
        Ok(CollisionWorld { mesh: Some(mesh) })
    }

    /// How many triangles it holds.
    pub fn triangles(&self) -> usize {
        self.mesh.as_ref().map_or(0, |mesh| mesh.indices().len())
    }

    /// The first surface a ray from `origin` along `direction` meets within `max_distance` metres. Surfaces are hit
    /// from either side.
    pub fn cast_ray(&self, origin: Vec3, direction: Vec3, max_distance: f32) -> Option<Hit> {
        let direction = direction.try_normalize()?;
        let ray = Ray::new(origin, direction);
        let hit = self.mesh.as_ref()?.cast_local_ray_and_get_normal(&ray, max_distance, false)?;
        Some(Hit {
            distance: hit.time_of_impact,
            point: origin + direction * hit.time_of_impact,
            normal: if hit.normal.dot(direction) > 0.0 { -hit.normal } else { hit.normal },
        })
    }

    /// How far `capsule`, centred at `centre`, moves along `motion` before it comes within `margin` metres of the
    /// world (0 to touch it); `None` when it moves all the way, or when `motion` is zero or not finite. A capsule
    /// already within the margin of something is stopped by it at distance 0 only if `motion` takes it closer: it
    /// moves away freely. Moving along a surface at exactly the margin, whether it meets it is down to rounding, so
    /// a mover keeps further than the margin from what it moves along.
    pub fn cast_capsule(&self, capsule: UprightCapsule, centre: Vec3, motion: Vec3, margin: f32) -> Option<Hit> {
        let length = motion.length();
        if !length.is_finite() || length <= 0.0 {
            return None;
        }
        let shape = Capsule::new_y(capsule.half_height, capsule.radius);
        let options = ShapeCastOptions {
            max_time_of_impact: 1.0,
            target_distance: margin.max(0.0),
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
        };
        let from = Pose::from_translation(centre);
        let hit = query::cast_shapes(&from, motion, &shape, &Pose::IDENTITY, Vec3::ZERO, self.mesh.as_ref()?, options)
            .expect("parry casts capsules against triangle meshes")?;
        Some(Hit {
            distance: hit.time_of_impact * length,
            // The mesh is in the world's own space.
            point: hit.witness2,
            // The capsule's own outward normal, in its frame, which turns nothing: away from the world, it is the
            // surface's normal turned around.
            normal: -hit.normal1.normalize_or_zero(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A floor 20 m square with its top at y = 0; a wall 1 m thick whose face is at x = −2.5; and a hill of
    /// triangles from x 30 to 40 and z −5 to 5, rising 1 m in every 2 m of x.
    fn level() -> Level {
        let mut level = Level::default();
        level.add_box(Vec3::new(0.0, -0.5, 0.0), Vec3::new(20.0, 1.0, 20.0));
        level.add_box(Vec3::new(-3.0, 5.0, 0.0), Vec3::new(1.0, 10.0, 20.0));
        level.add_heightfield((30.0, -5.0), 0.5, (20, 20), |x, _| (x - 30.0) / 2.0);
        level
    }

    fn world() -> CollisionWorld {
        CollisionWorld::new(&level()).expect("the sample builds")
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn a_level_builds_from_its_boxes_and_triangles_or_says_why_not() {
        assert_eq!(world().triangles(), 2 * 12 + 2 * 20 * 20);
        let none = CollisionWorld::new(&Level::default()).expect("an empty world builds");
        assert_eq!(none.triangles(), 0);
        assert_eq!(none.cast_ray(Vec3::Y, Vec3::NEG_Y, 10.0), None);
        let body = UprightCapsule { radius: 0.4, half_height: 0.5 };
        assert_eq!(none.cast_capsule(body, Vec3::Y, Vec3::NEG_Y, 0.0), None);
        let stray = Level { vertices: vec![Vec3::ZERO, Vec3::X], triangles: vec![[0, 1, 2]], ..Level::default() };
        assert!(CollisionWorld::new(&stray).is_err(), "a triangle of a vertex that is not there");
    }

    /// Right-handed: a box's triangles, and ground's, go anticlockwise seen from outside, so the cross product of
    /// two edges in turn points out of the box and up from the ground.
    #[test]
    fn triangles_are_wound_anticlockwise_seen_from_outside() {
        for [a, b, c] in CUBE_TRIANGLES.map(|triangle| triangle.map(|i| CUBE_CORNERS[i as usize])) {
            let normal = (b - a).cross(c - a);
            assert!(normal.dot(a + b + c) > 0.0, "{a} {b} {c}");
        }
        let mut ground = Level::default();
        ground.add_heightfield((-1.0, -1.0), 1.0, (2, 3), |x, z| 0.3 * x - 0.2 * z);
        assert_eq!((ground.vertices.len(), ground.triangles.len()), (3 * 4, 2 * 2 * 3));
        for [a, b, c] in ground.triangles.iter().map(|triangle| triangle.map(|i| ground.vertices[i as usize])) {
            assert!((b - a).cross(c - a).y > 0.0, "{a} {b} {c}");
        }
    }

    #[test]
    fn a_ray_meets_the_nearest_surface_facing_it() {
        let world = world();
        let down = world.cast_ray(Vec3::new(1.0, 3.0, 1.0), Vec3::NEG_Y * 7.0, 10.0);
        let down = down.expect("the floor");
        assert!(close(down.distance, 3.0), "{down:?}");
        assert!((down.normal - Vec3::Y).length() < 1e-5, "{down:?}");
        assert!((down.point - Vec3::new(1.0, 0.0, 1.0)).length() < 1e-4, "{down:?}");
        // From under the floor, its underside, facing down.
        let up = world.cast_ray(Vec3::new(1.0, -3.0, 1.0), Vec3::Y, 10.0).expect("the floor's underside");
        assert!(close(up.distance, 2.0) && (up.normal - Vec3::NEG_Y).length() < 1e-5, "{up:?}");
        // From inside the wall, the face it leaves by, facing back at it.
        let out = world.cast_ray(Vec3::new(-3.0, 5.0, 0.0), Vec3::X, 10.0).expect("the wall's face");
        assert!(close(out.distance, 0.5) && (out.normal - Vec3::NEG_X).length() < 1e-5, "{out:?}");
        let wall = world.cast_ray(Vec3::new(0.0, 5.0, 0.0), Vec3::NEG_X, 10.0).expect("the wall");
        assert!(close(wall.distance, 2.5) && (wall.normal - Vec3::X).length() < 1e-5, "{wall:?}");
        // Onto the hill, 2 m up it: its slope faces up and back down it.
        let hill = world.cast_ray(Vec3::new(34.0, 10.0, 0.2), Vec3::NEG_Y, 20.0).expect("the hill");
        assert!(close(hill.distance, 8.0), "{hill:?}");
        assert!((hill.normal - Vec3::new(-1.0, 2.0, 0.0).normalize()).length() < 1e-4, "{hill:?}");
        assert_eq!(world.cast_ray(Vec3::new(1.0, 3.0, 1.0), Vec3::Y, 10.0), None);
        assert_eq!(world.cast_ray(Vec3::new(1.0, 3.0, 1.0), Vec3::NEG_Y, 2.9), None, "out of reach");
        assert_eq!(world.cast_ray(Vec3::ONE, Vec3::ZERO, 10.0), None);
    }

    #[test]
    fn a_capsule_stops_where_it_first_touches() {
        let world = world();
        let body = UprightCapsule { radius: 0.4, half_height: 0.5 };
        let cast = |centre, motion| world.cast_capsule(body, centre, motion, 0.0);
        // Falling onto the floor: its bottom, 0.9 m below its centre, reaches y = 0.
        let high = Vec3::new(1.0, 5.0, 1.0);
        let fall = cast(high, Vec3::new(0.0, -10.0, 0.0)).expect("the floor");
        assert!(close(fall.distance, 4.1), "{fall:?}");
        assert!((fall.normal - Vec3::Y).length() < 1e-3, "{fall:?}");
        assert!((fall.point - Vec3::new(1.0, 0.0, 1.0)).length() < 1e-2, "{fall:?}");
        // With a margin, it stops that far short.
        let short = world.cast_capsule(body, high, Vec3::new(0.0, -10.0, 0.0), 0.25);
        assert!(close(short.expect("the floor").distance, 3.85), "{short:?}");
        // Walking into the wall: stops its radius short of the face.
        let walk = cast(Vec3::new(0.0, 2.0, 0.0), Vec3::new(-10.0, 0.0, 0.0)).expect("the wall");
        assert!(close(walk.distance, 2.1) && walk.normal.x > 0.99, "{walk:?}");
        // Above the wall's reach and the floor's, unhindered.
        assert_eq!(cast(Vec3::new(0.0, 12.0, 0.0), Vec3::new(-6.0, 0.0, 0.0)), None);
        assert_eq!(cast(Vec3::ONE, Vec3::ZERO), None);
        assert_eq!(cast(Vec3::ONE, Vec3::new(f32::NAN, 0.0, 0.0)), None);
    }

    #[test]
    fn a_capsule_near_the_floor_is_stopped_only_going_into_it() {
        let world = world();
        let body = UprightCapsule { radius: 0.4, half_height: 0.5 };
        let cast = |above: f32, motion| {
            let centre = Vec3::new(1.0, 0.9 + above, 1.0);
            world.cast_capsule(body, centre, motion, 0.01)
        };
        // Within the margin: stopped at once going down, and not going up.
        let down = cast(0.005, Vec3::NEG_Y).expect("the floor");
        assert!(close(down.distance, 0.0) && down.normal.y > 0.99, "{down:?}");
        assert_eq!(cast(0.005, Vec3::Y), None);
        // Clear of the margin: along the floor freely, and down until it is within it.
        assert_eq!(cast(0.02, Vec3::new(0.0, 0.0, 2.0)), None);
        assert_eq!(cast(0.02, Vec3::new(2.0, 0.0, 0.0)), None);
        let down = cast(0.02, Vec3::NEG_Y).expect("the floor");
        assert!(close(down.distance, 0.01), "{down:?}");
    }
}
