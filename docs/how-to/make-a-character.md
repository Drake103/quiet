# Make a character

_Drafted: 2026-11-17. Every step from a rigged model and its clips to a character the game draws, as the reference
soldier was made ([characters](../specs/characters.md), [ADR 0006](../adr/0006-mixamo-clips-retargeted-onto-syntys-rig-at-conversion.md)).
A character of your own takes the same steps; where it differs from the soldier, the step says what to change._

## What you need

| Thing | The soldier's | Yours |
|---|---|---|
| A rigged model (FBX) in a T-pose, its texture | `SK_Chr_MilitaryMale_01.fbx`, `PolygonBattleRoyale_Texture_01_A.png` (Synty Battle Royale) | Any humanoid in a T-pose, its skeleton's bones named consistently |
| Clips on a humanoid skeleton (FBX), also from a T-pose | Twelve Mixamo clips, `mixamorig:` skeleton, 30 fps | Mixamo's (download "Without Skin", 30 fps), or your own on any skeleton |
| Blender 5.2 | | |

Keep source files outside the repository: the soldier's clips are in `/home2/quiet-research/sources/mixamo/`.

## The steps

1. **Check both rest poses.** Retargeting copies each bone's turn away from rest, so both skeletons must rest in the
   same pose (both T-pose: arms out along the side axis, legs straight down). Open each FBX in Blender and look; a
   model in an A-pose needs a pose correction first.
2. **Map the bones.** Write which of the clips' bones drives which of your model's: the `BONES` table at the top of
   `tools/blender/character.py` (hips, three spine bones, neck, head, and per side: clavicle, upper arm, forearm,
   hand, thigh, shin, foot, toe). Bones left out stay at rest.
3. **List the clips** (for one-off actions and the lineup; locomotion is posed by the game, below). Each row of `CLIPS` names a clip as the game will call it, its kind, and its source file:
   - `idle`: standing still; exactly one is needed.
   - `cycle`: a loop the feet travel by (walk, jog, crawl, in any direction). Its first and last frames must match.
   - `once`: played from start to end (a jump, a takedown, a death).
4. **Point at your files**: `CHARACTER` and `TEXTURE` at the top of the script, or copy the script for a second
   character.
5. **Run it**:

   ```bash
   blender -b --factory-startup -P tools/blender/character.py -- \
       --synty ~/workplace/synty --clips /home2/quiet-research/sources/mixamo --out assets/characters
   ```

   For each clip it prints its length and the ground velocity its hips travelled at. Check them: a forward cycle
   should be +Z, a left one +X, a backward one −Z, an idle near zero. A cycle that travels the wrong way has the
   wrong file or a mirrored download.
6. **Look at every clip**: `cargo run -- --lineup --frames 20 --screenshot /home2/quiet-research/shots/lineup.png`
   (the log names each place). Twisted limbs mean a wrong bone in the map or rest poses that differ; a soldier
   floating or sunk means the hips' height.
7. **Drive it**: `cargo run`, then WASD, and the right mouse button to turn. Feet that slide mean a cycle's velocity
   is off; a pop between two directions means a gap in the cycles' directions (eight, 45° apart, is enough).
8. **Commit the result**, not the sources: `assets/characters/*.glb` go through git-lfs (`.gitattributes`), the
   `.ron` beside it is text.

## Motion made from numbers

Walking, running, crouching and crawling need no clip: the game poses the body every frame
([ADR 0011](../adr/0011-the-body-is-posed-every-frame.md), [characters](../specs/characters.md#motion)). A gait is a constant in
`crates/quiet/src/motion.rs` (`Gait::RUN` and the others):

| Number | Means |
|---|---|
| `speed` | metres a second at full input |
| `period`, `duty` | seconds a stride, and the share of it a foot is planted (under a half, the body flies between steps) |
| `lift`, `ahead` | metres a swinging foot rises; how far ahead of the hips the feet land, as a share of the stride |
| `hips`, `hips_still`, `bob` | the hips' height as a share of standing, moving and still; how far they rise and fall |
| `lean`, `lean_still`, `twist` | radians: the trunk the way it goes, and forward when still; the hips' turn with the stride |
| `arm`, `elbow`, `reach` | radians: the arms' swing, the elbows' bend, how far forward the arms are carried |
| `stagger` | metres the left foot stands ahead and the right behind when still: a crouch kneels |

Change a number, `cargo run`, and look; or see one moment of the stride from the side:
`cargo run -- --move 0,1 --stance crouch --orbit 90 --frames 104 --screenshot <file>` (change `--frames` by a few
to step through the stride). A character of your own needs its bone names in `BONES` and in the pose functions
where Synty's are, and unscaled bones.

## Props

`tools/blender/props.py` turns Synty static meshes into one library the game places by name
([the look](../specs/look.md#props)):

```bash
blender -b --factory-startup -P tools/blender/props.py -- --synty ~/workplace/synty --out assets/props
```

A prop is a row of `PROPS`: Quiet's name, a part of the pack's folder name, Synty's name (found in the packs'
`CATALOG.tsv`, which also names its atlas), a scale (100 for War's files), and whether it is a plant to tint dry.
It prints each prop's size in metres: check it against what the thing is. The game places a prop by a row in
`OUTPOST` or `SCATTERED` in `crates/quiet/src/ground.rs`.

## What the converter does, so you can check it

- Imports the model, puts its centimetres and axis turn into the bones (`transform_apply`), and sets the texture.
- For each clip and each frame: every mapped bone's world rotation × the inverse of its rest × your bone's rest is
  your bone's world rotation; turned into each bone's local rotation down the hierarchy and keyed.
- The hips' place is scaled by the two skeletons' hip heights; their travel across the ground is taken out, frame by
  frame, and kept as the clip's velocity.
- Writes one glTF (Y up, facing +Z) with an animation a clip, and the table of clips beside it.

## Sources

- `tools/blender/character.py`, `tools/blender/props.py`; `crates/quiet/src/character.rs`,
  `crates/quiet/src/motion.rs`, `crates/quiet/src/ground.rs`
- [ADR 0006](../adr/0006-mixamo-clips-retargeted-onto-syntys-rig-at-conversion.md)
