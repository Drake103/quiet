# ADR 0010 — Detail is generated, and grass leans on the CPU

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** the user ("push the fidelity of the game as far as you can", 2026-11-17); the choices, Claude

---

## Context

After [ADR 0008](0008-the-look-is-atmosphere-and-finish-first.md) the light was good and the things it fell on
were not: the ground was flat colour, the grass was a few fat Synty leaves that never moved, the hills and the sky
were empty, and the soldier carried nothing. The user's research doc says where fidelity comes from for a small
team: "procedural rules for most pixels", instancing, and motion; and that content cost, not the renderer, is the
ceiling. Bevy 0.20.1 ([ADR 0009](0009-bevy-0-20-1.md)) has mesh shaders, but a grass pipeline on them is a
project of its own (roadmap P4.3).

Measured before: 15.0 ms a frame.

---

## Decision

1. **The ground's surface is generated**: a tiling colour map and normal map of sand grain, ripples and round
   pebbles, made at startup with every smaller size of themselves, multiplied by the ground's colour by rule. No
   texture files.
2. **A road is cut by rule**: a centre line, level across, drawn as a finer ribbon over the ground.
3. **Grass is generated blades**: four shapes of tuft, each some twenty tapering blades coloured from dark root to
   straw tip and lit like the ground, planted from a seed where the ground is grassy. Synty's grass is dropped.
4. **The wind is a function of place and time**, and tufts within 42 m of the eye lean with it by turning their
   transforms on the CPU, less the farther they are. A shortcut until grass is built and blown on the GPU.
5. **The far field is dressed**: trees, bushes and boulders over the hills to 680 m, without shadows; Synty's
   clouds 2 to 9 km out.
6. **Every prop stands centred on its origin**, whatever pivot its file had, so scaling and turning keep it in
   place.
7. **The soldier carries a rifle** slung on the chest bone, in the character's own file.
8. **The lens**: motion blur of a third of a frame, a light vignette; shadow maps back to 4,096 pixels.
9. **Not attempted**: path-traced lighting and DLSS (Bevy's Solari is experimental and untried here: a spike of
   its own), volumetric clouds, GPU grass.

---

## Consequences

**Positive:**
- The frame holds up at the camera's distance: grain underfoot, grass that moves, a horizon with things on it.
- 15.05 ms a frame after, against 15.0 before: the detail cost nothing measurable.
- No new asset files but the rifle and three clouds.

**Negative / watch out for:**
- 14,000 tufts and 3,500 props are entities; the valley at full size cannot be dressed this way (P4.3).
- Grass beyond 42 m stands still, and beyond 150 m there is none.
- The grain repeats every 3 m; from above, on bare sand, the repeat shows.
- Synty's flat-shaded models are now the least detailed thing in the frame
  ([ADR 0005](0005-the-first-art-and-sound-are-the-users-own-packs.md)).

---

## Sources

- `crates/quiet/src/ground.rs` (`grain`, `pebble`, `road`, `SCATTERED`), `crates/quiet/src/grass.rs`,
  `crates/quiet/src/look.rs`, `tools/blender/props.py`, `tools/blender/character.py` (`sling`)
- `/home2/quiet-research/shots/fid-01.png` to `fid-final.png`, `fid-3.jpg` (2026-11-17)
- `/home2/quiet-research/notes/graphics-scale-sound-doc.md`
