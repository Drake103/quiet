# ADR 0017 — The window plays through a session, whatever its role

**Date:** 2026-11-18
**Status:** Accepted
**Deciders:** the user ("finish the rest of the milestones", 2026-11-17); the choices, Claude, for the user to
confirm

---

## Context

The engine, the network and the host were built (ADR 0014 to 0016), and the window still moved its soldier
itself, in the Bevy app, with nothing of them. ADR 0003 §6 asks for one binary in three roles, a host's own player
being a client over loopback. The window's soldier is posed from its velocity, stance, pace and aim (ADR 0011 to
0013); the server's walker stands or crouches at three paces, and sends others' places and views only.

---

## Decision

1. **There is no game without a server.** Run with no flag, the program hosts for itself alone on a loopback port
   and joins it; `--host` hosts for friends; `--join` joins; `--headless --host` is the dedicated server. The code
   that moved the soldier in the app is deleted.
2. **The keys make a command; the server moves the walker.** The view, the movement and the buttons go to the
   server each frame; the client predicts its own walker (ADR 0003 §2).
3. **Every walker shown is a soldier.** This program's own takes its stance, pace and aim from what its player
   asks and its velocity from its predicted walker; others are posed from how their places change.
4. **What the walker does not know is asked in its terms.** Aiming goes at the walker's walk, with a button of the
   game's own held; lying down is its crouch at a walk, drawn lying, until the walker lies down itself (P2.1).
5. **A window keeps real time**, as the server does; an unattended window counts frames.
6. **The command's shape is the engine's**, not hlk's action map: the harvest's row for it is dropped.

---

## Consequences

**Positive:**
- One path through the code whether alone, hosting or joined: what is seen alone is what friends will see of you.
- A dedicated server is the same binary with two flags.

**Negative / watch out for:**
- Friends are drawn standing and never aiming until their stance and aim are sent (P2.3): for a stealth game, a
  gap that matters.
- An unattended window's screenshots are no longer the same instant every run.
- Playing alone costs a server thread and a socket.
- Nothing has been played between two machines.

---

## Sources

- `crates/quiet/src/net.rs`, `crates/quiet/src/character.rs` (`intend`, `exchange`, `carry`),
  `crates/quiet/src/main.rs`
- `/home2/quiet-research/shots/net-run.png`, `net-3.jpg` (2026-11-18)
- [ADR 0003](0003-the-server-owns-the-world-on-k23s-netcode.md), [ADR 0016](0016-one-valley-for-both-ends-hosted-by-k23s-host.md)
