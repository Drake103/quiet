# Milestones

_Drafted: 2026-11-17. Live status index: what exists, what is next. Flip a cell here; keep the detail in the linked
doc. Order of work and the **Next up** list: [`roadmap.md`](roadmap.md)._

## Status

| Area | State | Detail |
|---|---|---|
| Project docs, ADR process, guidelines, docs checker and hooks (from berlin, k23, hlk, blocks) | **Done** (2026-11-17) | [CLAUDE.md](../../CLAUDE.md), [writing-docs](../guidelines/writing-docs.md), [coding](../guidelines/coding.md) |
| Foundation: Rust, Bevy pinned exactly; 0.20.1 since 2026-11-17 (compiled unchanged; 14.0 to 15.3 ms a frame against 15.7 on 0.19.1) | **Decided** | [ADR 0001](../adr/0001-rust-and-bevy-0-19-1-as-the-foundation.md), [ADR 0009](../adr/0009-bevy-0-20-1.md) |
| An original game in the genre; no other game's data | **Decided** (Claude) | [ADR 0002](../adr/0002-quiet-is-an-original-game.md) |
| The server owns the world, 30 Hz, on k23's netcode | **Decided** (Claude; for the user to confirm) | [ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md) |
| The simulation is a `bevy_ecs` world apart from the app; parry3d; a baked navmesh | **Decided** (Claude; for the user to confirm) | [ADR 0004](../adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md) |
| The first art and sound: the user's Synty and Ovani packs | **Decided** (Claude; for the user to confirm) | [ADR 0005](../adr/0005-the-first-art-and-sound-are-the-users-own-packs.md) |
| Research folder `/home2/quiet-research`: the four projects surveyed, the Bevy 0.19 crates | **Done** (2026-11-17) | [research](../how-to/research.md), [harvest](harvest.md) |
| The game's design target | **Drafted** (2026-11-17) | [game design](game-design.md) |
| **Phase 0: the workspace** — the skeleton: window, headless, `--frames`, `--screenshot` | **Done** (2026-11-17: first build 4 min 13 s on 8 cores; 90 headless ticks in 0.01 s) | [architecture](../specs/architecture.md), [roadmap](roadmap.md#phase-0--the-workspace-done-2026-11-17) |
| P0.3 The reference character: Synty soldier, Mixamo clips retargeted in Blender, idle + eight-way jog blended in phase, `--lineup`, `--move` | **Done** (2026-11-17: 12 clips converted in 5 s; the soldier moves in the client alone, until P1.2) | [characters](../specs/characters.md), [ADR 0006](../adr/0006-mixamo-clips-retargeted-onto-syntys-rig-at-conversion.md), [make a character](../how-to/make-a-character.md), [animations](animations.md) |
| P0.4 The look and the move set: physical sky, sun shafts, cascades and contact shadows, a filmic grade; a generated valley with a Synty outpost and scattered dry plants; walk, sprint, crouch and crawl generated on the rig; stances and paces; a close shoulder camera | **Done** (2026-11-17: 33 clips; 10,348 props; 15.7 ms a frame in a dev build at 936 × 1014 on the RTX 5060 Ti) | [the look](../specs/look.md), [characters](../specs/characters.md), [ADR 0007](../adr/0007-gaits-are-generated-on-the-rig.md), [ADR 0008](../adr/0008-the-look-is-atmosphere-and-finish-first.md) |
| P0.5 Fidelity: generated sand grain and pebbles, a road, generated grass leaning in the wind, hills dressed to 680 m, clouds, a rifle on the soldier's back, motion blur | **Done** (2026-11-17: 13,963 tufts, 3,499 props; 15.05 ms a frame, as before) | [the look](../specs/look.md), [ADR 0010](../adr/0010-detail-is-generated-and-grass-leans-on-the-cpu.md) |
| P0.6 Procedural animation: the driven soldier posed every frame from a gait's numbers, fitted to the reference recording — run, sprint, crouched run, sneak, kneel, crawl, easing between them, feet on the ground's slope; Blender's gait generator deleted | **Done** (2026-11-17; judged from still frames, not in motion; the body faces the way it goes, ADR 0012) | [characters](../specs/characters.md#motion), [ADR 0011](../adr/0011-the-body-is-posed-every-frame.md), [ADR 0012](../adr/0012-the-body-faces-the-way-it-goes.md) |
| P0.7 Mouse look with the cursor held; aiming on the right button: the rifle shouldered and pointed along the view, arms solved onto it, the body strafing, a close camera and a dot | **Done** (2026-11-17; no shot yet) | [characters](../specs/characters.md#showing-it), [ADR 0013](../adr/0013-the-mouse-looks-and-the-right-button-aims.md) |
| P1.1 The engine (k23's core, Bevy's axes and glam, 30 Hz) | **Next** | [roadmap](roadmap.md#phase-1--the-spine-sixteen-players-on-one-server) |
| P1.2 Collision and the walker | Planned | [roadmap](roadmap.md#phase-1--the-spine-sixteen-players-on-one-server) |
| P1.3 The network (k23's net, berlin's socket and fault link) | Planned | [roadmap](roadmap.md#phase-1--the-spine-sixteen-players-on-one-server) |
| P1.4 Three roles, one binary; the client's mirror | Planned | [roadmap](roadmap.md#phase-1--the-spine-sixteen-players-on-one-server) |
| P1.5 Bots and the soak (16 bots, 250 dummies, real UDP, faults) | Planned | [roadmap](roadmap.md#phase-1--the-spine-sixteen-players-on-one-server) |
| P1.6 The unattended harness and golden runs | Planned | [roadmap](roadmap.md#phase-1--the-spine-sixteen-players-on-one-server) |
| **Phase 1: the spine** | Planned | [roadmap](roadmap.md#phase-1--the-spine-sixteen-players-on-one-server) |
| **Phase 2: a body in the world** (stances, camera, a person, shooting, an outpost patch, takedowns) | Planned | [roadmap](roadmap.md#phase-2--a-body-in-the-world) |
| **Phase 3: the garrison, and the first playtest** | Planned | [roadmap](roadmap.md#phase-3--the-garrison-and-the-first-playtest) |
| **Phase 4: the valley** | Planned | [roadmap](roadmap.md#phase-4--the-valley) |
| **Phase 5: Extraction** | Planned | [roadmap](roadmap.md#phase-5--extraction) |
| **Phase 6: the friends' package** | Planned | [roadmap](roadmap.md#phase-6--the-friends-package) |
| **Phase 7: look, sound and feel** | Planned | [roadmap](roadmap.md#phase-7--look-sound-and-feel) |
| **Phase 8: wider** | Planned | [roadmap](roadmap.md#phase-8--wider) |

## Sources

- [roadmap](roadmap.md), [harvest](harvest.md), [game design](game-design.md)
