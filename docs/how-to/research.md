# Research

_Drafted: 2026-11-17. Where research material lives and what goes there._

## The research folder

Research is kept outside the repository, in `/home2/quiet-research/` (the user, 2026-11-17: "keep the research
at ~/home2/quiet-research"; `/home2` is the disk the other projects' research is on, `~/research` linking to
`/home2/research`):

```
/home2/quiet-research/
  notes/     surveys and studies, a Markdown file each, dated: what the four earlier projects offer, the
             Bevy 0.19 crates, the netcode and AI designs weighed
  shots/     screenshots from unattended runs (--screenshot), compared by eye or by diff
  traces/    profiles and Chrome traces (large)
  scratch/   anything made to look at once
```

`notes/` exists from the start; each other folder is made the first time something goes in it. Nothing in the
research folder is committed. What a note concludes that the code depends on is decided in an ADR or written in a
spec or a plan, which cites the note by its path and date.

## The four earlier projects

Quiet copies subsystems from the user's own projects, never from anyone else's code
([harvest](../plans/harvest.md)). They are read in place, in `~/workplace/`:

| Project | What it is | Where to look first |
|---|---|---|
| `hlk` | A first-person shooter engine on Bevy 0.19.1: walker, NPC brains, nav grid, its own netcode, console, golden runs | `CLAUDE.md`, `docs/specs/` |
| `k23` | An engine on `bevy_ecs` and wgpu: Counter-Strike-style netcode, bots with sight and hearing, sound that travels | `CLAUDE.md`, `docs/specs/` |
| `blocks` | A game on Bevy 0.19.1 and avian3d: lockstep, lobby and teams, voice chat, packaging for friends, scripted runs | `CLAUDE.md`, `docs/specs/` |
| `berlin` | An RTS engine on Bevy 0.19.1: lockstep through a relay, any-angle paths, steering, the docs tooling Quiet copies | `CLAUDE.md`, `docs/specs/` |

Copying a subsystem means reading its spec and code, copying the files, cutting what ties them to their game,
and keeping its tests. The copy says where it came from in its module's `//!` doc (project, path, commit) and
from then on is Quiet's own code.

## Sources

- The user's direction, 2026-11-17
- `~/workplace/berlin/docs/how-to/research.md`: the layout copied
