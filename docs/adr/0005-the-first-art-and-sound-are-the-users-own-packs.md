# ADR 0005 — The first art and sound are the user's own packs

**Date:** 2026-11-17
**Status:** Accepted
**Deciders:** Claude, for the user to confirm (the look above all)

---

## Context

Quiet is original (ADR 0002), so every model, animation, texture and sound must be made or licensed. The user owns,
on this machine:

- **Seventeen Synty POLYGON packs** in `~/workplace/synty` (with `CATALOG.tsv`, 4,878 assets): War (563 assets),
  War Map (106), Battle Royale (345), Farm (494), Town (703), Generic (467), Explorer Kit, Gang Warfare, Heist,
  City, Office and others. hlk already imports one of their military rigs (`SK_Chr_MilitaryMale_01`).
- **Ovani audio packs** in `/home2/yellow13/ovani`: ambient and action music, sound effects for motion and impacts,
  machinery, action.
- **Blender 5.2** and blocks' headless Blender pipeline (`~/workplace/blocks/tools/blender/`), which makes props as
  glTF with their collision boxes.

None of the packs holds animations. The user's other projects asked for realism (hlk ADRs 0283, 0287) and for
"Deadlock level, simple but nice" (blocks ADR 0125); Synty's look is stylised.

---

## Decision

1. **Until there is a person to draw** (Phase 1), placeholders: capsules and boxes.
2. **The world and its people are Synty's**: War, War Map, Battle Royale, Farm, Town, Generic and Explorer Kit cover a
   rural valley held by soldiers. They are converted from FBX to glTF by a headless Blender script in `tools/`, and
   the converted files are kept with git-lfs; the packs' source files are never committed.
3. **Animations come from a library licensed for games**, retargeted in Blender onto Synty's rig: a CC0 humanoid set
   first (Quaternius's Universal Animation Library), Mixamo where it falls short. Chosen at Phase 2 by what the
   takedowns, prone and carrying need.
4. **Sound is Ovani's**, with recorded or generated sounds where it has none.
5. **Our own props** (crates, sandbags, towers, fences) are made by blocks' Blender pipeline at metre scale; terrain
   textures and skies from Poly Haven (CC0).
6. **Builds carry the converted files only**, packed in the binary or beside it, and go only to the user's friends.

---

## Consequences

**Positive:**
- A consistent military look from day one of Phase 2, at no cost, from packs the user already licensed.
- One conversion script turns any pack the user buys later into Quiet's files.

**Negative / watch out for:**
- Stylised, not realistic. If the user wants realism, this is the ADR to supersede, before Phase 7's art pass.
- Synty's licence covers games, not the raw files: the repository stays private and builds are not published.

---

## Sources

- `~/workplace/synty/CATALOG.tsv`, `~/workplace/synty/AGENTS.md`; `/home2/yellow13/ovani` (listed 2026-11-17)
- `/home2/quiet-research/notes/harvest-hlk.md`, `harvest-blocks.md`: the import and the Blender pipeline
