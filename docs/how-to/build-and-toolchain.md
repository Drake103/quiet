# Build and toolchain

_Drafted: 2026-11-17. What a machine needs to build and run Quiet, and where the builds go._

## The toolchain

- **Rust stable** (1.99 on 2026-11-17), edition 2024. No nightly, no extra linker: Rust links x86-64 Linux with
  `rust-lld` itself.
- **Bevy `=0.20.1`** comes through cargo ([ADR 0009](../adr/0009-bevy-0-20-1.md)).
- **Linux system libraries** Bevy needs: ALSA, udev, Wayland, xkbcommon and a Vulkan driver (on Arch and CachyOS:
  `alsa-lib systemd-libs wayland libxkbcommon vulkan-icd-loader`; on Ubuntu: `libasound2-dev libudev-dev
  libwayland-dev libxkbcommon-dev`). libopus is installed for voice later (Phase 6).
- **Python 3** for the docs checker and hooks (`python -I tools/docs/check.py`).
- **Blender 5.2** for converting asset packs: the reference character
  ([make a character](make-a-character.md)), props later
  ([ADR 0005](../adr/0005-the-first-art-and-sound-are-the-users-own-packs.md)).
- **git-lfs** for `assets/**/*.glb` (`.gitattributes`).

## Where builds go

`/workplace` is short of room, so builds go to the research disk, as hlk's do:

```bash
export CARGO_TARGET_DIR=/home2/quiet-research/target
```

Put it in the shell's profile, or give it to every cargo command. The binaries land in
`/home2/quiet-research/target/debug/` (or `release/`).

## Build and run

```bash
cargo build                                    # the first build compiles Bevy: 4 min 13 s on 8 cores
cargo run                                      # a window on the test ground
cargo run -- --headless --frames 90            # no window, 90 ticks as fast as they go, then exit
cargo run -- --frames 60 --screenshot /home2/quiet-research/shots/x.png   # the 60th tick's frame, then exit
cargo test --workspace && cargo clippy --workspace --all-targets && cargo fmt --all
python -I tools/docs/check.py                  # the docs against the code; prints nothing when they agree
```

The dev profile optimises dependencies fully and Quiet's own code lightly, with line tables only, as hlk's does.

## Builds for friends

Linux, Windows (cross-built on Linux with cargo-zigbuild) and macOS (on a Mac) packages come with the first playtest,
copied from blocks' `packaging/` ([harvest](../plans/harvest.md), roadmap P3.7). Until then there is nothing to send.

## Sources

- `~/workplace/hlk/docs/how-to/build-and-toolchain.md`: `CARGO_TARGET_DIR` under the research folder
- `/home2/quiet-research/notes/harvest-blocks.md`: the packaging to copy
- The first build and run, 2026-11-17
