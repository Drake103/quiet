# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

**Quiet** is an original open-world co-op stealth game for 1 to 16 players, in Rust on Bevy 0.20.1
([ADR 0009](docs/adr/0009-bevy-0-20-1.md)). Squads cross a guarded valley; the garrison
sees, hears, radios its command posts and searches. The flagship mode, **Extraction**, is the user's: "4 of 4 player
teams trying to extract a certain person on the map" (2026-11-17); **Operation** is the same valley played together
against the garrison ([game design](docs/plans/game-design.md)). It is played with friends: one hosts, or a
dedicated server runs.

Quiet is built the way the user's other projects are — k23, blocks, hlk and berlin in `~/workplace/`, all on Bevy
0.19.1 — and copies their subsystems where that saves work, porting each to 0.20.1 as it is copied ([harvest](docs/plans/harvest.md)): k23's engine, netcode, match layer and
sound propagation; hlk's NPC brains and senses, harness and golden runs; blocks' voice, chat, options, packaging and
Blender pipeline; berlin's sockets, fault injection, lobby and docs tooling.

[`docs/plans/milestones.md`](docs/plans/milestones.md) is the live status. Read it, and the **Next up** section of
[`docs/plans/roadmap.md`](docs/plans/roadmap.md), at the start of every session.

## Ground rules (non-negotiable)

- **Quiet is original.** No other game's data, names, characters, maps, art, music or code, read or shipped; never
  import from a game install, and never copy any project's importer. Mechanics of the genre are fair game, named in
  plain words ([ADR 0002](docs/adr/0002-quiet-is-an-original-game.md)).
- **The server owns the world.** Clients send commands, predict only their own character, and draw the rest from
  snapshots ([ADR 0003](docs/adr/0003-the-server-owns-the-world-on-k23s-netcode.md)). The simulation is a `bevy_ecs`
  world apart from Bevy's app, one thread, 30 ticks a second, changed only by ticks
  ([ADR 0004](docs/adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md),
  [coding](docs/guidelines/coding.md#the-simulation)).
- **The netcode is proven before the game is built on it**, with bots and numbers
  ([roadmap](docs/plans/roadmap.md#how-the-work-is-ordered)).
- **Research and builds live outside the repository**, in `/home2/quiet-research/` (notes, shots, traces, the
  `target` folder) ([research](docs/how-to/research.md)). Asset packs' source files are never committed
  ([ADR 0005](docs/adr/0005-the-first-art-and-sound-are-the-users-own-packs.md)).
- **Do not publish.** No pushing to public remotes or sharing builds or files without the user asking. Commit only
  when the user asks.

## Build and run

Toolchain, system libraries and every command: [`docs/how-to/build-and-toolchain.md`](docs/how-to/build-and-toolchain.md);
what proves a change done: [`docs/how-to/verify.md`](docs/how-to/verify.md).

```bash
export CARGO_TARGET_DIR=/home2/quiet-research/target   # /workplace is short of room
cargo build                                    # first build compiles Bevy: ~4 minutes
cargo run                                      # the soldier at the outpost: mouse looks, WASD, C crouch, Z prone,
#   Shift sprint, Alt walk, right button aims and strafes, Escape frees the cursor
cargo run -- --host                            # the same, hosting for friends on UDP 28770 (--dummies 12: company)
cargo run -- --join 192.168.1.20               # join a friend's game; cargo run -- --headless --host: a dedicated server
cargo run -- --headless --frames 90            # unattended, no window: logs `ran 90 ticks`, exits 0
cargo run -- --frames 60 --screenshot /home2/quiet-research/shots/x.png   # look at it
cargo run -- --lineup --frames 20 --screenshot /home2/quiet-research/shots/lineup.png   # every clip of the character
cargo run -- --move 0,1 --stance crouch --orbit 90 --frames 104 --screenshot /home2/quiet-research/shots/crouch.png
#   a fixed input (right, forward), a stance (stand, crouch, prone), a pace (walk, run, sprint) and the camera
#   round the soldier (90: from its right side) instead of the keys (--aim: the rifle shouldered); the log's `X ms a frame` is the run's second half
blender -b --factory-startup -P tools/blender/character.py -- --synty ~/workplace/synty \
    --clips /home2/quiet-research/sources/mixamo --out assets/characters   # remake the character (5 s)
blender -b --factory-startup -P tools/blender/props.py -- --synty ~/workplace/synty --out assets/props   # the props
cargo test --workspace && cargo clippy --workspace --all-targets && cargo fmt --all   # every crate, not only the game
cargo run --release -p quiet-server --bin quiet-soak -- --bots 16 --dummies 250 --seconds 600 --link 25/10/20/0
#   the soak: a server, its dummies and 16 bots over UDP for ten minutes, each link a 50 ms round trip, up to 10 ms
#   more each way, 2% lost (loss is per thousand); a line a measure, and exit 0 when nobody dropped, no client was
#   sent over 36,000 B/s and the tick's p99 was within 10 ms
python -I tools/docs/check.py                  # prints nothing when the docs agree with the code
```

## Repository layout

| Path | Holds |
|---|---|
| `crates/quiet` | The game's program: for now the skeleton ([architecture](docs/specs/architecture.md)) and the reference character ([characters](docs/specs/characters.md)) on a lit ground with props ([the look](docs/specs/look.md)) |
| `crates/quiet-world` | The valley's ground as a function of place (height, road, grass, noise), which the server walks on and the client draws ([the look](docs/specs/look.md#the-ground)); glam alone |
| `crates/quiet-engine` | The simulation's engine, k23's core ported: a `bevy_ecs` world ticked 30 times a second from commands, the registry, replication, prediction, recordings, collision and the walker ([engine](docs/specs/engine.md)); the server runs on it, the game's program not yet |
| `crates/quiet-net` | The netcode, k23's net ported with berlin's sockets: the wire, a server and a predicting client as state machines, snapshots to a 1,200 B datagram a tick, events, a seeded loopback, the UDP socket, its thread and its fault link ([network](docs/specs/network.md)); the server and its bots drive it, the game's program not yet |
| `crates/quiet-server` | The valley hosted, k23's host ported: the world both ends make, a `Host` that lets up to 16 players in as walkers, `Serving` (the host on its own thread), dummies, a `Bot`, and the soak with its binary `quiet-soak` ([server](docs/specs/server.md)) |
| `assets/` | What the game loads; `*.glb` through git-lfs, made by `tools/blender/` |
| `tools/blender` | Headless Blender scripts: `character.py` makes the soldier ([make a character](docs/how-to/make-a-character.md)); `props.py` the outpost's props |
| `tools/docs` | `check.py` (the docs against the code) and `hooks.py` (Claude Code's hooks), from berlin |
| `.claude/settings.json` | The hooks: a commit refused while the docs drift; a session asked once to update a spec |
| `docs/` | Everything written down. See **Docs** below |

Crates are created when work reaches them ([the shape it grows into](docs/plans/roadmap.md#the-shape-it-grows-into)).

## Docs

| Path | Holds |
|---|---|
| [`docs/plans/milestones.md`](docs/plans/milestones.md) | **Live status index.** Flip a cell here; keep detail in the linked doc |
| [`docs/plans/roadmap.md`](docs/plans/roadmap.md) | Phases, done tests, risks, open decisions, and the **Next up** list a session starts from |
| [`docs/plans/game-design.md`](docs/plans/game-design.md) | The game built toward: modes, a round, the player, the garrison, the valley, the numbers |
| [`docs/plans/harvest.md`](docs/plans/harvest.md) | What is copied from k23, hlk, blocks and berlin, from where, at which milestone |
| [`docs/plans/animations.md`](docs/plans/animations.md) | Every clip a person needs, what each must do, which exist |
| [`docs/specs/`](docs/specs) | **Current truth** about our code. Rewritten in place; carries no history |
| [`docs/adr/`](docs/adr) | **Architecture Decision Records.** One decision each, numbered, never edited after they land |
| [`docs/how-to/`](docs/how-to) | [Toolchain](docs/how-to/build-and-toolchain.md), [verification](docs/how-to/verify.md), [research](docs/how-to/research.md), [make a character](docs/how-to/make-a-character.md) |
| [`docs/guidelines/`](docs/guidelines) | [`coding.md`](docs/guidelines/coding.md), [`writing-docs.md`](docs/guidelines/writing-docs.md) |

**On drift, the code wins over any doc, and a spec wins over this file.** Flag stale docs when you hit them and fix
them in the same change.

## Decisions so far

- [ADR 0001](docs/adr/0001-rust-and-bevy-0-19-1-as-the-foundation.md): Rust and Bevy, pinned exactly (the version revised by ADR 0009)
- [ADR 0002](docs/adr/0002-quiet-is-an-original-game.md): an original game; no other game's data
- [ADR 0003](docs/adr/0003-the-server-owns-the-world-on-k23s-netcode.md): the server owns the world at 30 Hz, on
  k23's netcode (for the user to confirm)
- [ADR 0004](docs/adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md): the simulation is a
  `bevy_ecs` world apart from the app; parry3d; a baked navmesh (for the user to confirm)
- [ADR 0005](docs/adr/0005-the-first-art-and-sound-are-the-users-own-packs.md): the first art and sound are the
  user's Synty and Ovani packs (for the user to confirm)
- [ADR 0006](docs/adr/0006-mixamo-clips-retargeted-onto-syntys-rig-at-conversion.md): Mixamo clips retargeted onto
  Synty's rig at conversion, played in place, blended in phase
- ADR 0007 (gaits generated in Blender): superseded by ADR 0011
- [ADR 0008](docs/adr/0008-the-look-is-atmosphere-and-finish-first.md): the look is atmosphere and finish first,
  on Bevy's own renderer (for the user to confirm)
- [ADR 0009](docs/adr/0009-bevy-0-20-1.md): Bevy 0.20.1; what is copied from the 0.19.1 projects is ported as it is copied
- [ADR 0010](docs/adr/0010-detail-is-generated-and-grass-leans-on-the-cpu.md): the ground's grain, the road and the grass are
  generated; grass near the eye leans in the wind on the CPU, until P4.3
- [ADR 0011](docs/adr/0011-the-body-is-posed-every-frame.md): the driven soldier's body is posed every frame from a gait's
  numbers (`crates/quiet/src/motion.rs`), fitted to the reference recording; no clips for locomotion
- [ADR 0012](docs/adr/0012-the-body-faces-the-way-it-goes.md): the body turns to face the way it goes
- [ADR 0013](docs/adr/0013-the-mouse-looks-and-the-right-button-aims.md): the mouse looks without a button; the right button aims:
  the rifle shouldered, the body strafing
- [ADR 0014](docs/adr/0014-the-engine-is-k23s-core-turned-to-bevys-axes-at-30-hz.md): the engine is k23's core, mirrored in z to
  Bevy's axes, at 30 Hz, its game taken out; collision is one mesh from Quiet's own level (for the user to confirm)
- [ADR 0015](docs/adr/0015-the-network-is-k23s-sessions-with-berlins-socket-and-faults.md): the network is k23's sessions at 30 Hz
  with berlin's socket, socket thread, fault link and build hash; packets bounded as they are read; the near that do
  not fit a snapshot take their turn with the rest (for the user to confirm)
- [ADR 0016](docs/adr/0016-one-valley-for-both-ends-hosted-by-k23s-host.md): the ground is one crate both ends
  compute; the server is k23's host and serving thread on it, with dummies, bots and a soak in one process; a
  walker that stands still stays put to the bit, so it costs a snapshot nothing (for the user to confirm)
- [ADR 0017](docs/adr/0017-the-window-plays-through-a-session-whatever-its-role.md): the window always plays through a
  session: alone on its own host, hosting, or joined; a dedicated server is `--headless --host`

## ADR process

Decisions with real trade-offs get an ADR in [`docs/adr/`](docs/adr), `NNNN-kebab-title.md`, numbered from the
highest existing file, starting from [`0000-template.md`](docs/adr/0000-template.md). **ADRs are never edited after
they land.** To change one, write a new ADR with `**Supersedes:**` or `**Revises:**`, and flip the old one's status
line (the only edit ever allowed). Once a decision has an ADR, specs state the outcome and link to it. Full rules:
[`docs/guidelines/writing-docs.md`](docs/guidelines/writing-docs.md).

## Session workflow

1. **Start:** read `milestones.md` and the roadmap's **Next up**. Check `git log --oneline | head` for what the last
   session did.
2. **Work in small, verified steps.** When copying from another project, read its spec and code first and carry its
   tests ([harvest](docs/plans/harvest.md)). Follow [`docs/guidelines/coding.md`](docs/guidelines/coding.md). See it
   working before calling it done ([verify](docs/how-to/verify.md)).
3. **End:** update the milestones cell, the roadmap's **Next up**, any spec the change touched, and add ADRs for
   decisions made; `python -I tools/docs/check.py` prints nothing (the hooks refuse a commit while it does, and ask
   once when code changed without a spec). Commit only when the user asks.

## Sources

- [`docs/adr/`](docs/adr): ADRs 0001–0017
- `~/workplace/berlin/CLAUDE.md`, `~/workplace/hlk/CLAUDE.md`, `~/workplace/k23/CLAUDE.md`,
  `~/workplace/blocks/CLAUDE.md`: the doc and ADR process, coding rules and session workflow this project copies
