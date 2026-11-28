# The look

_Drafted: 2026-11-17. How a frame is lit and finished, and the ground and props it shows, as they stand
([ADR 0008](../adr/0008-the-look-is-atmosphere-and-finish-first.md), [ADR 0010](../adr/0010-detail-is-generated-and-grass-leans-on-the-cpu.md))._

_Updated: 2026-11-17. The ground's height, road, grass patches and noise moved to `crates/quiet-world`, which the
server walks on too ([ADR 0016](../adr/0016-one-valley-for-both-ends-hosted-by-k23s-host.md)); what is drawn did not change._

## Light and air

`crates/quiet/src/look.rs` spawns, once:

- **The planet's air**: Bevy's atmosphere, earth's, which draws the sky and hazes what is far.
- **The sun**: a directional light of raw sunlight (130,000 lux) along `SUNLIGHT`, 37° above the horizon and ahead
  of a camera looking north, so edges are rimmed and shadows fall toward the eye. Four shadow cascades reach
  `SHADOWS_TO` (260 m), the first 9 m, in 4,096-pixel maps; contact shadows are on.
- **Haze**: a fog volume `HAZE` in size (900 × 120 × 900 m) that the sun's shafts are marched through.

## The camera

`look::camera` is what every camera that draws the world carries:

| Part | Setting |
|---|---|
| Lens | 52° vertical field of view, far plane 20 km, HDR, no MSAA |
| Exposure | EV100 14.6, for sunlight |
| Sky | the atmosphere drawn and applied as aerial perspective; its light on the scene from an environment map 128 pixels a face, multiplied by `SKY_FILL` (2.6) to stand in for light bounced off the ground |
| Shadows | contact shadows 0.6 m long, screen-space ambient occlusion, shadow filtering spread over frames |
| Air | volumetric fog, 16 steps, no ambient |
| Finish | temporal anti-aliasing, contrast-adaptive sharpening 0.15, natural bloom, motion blur (a shutter open 0.35 of a frame), a light vignette, the TonyMcMapface tonemap, a grade: saturation 1.15, a little warm, shadows deepened |

## The ground

The ground is a function of place, in `crates/quiet-world` (glam alone: no Bevy, no engine), so that the server
that walks on it and the client that draws it compute the same numbers ([server](server.md#the-world-both-ends-make)):
`quiet_world::height` is level within 46 m of the origin (the outpost's pad), rolling ±16 m beyond, rising from
240 m out to a rim of hills 100 m and more high, broken by crags where a ridged noise peaks. `noise` is value noise
on a lattice (`lattice_value`), `smooth` the easing everything is shaped with, `quiet_world::Random` the SplitMix64
the scatter and the grass draw from.

`crates/quiet/src/ground.rs` builds one mesh of it 1,400 m a side on the valley's grid (`CELL`, 2 m), each square
cut as the server's level cuts it. Each vertex is coloured by rule: sand, dry grass where `grassy`, bare rock where
steep. A walker can be in the middle 480 m of it (`PLAYABLE`).

**The surface** ([ADR 0010](../adr/0010-detail-is-generated-and-grass-leans-on-the-cpu.md)): `grain` makes two tiling textures at startup, 512 pixels a side and
repeating every 3 m: a colour map of fine sand with darker and paler specks, and a normal map of ripples and
round pebbles (`pebble`: a dome in half the cells of a grid). Each carries every smaller size of itself, so it
does not shimmer far away, and is sampled with 16× anisotropy. The colour map multiplies the vertex colour.

**The road**: `road` is 1 on a track 4.4 m wide that leaves the outpost's gate southward and wanders for 520 m
(`road_centre`); the ground is level across it, and nothing is scattered or planted on it. It is drawn as a
ribbon a metre a row and ten vertices across, just over the ground: packed earth, darker in two ruts, its edges
the ground's own colour.

## Grass

`crates/quiet/src/grass.rs` generates four shapes of tuft (`KINDS`): 12 to 26 blades each, a blade a tapering
strip 2.8 cm wide at the root, bent outward, coloured from a dark root to a straw tip (some greener, some
bleached), lit as the ground is. About 14,000 tufts are planted from a fixed seed within 150 m of the origin,
thicker near it and where the ground is `grassy`, none on the road, few in the outpost's yard. They cast no shadow.

**Wind**: `lean` gives how far grass leans at a place and time: a steady lean, a slow gust crossing the ground and
a quick flutter. Every frame the tufts within `SWAY_WITHIN` (42 m) of the camera are turned by it, less the
farther they are.

## Props

`tools/blender/props.py` converts 23 Synty meshes (Battle Royale, War, Generic) into `assets/props/outpost.glb`:
each a named mesh in metres standing centred on its own origin, atlases embedded at 1,024 pixels, plants
multiplied by a dry tint written as the material's base colour. `place_props` puts them on the ground once the
library loads (3,499 in all):

- **The outpost** (`OUTPOST`, 26 places laid by hand on the pad): two guard towers, a radio tower, a small building,
  a shack, two tents, a container, a truck, barriers, sandbag walls, crates and barrels.
- **Round it** (`SCATTERED`, from a fixed seed, to 170 m): 320 bushes, 240 rocks, 900 pebbles, 116 trees, with
  shadows but for the pebbles.
- **The hills** (to 680 m, without shadows, which do not reach): 520 trees, 700 bushes, 660 boulders up to 4.5
  times their size.
- **The sky**: 46 clouds (`CLOUDS`) 1.8 to 9 km out and 700 to 1,500 m up, 45 to 125 times their size.

A missing mesh name stops the placing with the name.

## Measured

2026-11-17, on Bevy 0.19.1, RTX 5060 Ti, dev build, a 936 × 1014 window, the driven view, the second half of a 600-frame unattended
run: **15.7 ms a frame**. Of it, by turning one thing off at a time: the sky's environment map at its default 512
pixels 3.0 ms (128 is used), shadows 2.2 ms, ambient occlusion 2.0 ms, the fog's steps from 48 to 16 0.5 ms, grass
none measurable. An unattended run logs its own (`ran N ticks, X ms a frame`).

**On Bevy 0.20.1** (2026-11-17, the same view and run, three times on an idle machine): **14.0 to 15.3 ms a
frame**, no slower than 0.19.1. The parts were not measured again. A run that shares the machine with a build
reads 35 to 40 ms: measure with nothing else running.

**With the detail of ADR 0010** (the grain, the road, 14,000 tufts leaning in the wind, the dressed hills, clouds,
motion blur, 4,096-pixel shadow maps; two runs, the machine lightly loaded): **15.05 ms a frame**.

## What is not built

- No light bounced between surfaces (the sky's light is raised instead), no clouds, no time of day, no night.
- Grass is entities turned on the CPU: it stands still past 42 m, stops at 150 m, and has no levels of detail
  (roadmap P4.3). Bushes and trees do not move.
- The grain repeats every 3 m and is the same on sand, grass and rock. The ground is one function and one mesh:
  the region's tiles are roadmap Phase 4. The server collides walkers with it ([server](server.md)); the soldier
  the window drives still follows `height` itself, until the client is joined to a server (roadmap P1.4).
- Clouds are Synty's meshes, still; no volumetric clouds, no cloud shadows.
- Props have no collision: the soldier walks through them.
- No per-pass GPU timings, no VRAM report; 1440p is unmeasured.
- Ray-traced lighting, DLSS and mesh-shader grass: Bevy 0.20.1 has them ([ADR 0009](../adr/0009-bevy-0-20-1.md)); nothing uses
  them yet (ADR 0008 §7).

## Sources

- `crates/quiet/src/look.rs`: `camera`, `SUNLIGHT`, `SKY_FILL`, `SHADOWS_TO`, `HAZE`
- `crates/quiet-world/src/lib.rs`: `height`, `road`, `road_centre`, `grassy`, `noise`, `smooth`, `lattice_value`,
  `Random`, `CELL`, `PLAYABLE`; tests `the_outposts_pad_is_level_and_the_hills_rise_round_it`,
  `the_road_is_level_across_and_leaves_by_the_gate`, `the_scatter_is_the_same_every_run`,
  `inside_the_playable_square_the_ground_rolls_and_no_rim_rises`
- `crates/quiet/src/ground.rs`: `grain`, `pebble`, `place_props`, `OUTPOST`, `SCATTERED`, `CLOUDS`; test
  `the_grain_tiles_and_has_every_size`
- `/home2/quiet-research/shots/world-before.png`, `world-after.png` (2026-11-17): the same view before and after
  the move, the same bytes
- `crates/quiet/src/grass.rs`: `KINDS`, `SWAY_WITHIN`, `lean`; tests
  `a_tuft_has_its_blades_and_nothing_below_the_ground`, `the_wind_leans_grass_one_way_and_never_flat`
- `tools/blender/props.py`
- `/home2/quiet-research/shots/fid-final.png`, `fid-3.jpg`, `fid-lineup.png` (2026-11-17)
