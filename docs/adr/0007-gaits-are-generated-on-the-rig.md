# ADR 0007 — Gaits are generated on the rig

**Date:** 2026-11-17
**Status:** Superseded by ADR 0011
**Deciders:** the user ("build custom animations", 2026-11-17); the method, Claude
**Revises:** ADR 0006 (§1: Mixamo is the source only of what was captured)

---

## Context

The reference character had twelve Mixamo clips: an idle, a jog in eight directions, a jump, a landing, a death
(ADR 0006). The game needs a walk, a sprint, a crouch and a crawl at least
([animations](../plans/animations.md)), and more Mixamo clips need the user's sign-in to download. The user asked
for custom animations, and gave a recording of the genre's reference game to match in feel
(`/home2/quiet-research/notes/reference-video.md`): a low crouched run, a flat crawl, a leaning sprint.

A locomotion cycle is regular enough to compute: feet planted and swung on a schedule, legs solved from hip to
ankle, hips bobbing twice a stride, arms against legs.

---

## Decision

### 1. A gait is numbers

`tools/blender/gait.py` builds a cycle from a period, a stride (how far a planted foot travels back), a duty (the
share of the stride it is planted), a lift, the hips' height, a lean, an arm swing and a heading. The body's speed
follows: stride ÷ (duty × period). So a planted foot does not slide, by construction.

### 2. Poses in world space, keyed by the converter

The generator returns each frame's bone rotations in world space and the hips' place; `character.py` keys them
onto Synty's rig exactly as it keys a retargeted clip, into the same glTF. Legs are solved analytically (two bones,
the knee forward); a crawl is its own pose function.

### 3. What is generated, what is captured

Generated: walk in eight headings, sprint ahead, crouch idle and crouch-walk in eight, prone idle, crawl forward
and backward. Captured (Mixamo): the standing idle, the jog in eight, jump, landing, death. A clip belongs to a
set (`stand`, `walk`, `run`, `sprint`, `crouch`, `prone`) and the game blends within one set at a time, easing
between sets.

### 4. Every cycle must close

The converter refuses a generated clip whose last frame is not its first.

---

## Consequences

**Positive:**
- Any gait the design asks for is a row of numbers, tuned without an animator or a download; speeds and clips
  cannot disagree.
- The user's own character gets the same gaits by naming its bones.

**Negative / watch out for:**
- Computed motion is cleaner than a person's: no weight shift, no overshoot, feet flat. It reads as stylised next
  to the captured jog. Captured clips replace generated ones where it shows.
- One-off actions (takedowns, vaults, carrying) are not cycles and are not generated.
- The generator knows Synty's bone names.

---

## Sources

- `tools/blender/gait.py`, `tools/blender/character.py` (`generate`)
- `/home2/quiet-research/shots/gaits-1.jpg`, `final-3.jpg` (2026-11-17)
- [ADR 0006](0006-mixamo-clips-retargeted-onto-syntys-rig-at-conversion.md)
