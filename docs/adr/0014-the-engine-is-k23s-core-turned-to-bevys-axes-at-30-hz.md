# ADR 0014 — The engine is k23's core, turned to Bevy's axes at 30 Hz

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** Claude, for the user to confirm

---

## Context

ADR 0003 and ADR 0004 decided that Quiet's simulation and netcode start as k23's, and ADR 0009 that what is copied
is ported to `bevy_ecs` 0.20.1 as it is copied, its tests carried. Roadmap P1.1 and P1.2 are that copy for the
engine core, collision and the walker. k23 was read at commit 285263c, read-only.

What stood between k23's code and Quiet, as found on 2026-11-17:

- **Axes.** k23 computes in Unity's left-handed space: Y up, forward +Z, a positive yaw to the right
  (`crates/engine/src/command.rs`, `View`). Quiet is Bevy's: right-handed, Y up, forward −Z.
- **Rate.** k23 ticks 64 times a second; Quiet 30 (ADR 0003 §3). Three of the ported constants count ticks.
- **Libraries.** k23 is on `bevy_ecs` 0.19.1 and glam 0.34, and crosses to parry3d's glam through arrays. Bevy
  0.20.1 builds glam 0.33.12, and so does parry3d 0.31.1, the version k23 uses (through `glamx` 0.3.1): in Quiet
  the simulation and parry3d share one glam.
- **The game in the engine.** k23's engine "names no game type", but its `UserCommand` has a shooter's fields (fire,
  the trigger's count, vault, a prone stance), its `Event` is an enum of shots, bullets' stops, footfalls, strikes
  and bursts, and `engine.rs` and `replicate.rs` run and replicate doors, bullets, ragdolls, animation and things
  dropped and thrown.
- **The map.** `CollisionWorld::new` and `Walker::with_body` read k23's map cache, whose shapes come from another
  game's install (ADR 0002 forbids both the reader and the numbers).

---

## Decision

### 1. What is copied

Into `crates/quiet-engine`, each module's `//!` saying where from and what changed: `engine.rs`, `tick.rs`,
`command.rs`, `spectator.rs`, `event.rs`, `registry.rs`, `replicate.rs`, `replay.rs`, `math.rs`, the casts of
`collision.rs`, the walker of `walker.rs`, and the FNV-1a hash of k23's `crates/cache/src/fnv.rs` (a hash, not a
reader). 36 of k23's tests for them are carried and pass; 3 are new.

### 2. The axes rule

k23's space is mirrored in z, once, in the code:

- A place or direction (x, y, z) is (x, y, −z). Forward is −Z; right stays +X; up stays +Y.
- A turn about an axis in the mirror's plane changes sign: yaw (about Y) and a tilt about X. So a positive yaw turns
  left, as `Quat::from_rotation_y` does, and a `View` is the rotation Bevy's camera has.
- A cross product changes sign, so a triangle's winding is reversed: anticlockwise seen from outside.
- Pitch, heights, speeds and everything measured along a body's own right and forward are unchanged.

In practice the rule lands in three places: `View::forward` and `View::right`; the box's triangles and the height
field's in `collision.rs`; and the carried tests, whose every z and yaw is mirrored. The walker's own sums go
through the view's two directions, and its one cross product makes a line whose sense does not matter, so its code
is k23's unchanged. Nothing converts at run time.

### 3. Thirty ticks a second

Every constant counted in ticks keeps its length in seconds, and says so beside it:

| Constant | k23 (64 Hz) | Quiet (30 Hz) |
|---|---|---|
| `TICK_RATE` | 64 | 30 |
| `TICK` | 15,625,000 ns exactly | 33,333,333 ns, a third of a nanosecond short |
| `MAX_TICKS_PER_FRAME` | 8 (125 ms) | 4 (133 ms) |
| `FINGERPRINT_EVERY` | 64 (a second) | 30 (a second) |
| `STILL_PROBE` | 8 (125 ms) | 4 (133 ms) |

Speeds, accelerations and the eye's duck are per second and unchanged.

### 4. What the port met in the libraries

- **`bevy_ecs` 0.20.1.** One call changed: `World::inspect_entity` yields each component's ID with its info, where
  0.19.1 yielded the info. Everything else compiled as written.
- **One glam.** k23's `to_parry` and `from_parry` are gone: a `Vec3` goes to parry3d as it is.
- **Components are made known when registered.** `Engine::keep`, `send` and `order` now register the component with
  the `World`. The walker's `blockers` queries a world it may not change, and bevy refuses such a query while a
  component it names is unknown to the world; a client's world runs no tick, so it would never learn of one that is
  never sent. The carried prediction test showed it: predicted in a world that had not ticked, a walker went through
  another's body. k23's `blockers` is written the same way; whether k23's clients meet this was not checked.

### 5. The game is taken out of the engine

- `UserCommand` is a view, two movement axes, `Buttons` as bits (sprint, jump, crouch, walk, and a game's own from
  bit 8) and `seen`. k23's up axis is the jump and crouch buttons.
- An `Event` is one shape: a kind and a value its game reads, an entity, a place and a reach. A `Predictor` returns
  nothing and tells what it has to as events.
- The stages keep k23's names and order. The engine's own systems are what is left: remembering places and flying
  spectators in `Start`, walking in `Move`, clearing events in `Pose`.
- Not copied, each for the milestone the harvest gives it: navigation, bullets and the bodies' past, bodies and
  death, ragdolls, animation, footsteps, doors, things dropped and thrown, vaults. Not copied at all: the map cache
  and everything that read it.

### 6. Collision is one mesh from Quiet's own level

A `Level` is triangles, boxes and ground from a height function, baked into one parry3d triangle mesh. Left behind
with the cache: meshes shared between placements and the tree over them, convex hulls, spheres and capsules,
layers, doors' parts, the collider a ray names, hit boxes.

### 7. The walker stands and crouches, at the design's paces

A walker runs unless it holds walk or sprint, standing and crouched, with the design's stand-in numbers; k23's
walked unless it sprinted. Prone, vaults, noclip and the dead are not copied; the body another game's install gave
k23's walker is neither copied nor its numbers used, and the test that walked in it walks in a made-up body.

---

## Consequences

**Positive:**
- The netcode (P1.3) has what it calls: stepping, commands, orders, replicas since a change tick, receiving,
  blending, prediction, the layout hash.
- The risk "k23's code turns wrong in the port" is retired for the engine: the mirrored tests pass, and a test of
  each mirrored thing was seen failing with the mirror undone (the view's yaw, the walker's sideways input).
- One glam across the simulation and parry3d removes a conversion at every cast.

**Negative / watch out for:**
- At 30 Hz a tick moves a sprinting walker 0.2 m. The carried tests pass at that step, but a sweep stops early by up
  to 5 mm at times and a wall costs up to 0.015 m/s along it; the same was measured in the port at 64 Hz, so it is
  k23's, seen more often. Two tolerances in the carried wall test were widened for it.
- A walker's peak overshoots its jump height by 0.06 m (k23's 0.03 m), from stepping at the tick's end velocity.
- hlk's numbers for feel (roadmap P1.2) were not applied: the design's stand-ins are used, and tuning waits for
  play.
- The collision world is a subset of k23's. Placed shapes, a height field a tile and doors must come back with the
  outpost (P2.5), and a ray must name what it hit for shots (P2.4).
- Generic events lose k23's typed fields: a game reads its own bytes, and the wire (P1.3) cannot quantize an
  event's fields by kind.
- k23's `Shown`, events kept across the ticks of one frame for a window, is not carried; a client that runs several
  ticks a frame must collect them itself.
- The engine and k23 now differ; a fix in one is ported by hand to the other.

---

## Sources

- `~/workplace/k23/crates/engine/src/{engine,tick,command,spectator,event,registry,replicate,replay,math,collision,walker}.rs`,
  `~/workplace/k23/crates/cache/src/fnv.rs`, commit 285263c
- `crates/quiet-engine/src/`: the port; `Cargo.toml` (`bevy_ecs`, `glam`, `parry3d`, `postcard`, `thiserror`)
- `Cargo.lock` (2026-11-17): glam 0.33.12 under both `bevy_math` 0.20.1 and `glamx` 0.3.1
- `cargo test -p quiet-engine` (2026-11-17): 39 tests pass; the wall's gap and speed measured by a test printed
  and removed
- [ADR 0002](0002-quiet-is-an-original-game.md), [ADR 0003](0003-the-server-owns-the-world-on-k23s-netcode.md),
  [ADR 0004](0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md), [ADR 0009](0009-bevy-0-20-1.md)
- [engine spec](../specs/engine.md), [harvest](../plans/harvest.md)
