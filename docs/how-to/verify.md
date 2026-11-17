# Verify a change

_Drafted: 2026-11-17. What proves a change done, without a person at the keyboard where possible. It grows a section
with each phase's harness: the network's loopback and soak (Phase 1), golden runs (Phase 1), seeded sneaks (Phase 3)._

## Every change

```bash
export CARGO_TARGET_DIR=/home2/quiet-research/target
cargo fmt --all
cargo clippy --all-targets          # warning-free
cargo test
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

## What a test must have done

A test is trusted once it has been seen failing: break the behaviour on purpose, watch the test fail, restore it. A
network behaviour gets a test over the loopback that fails without it.

## Sources

- `~/workplace/berlin/docs/how-to/verify.md`, `~/workplace/hlk/docs/guidelines/testing.md`,
  `~/workplace/blocks/docs/how-to/verify-a-change.md`: the practice copied
- `tools/docs/check.py`, `tools/docs/hooks.py`, `.claude/settings.json`
