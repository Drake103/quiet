# Roadmap

_Drafted: 2026-11-17. The order of work, phase by phase, each ending in a test that proves it done, and the
**Next up** list a new session starts from. Status lives in [`milestones.md`](milestones.md); the game being built
toward in [`game-design.md`](game-design.md); what is copied from the user's other projects, and when, in
[`harvest.md`](harvest.md)._

The goal (the user, 2026-11-17): **"an open world co-op stealth game"** in Rust and Bevy, **"so I can play it with
friends"**, for **"16 players, so we can have 4 of 4 player teams trying to extract a certain person on the map"**,
subsystems copied from k23, blocks, hlk and berlin where they save work, and those projects' way of working kept.
Quiet is an original game in that genre ([ADR 0002](../adr/0002-quiet-is-an-original-game.md)).

## How the work is ordered

- **The netcode first, proven before the game is built on it.** The user set that order for berlin ("StarCraft 2
  level", 2026-10-10) and for k23 (hit registration first, 2026-10-15); sixteen players and 250 guards on one server
  is the thing most likely to sink this game, so Phase 1 measures it with bots before any content exists.
- **Copy before writing.** Each phase starts from the [harvest](harvest.md): the user's own code, read in its spec,
  copied with its tests, adapted, and from then on Quiet's.
- **Friends play at the end of Phases 3, 4 and 5.** Each playtest's notes become the next ADRs. Packaging comes with
  the first one, not at the end.
- **Every phase ends in a done test that is measured**: a number, a hash, a screenshot looked at, a run that passes
  unattended ([verify](../how-to/verify.md)).
- **Numbers are [stand-in] until play tunes them**; the systems are built so that tuning is data, not code.

## The shape it grows into

Crates are made when work reaches them, not before. The map they grow into, after k23's
([ADR 0004](../adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md)):

```mermaid
flowchart TD
    world["quiet-world: the region's files (terrain, placements, roads, foliage, navmesh)"]
    engine["quiet-engine: Engine, tick, stages, registry, replication, collision, walker, navigation (names no game thing)"]
    game["quiet-game: guards, senses, alert, command posts, takedowns, items, the target"]
    modes["quiet-modes: squads, rounds, Operation, Extraction"]
    net["quiet-net: wire, sessions, snapshots, relevancy, prediction, loopback, sockets"]
    server["quiet-server: host and dedicated serving loop, bots"]
    voice["quiet-voice: capture, codec, jitter buffer"]
    client["quiet: the Bevy client, the host, the dedicated server"]
    tools["quiet-tools: region generator and editor, navmesh baker, asset converter, golden runs, packaging"]
    world --> engine
    engine --> game
    engine --> modes
    game --> modes
    engine --> net
    net --> server
    modes --> server
    server --> client
    voice --> client
    world --> client
    world --> tools
    engine --> tools
```

The server's simulation is one `bevy_ecs` world at 30 Hz on one thread; each client holds one too, predicts its own
character in it, and mirrors it into Bevy's app to draw ([ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md),
[ADR 0004](../adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md)):

```mermaid
sequenceDiagram
    participant C as Client (Bevy app + its own sim world)
    participant S as Server (sim world, 30 Hz)
    C->>S: commands for ticks n..n+k (sent until acknowledged)
    S->>S: run tick: commands, walkers, guards, senses, rules
    S->>C: snapshot: delta against the last acknowledged, nearest first, filtered by squad
    C->>C: reconcile own character, replay unacknowledged commands
    C->>C: draw others between the last two snapshots
```

## Phase 0 — The workspace (done, 2026-11-17)

- **P0.1** The workspace on Bevy 0.19.1 ([ADR 0001](../adr/0001-rust-and-bevy-0-19-1-as-the-foundation.md)), the
  house lints, formatting, docs layout, ADR process, berlin's docs checker and Claude Code hooks, the research
  folder ([research](../how-to/research.md)).
- **P0.2** The skeleton: a window on a test ground; the same app headless; `--frames` and `--screenshot`
  ([architecture](../specs/architecture.md)).
- **P0.3** The reference character, on the user's word ahead of the netcode (2026-11-17): a Synty soldier with
  Mixamo clips retargeted onto its rig by a headless Blender script, idle and an eight-way jog blended in phase,
  driven by the keys or `--move`, every clip in a `--lineup`; the steps to make one's own
  ([make a character](../how-to/make-a-character.md)) and the clips the game needs ([animations](animations.md))
  ([characters](../specs/characters.md), [ADR 0006](../adr/0006-mixamo-clips-retargeted-onto-syntys-rig-at-conversion.md)).
- **P0.4** The look and the move set, on the user's word (2026-11-17: Synty assets, custom animations, their
  graphics research and k23's latest findings, graphics beyond the reference game's): the sky, sun, air and
  finish ([the look](../specs/look.md), [ADR 0008](../adr/0008-the-look-is-atmosphere-and-finish-first.md)); a
  generated valley with a Synty outpost; walk, sprint, crouch and crawl generated on the rig
  ([ADR 0007](../adr/0007-gaits-are-generated-on-the-rig.md)); stances, paces and a close shoulder camera.
- **P0.5** Fidelity, on the user's word (2026-11-17): the ground's grain and pebbles, a road, grass of generated
  blades that leans in the wind, the hills dressed and clouds in the sky, a rifle on the soldier's back, motion
  blur ([ADR 0010](../adr/0010-detail-is-generated-and-grass-leans-on-the-cpu.md)), at no cost in frame time.
- **P0.6** Procedural animation, on the user's word (2026-11-17): the driven soldier's body posed every frame
  from a gait's numbers, fitted to the reference recording ([ADR 0011](../adr/0011-the-body-is-posed-every-frame.md)).
- **Done test (passed 2026-11-17):** build, test, clippy and fmt clean; `python -I tools/docs/check.py` silent;
  `quiet --headless --frames 90` logs `ran 90 ticks` and exits 0; `--frames 60 --screenshot` shows the test ground;
  `--lineup` shows the 12 captured clips; `--move 0,1` with each stance and pace shows the soldier walking,
  sprinting, crouched and crawling, posed live; a 600-frame run reports 15.7 ms a frame.

## Phase 1 — The spine: sixteen players on one server

The netcode, proven with bots and measured before a game is built on it.

- **P1.1 The engine (done, 2026-11-17).** k23's engine core — `Engine`, tick and stages, commands, events, the component registry,
  replication by change ticks, prediction, input recordings — copied into `quiet-engine`, moved to `bevy_ecs`
  0.20.1, turned to Bevy's right-handed Y-up axes and glam, retuned to 30 Hz, its tests passing
  ([engine](../specs/engine.md), [ADR 0014](../adr/0014-the-engine-is-k23s-core-turned-to-bevys-axes-at-30-hz.md)).
- **P1.2 Collision and the walker (done, 2026-11-17; hlk's numbers not applied).** k23's parry3d collision world, built from a test level of ground and boxes;
  k23's walker standing and crouching, hlk's numbers for feel; tests for sweeps, steps, slopes and ground in the new
  axes.
- **P1.3 The network (done, 2026-11-17).** k23's net — wire, sessions, snapshots, relevancy, prediction, interpolation, loopback —
  copied into `quiet-net`; berlin's UDP socket, fault link and socket thread beside it; the handshake refusing other
  builds; the tick-count constants retuned for 30 Hz; lag compensation left for P2.4
  ([network](../specs/network.md), [ADR 0015](../adr/0015-the-network-is-k23s-sessions-with-berlins-socket-and-faults.md)).
- **P1.4 Three roles, one binary (the server half done, 2026-11-17).** Done: the ground as `quiet-world`, one
  function for both ends; k23's host and serving thread in `quiet-server`, on the valley, sixteen seats
  ([server](../specs/server.md), [ADR 0016](../adr/0016-one-valley-for-both-ends-hosted-by-k23s-host.md)). To do:
  `quiet --host`, `--join <address>`, `--headless --host` (the dedicated server); the client mirrors its world
  into Bevy (k23's link) and draws capsules on the ground; keys and mouse become commands through an action map
  (hlk's).
- **P1.5 Bots and the soak (built and run, 2026-11-17; the tick's p99 not judged).** A bot client that walks seeded
  routes; server-side dummies roaming about their posts to load relevancy; `quiet-soak`, sixteen bots in one
  process against a served host over real UDP, each through berlin's fault link. Ten minutes, 250 dummies, a 50 ms
  round trip with 2% lost: nobody dropped, 35,779 B/s down at most, the tick 7.1 ms on average and 18.7 ms at p99
  on a machine busy with another project's builds ([its numbers](../specs/server.md#measured)). A walker standing
  still was found to change place at every look for its ground, and no longer does.
- **P1.6 The unattended harness.** hlk's scripted input and golden runs (a seed and a script give one hash of the
  server's world), blocks' script commands that apply (walk, look, wait, exit).
- **Done test:** (1) sixteen bots and 250 dummies on one server over real UDP, 50 ms ± 10 ms, 2% loss, for ten
  minutes: nobody dropped, every client ≤ 36 KB/s down, server tick p99 ≤ 10 ms; (2) a window joined to that server
  draws the others moving smoothly and its own capsule with no visible correction on flat ground; (3) a golden run
  gives the same hash twice; (4) the numbers written into the network spec.
  **As of 2026-11-17:** of (1), nobody dropped and 35,779 B/s at most are passed; the tick's p99 read 18.7 ms on a
  busy machine and is to be measured on an idle one (`quiet-soak --link 25/10/20/0`: a link's loss is per
  thousand, its latency each way). (4) is in [the server's spec](../specs/server.md#measured).

## Phase 2 — A body in the world

- **P2.1 The walker grows up.** Prone and crawl; walk, run and sprint by stance; vault and climb (k23's vault); a
  noise per step by speed and surface.
- **P2.2 The camera.** Over the shoulder, shoulders swapped, closer to aim, kept out of walls.
- **P2.3 A person.** P0.6's posing driven by the walker's state rather than the keys, and by what is replicated
  for others; the vault, the lean and turning on the spot as pose functions ([animations](animations.md)).
- **P2.4 Shooting.** Aiming is posed already ([ADR 0013](../adr/0013-the-mouse-looks-and-the-right-button-aims.md)); k23's shots and lag compensation; hit volumes per stance (hlk's); the dart, the suppressed
  pistol, the rifle; damage and the downed state.
- **P2.5 A first outpost.** A 256 m terrain patch as a parry3d heightfield and a mesh; an outpost blocked out from
  Synty pieces and blocks' Blender props at metre scale; doors (k23's); each prop's collision baked by the tool.
- **P2.6 Hands on things.** The takedown from behind and the hold-up; carrying, dropping and hiding a body (k23's
  ragdolls); a thrown stone (k23's thrown things).
- **Done test:** two players over the network on the patch walk, crouch, crawl, vault, shoot each other (a scripted
  shot at 150 ms round trip hits where it aimed), take a dummy down from behind and carry it; a screenshot of each;
  golden runs.

## Phase 3 — The garrison, and the first playtest

- **P3.1 Guards on the engine.** hlk's NPC core — the `Brain` interface, beliefs, squads, factions, spawner, patrols —
  ported onto `quiet-engine` as k23 ported hlk's brain to its operators; posts and patrol routes as data in the
  outpost's file.
- **P3.2 Senses.** Sight with light (sun, moon, lamps, flashlights), stance, motion, concealment, distance and cone;
  hearing through k23's sound propagation, run on the server for each noise and each guard in reach, under a
  per-tick budget; what each guard is noticing sent to the players it concerns.
- **P3.3 The alert ladder and the command post.** Calm, Suspicious, Alarm, Search, Wary; reports and radio checks
  with a speaker's delay; the radio destroyable; the siren; reinforcements from the outpost's barracks.
- **P3.4 Bodies and absences.** Sleepers wake; a body found raises the alarm; a guard missing at the radio check is
  looked for; a hidden body is found only by stepping near it.
- **P3.5 Paths.** The outpost's navmesh baked by `rerecast` in the tools and searched by k23's navigation; berlin's
  crowd steering; search patterns from the last known place; a guard sent to the last corner of a sound's way.
- **P3.6 Budgets and seeing inside.** Guards far from every player think less often; work staggered across ticks;
  the F9 panel of gizmos (cones, beliefs, ways, alert) and an AI trace; seeded sneaks in the golden runs.
- **P3.7 The first package.** blocks' packaging (Linux, Windows cross-built, macOS on the user's iMac), a menu with
  Host, Join and Options (blocks' pages), a play guide (k23's: ports, firewall, Tailscale), and co-op Operation on
  one outpost: carry the target out to an exit (k23's exits).
- **Done test:** 60 guards on the outpost cost ≤ 3 ms a server tick; the seeded sneaks pass (a dark route unseen, a
  lit one seen); four friends, at least one on Windows, play an Operation on the outpost. **First playtest.**

## Phase 4 — The valley

- **P4.1 The region's files.** `quiet-world`: terrain tiles, placements, roads, foliage density, navmesh tiles, each
  format versioned and its version checked against its spec.
- **P4.2 Making the valley.** A generator in the tools (noise, erosion, pads stamped for outposts, roads carved) and
  an editor in berlin's builder's shape: edits as plain functions, a text script of them, a window with
  `--screenshot`.
- **P4.3 Drawing the valley.** Chunked terrain with levels of detail, a splat material, steep faces triplanar;
  grass built on the GPU with wind, bushes and trees fading to a far field that keeps its shadows, built on a
  background thread (blocks' `store.rs` pattern); per-pass GPU timings and a VRAM report first, as the user's
  research doc orders ([ADR 0008](../adr/0008-the-look-is-atmosphere-and-finish-first.md) §7).
- **P4.4 Day and night.** k23's time of day (sun and moon by date and latitude), replicated; the sky, clouds;
  light bounced off the ground in place of the raised sky light (probes or radiance cascades); lamps,
  floodlights and flashlights; the guards' light term reading the same light the renderer draws.
- **P4.5 Concealment.** The foliage density as a field the server reads, the same data that places the foliage;
  shadow from the sun's visibility at the target.
- **P4.6 The garrison across the valley.** Six to eight outposts and the compound; patrols on a road graph between
  them; the valley's readiness; reinforcements by road, decided by a commander built in berlin's AI's shape
  (concerns over one shared plan); shifts and sleep.
- **P4.7 Relevancy at scale.** Nearest first, a round-robin share for the rest, the squad filter
  ([ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md) §5), measured with sixteen bots spread
  over the valley.
- **Done test:** sixteen bots and 250 guards on the valley: server p99 ≤ 12 ms, ≤ 36 KB/s a client; 60 fps at 1440p
  with the valley in view on the RTX 5060 Ti; friends play an Operation across the valley. **Second playtest.**

## Phase 5 — Extraction

- **P5.1 Squads and the lobby.** berlin's lobby (presence, rooms, teams, credentials, chat, sixteen seats) with
  blocks' flow (a knock, the lineup, the start once all have loaded); squads A to D; the round's settings.
- **P5.2 The match.** k23's match layer — teams, choosing, deploying, exits, extracting, the scoreboard — made into
  insertion points, a round clock, a winner and an end screen.
- **P5.3 The target.** His routine and escort, the intel that finds him, capture, carrying and walking him, never
  dying.
- **P5.4 Getting out.** The landing zone and the helicopter; the lift balloon and shooting it down.
- **P5.5 Down, out and back.** Downed, revived, bled out, redeployed; a squad's wipe; spectating squadmates
  (blocks' observer cameras).
- **P5.6 Sixteen for the tests.** Scripted bot squads, so a sixteen-player round runs unattended.
- **Done test:** a whole round runs unattended to each kind of extraction (golden runs); friends fill as many seats
  as they can, bots the rest. **Third playtest.**

## Phase 6 — The friends' package

- **P6.1 Voice.** blocks' voice with Opus, routed on the server: the squad radio (push to talk, anywhere) and
  proximity (heard by whoever is near, rivals and guards included, the guards as noise); its bandwidth in an ADR.
- **P6.2 Chat.** blocks' chat, squad and all; muting covers both.
- **P6.3 Options.** blocks' options: graphics, controls, audio, voice devices, push to talk.
- **P6.4 Staying in.** Reconnecting to a running round, joining one under way, a vote to kick.
- **P6.5 Hosting.** A static Linux dedicated server (berlin's musl setup), the play guide's ports and Tailscale,
  port mapping where the router allows.
- **P6.6 Every machine.** Linux, Windows and macOS builds run on real machines (the user's iMac, a Windows friend);
  crash logs kept (blocks'); a refused build says why.
- **Done test:** friends on three operating systems in one round, both voice channels working; a dedicated server
  holding sixteen.

## Phase 7 — Look, sound and feel

The art pass (revisit [ADR 0005](../adr/0005-the-first-art-and-sound-are-the-users-own-packs.md)), the animation
pass (takedowns, carrying, vaulting, prone, hits), the sound pass (Ovani's music by alert, steps by surface, guards'
voices and radio, ambience by hour; the audio engine chosen in an ADR), weather with its effect on the senses,
lighting at night, the client's levels of detail, a quiet HUD. **Done test:** 60 fps at 1440p on an RTX 3060-class
GPU, and the user's verdict on screenshots and a round.

## Phase 8 — Wider

Vehicles (the garrison's convoys first), helicopter patrols, more modes (a rescue race, Defend), a second region,
progression between rounds, Steam (lobbies, relay, invites), the server checking speed, reach and fire rate, shared
custom maps (berlin's file transfer). Each is planned when Phase 7 is done.

## Next up

**P1.6, the unattended harness, and Phase 1's done test on an idle machine.** P1.1 to P1.5 are built, and the
window plays through the server in every role ([the client](../specs/client.md), [ADR 0017](../adr/0017-the-window-plays-through-a-session-whatever-its-role.md)).

1. Run `quiet-soak` (16 bots, 250 dummies, `25/10/20/0`, 600 s, release) with nothing else running, and judge the
   tick's p99 against 10 ms ([the server](../specs/server.md)): the one part of Phase 1's done test not yet judged.
2. P1.6: a seed and a script of commands give one hash of the server's world, twice (hlk's golden runs, blocks'
   script commands), so a change that must not alter the simulation can prove it.
3. Play it on two machines: `quiet --host` on one, `quiet --join <address>` on the other.
4. Then Phase 2, in this order because friends are drawn standing until it is done: P2.3's replication of stance
   and aim to others, P2.1's walker lying down, then P2.4.

## Risks, and when each is retired

| Risk | Retired by |
|---|---|
| Sixteen players and 250 guards overrun the tick or the bandwidth | The bandwidth: retired by P1.5's soak (35,779 B/s at most, 2026-11-17). The tick: 7.1 ms with all 250 moving and 2.6 ms with 200 standing, on a busy machine, its p99 past 10 ms in the first case; the soak again on an idle machine, then P3.6 and P4.7 (guards and relevancy at scale) |
| A host whose machine is busy (a player's own, drawing the game) runs late ticks: another program's work doubled the tick's time ([server](../specs/server.md#measured)) | The client half of P1.4 says what a hosting window costs its own server; P3.6's budgets; a dedicated server for a full valley |
| A player in a crowd is corrected: sixteen bots crossing each other were each put back every 5 s, by up to 0.86 m ([server](../specs/server.md#measured)) | The client half of P1.4 shows whether it is seen; P2.1 (smoothing a correction, or k23's `Crowded` where players come in) |
| k23's code turns wrong in the port (left-handed axes, glam 0.34, 64 Hz) | P1.1–P1.3: its tests carried over and passing in the new axes (the engine's and the network's do, 2026-11-17) |
| The 36 KB/s budget is full with about fifty walkers moving near and far: with 190 moving, others are shown 0.6 s old on average and 3.5 s at worst at a 50 ms round trip, 0.9 s and 9.7 s at 100 ms ([server](../specs/server.md#measured)). Standing walkers cost nothing since ADR 0016 | P4.7's relevancy; guards that mostly stand (P3.1) |
| A command sees 267 ms back at a 100 ms round trip, past k23's 200 ms cap on lag compensation | P2.4 |
| Guards' sight and hearing cost too much | P3.6's budgets, measured with 60 and then 250 guards |
| The valley does not draw at 60 fps | P4.3 measured on the RTX 5060 Ti; the patch in P2.5 is the first look |
| Not enough animation for takedowns, prone and carrying | [animations](animations.md) lists them; P2.3 fetches the gaits, P2.6 the paired clips, before Phase 3 needs them |
| Friends cannot connect through their routers | P3.7's play guide and Tailscale; P6.5 |
| Windows and macOS builds fail on real machines (blocks' `.exe` never ran on Windows) | P3.7's playtest needs a Windows friend; P6.6 |
| Code copied from the 0.19.1 projects does not compile on 0.20.1 as it is | Each subsystem ported as it is copied, its tests carried ([ADR 0009](../adr/0009-bevy-0-20-1.md)); P1.1 is the first |
| A rival squad sees through walls | P4.7's squad filter |

## Decisions still open

| Decision | Decided in |
|---|---|
| Darts: hitscan with a delay, or projectiles that fly | P2.4 |
| The menus' toolkit (bevy_ui as blocks, or Bevy's widgets) | P3.7 |
| The terrain's level-of-detail scheme | P4.3 |
| One sparse world structure shared by light, sound and sight (the research doc's bet) | After Phase 4 is measured |
| The voice codec (libopus, or a pure-Rust Opus for the Windows cross-build) | P6.1 |
| Where friends host (a player's machine, a rented server, Steam's relay) | P6.5 |
| The audio engine (Bevy's, or Firewheel through bevy_seedling) | Phase 7 |
| Realistic or stylised art | Phase 7, superseding [ADR 0005](../adr/0005-the-first-art-and-sound-are-the-users-own-packs.md) if so |

## Sources

- The user's request, 2026-11-17
- `/home2/quiet-research/notes/harvest-k23.md`, `harvest-hlk.md`, `harvest-blocks.md`, `harvest-berlin.md`,
  `bevy-0.19-crates.md` (2026-11-17)
- [ADR 0001](../adr/0001-rust-and-bevy-0-19-1-as-the-foundation.md) to [ADR 0017](../adr/0017-the-window-plays-through-a-session-whatever-its-role.md)
