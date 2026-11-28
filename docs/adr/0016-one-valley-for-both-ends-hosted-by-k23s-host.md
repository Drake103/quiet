# ADR 0016 — One valley for both ends, hosted by k23's host

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** Claude, for the user to confirm

---

## Context

ADR 0014 and ADR 0015 ported k23's engine and netcode; nothing ran them but their tests. Roadmap P1.4's server half
is the host and its serving loop, and P1.5 the bots and the soak that is Phase 1's done test: sixteen bots and 250
dummies on one server over real UDP, "50 ms ± 10 ms, 2% loss, for ten minutes: nobody dropped, every client
≤ 36 KB/s down, server tick p99 ≤ 10 ms". k23 was read at commit 285263c, read-only.

What stood in the way, as found on 2026-11-17:

- **The ground was the client's.** `height` and the functions under it were in `crates/quiet/src/ground.rs`, a
  crate that depends on Bevy's renderer. A server that walks on the valley must compute the same numbers and may
  not depend on Bevy's app (ADR 0004).
- **k23's host is its game's.** `crates/server/src/lib.rs` (381 lines) takes a raid made from a map's cache, lets a
  player in as a spectator its match places a tick later, tells the match of bodies left behind, keeps a demo, and
  plays a player of its own for the hosting window. Its `main.rs` and `args.rs` (517 lines) are the dedicated
  server's command line: maps, mods, modes. None of that exists in Quiet, and the map cache may not (ADR 0002).
- **Nothing could say two ends made the same world.** `Server::new` and `Client::new` take a number for "what both
  ends load besides the code" (ADR 0015 §5); nothing made one.
- **A link's numbers.** `Link` reads `latency/jitter/loss/duplicate` as milliseconds each way and losses per
  thousand (berlin's). The done test's "50 ms ± 10 ms, 2% loss", as the loopback's capacity test took it, is
  `25/10/20/0`. `50/10/2/0` is a 100 ms round trip with 0.2% lost.
- **A walker standing still did not stand still.** Measured while preparing the soak: of 250 walkers standing in the
  valley, 173 changed place at every look for their ground (`STILL_PROBE`, every 4 ticks): 172 by under a tenth of a
  millimetre, one going up and down 0.2 mm between two resting places. The sweep that finds the ground ends a little off
  on sloping ground, and k23's walker, as ported, took where it ended. A server sends what changed, and a snapshot
  changes a state a round trip old, so each of them was in every snapshot. With 200 of 250 dummies standing and 50
  roaming, every snapshot was still cut short (100%), and a client showed some entity 84 ticks (2.8 s) old.
  ADR 0015 and the network spec both said a guard that stands still costs nothing; on level test ground that was
  true.

---

## Decision

### 1. The ground is its own crate, which both ends compute

`crates/quiet-world` holds `height`, the road, the grass patches, the noise and its lattice, the easing and the
scatter's `Random`, moved as they were, with their tests. It depends on glam alone: the glam Bevy builds, so
`f32::lerp` is the same function it was. The client's `ground.rs`, `grass.rs` and `character.rs` call it. Two more
constants live there because both ends must agree on them: `CELL`, the 2 m grid the ground is drawn and collided on,
and `PLAYABLE`, the 480 m square a walker can be in.

The move changed nothing drawn: the same unattended view, 60 frames in, gave the same PNG to the byte before and
after (and twice before, so the comparison means something).

### 2. One function makes the world

`quiet_server::valley` is what a server and every client start from: the engine, the dummies' component registered
after the engine's own (on a client too, since the registry's order is part of the build), and the valley's ground
as the engine's collision world. It returns with it a number for what it loaded: FNV-1a over every corner, triangle
and box of the level, bit for bit. That is ADR 0015 §5's "fold its own hash into the host's number": a client whose
ground differs at one corner is refused, without `quiet-net`'s build script having to know of `quiet-world`.

The level is the height function over the playable square, on the drawn grid and cut the same way (115,200
triangles), and a wall along each edge. The rim's hills are drawn but not walked: the whole drawn ground would be
980,000 triangles for the server and for each of sixteen bots in one process.

### 3. The host is k23's, without its game

Copied into `crates/quiet-server`: `Host` (`host.rs`) and `Serving` (`serving.rs`), and k23's `tests/host.rs`
rewritten for a world with no match. Changed:

- A player is a walker entered at once at the spawn point of the first free seat, of sixteen, south of the gate. A
  seat is freed when its client leaves, falls silent, or asks again in a new session.
- The socket is berlin's `Socket`, whose errors are returned; k23's counted what it dropped.
- A hosting window joins as any client does (k23's own ADR 0262), so `enter` and `own` are gone.
- It tallies its ticks' times and each client's bytes, and can keep the last ticks' places, for the soak.
  `Serving::ask` brings an answer back from the host's thread.

Left out: the raid, the match, the scoreboard, bodies left behind, the demo, k23's `main.rs` and `args.rs`. The
dedicated server is to be `quiet --headless --host`, a `Serving` in the game's program (ADR 0003 §6), not a binary
of its own. berlin's `paths.toml` is not copied: the server reads no file.

### 4. Dummies and bots stand in for guards and players

- A `Dummy` is a walker the server moves by a seed, kept to a post so a ten-minute run stays on the ground; some
  can stand for good, as most guards will. They are the capacity test's dummies, made part of the world.
- A `Bot` is a real client: the valley, a `Client`, a `Connection` through a `Link`, and a route drawn from a seed.
  It predicts and is corrected as a player's client is.

### 5. The soak is one process, and its link is the done test's

`quiet-soak` starts a `Serving` on a port of the machine's choosing and its bots in the same process, on one
thread, each on its own socket and socket thread through its own faulty link. berlin's harness for child processes
is not copied: sixteen processes on one machine would measure the same sockets with more to go wrong. It fails for
a bot dropped, a client sent over 36,000 B/s, or a tick p99 over 10 ms; a six-second soak of four bots runs with
the tests and asserts the same.

The done test's conditions are `--link 25/10/20/0`, and that is what the docs' command says.

### 6. A walker standing still stays where it stood, to the bit

In `quiet-engine`'s walker: a walker standing still that looks for its ground and finds it within `SETTLED` (1 mm, a
tenth of the skin it keeps from the ground) of where it stood, stays exactly where it stood. Its `Position` does
not change, so nothing of it is sent.

This changes the simulation, not what a packet holds: `PROTOCOL_VERSION` stays 1. Two builds either side of it
refuse each other all the same, because `BUILD` hashes the engine's sources (ADR 0015 §5).

### 7. Places are not sent in fewer bytes yet

Considered and left for P4.7. A moving walker costs a snapshot about 19 bytes: its ID, a count, and its place as 11
or 12 bytes of three floats spliced. Sent in millimetres as three varints it would be 8 or 9, about a sixth less of
the record (by the format, not measured), and the engine would need a second form of a component for those who do
not own it, since an owner must be sent its place exactly to predict it bit for bit. A sixth more walkers a
snapshot does not change what a client sees; not sending the standing ones did.

### 8. Two changes to the crates below

- `quiet-engine`: `SETTLED`, above, and a test of it.
- `quiet-net`: a `Client` keeps `furthest`, the most metres any correction put its own entity from where it
  predicted, for the soak to report; a carried test asserts it.

---

## Consequences

**Positive:**
- The netcode is run as it will be played: a served host on its own thread, real sockets, real clocks, faulty
  links. Sixteen clients stayed ten minutes through 2% loss, and none was sent over 36,000 B/s (35,784 at most).
- A server and a client cannot walk on different ground: one function, one crate, and a hello that carries what
  the ground hashed to.
- Standing walkers cost a snapshot nothing. With 200 of 250 dummies standing, snapshots cut short went from 100%
  to 6%, the oldest a client showed anything from 84 ticks to none, and the tick to 2.6 ms.
- The budget has a size in walkers: about fifty moving near a client fill its snapshots, some 20 B each.
- The client half of P1.4 has its calls: `valley`, `Serving::spawn` and `end`, and `Bot::advance` as the model of
  a client's frame.
- Thirteen behaviours were each broken once and a test seen to fail.

**Negative / watch out for:**
- **The done test's tick is not passed as measured.** The ten-minute soak read 7.1 ms a tick on average and
  18.7 ms at p99, against 10 ms asked, on a machine that another project's builds kept at load 2 to 13; the same
  evening the loopback's test read 8.9 ms where it had read 4.4. The soak must be run on an idle machine before
  Phase 1's done test (1) is called passed. A tick of 5 ms and more is cut into whenever a machine has more to run
  than cores, which a player's own machine hosting and drawing may well have.
- **With most walkers moving the budget is full, worse over UDP than over the loopback.** 190 moving, every
  snapshot cut short: others shown 0.6 s old on average and 3.5 s at worst at a 50 ms round trip, 0.9 s and 9.7 s
  at 100 ms. The soak's bots all come in at one place, so all are near each other. Guards that mostly stand avoid
  it; P4.7 must still leave out or thin what is far.
- **A crowd corrects its members**: a bot among fifteen others crossing its path was put back every 5 s, by up to
  0.86 m, where a bot alone is corrected only as it joins. Corrections snap (ADR 0015). The window of P1.4 will
  show how that looks; smoothing, or k23's `Crowded` where players come in, is the remedy to weigh.
- A link's numbers are easy to misread: `50/10/2/0` is 100 ms there and back and 0.2% lost.
- The walker differs from k23's by `SETTLED`: a standing walker whose ground moves less than a millimetre under it
  does not follow it. Nothing moves the ground yet; a lift or a door's floor would have to move it more, or wake
  it.
- The playable square ends in a wall no client draws, 240 m out, with the drawn hills beyond it.
- One process on one machine: no bot was a process of its own, and nothing crossed a real network.
- The host lets anyone of the same build in and keeps nothing of them: names, squads and a round are the match's
  (P5.2).
- `quiet-server` and k23's server now differ; a fix in one is ported by hand.

---

## Sources

- `~/workplace/k23/crates/server/src/{lib,main,args}.rs`, `~/workplace/k23/crates/server/tests/host.rs`,
  `~/workplace/k23/docs/specs/net.md`, commit 285263c
- `crates/quiet-world/src/lib.rs`; `crates/quiet-server/src/{world,host,serving,dummies,bot,soak,timing}.rs`,
  `crates/quiet-server/src/bin/quiet-soak.rs`, `crates/quiet-server/tests/{host,soak}.rs`
- `crates/quiet-engine/src/walker.rs` (`SETTLED`, in `Body::walk`), `crates/quiet-engine/src/walker/tests.rs`
  (`a_walker_standing_on_a_slope_stays_where_it_stood_to_the_bit`); `crates/quiet-net/src/client.rs` (`furthest`)
- `/home2/quiet-research/shots/world-before.png`, `world-before-again.png`, `world-after.png` (2026-11-17,
  `cargo run -- --move 0,0 --frames 60 --screenshot`): one SHA-256, 7eac3d84…
- `/home2/quiet-research/traces/soak/` (2026-11-17, Intel i7-9700K, 8 cores): `soak-600-done-test.txt` and
  `soak-600-as-asked.txt`, the ten-minute soaks, each with the machine's load beside it (`.load`); `before.txt` and `after.txt`, 90 s soaks before and after
  §6; the count of standing walkers that changed place, by a test printed and removed
- `cargo test --workspace` (2026-11-17): 115 tests pass: `quiet` 13, `quiet-world` 4, `quiet-engine` 40, `quiet-net` 42,
  `quiet-server` 16
- [ADR 0002](0002-quiet-is-an-original-game.md), [ADR 0003](0003-the-server-owns-the-world-on-k23s-netcode.md),
  [ADR 0004](0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md),
  [ADR 0014](0014-the-engine-is-k23s-core-turned-to-bevys-axes-at-30-hz.md),
  [ADR 0015](0015-the-network-is-k23s-sessions-with-berlins-socket-and-faults.md)
- [server spec](../specs/server.md), [engine spec](../specs/engine.md), [network spec](../specs/network.md),
  [harvest](../plans/harvest.md)
