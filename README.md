# Quiet

An original open-world co-op stealth game for 1 to 16 players, in Rust on Bevy 0.20.1. Squads cross a guarded valley
by day or night; the garrison sees, hears, radios its command posts, raises the alarm and searches. In
**Extraction**, up to four squads of four race to find, capture and extract one person held in the valley. In
**Operation**, everyone plays together against the garrison. See [`docs/plans/game-design.md`](docs/plans/game-design.md).

## Status

Phase 0 is done: the workspace, the docs and their checks, and a skeleton — a window on a test ground, the same app
headless, unattended runs and screenshots — and a reference character: a Synty soldier with Mixamo clips
retargeted onto it, driven with WASD or stood in a lineup of every clip. Next is Phase 1: the netcode, sixteen bots
on one server, measured before the game is built on it. See [`docs/plans/milestones.md`](docs/plans/milestones.md) and
[`docs/plans/roadmap.md`](docs/plans/roadmap.md).

## Build

```bash
export CARGO_TARGET_DIR=/home2/quiet-research/target
cargo run                               # a window on the test ground
cargo run -- --headless --frames 90     # no window: 90 ticks, then exit
cargo run -- --lineup                   # every animation clip, side by side
cargo run -- --help
```

Linux needs ALSA, udev, Wayland, xkbcommon and Vulkan: [`docs/how-to/build-and-toolchain.md`](docs/how-to/build-and-toolchain.md).

## Docs

- [`CLAUDE.md`](CLAUDE.md): working guide, ground rules, layout
- [`docs/specs/architecture.md`](docs/specs/architecture.md): the system as it stands
- [`docs/plans/roadmap.md`](docs/plans/roadmap.md): what comes next, phase by phase
- [`docs/plans/harvest.md`](docs/plans/harvest.md): what is copied from k23, hlk, blocks and berlin
- [`docs/adr/`](docs/adr): decisions and why
