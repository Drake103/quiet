# ADR 0013 — The mouse looks, and the right button aims

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** the user ("support mouse look without clicking, and support proper aiming with strafing on right
mouse button", 2026-11-17); the method, Claude
**Revises:** ADR 0012 (§5: strafing is built, for aiming)

---

## Context

The view turned only while the right button was held, and that button had no other use. The body always faced the
way it went (ADR 0012), so nothing could be faced while moving another way, and the rifle never left the back.

---

## Decision

### 1. The window holds the cursor

A window someone sits at locks and hides the cursor, and the mouse turns the view all the time. Escape lets the
cursor go; a click takes it back. An unattended run (`--frames`) leaves the cursor alone.

### 2. The right button aims

While it is held (and the body is not lying down): the body turns to face where the view looks; it steps any way
without turning, at a short even step (`Gait::AIM`, and `Gait::AIM_LOW` crouched); the camera closes in behind
the right shoulder and narrows; a dot marks the middle of the screen.

### 3. The rifle comes to the shoulder

Aiming is a number eased from 0 to 1. As it rises the rifle is carried from its place on the back to the right
shoulder, pointed along the view with its sights up; each hand is put on it (the right at the grip, the left ahead
on the guard) and each arm solved from shoulder to hand with the elbow down and out; the trunk follows the eyes a
little. At 0 the rifle is its bone's again.

### 4. Sidesteps do not cross

Going sideways, each foot's time on the ground is shifted out to its own side, so the feet step apart and together.

---

## Consequences

**Positive:**
- The controls of a third-person shooter: look, move, hold to aim, strafe while aiming.
- One rifle, one pose function: no separate "aiming" clips or model.

**Negative / watch out for:**
- Nothing is fired: there is no shot, recoil or hit (roadmap P2.4).
- The rifle points along the view from the shoulder, not at the point the dot is on: at close range they differ by
  the camera's offset.
- No aiming lying down; the head does not come down to the sights; hands do not close on the rifle.
- Where the rifle's muzzle and top are on the back at rest is written as two constants, true of this soldier's
  file only.

---

## Sources

- `crates/quiet/src/character.rs`: `look`, `steer`, `follow`; `crates/quiet/src/motion.rs`: `Gait::AIM`,
  `rifle_turn`, `Rig`; test `a_shouldered_rifle_points_along_the_sight_with_its_top_up`
- `/home2/quiet-research/shots/aim-2.jpg` (2026-11-17)
- [ADR 0011](0011-the-body-is-posed-every-frame.md), [ADR 0012](0012-the-body-faces-the-way-it-goes.md)
