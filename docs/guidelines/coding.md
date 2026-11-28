# Coding — guidelines

_Drafted: 2026-11-17. Rust conventions for Quiet, carried over from berlin's (`~/workplace/berlin/docs/guidelines/
coding.md`), k23's and hlk's, with the rules a server-owned simulation and its network add. Written before the
codebase grows, so it grows one way._

Rust stable, edition 2024, one cargo workspace. The house rule is the user's: **the code should read as the
documentation**, "code a human can deep-dive into" (k23, 2026-10-07). Someone new should be able to open a crate's
`lib.rs` and follow it down. Comments are for what code cannot say: why, which measurement, where a copied piece came
from.

## Workspace and crates

- Every crate lives in `crates/<name>/`, package `quiet-<name>` (import path `quiet_<name>`); the game's program is
  `crates/quiet`. Shared dependency versions go in the root `Cargo.toml` under `[workspace.dependencies]`, each with
  a comment saying what it is for when that is not obvious.
- **A crate has one job and a short dependency list.** The engine names no game thing (no guard, squad or target);
  only the client crate depends on `bevy`'s renderer; the simulation crates depend on `bevy_ecs`, never on Bevy's
  app ([ADR 0004](../adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md)).
- **Create a crate when there is code for it, not before.** No empty scaffolding.
- `lib.rs` starts with a `//!` doc saying what the crate is for and what it deliberately does not do. A module copied
  from another of the user's projects says where from (project, path, commit) in its `//!` doc.
- **A library returns; a binary prints.** No `println!` or `eprintln!` in a library; each library's `lib.rs` turns
  on `clippy::print_stdout` and `clippy::print_stderr`.

## Naming

Standard Rust casing. Name things after what they mean in Quiet (`Guard`, `Squad`, `Belief`, `CommandPost`), in plain
words. No name, term or text from another game ([ADR 0002](../adr/0002-quiet-is-an-original-game.md)).

A literal with a reason is a named constant with the reason in its doc comment (`TICK_HZ`). A tunable number of the
game's design is data, not a constant, marked **[stand-in]** in the design until play has tuned it.

## Untrusted input

Everything a client sends, every file a player could edit, and every packet is untrusted:

- **No panics on bad input.** Decoders return `Result`; a packet decodes whole or is ignored; refuse what is not
  recognised rather than guess.
- Library crates define an error enum with `thiserror`. Binaries may use `Box<dyn Error>` at the top.
- `expect` only for invariants our own code guarantees, with the invariant as its message.
- **Never allocate a size read from outside without bounding it.** Every list in a packet is bounded by a `MAX_*`
  constant, and every packet fits `MAX_PACKET_BYTES`.
- **Narrowing a number uses `try_from`**, never `as`; `as` is for widening. A meant narrowing lives in a small named
  function with `#[expect(clippy::cast_possible_truncation, reason = "…")]`. `#[expect]` with a reason is the only
  way a lint is set aside; `#[allow]` is not used.
- A name from outside becomes a path only through one checked function.

## Size and shape

- **A function does one thing and fits on two screens: 100 lines at most**, as clippy's `too_many_lines` counts them.
- **A module is one concern and under about 800 lines**, its tests beside it not counted.

## Space and numbers

- **Bevy's space everywhere**: right-handed, Y up, metres, −Z forward. Code copied from k23 (Unity's left-handed
  axes) is turned once, when it is copied, with its tests; nothing converts at run time.
- The simulation computes in `f32` with Bevy's glam (0.33), which parry3d 0.31 computes in too, so its vectors pass
  as they are ([ADR 0014](../adr/0014-the-engine-is-k23s-core-turned-to-bevys-axes-at-30-hz.md)). rapier3d's types
  convert in the module that calls them.

## The simulation

These hold for the simulation crates from their first line
([ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md),
[ADR 0004](../adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md)):

- **Only a tick changes it**, 30 a second, from the commands for that tick. Nothing in it reads the wall clock, the
  window, an input device, the network or Bevy's `Time`.
- **One thread**: its schedule runs on the single-threaded executor; a tick's stages are one chain; no system runs in
  an order Bevy picks.
- No iteration over a `HashMap` or `HashSet` where order can change a result; use `BTreeMap`, a `Vec`, or sort first.
- **Randomness from the run's seed only**; presentation (which sound plays, particles) draws from its own generators.
- **Entities are named on the wire and in recordings by network ids**, never by `Entity`.
- **Whatever a client sends is checked as it runs**: a command can neither panic the server nor move a character
  further than its walker allows. A command's sender is the connection's, never a field of the message.
- **A guard thinks within a budget.** Work that is not needed every tick (a path, a hearing, a far guard's thought) is
  staggered and capped per tick, and its cap is a named constant.
- **The client never writes the simulation's truth**: its world holds snapshots and its own predicted character;
  Bevy's app reads it and draws.

## The network

From berlin's rules, which k23's net already follows:

- Sessions are state machines: no clock, no socket, no thread. The driver hands in packets and the time, so they are
  tested over a simulated network from a seed, exactly.
- A change to what a packet holds raises `PROTOCOL_VERSION`, and the network spec states the version in the phrase
  `tools/docs/check.py` reads.
- A client reads its socket on its own thread, stamping each packet's arrival; the game's thread never decides when a
  packet arrived.
- **A behaviour of the network has a test that fails without it**: break it on purpose once to see the test fail.

## Bevy (the client)

- Components are data; behaviour lives in systems, grouped into plugins per feature as the crate grows.
- What a frame draws, it reads from the simulation; presentation state (effects, the HUD) is filled from what the
  simulation says happened, and never read back by it.
- Bevy's version is pinned exactly (`=0.20.1`); upgrade deliberately, in its own commit.
- Screenshot runs set `RenderPlugin::synchronous_pipeline_compilation`, or frames leave out whatever is still
  compiling.

## `unsafe`

None. Prefer a safe crate over our own `unsafe`; if that ever fails, a `// SAFETY:` comment states the invariant and
the use is confined to one module.

## Formatting, lints, tests

- `cargo fmt`, and `cargo clippy --workspace --all-targets` warning-free before work is called done. The workspace `Cargo.toml`
  carries the lints (`cast_possible_truncation`, `cast_sign_loss`, `cast_possible_wrap`, `unwrap_used`,
  `too_many_lines`); every crate has `[lints] workspace = true`; `clippy.toml` holds `too-many-lines-threshold = 100`
  and `allow-unwrap-in-tests = true`.
- **Tests build their own fixtures** (`test_`-named levels, kits, routes), never content a player or designer edits
  (k23, 2026-11-06).
- **A test nobody has seen fail is not yet a test** (hlk's testing rule).
- Three layers, as the code grows ([verify](../how-to/verify.md)): unit tests beside the code for exact answers
  (encodings, the walker's sweep, a belief's fill); session and capacity tests over the loopback for the network;
  unattended runs and golden runs for what emerges from play.

## Sources

- `~/workplace/berlin/docs/guidelines/coding.md`, `~/workplace/hlk/docs/guidelines/testing.md`: the rules carried over
- `/home2/quiet-research/notes/harvest-k23.md`: the user's stated preferences in k23
- `Cargo.toml` (`[workspace.lints.clippy]`), `clippy.toml`
