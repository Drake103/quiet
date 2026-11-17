# ADR 0003 — The server owns the world, on k23's netcode

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** the user (sixteen players, four squads of four, 2026-11-17); the model, the rate and the source of the
code, Claude, for the user to confirm

---

## Context

The user's target is up to sixteen players, "4 of 4 player teams trying to extract a certain person on the map"
(2026-11-17), played with friends over the internet, one of them hosting. The map is guarded by some 250 guards
that no player controls.

Four ways were on the table, three of them in the user's own projects (surveys in `/home2/quiet-research/notes/`,
2026-11-17):

| Way | What it is | Against it for Quiet |
|---|---|---|
| Lockstep (blocks, berlin) | Every machine simulates everything from everyone's commands | blocks stops at 6 players with 6–20 ticks of input delay and "felt really jittery" at 4 (its ADR 0081). Sixteen machines would each run 250 guards, the slowest setting the pace; a late join resyncs the world |
| A replication crate (lightyear 0.30.1, bevy_replicon 0.44.3) | Complete, for Bevy 0.19 | Pins Bevy upgrades to its releases, the reason hlk turned them down (hlk ADR 0229); its sessions are not the I/O-free state machines the user's tests drive from a seed |
| hlk's netcode | A CS2-style core in a Bevy app: prediction with replay, lag compensation | A listen server for ≤ 8 clients, tested with one; sends every frame; everything to everyone; a snapshot over 1,200 B is silently not sent, so some 40–70 moving NPCs freeze every client; the protocol is the shooter's |
| k23's netcode | Generic component replication by change ticks, deltas against acknowledged states, one ≤ 1,200 B datagram a tick filled nearest-first within 100 m then a round-robin of the rest, events resent until acknowledged, I/O-free sessions over a seeded loopback, a dedicated server loop | No line-of-sight or per-team culling (wallhacks), no fragmentation; its own `bevy_ecs` world (ADR 0004), Unity's left-handed axes, glam 0.34, 64 Hz |

k23's is the only one measured at this size: 16 players and 23 bots at 4.4 ms a tick, 64 players at 14.1 ms, over
its loopback (`crates/net/tests/capacity.rs`), and its match layer already has teams, deployment and extraction.

The rate: k23 ticks at 64 Hz, hlk at 60. A friend's machine serving fifteen others one full datagram a tick each
sends 9.2 Mbit/s at 64 Hz and 4.3 Mbit/s at 30, which a home upload can carry. 250 guards at k23's measured cost of
about 0.05 ms a bot a tick is 12.5 ms: over 64 Hz's 15.6 ms budget once everything else is counted, comfortable in
30 Hz's 33 ms.

---

## Decision

### 1. The server owns the world

Clients send commands; the server runs the simulation and sends each client its snapshot. Nothing a client sends is
trusted beyond its own commands, which are bounded and checked as they run.

### 2. Clients predict their own character and draw the rest from the past

A client predicts its own character from its unacknowledged commands and reconciles on every snapshot; everything
else is drawn interpolated between snapshots. Shots and every reach that decides an outcome (a takedown, a grab) are
lag compensated, at most 200 ms back (k23's cap).

### 3. Thirty ticks a second

30 Hz is the server's tick, the snapshot rate and the step every client predicts with.

### 4. The code starts as k23's

`k23-net` and `k23-server` are copied and adapted — Bevy's right-handed, Y-up axes, Bevy's glam, 30 Hz, Quiet's
names — with their tests. No replication crate, no lockstep.

### 5. The server decides what each client knows

Relevancy is k23's (nearest first within a radius, a round-robin share for the rest) with a squad filter added: a
client is not sent a rival squad's members its squad cannot perceive.

### 6. One binary, three roles

The same program is the client, the host (a server on its own thread in the same process, its player a client over
loopback) and the dedicated server (`--headless`: no window, no GPU), k23's `Serving` loop.

### 7. The budget

At most one 1,200 B datagram a tick to each client: ≤ 36 KB/s down a client, ≤ 4.3 Mbit/s up for a host serving
fifteen. Voice is routed on the server and counted apart (ADR to come with it).

---

## Consequences

**Positive:**
- The most measured netcode of the four projects, already shaped for a match of teams with extraction.
- The dedicated server needs no window or GPU, and sessions are tested over a seeded loopback faster than real time.

**Negative / watch out for:**
- 30 Hz quantizes input to 33 ms where 64 Hz gives 16. If shots feel late, hlk's sub-tick command timing is the
  remedy, not a faster tick.
- k23's code was built on Windows only, in left-handed axes, on glam 0.34: the copy is a port, carried by its tests.
- Per-squad culling and fragmentation of large reliable messages are new work.
- No encryption and no authentication: a game among friends. A public server would need both.

---

## Sources

- `/home2/quiet-research/notes/harvest-k23.md`, `harvest-hlk.md`, `harvest-blocks.md`, `harvest-berlin.md`
  (2026-11-17): the four projects' netcode as surveyed
- `~/workplace/k23/docs/specs/net.md`, `~/workplace/k23/crates/net/tests/capacity.rs`: the measurements
- `~/workplace/hlk/docs/adr/0229-*`: why hlk turned replication crates down
- [ADR 0004](0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md): where the simulation lives
