# ADR 0004 — The simulation is a bevy_ecs world apart from the app

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** Claude, for the user to confirm

---

## Context

The netcode Quiet starts from (ADR 0003) is written against k23's `Engine`: a `bevy_ecs` 0.19.1 `World` stepped by a
single-threaded schedule of chained stages at a fixed rate, owned by a value that a server thread or a client holds.
berlin's simulation is built the same way (berlin ADR 0002); hlk and blocks instead simulate in the Bevy app's
`FixedUpdate`.

What Quiet's simulation needs:

- **To run without a window or GPU** — the dedicated server, and tests faster than real time.
- **To replay**: the same seed and the same commands give the same run, as hlk's golden runs check.
- **Collision for walking, sight and shots** over a 2 km valley: a terrain heightfield, buildings, props. k23 queries
  parry3d directly (a BVH of 2.4 M triangles built in 0.18 s); blocks uses avian3d, which is a Bevy plugin and needs
  an app; hlk's own collision is a 2 m grid that coarsens past 256 m and has no heightfield (hlk ADR 0192: "cells,
  not an open world").
- **Paths across the valley**: hlk's nav grid stops at about 1.6 km square and berlin's grid would allocate about
  112 MB a search at 1 m cells over 4 km (projections, `/home2/quiet-research/notes/harvest-*.md`). k23 searches a
  baked navmesh (`navigation.rs`) but has no baker; `rerecast` 1.0, a Rust port of Recast with no Bevy dependency,
  bakes one.

---

## Decision

### 1. A world of its own

The simulation is a `bevy_ecs` `World` stepped by its own schedule of chained stages on one thread, 30 times a second
(k23's `Engine`). It knows no window, renderer, audio device or input device, and reads no clock: only its ticks
advance it.

### 2. The server holds one; so does each client

The server's is the truth. A client's holds the snapshots applied and its own character predicted. The client's Bevy
app mirrors the simulation's entities into drawn ones every frame (k23's `viewer/src/link.rs`), interpolating, and
never writes the simulation.

### 3. Collision is parry3d's; the walker is kinematic

Static geometry in parry3d's BVH, the terrain as heightfield tiles, queried for walking, sight, hearing and shots
(k23's `collision.rs`). Characters move by a kinematic walker that is a pure function of state, command and step
(k23's walker, tuned with hlk's numbers for feel). rapier3d only where bodies fall and things are thrown.

### 4. Navigation is a baked navmesh

The region's navmesh is baked by `rerecast` from its collision, in the tools, and searched by k23's `navigation.rs`.

### 5. Bevy's glam inside

The simulation computes in the glam Bevy 0.19.1 uses (0.32). parry3d's and rapier3d's types convert in the modules
that call them.

---

## Consequences

**Positive:**
- The dedicated server and every simulation test run without Bevy's app; one thread and one stage order make a run
  repeatable from its seed and commands.
- k23's engine, net, server and match code copy across with their tests.

**Negative / watch out for:**
- A client holds two worlds and a mirror between them; avian3d and other app plugins cannot run in the simulation.
- One thread: 250 guards must fit a tick's budget, so guards far from every player think less often.
- k23's walker and collision are left-handed and must be turned to Bevy's axes once, under tests, when copied.

---

## Sources

- `/home2/quiet-research/notes/harvest-k23.md`, `harvest-hlk.md`, `harvest-berlin.md`, `harvest-blocks.md`
  (2026-11-17)
- `~/workplace/k23/crates/engine/src/{engine,tick,collision,navigation}.rs`, `~/workplace/k23/crates/viewer/src/link.rs`
- `~/workplace/berlin/docs/adr/0002-a-deterministic-simulation-apart-from-the-bevy-app.md`
- [ADR 0003](0003-the-server-owns-the-world-on-k23s-netcode.md)
