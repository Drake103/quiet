# ADR 0008 — The look is atmosphere and finish first, on Bevy 0.19.1

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** the user (their research doc, "go beyond" the reference game's graphics, 2026-11-17); the choices,
Claude, for the user to confirm

---

## Context

The user asked for the closest thing to the genre's reference game, built from Synty assets, with graphics beyond
it, and gave three inputs:

- **Their research doc** (`/home2/quiet-research/notes/graphics-scale-sound-doc.md`): the limits are light
  transport, memory and content cost, not polygons; for a small team "believable light and sound on simple,
  consistent, procedural content"; an outdoor slice first — atmosphere, fog, cascades and contact shadows, GPU
  grass — measured per pass; avoid rebuilding Nanite; sound later.
- **k23's latest findings** (`~/workplace/k23/docs/design/visuals-against-ix-ray.md`): what a strong frame has
  that a flat one lacks is "atmosphere and finish": depth in the air, a sun that glows and throws shafts, a filmic
  grade, grass; "the biggest win for the least work" is the grade.
- **A recording of the reference game**, for its feel: a close camera over the right shoulder, a dry sunlit
  valley, long views.

What is taken from the reference game is its feel and the genre's mechanics; its characters, map, interface and
names are not ([ADR 0002](0002-quiet-is-an-original-game.md)).

The doc is written against Bevy 0.20 (mesh shaders, Solari with DLSS ray reconstruction 4.5). Quiet is pinned to
0.19.1 ([ADR 0001](0001-rust-and-bevy-0-19-1-as-the-foundation.md)), which has the procedural atmosphere with
aerial perspective, an environment light made from it, volumetric fog, cascaded and contact shadows, SSAO, TAA,
bloom and colour grading. The machine has an RTX 5060 Ti, not the doc's 5070.

---

## Decision

1. **One sun, a physical sky, and the air between**: Bevy's atmosphere draws the sky and hazes the distance; the
   sky lights the scene through an environment map made from it; a fog volume carries the sun's shafts.
2. **Shadows in two scales**: four cascades to 260 m, contact shadows under them, ambient occlusion in creases.
3. **A film's finish**: HDR, exposure set for sunlight, a filmic tonemap, a grade of warm sun against cool shade,
   bloom, temporal anti-aliasing with a sharpen.
4. **Content by rule**: the ground is a height function coloured by slope and noise; grass, rocks, bushes and trees
   are scattered from a seed; only the outpost is laid by hand. All of it Synty's
   ([ADR 0005](0005-the-first-art-and-sound-are-the-users-own-packs.md)), plants tinted dry.
5. **Bounce light is stood in for**: nothing computes light bounced off the ground yet, so the sky's light is
   raised by a constant.
6. **Measured**: an unattended run reports its frame time; the look's spec states it.
7. **Deferred, in the doc's order**: GPU grass with wind and a far field (roadmap P4.3), real bounce light — probes
   or radiance cascades over a shared sparse world (the doc's bet), ray-traced interiors and DLSS with the move to
   Bevy 0.20, clouds, and geometry-aware sound.

---

## Consequences

**Positive:**
- A frame with depth, a readable sun and a consistent grade, from what Bevy 0.19.1 ships; no renderer of our own.
- Every later step of the doc's path has a place in the roadmap.

**Negative / watch out for:**
- Synty's flat-shaded models cap realism whatever the light does; a realistic art pass would supersede ADR 0005.
- 15.7 ms a frame at 936 × 1014 on the RTX 5060 Ti leaves little room at 1440p: the sky's environment map (3 ms
  at its default size), shadows and occlusion are the first to budget.
- The raised sky light is a constant, wrong indoors and at night.
- 10,000 plants are entities with no wind, and none past 170 m.

---

## Sources

- `/home2/quiet-research/notes/graphics-scale-sound-doc.md`, `reference-video.md` (2026-11-17)
- `~/workplace/k23/docs/design/visuals-against-ix-ray.md`
- `crates/quiet/src/look.rs`, `crates/quiet/src/ground.rs`, `tools/blender/props.py`
- `/home2/quiet-research/shots/look-06.png`, `final-3.jpg`, `lineup-2.png` (2026-11-17)
