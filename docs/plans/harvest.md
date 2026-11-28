# Harvest

_Drafted: 2026-11-17. What Quiet copies from the user's own projects (`~/workplace/{k23,hlk,blocks,berlin}`), from
where, and at which milestone of the [roadmap](roadmap.md). From read-only surveys of the four, kept in
`/home2/quiet-research/notes/harvest-*.md`; LOC are `wc -l` as of 2026-11-17 and include tests where noted._

**How a subsystem is copied** ([research](../how-to/research.md#the-four-earlier-projects)): read its spec and code,
copy the files with their tests, cut what ties them to their game, turn k23's left-handed axes and glam 0.34 to
Bevy's (ADR 0004), and say where it came from (project, path, commit) in the module's `//!` doc. From then on it is
Quiet's code. Never copied: any project's importer or reader of another game's data, or anything derived from it
([ADR 0002](../adr/0002-quiet-is-an-original-game.md)).

## By milestone

| When | Quiet part | From | Paths in that project | LOC | How |
|---|---|---|---|---|---|
| P1.1 **done** | Engine: tick, stages, commands, events, registry, replication, prediction, recordings | k23 | `crates/engine/src/{engine,tick,command,spectator,event,registry,replicate,replay,math}.rs`, `crates/cache/src/fnv.rs` | 3,025 | copied 2026-11-17 into `crates/quiet-engine` (2,155 lines): axes, one glam, 30 Hz, the shooter's command fields and events out ([ADR 0014](../adr/0014-the-engine-is-k23s-core-turned-to-bevys-axes-at-30-hz.md)) |
| P1.2 **done** | Collision queries (parry3d BVH) | k23 | `crates/engine/src/collision.rs` | 1,385 | copied 2026-11-17 (320 lines): the ray cast and the capsule sweep over one mesh baked from Quiet's `Level`; placed shapes, doors and hit boxes left for P2.4 and P2.5 |
| P1.2 **done** | Walker | k23 | `crates/engine/src/walker.rs` | part of 3,516 | copied 2026-11-17 (1,133 lines with its tests): standing and crouched, walk, run, sprint, jump; the design's stand-in numbers, hlk's not applied |
| P1.3 **done** | Netcode: wire, sessions, snapshots, relevancy, prediction, interpolation, loopback | k23 | `crates/net/src/{wire,state,server,client,loopback}.rs`, `crates/net/tests/{loopback,sessions,capacity}.rs` | 3,303 + 2,962 tests | copied 2026-11-17 into `crates/quiet-net` (2,349 lines with `told.rs`, and 1,364 of tests): the engine's one event, 30 Hz, every list bounded; `shots.rs`, `history.rs`, `demo.rs` and the tests of them left out ([ADR 0015](../adr/0015-the-network-is-k23s-sessions-with-berlins-socket-and-faults.md)) |
| P1.3 **done** | UDP socket | berlin | `crates/net/src/udp.rs` | 72 | copied 2026-11-17 as it is (`udp.rs`, 66 lines) |
| P1.3 **done** | Fault link (latency, jitter, loss, duplication from a seed) | berlin | `crates/net/src/fault.rs`, `crates/sim/src/random.rs` | 333 | copied 2026-11-17 as they are (`fault.rs`, `random.rs`, 285 lines); the loopback draws from the same generator |
| P1.3 **done** | Socket thread stamping arrivals | berlin | `crates/net/src/client.rs` (`Connection`, `carry`) | ~125 | copied 2026-11-17 (`connection.rs`, 118 lines); the sessions do not read the stamps yet |
| P1.3 **done** | Build hash (other builds refused) | berlin | `crates/sim/build.rs` | 49 | copied 2026-11-17 (`build.rs`, 49 lines): hashes the net's and the engine's sources |
| P1.4 **done** | Host and serving thread | k23 | `crates/server/src/lib.rs`, `crates/server/tests/host.rs` | 381 + 243 tests | copied 2026-11-17 into `crates/quiet-server` (`host.rs`, `serving.rs`, 334 lines; `tests/host.rs`, 186): the valley for a raid, a walker at a seat's spawn point for a match's placing, berlin's socket; the match, the demo, the host's own player, the dedicated server's `main.rs` and `args.rs` (517 lines) left out ([ADR 0016](../adr/0016-one-valley-for-both-ends-hosted-by-k23s-host.md)) |
| P1.4 | The client's mirror of the sim world | k23 | `crates/viewer/src/link.rs` | — | copy+adapt into Bevy entities |
| — | Commands and the action map | hlk | `crates/hlk-engine/src/usercmd.rs`, `crates/hlk/src/actions.rs` | ~300 | not copied: the command's shape is the engine's (ADR 0017) |
| P1.4 | Folders named in one file (`paths.toml`) | berlin | `crates/cache/src/paths.rs` | 138 | copy as-is, when the server has a folder to name: it reads no file yet |
| P1.5 **done without it** | Network test harness (fake network, freezes, clock drift, child processes) | berlin | `crates/net/tests/harness/mod.rs`, `crates/net/tests/programs/mod.rs` | 548 | not copied: the soak's bots are in its own process, each on a `Connection`'s thread through a `Link` ([server](../specs/server.md#the-soak)); copy it if a soak of separate processes, a frozen client or a drifting clock is wanted |
| P1.6 | Unattended runs and scripted input | hlk | `crates/hlk-engine/src/unattended.rs`, `hlk-fps` `input::ScriptStep` | ~280 | copy as-is |
| P1.6 | Golden runs | hlk | `crates/hlk-tools/src/bin/hlk-golden.rs`, `lib.rs` | part of 812 | copy+adapt |
| P1.6 | Script commands | blocks | `crates/blocks/src/{script,unattended}.rs` | 1,740 | copy+adapt the parser and the commands that apply |
| P1.6 | Console (`+` statements, `exec`, `wait`) | hlk | `crates/hlk-engine/src/{console,console_ui,actions,printf}.rs` | 1,444 | copy+adapt |
| P2.1 | Vault and climb | k23 | `crates/engine/src/walker/vault.rs` | — | copy+adapt |
| P2.3 | Foot placement, two-bone reach | blocks | `crates/blocks/src/legs.rs` (`reach`, `Gait`) | 743 | copy+adapt |
| P2.1 | A client's own steps heard as it predicts them | k23 | `crates/net/src/shots.rs` (`tread`, `match_trodden`) | part of 360 | copy+adapt onto `told.rs` |
| P2.4 | Shots, lag compensation, hit history | k23 | `crates/engine/src/{bullet,past}.rs`, `crates/net/src/shots.rs`, `crates/net/tests/shooting.rs` | part of 2,143 + 360 | copy+adapt: darts |
| P2.4 | Hit volumes per stance | hlk | `crates/hlk-combat/src/{lagcomp,event}.rs` | 217 | design reference |
| P2.5 | Doors | k23 | `crates/engine/src/door.rs` | part of 2,143 | copy+adapt |
| P2.5 | Props made by script, with collision | blocks | `tools/blender/{ktx2,solids}.py`; `{props,textures,sets,library}.py` | ~2,100 | copy; adapt to metres |
| P2.6 | Ragdolls; thrown and dropped things | k23 | `crates/engine/src/{ragdoll,thrown,dropped,body}.rs` | 944 + part of 2,143 | copy+adapt; carrying is new |
| P3.1 | NPC core: `Brain`, beliefs, squads, spawner, patrols | hlk | `crates/hlk-combat/src/npc/{base,brain,world,mod,squads,spawner,scripted,inputs,field,tiers,classes}.rs` | ~7,200 | copy+adapt onto the engine, as k23's operators did |
| P3.1 | Factions as data | hlk | `crates/hlk-combat/src/{factions,sides}.rs` | 654 | copy as-is |
| P3.2 | Sound propagation (straight through walls, or round by the navmesh) | k23 | `crates/audio/src/propagation.rs` | 341 | copy as-is; run on the server for guards |
| P3.2 | The sound table feeding both ears and guards' hearing | hlk | `crates/hlk-fps/src/{effects,ambience}.rs` | 1,252 | copy+adapt |
| P3.5 | Navmesh search | k23 | `crates/engine/src/navigation.rs` | 913 | copy+adapt; baked by `rerecast` |
| P3.5 | Crowd steering and spatial buckets | berlin | `crates/sim/src/{steering,buckets}.rs` | 740 | copy+adapt (fixed point kept or turned to f32: decided then) |
| P3.5 | Cover points along edges | hlk | `crates/hlk-engine/src/physics/cover_map.rs` | part of 1,419 | copy+adapt onto the navmesh |
| P3.6 | Staggered budgets, cheap-first sight checks | berlin, k23 | berlin `crates/sim/src/combat.rs`; k23 `crates/tarkov/src/fight.rs` (`sighted`) | — | design reference |
| P3.6 | AI gizmos panel (F9) and console command | k23 | `crates/viewer/src/{gizmos,panel}.rs` | part of 2,860 | design reference, on Bevy's `Gizmos` |
| P3.7 | Packaging: Linux, Windows by cargo-zigbuild, macOS | blocks | `packaging/package.sh`, `PLAY.txt` | 99 | copy+adapt; a server target added |
| P3.7 | Options, UI kit, controls, render scale | blocks | `crates/blocks/src/{options,ui,icons,controls,graphics}.rs` | 2,768 | copy+adapt |
| P3.7 | Play guide (ports, firewall, Tailscale) | k23 | `docs/how-to/playtest.md` | — | copy+adapt |
| P3.7 | Exits and extracting | k23 | `crates/modes/src` | part of 1,955 | copy+adapt |
| P4.2 | Editor's shape: edits as functions, a script of them, a window | berlin | `crates/builder/src/{lib,main}.rs` | 1,443 | copy the shape; Quiet's own map model |
| P4.3 | Heightfield colliders and meshes built off the main thread | blocks | `crates/blocks/src/store.rs` | — | design reference |
| P4.4 | Time of day: sun and moon, replicated | k23 | `crates/tarkov/src/time_of_day.rs` | 351 | copy+adapt |
| P4.6 | A commander's structure: concerns over one plan | berlin | `crates/ai/src/lib.rs` (`Ai::think`, `Plan`) | 2,654 | design reference |
| P5.1 | Lobby: presence, rooms, teams, credentials, chat | berlin | `crates/net/src/lobby.rs`, `crates/viewer/src/shell/lan.rs` | ~950 | copy+adapt |
| P5.1 | Lobby flow: knock, lineup, start when loaded | blocks | `crates/blocks/src/menu/lobby.rs` | 988 | design reference |
| P5.2 | Match: teams, choosing, deploying, extraction, scoreboard, kill feed | k23 | `crates/modes/src`, `crates/modes/tests/matches.rs` | 1,955 + 849 | copy+adapt |
| P5.5 | Observer cameras (follow, behind, free) | blocks | `crates/blocks/src/camera.rs` | 758 | copy+adapt |
| P6.1 | Voice: capture, jitter buffer, spatial playback | blocks | `crates/blocks/src/voice.rs` | 814 | copy+adapt: Opus, routed on the server |
| P6.2 | Text chat | blocks | `crates/blocks/src/chat.rs` | 182 | copy+adapt: squad and all |
| P6.5 | Static Linux server build | berlin | `.cargo/config.toml` (musl, `rust-lld`) | — | copy |
| P6.6 | Crash logs kept | blocks | `crates/blocks/src/lib.rs` (`keep_crashes`) | — | copy |
| Later | Sending custom maps | berlin | `crates/net/src/files.rs` | 293 | copy as-is |
| Done | Docs checker and hooks | berlin | `tools/docs/{check,hooks}.py`, `.claude/settings.json` | 296 | copied 2026-11-17 |
| Done | ADR template, writing guide, lints, formatting | berlin, k23, blocks, hlk | `docs/adr/0000-template.md`, `docs/guidelines/writing-docs.md`, `clippy.toml`, `rustfmt.toml`, `.editorconfig` | — | copied 2026-11-17 |

## Not copied, and why

| What | From | Why not |
|---|---|---|
| Lockstep, its resyncs, host takeover | blocks, berlin | Quiet's server owns the world (ADR 0003) |
| hlk's netcode and protocol | hlk | k23's is the same model, generic and measured at sixteen; hlk's sends everything to everyone |
| hlk's collision world and nav grid at valley scale | hlk | A 2 m grid that coarsens past 256 m; a grid of ~1.6 km at most |
| berlin's grid pathfinding for the valley | berlin | ~112 MB a search at 1 m over 4 km (projection) |
| blocks' chunked ground | blocks | A voxel grid at toy scale, no levels of detail |
| k23's renderer, mixer, cache formats | k23 | Bevy draws and plays; the cache is shaped by another game's data |
| Demos and a killcam's history | k23 | `crates/net/src/{demo,history}.rs`: no replay is planned; copy them if one is |
| Saves | hlk | A round is not saved |
| Every importer | all | ADR 0002 |

## Sources

- `/home2/quiet-research/notes/harvest-k23.md`, `harvest-hlk.md`, `harvest-blocks.md`, `harvest-berlin.md`
  (2026-11-17)
