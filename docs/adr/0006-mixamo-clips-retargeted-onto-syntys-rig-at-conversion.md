# ADR 0006 — Mixamo clips retargeted onto Synty's rig at conversion

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** the user ("start with the reference character milestone", 2026-11-17); the method, Claude
**Revises:** ADR 0005 (§3: which animation library comes first)

---

## Context

The user wants a reference character that is known to be right, to debug the engine against before making their
own assets, and to learn every step a character takes (2026-11-17). ADR 0005 chose Synty's packs for people and a
CC0 animation set first, Mixamo where it falls short.

On this machine (2026-11-17):

- Synty's `SK_Chr_MilitaryMale_01` (Battle Royale pack): a 49-bone skeleton (`Root`, `Hips`, `Spine_01`…, fingers,
  eyes), centimetres, 24 fps, in a T-pose, its atlas `PolygonBattleRoyale_Texture_01_A.png`. No animations.
- Twelve Mixamo clips the user downloaded earlier (an idle, eight jogs in every direction, a jump, a landing, a
  death): a 25-bone `mixamorig:` skeleton, 30 fps, T-pose, **with root motion** (the forward jog's hips travel
  2.04 m in 25 frames). Copied to `/home2/quiet-research/sources/mixamo/`.
- No CC0 humanoid set is on the machine; Mixamo's licence allows its clips in games.

Measured by inspecting both in Blender 5.2: the two rest poses agree (arms along +X, legs down; Synty's upper arm
5° lower), so a rotation copied as a change from rest carries over without a pose correction.

---

## Decision

### 1. Mixamo first

The reference character's clips are Mixamo's; a CC0 set is a fallback, not the first source.

### 2. Retargeted at conversion, in Blender

`tools/blender/character.py` imports the Synty character and each clip, and for every frame gives each Synty bone
the world-space rotation its Mixamo bone has turned through since rest. Bones Mixamo lacks stay at rest; the hips'
height is scaled by the two skeletons' hip heights. The game loads only the result, one glTF; no retargeting at
run time.

### 3. Clips play in place; the speed is kept beside them

The horizontal travel of the hips is taken out of every clip, frame by frame, and written as the clip's ground
velocity in a table beside the glTF (`soldier.ron`). The game moves the character; the clips only animate it.

### 4. Directions blended, cycles kept in phase

The two cycles whose directions are either side of the character's are weighted by nearness, idle blended in below
their speed, and every cycle seeked to one shared phase, so feet fall together and match the ground speed.

---

## Consequences

**Positive:**
- A character that walks right on day one, from assets the user licensed, through the same steps their own will take.
- The engine never knows about two skeletons; a new clip is a row in the converter's table.

**Negative / watch out for:**
- Mixamo has no fingers and no prop bones: hands stay open until a clip set with fingers, or a grip pose, exists.
- A clip whose motion is not travel (a death that falls back) loses its drift too.
- Mixamo clips need the user's Adobe sign-in to download; the converter cannot fetch them.

---

## Sources

- `tools/blender/character.py`, `assets/characters/soldier.ron`
- [ADR 0005](0005-the-first-art-and-sound-are-the-users-own-packs.md)
- `/home2/quiet-research/shots/lineup.png`, `drive-diagonal.png` (2026-11-17)
