# Verify a change

_Drafted: 2026-11-17. What proves a change done, without a person at the keyboard where possible. It grows a section
with each phase's harness: the network's loopback and soak (Phase 1), golden runs (Phase 1), seeded sneaks (Phase 3)._

## Every change

```bash
export CARGO_TARGET_DIR=/home2/quiet-research/target
cargo fmt --all
cargo clippy --workspace --all-targets   # warning-free; without --workspace, only the game's crate
cargo test --workspace
python -I tools/docs/check.py       # prints nothing
```

Then, for anything that runs:

```bash
cargo run -- --headless --frames 90                                        # logs `ran 90 ticks`, exits 0
cargo run -- --frames 60 --screenshot /home2/quiet-research/shots/<name>.png
```

and **look at the screenshot**. A change is not done until what it changes has been seen working: a log line, a
number, a picture.

Before ending a session, the spec of everything the change touched says what is now true, its "What is not built"
included; the milestones cell is flipped; the roadmap's **Next up** is current; a decision with a trade-off has its
ADR. The project's hooks hold to this: a commit is refused while `tools/docs/check.py` finds drift, and a session
that changed code under `crates/` without touching `docs/specs/` is asked once to update the spec or say why none
needs it.

## The network

```bash
cargo test -p quiet-net                                               # 42 tests, about 9 s: the sessions over a seeded loopback
cargo test --release -p quiet-net --test capacity -- --nocapture      # the numbers the network spec records
```

The capacity test prints, for each mix of dummies and players, the server's milliseconds a tick (mean and worst), the
bytes a second a client is sent, and how old others are shown. A change to what is sent or when is done once those
are read and [the network spec's table](../specs/network.md#measured) says what they are now.

## The server and the soak

```bash
cargo test -p quiet-server                                             # 16 tests, about 13 s: the host, its thread, bots, two small soaks
cargo run --release -p quiet-server --bin quiet-soak -- --bots 16 --dummies 250 --seconds 600 --link 25/10/20/0
uptime; pgrep -c rustc                                                 # what else the machine was doing
```

The soak is Phase 1's done test: a server, 250 dummies and 16 bots over UDP on this machine for ten minutes, each
bot's link a 50 ms round trip with up to 10 ms more each way and 2% lost (`--link` counts losses per thousand, each
way). It prints a line a measure and exits 0 when nobody was dropped, no client was sent over 36,000 B/s and 99
ticks in 100 were within 10 ms. `--still 200` makes 200 of the dummies stand, as most guards will. **Run it with
nothing else running**: on a machine busy with builds the tick's time doubles and its p99 fails. A change to the server, the
walker or what is sent is done once the soak has run and [the server spec](../specs/server.md#measured) says what
it printed, with the machine's load at the time.

## What a test must have done

A test is trusted once it has been seen failing: break the behaviour on purpose, watch the test fail, restore it. A
network behaviour gets a test over the loopback that fails without it.

## Sources

- `~/workplace/berlin/docs/how-to/verify.md`, `~/workplace/hlk/docs/guidelines/testing.md`,
  `~/workplace/blocks/docs/how-to/verify-a-change.md`: the practice copied
- `tools/docs/check.py`, `tools/docs/hooks.py`, `.claude/settings.json`
- `crates/quiet-net/tests/capacity.rs`
- `crates/quiet-server/src/soak.rs`, `crates/quiet-server/src/bin/quiet-soak.rs`, `crates/quiet-server/tests/soak.rs`
