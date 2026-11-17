# ADR 0001 — Rust and Bevy 0.19.1 as the foundation

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** the user ("Use Rust bevy", 2026-11-17); the version, Claude

---

## Context

The user asked for the game in Rust on Bevy, and for subsystems to be copied from their earlier projects where
that saves work. Three of those run on Bevy 0.19.1, pinned exactly: hlk and blocks as a full Bevy app, berlin as a
Bevy client over a `bevy_ecs` simulation; k23 runs `bevy_ecs` 0.19.1 alone under its own wgpu renderer. Bevy
0.20.0 came out on 2026-10-08; each of those projects records taking it up as a deliberate step, not drift.

Every crate Quiet is likely to want has a release for 0.19 (crates.io's index, 2026-11-17): avian3d 0.7.0,
lightyear 0.30.1, bevy_replicon 0.44.3, bevy_egui 0.42.0, bevy_landmass 0.12.1, bevy_rerecast 0.5.0,
vleue_navigator 0.16.0, bevy_enhanced_input 0.26.0, bevy_seedling 0.8.0, bevy_hanabi 0.19.0,
bevy_mod_outline 0.13.1.

---

## Decision

1. **Rust stable, edition 2024, one cargo workspace**, `crates/*`, with the lints, `clippy.toml` and `rustfmt.toml`
   the user's other projects use.
2. **Bevy pinned to `=0.19.1`**, with its default features. Moving to 0.20 is a commit of its own, taken when a
   reason appears (a crate Quiet needs, a fix), with every crate that follows Bevy's version moved with it.
3. **The workspace's profiles are hlk's**: dependencies optimised in dev, our code lightly, line tables only.

---

## Consequences

**Positive:**
- Code copied from hlk, blocks and berlin compiles against the same Bevy, ECS, glam and wgpu; k23's
  `bevy_ecs` code sees the same ECS.
- Every candidate crate for physics, netcode, navigation, input, audio and UI has a 0.19 release.

**Negative / watch out for:**
- Fixes and features that land only in 0.20 and later are not available until the upgrade, and the ecosystem's
  newest releases (lightyear 0.31, avian3d 0.8) are on 0.20.
- The upgrade, when it comes, touches every Bevy-facing module at once.

---

## Sources

- `~/workplace/blocks/Cargo.toml`, `~/workplace/hlk/Cargo.toml`, `~/workplace/berlin/Cargo.toml`,
  `~/workplace/k23/Cargo.toml`: the pins and the profile
- crates.io's sparse index, read 2026-11-17: the releases for Bevy 0.19
- `/home2/quiet-research/notes/bevy-0.19-crates.md`: the survey
