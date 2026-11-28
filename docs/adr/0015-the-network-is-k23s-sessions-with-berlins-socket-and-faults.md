# ADR 0015 — The network is k23's sessions, with berlin's socket and faults

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** Claude, for the user to confirm

---

## Context

ADR 0003 decided that Quiet's netcode starts as k23's, at 30 ticks a second, within one 1,200 B datagram a tick to
each client; ADR 0014 ported the engine it runs on. Roadmap P1.3 is the copy of the netcode itself, with berlin's
socket, socket thread and fault link beside it. k23 was read at commit 285263c and berlin at 9cf07c3, both
read-only.

What stood between that code and Quiet, as found on 2026-11-17:

- **k23's game in its net.** `wire::Event` is an enum of shots, bullets' stops, footfalls, strikes and bursts;
  `shots.rs` (360 lines) flies bullets on the client and matches its own shots and feet with the server's;
  `Command` carries fire, a trigger's count, a stance and a vault; `Server::disconnect` leaves a dead body behind;
  `history.rs` and `demo.rs` keep a killcam's and a demo's frames. The engine as ported has one shape of event and
  none of those components (ADR 0014 §5).
- **The rate.** Twelve of k23's constants that are kept count ticks, snapshots or packets at 64 Hz.
- **Untrusted input.** Quiet's rule is that every list in a packet has a `MAX_*` bound and nothing received may
  panic ([coding](../guidelines/coding.md#untrusted-input)). k23 bounds a packet's length only; as read, not run,
  its `(packet.first..).zip(commands)` and `snapshot.tick + KEPT` overflow on a tick near 2⁶⁴, which panics an
  unoptimised build; a client's orders ride in each of four commands with no bound, so its packets can pass a
  datagram.
- **The clock.** Quiet's sessions read no clock ([coding](../guidelines/coding.md#the-network)). k23's client picks
  its session by hashing `SystemTime::now()`; its server times its own ticks with `Instant`.
- **The build.** k23's `build` hashes the registry's layout and what the host says was loaded, not the code.
  berlin hashes its simulation's sources at build time (`crates/sim/build.rs`).
- **Scale.** The largest mixes of k23's capacity test are 23 bots with 64 players and 200 bots with 8. Quiet's
  target is 250 guards and 16 players in one world, which no test of k23's had run.

---

## Decision

### 1. What is copied

Into `crates/quiet-net`, each module's `//!` saying where from and what changed:

| From | Files | Into |
|---|---|---|
| k23 `crates/net/src` | `wire.rs`, `state.rs`, `server.rs`, `client.rs`, `loopback.rs` | the same names |
| k23 `crates/net/tests` | `loopback.rs`, `sessions.rs`, `capacity.rs` | the same names |
| berlin `crates/net/src` | `udp.rs`, `fault.rs`, `client.rs` (`Connection`, `carry`) | `udp.rs`, `fault.rs`, `connection.rs` |
| berlin `crates/sim` | `src/random.rs`, `build.rs` | `random.rs`, the crate's `build.rs` |

28 of k23's tests and 5 of berlin's are carried and pass; 9 are new.

### 2. What is cut

- `shots.rs`: bullets flown for show, a client's own shots, lag compensation (P2.4), and its own feet heard as
  predicted (P2.1). What is left of it is `told.rs`: what a client is told is kept until its view reaches it and
  handed on once.
- `history.rs` and `demo.rs`, and the tests of them; the test of k23's shooting.
- A dead body left behind by its client: the engine has no death. A client's entity always leaves with it.
- The fields of a command and of an event that were k23's shooter's. A command is the engine's (two axes, buttons
  as bits, `seen`); an event is the engine's one shape with its entity by network ID.
- berlin's lockstep `Client`, relay and session, which were never wanted (ADR 0003).

### 3. Thirty ticks a second

A constant counted in ticks keeps its seconds. One counted in snapshots or packets keeps its count, because its
reason is a count ("one lost is not missed"), and so is longer in time.

| Constant | k23 (64 Hz) | Quiet (30 Hz) |
|---|---|---|
| `AHEAD`, `TOLD_FOR`, the most ticks shifted at once, an event's wait for its entity | 64 (1 s) | 30 (1 s) |
| `TIMEOUT` | 320 (5 s) | 150 (5 s) |
| `KEPT` | 32 (0.5 s) | 15 (0.5 s) |
| The most ticks made up by a faster or slower clock | 4 (62 ms) | 2 (67 ms) |
| Ticks between hellos | 16 (250 ms) | 8 (267 ms) |
| `INTERPOLATION` | 2 snapshots (31 ms) | 2 snapshots (67 ms) |
| `MARGIN` | 1 packet (16 ms) | 1 packet (33 ms) |
| `REPEATED` | 4 packets (62 ms) | 4 packets (133 ms) |

### 4. Packets are bounded as they are read

`wire::decode` gives a packet only when it is whole, fits a datagram, and every list in it is within a named bound
(`MAX_COMMANDS`, `MAX_ORDERS`, `MAX_ORDERS_BYTES`, `MAX_NAME_BYTES`, `MAX_REASON_BYTES`, `MAX_TOLD`,
`MAX_EVENT_BYTES`, `MAX_REMOVED`, `MAX_CHANGED`, `MAX_COMPONENTS`) and every tick at most `MAX_TICK` (2⁴⁰).
`Client::order` refuses an order that would take a command past its bounds, so the fullest commands fit a datagram.
A server never tells an event whose value is over its bound, and tells at most `MAX_TOLD` a snapshot. The protocol
starts again at `PROTOCOL_VERSION` 1.

### 5. The build covers the code

`wire::build` hashes `BUILD` with the registry's layout and the host's number. `BUILD` is berlin's build script
turned on the sources of `quiet-net` and `quiet-engine`, their manifests and the lock file. A crate added to the
simulation later (the game's) must be added to that script, or fold its own hash into the host's number.

### 6. No clock in the sessions

A client's session is a draw from the standard library's randomly keyed hasher, not from the time. The server
keeps k23's two timers of its own work, read by its host and by nothing it does.

### 7. Two changes to what k23 sends, both from Quiet's scale

- **The near that do not fit take their turn with the rest.** k23 writes the entities within `NEAR`, nearest
  first, in three quarters of a snapshot's room, then the far round-robin, then the near left over. Carried as it
  was, with 250 walkers and 16 players the near left over were never written: the capacity test found clients
  holding 263 of 266 entities after 20 s. Now a near entity there was no room for is one of the rest.
- **Every event is told by its place and reach.** k23 told every shot to everyone and feet within their reach;
  the engine's events all have a place and a reach (`f32::INFINITY` for everywhere).

One change was tried and taken back: starting the round-robin where the newest snapshot sent stopped, not where
the acknowledged one did. Far walkers were shown no newer (11.8 ticks old on average against 12.0) and the oldest
older (55 against 43), since the states a client holds then differ in which far entities they have.

### 8. One change to the engine

`quiet_engine::Fnv` is public, for `wire::build`. k23's was in its cache crate.

---

## Consequences

**Positive:**
- The risk "sixteen players and 250 guards overrun the tick" is measured for the netcode: 4.4 ms of a 33.3 ms tick
  on average, 7.1 ms at worst, over the loopback ([network](../specs/network.md#measured)).
- No client can be sent more than 36 KB/s (ADR 0003 §7): the cap is a datagram a tick, and the longest seen is
  1,197 B.
- 22 behaviours were each broken once and a test seen to fail. Two that no test caught became tests (events that
  do not fit one snapshot; the view's distance behind the newest snapshot).
- A hostile packet cannot panic either end, and the tests say so with packets that decode but lie.

**Negative / watch out for:**
- **The budget is full at the target.** With 190 of 250 walkers moving, every snapshot is cut short; a client is
  shown the nearest few dozen every tick and the rest 0.4 s old on average, 1.4 s at worst. Far guards will be seen
  to jump until P4.7 leaves out what a client cannot perceive, sends places in fewer bytes, or sends far ones less
  often on purpose. A snapshot changes a state a round trip old, so the far entities' share is spent about four
  times over at a 50 ms round trip; changing that changes how states are acknowledged.
- **A command sees further back than k23's.** At a 100 ms round trip a command says it saw the world 8 ticks
  (267 ms) before its own tick, where k23's saw about 150 ms: each way rounds up to a 33 ms tick, and
  `INTERPOLATION` and `MARGIN` kept their counts. k23's 200 ms cap on lag compensation (ADR 0003 §2) will not cover
  that. P2.4 must raise the cap, or cut `INTERPOLATION` to 1 and accept a hitch on each lost snapshot.
- A client's own events (its steps) are heard a round trip late until P2.1 brings k23's matching back.
- The arrival stamps of berlin's `Connection` are carried and unread: k23's client takes a snapshot when it is
  handed in, and steers its clock by what the server says of its commands.
- A forged snapshot from a client's server address leaves it a wrong world, and one that says its commands come
  early makes it run ahead: no authentication (ADR 0003).
- `quiet-net` and k23's net now differ; a fix in one is ported by hand.
- Nothing has run over a real network between two machines.

---

## Sources

- `~/workplace/k23/crates/net/src/{wire,state,server,client,loopback,shots,history,demo}.rs`,
  `~/workplace/k23/crates/net/tests/{loopback,sessions,capacity}.rs`, `~/workplace/k23/docs/specs/net.md`, commit
  285263c
- `~/workplace/berlin/crates/net/src/{udp,fault,client}.rs`, `~/workplace/berlin/crates/sim/src/random.rs`,
  `~/workplace/berlin/crates/sim/build.rs`, commit 9cf07c3
- `crates/quiet-net/src/`, `crates/quiet-net/tests/`, `crates/quiet-net/build.rs`: the port
- `cargo test --release -p quiet-net --test capacity -- --nocapture` (2026-11-17, Intel i7-9700K): the tick, the
  bytes and how old others are shown; the same test with k23's order of the near (263 of 266 entities held) and with
  the round-robin from the newest snapshot sent
- `cargo test -p quiet-net` (2026-11-17): 42 tests pass; each break listed in the
  [network spec](../specs/network.md#measured) run once and reverted
- [ADR 0002](0002-quiet-is-an-original-game.md), [ADR 0003](0003-the-server-owns-the-world-on-k23s-netcode.md),
  [ADR 0004](0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md),
  [ADR 0014](0014-the-engine-is-k23s-core-turned-to-bevys-axes-at-30-hz.md)
- [network spec](../specs/network.md), [harvest](../plans/harvest.md)
