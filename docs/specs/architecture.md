# Architecture

_Drafted: 2026-11-17. The system as it stands. Start here; the shape it grows into is the
[roadmap's](../plans/roadmap.md#the-shape-it-grows-into)._

## The workspace

One cargo workspace, `crates/*`, on Bevy `=0.20.1` ([ADR 0009](../adr/0009-bevy-0-20-1.md)).
Five crates so far:

| Crate | Binary | What it is |
|---|---|---|
| `quiet` (`crates/quiet`) | `quiet` | The game's program. For now the skeleton below and the reference character ([characters](characters.md)) |
| `quiet-world` (`crates/quiet-world`) | — | The valley's ground as a function of place, which the server walks on and the game's program draws ([the look](look.md#the-ground)); it depends on glam alone |
| `quiet-engine` (`crates/quiet-engine`) | — | The simulation's engine: a `bevy_ecs` world apart from the app, its tick, commands, replication, prediction, collision and walker ([engine](engine.md)). The game's program does not use it yet |
| `quiet-net` (`crates/quiet-net`) | — | The netcode over the engine: the wire, a server and a predicting client, a simulated network, the UDP socket and its thread ([network](network.md)). The game's program does not use it yet |
| `quiet-server` (`crates/quiet-server`) | `quiet-soak` | The valley hosted over UDP: the world both ends make, the host and its serving thread, dummies, bots and the soak ([server](server.md)). The game's program does not use it yet |

`cargo run`, `cargo build` and `cargo test` alone mean the game's crate; `--workspace` means all five.

```mermaid
flowchart TD
    world["quiet-world: the ground"]
    engine["quiet-engine: the simulation"]
    net["quiet-net: the netcode"]
    server["quiet-server: host, serving thread, dummies, bots, soak"]
    client["quiet: the game's program"]
    world --> server
    engine --> net
    net --> server
    world --> client
```

Builds go to `/home2/quiet-research/target` (`CARGO_TARGET_DIR`,
[toolchain](../how-to/build-and-toolchain.md)). Assets are in `assets/`, found from the source tree (`ASSETS`);
`tools/blender/` holds the Blender scripts that make them.

## The skeleton

`crates/quiet/src/main.rs` builds one Bevy app from the command line (`Args`):

- **Windowed** (the default): Bevy's default plugins; the sky, sun and camera's finish and the ground with its
  props ([the look](look.md)), a stand-in for the region; and the reference character, its body posed every frame, driven or in a
  lineup of its captured clips ([characters](characters.md)).
- **Headless** (`--headless`): no window and no GPU: Bevy's minimal plugins and its log, as a dedicated server will
  run. Without `--frames` the loop waits a tick between updates rather than spinning a core.

Either way the fixed schedule ticks at `TICK_HZ`, 30 a second ([ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md)),
and `count_tick` counts the ticks in `Ticks`.

**Unattended runs.** `--frames N` ends a run after N: headless, N ticks, every update exactly one
(`TimeUpdateStrategy::FixedTimesteps(1)`), as fast as the machine; in a window, N frames in real time, counted once
this player's soldier is in the game or the lineup has loaded ([the client](client.md#unattended)). At the end
`end_run` logs `ran N ticks, X ms a frame` (the second half of the run timed, a window drawing without waiting for
the screen) and leaves. `--screenshot <file.png>` (a window, with `--frames`) saves the last frame first: the
render plugin compiles its pipelines synchronously, so nothing is left out of the picture.
`an_unattended_run_ends_on_its_last_tick` tests the headless run's length.

Measured 2026-11-17 on the user's machine (8 cores, RTX 5060 Ti, Wayland): the first build 4 min 13 s on Bevy 0.19.1 (6 min 22 s on 0.20.1, the machine shared with another build); 90
headless ticks in 0.01 s.

## What is not built

Everything past P1.5 of the [roadmap](../plans/roadmap.md), and the client half of P1.4: the program joined to a
server and running on the engine's world
([ADR 0004](../adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md), [engine](engine.md),
[server](server.md)), the garrison, the valley, the modes. The skeleton's fixed schedule is a stand-in for the simulation's own; the ground
is a stand-in for the region. A build run away from the repository finds no assets: packaging (roadmap P3.7)
puts them beside the binary. A wgpu validation message about a swapchain image's layout is printed once on
the first frame of a windowed debug run; it comes from wgpu, not from Quiet, and changes nothing drawn.

## Sources

- `crates/quiet/src/main.rs`: `Args`, `app`, `count_tick`, `end_run`, `TICK_HZ`, `ASSETS`, `parse_move`
- `/home2/quiet-research/shots/skeleton.png` (2026-11-17): the test ground as first drawn
