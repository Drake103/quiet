# ADR 0002 — Quiet is an original game

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** Claude (2026-11-17)

---

## Context

The user asked for "an MGS V co-op version", pointing at their Steam install of *Metal Gear Solid V: The Phantom
Pain*, and in the same request for "an open world co-op stealth game" for up to sixteen players. Two of the
user's projects run a commercial game's own data from the user's install through an engine of their own (k23,
berlin), and hlk imports maps from one.

Claude does not build a recreation of an existing game — its name, characters, story, maps, art, music or look —
from that game's data or by copying it, whatever the source of the data. That rules out the k23 and berlin model
here, but not the genre: open-world tactical stealth, and the mechanics it shares across many games, are no one's
property.

---

## Decision

1. **Quiet is an original open-world co-op stealth game.** Its world, characters, names, story, art, sound and
   code are its own or licensed for it.
2. **No other game's data is read, imported or shipped**, and the MGS V install is not touched. No code reads
   another game's formats.
3. **Mechanics of the genre are fair game**: stances, light and shadow, sound, guards with alert states and
   radios, non-lethal takedowns, carrying bodies, marking, extraction. Each is designed for Quiet's own modes
   (sixteen players, rival squads) rather than reproduced from a particular game, and named in plain words.
4. **Assets come from the user's own licensed packs, CC0 libraries, or our own tools** (Blender scripts, as
   blocks makes its models). The harvest from the user's projects takes engine code only, never their importers.

---

## Consequences

**Positive:**
- A build can be sent to friends whole: nobody needs to own another game, and nothing in it is anyone else's.
- No importer, no reverse-engineered formats.

**Negative / watch out for:**
- Every model, animation, texture and sound must be made or licensed; the art pipeline is a phase of the roadmap
  of its own.
- There is no ready-made world: the valley is generated and authored.

---

## Sources

- The user's request, 2026-11-17
- `~/workplace/k23/README.md`, `~/workplace/berlin/README.md`: the model this departs from
