# ADR 0011 — The body is posed every frame

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** the user ("make a shift to procedural animation ... check the video again and create a matching
procedural animation", 2026-11-17); the method, Claude
**Supersedes:** ADR 0007
**Revises:** ADR 0006 (§4: nothing blends clips any more; captured clips play only in the lineup)

---

## Context

The driven soldier played clips: a captured jog and idle (ADR 0006) and gaits generated in Blender (ADR 0007),
blended by direction within a set and cross-faded between sets. That had limits a clip cannot escape: one speed a
gait, a cross-fade for every change of stance, no feet on a slope, no lean into a turn or a start, and a converter
run for every number changed.

The user's reference recording was read again, frame by frame (`/home2/quiet-research/notes/reference-video.md`):
a run of quick short strides (about 0.45 s a stride) with the trunk forward and elbows square; a sprint leaning
some 30° with heels kicking up; a crouched run with the back pitched about 45°, the head up, hips low and feet
reaching ahead; kneeling on one knee when crouched and still; a crawl of 0.8 s a stride with a knee drawn up
beside the body. What is matched is that feel, with our own numbers on our own rig (ADR 0002).

---

## Decision

### 1. The game computes the pose

`crates/quiet/src/motion.rs` poses the driven soldier's skeleton every frame from its gait, its place in the
stride, its velocity and its acceleration. No clip is played for it.

### 2. A gait is numbers, eased

A gait (`Gait`) is its speed, the stride's period, the share of it a foot is planted, lift, hips' height, lean,
arm swing and carry, twist, how far ahead the feet land, and whether the body lies down. Walk, run, sprint, crouch,
sneak and crawl are constants fitted by eye to the recording. A change of stance or pace eases every number toward
the new gait, so the body passes through the poses between: a crouch sinks, going prone is a dive.

### 3. Feet are planted by construction

A foot is planted for its share of the stride and carried back at the body's own speed, whatever that speed is;
then swung forward. Legs are solved from hip to ankle with the knee forward. Each foot asks the ground how high it
is, and the hips follow the lower foot.

### 4. The body answers what it is doing

The trunk leans the way it travels and into its acceleration; the head stays on where the eyes look; standing
still, it breathes; crouched and still, it kneels.

### 5. Captured clips stay for what is not a cycle

The converter keeps retargeting Mixamo clips (ADR 0006): they play in the lineup and are the route for one-off
actions until those are posed too. The Blender gait generator is deleted.

---

## Consequences

**Positive:**
- A gait is tuned by changing a constant and running the game, not the converter; the same stride works at any
  speed, on any slope.
- Stances change as motion, with no clip of the change.
- The soldier's file went from 33 clips to 12.

**Negative / watch out for:**
- Computed motion has no weight shift, overshoot or individuality: it is cleaner than a person. It was judged
  from still frames against the recording, not in motion.
- The pose function knows Synty's bone names and assumes unscaled bones.
- Server and client must pose alike only for what a hit tests (P2.4): the pose is presentation, computed where it
  is drawn.
- Takedowns, vaults and carrying still need clips or pose functions of their own.

---

## Sources

- `crates/quiet/src/motion.rs` (`Gait`, `Rig`), `crates/quiet/src/character.rs` (`steer`, `pose`, `follow`)
- `/home2/quiet-research/shots/pm-sides.jpg`, `pm-crouch-side.jpg`, `pm-views.jpg` (2026-11-17)
- `/home2/quiet-research/notes/reference-video.md`
- [ADR 0006](0006-mixamo-clips-retargeted-onto-syntys-rig-at-conversion.md), [ADR 0007](0007-gaits-are-generated-on-the-rig.md)
