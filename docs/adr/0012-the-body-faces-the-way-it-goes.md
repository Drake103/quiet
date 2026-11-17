# ADR 0012 — The body faces the way it goes

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** the user ("can you fix the diagonal run", 2026-11-17); the fix, Claude
**Revises:** ADR 0011 (how the driven soldier is steered; the posing stands)

---

## Context

The driven soldier strafed: its body faced the view's way whatever way it went. A diagonal or sideways run then
leaned the trunk sideways and crossed the legs under a body pointed elsewhere
(`/home2/quiet-research/shots/diag-before.jpg`). In the reference recording the body turns to face the way it runs
and the camera stays where the player put it (`/home2/quiet-research/notes/reference-video.md`).

---

## Decision

1. **The keys ask for a direction relative to the view**; the soldier's velocity over the ground eases toward it.
2. **The body turns to face the way it is asked to go**, the short way round, at the rate its speed eases. Standing
   still it keeps its facing.
3. **The pose is given the velocity in the body's own space**: ahead in a steady run, briefly sideways while the
   body is still turning.
4. **Sprint goes any way**, since any way is ahead of the body.
5. **Strafing is not built.** It returns with aiming (P2.4), when the body must face what it aims at.

---

## Consequences

**Positive:**
- Every direction is the same forward gait, the one fitted to the recording.
- Turning is seen: the body comes round as it changes course.

**Negative / watch out for:**
- Backing away from something while watching it is not possible until aiming.
- The head does not yet turn toward where the view looks when the body faces elsewhere.

---

## Sources

- `crates/quiet/src/character.rs`: `steer`, `facing`, `turned`, `own`; test
  `a_body_faces_the_way_it_goes_and_turns_the_short_way`
- `/home2/quiet-research/shots/diag-before.jpg`, `diag-after.jpg` (2026-11-17)
