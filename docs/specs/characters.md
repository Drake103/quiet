# Characters

_Drafted: 2026-11-17. The reference character as it stands: how it is made from the user's Synty pack, how the
client poses its body every frame, and how it is driven and shown. The steps for a character of one's own:
[make a character](../how-to/make-a-character.md); what a person must be able to do:
[animations](../plans/animations.md). Updated: 2026-11-17, the body posed every frame (ADR 0011)._

## Making it

`tools/blender/character.py`, run headless by Blender 5.2, writes two files into `assets/characters/`
([ADR 0006](../adr/0006-mixamo-clips-retargeted-onto-syntys-rig-at-conversion.md)):

- **`soldier.glb`**: Synty's `SK_Chr_MilitaryMale_01` (1,578 triangles, 49 bones), in metres, its atlas embedded,
  facing +Z as glTF does; a Synty rifle (`SM_Wep_Rifle_Assault_01`) slung across its back, a child of the chest's
  bone; and twelve captured clips at 30 fps, Mixamo's retargeted onto the rig: an idle, a jog in eight directions,
  a jump, a landing, a death.
- **`soldier.ron`**: each clip's name, and what the converter measured of it (kind, seconds, ground velocity).

The whole conversion takes 5 s.

## Motion

The driven soldier's body is posed every frame by `crates/quiet/src/motion.rs`
([ADR 0011](../adr/0011-the-body-is-posed-every-frame.md)); no clip plays on it.

**The skeleton.** When the model is spawned, `Rig` reads every node under it, parents first, with each one's place
and rotation at rest, and finds the bones a pose turns by Synty's names (`BONES`). A missing or scaled bone is an
error.

**A gait** (`Gait`) is numbers, fitted by eye to the reference recording:

| Gait | Speed | Stride | Planted | Shape |
|---|---|---|---|---|
| `WALK` | 1.5 m/s | 1.0 s | 62% | upright, arms hanging |
| `RUN` | 4.2 m/s | 0.46 s | 38% | trunk 15° forward, elbows square and flaring back |
| `SPRINT` | 6.5 m/s | 0.4 s | 32% | trunk 31° forward, heels kicked up, arms pumping |
| `CROUCH` | 3.2 m/s | 0.7 s | 36% | back pitched 45°, head up, hips at 0.7 of standing, arms carried low in front, feet landing ahead; still, it kneels on the right knee |
| `SNEAK` | 1.3 m/s | 0.95 s | 62% | the crouch at a walk |
| `AIM` | 1.8 m/s | 0.5 s | 60% | upright behind the rifle, feet apart, any way without turning |
| `CRAWL` | 1.2 m/s | 0.8 s | — | face down on the elbows, a knee drawn up beside the body as the other arm reaches, shoulders rocking |

**The pose.** `Rig::pose` takes the gait, the place in the stride, the body's velocity and acceleration in its own
space, where the head looks and the time:

- Each foot is planted for the gait's share of the stride and carried back at the body's own speed (the stride's
  length is speed × share × period), then swung forward and lifted. So a planted foot stays where it was put at
  any speed, and at no speed the feet stand under the body.
- Each foot asks how high the ground is under it; the hips follow the lower foot, and each leg is solved from hip
  to ankle with the knee forward.
- The hips bob (lowest as a foot lands in a walk, in the middle of its time on the ground in a run), sway over the
  planted foot and turn with the stride, the shoulders against them.
- The trunk leans the way the body travels, and into its acceleration; the head stays on where the eyes look;
  standing still, the chest breathes.
- An arm swings against the other side's leg, about a point behind the hip, its elbow flaring out as it comes
  back; arms carried in front come together.
- Lying down is a second pose; between upright and lying every bone is part of the way from one to the other.

**Easing.** The soldier's speed, facing and gait follow what its stance, pace and input ask at `EASE` (9 a second): it
gathers speed and slows, and a change of stance is every number of the gait easing — a crouch sinks, going prone
is a dive forward.

## Showing it

- **Driven** (the default): this player's soldier, a walker on the server it plays through
  ([the client](client.md), [ADR 0017](../adr/0017-the-window-plays-through-a-session-whatever-its-role.md)), and every other walker the server shows as a soldier too. The window holds
  the cursor and the mouse turns the view (Escape lets the cursor go, a click takes it back). WASD moves the
  soldier the way the view looks, and its body turns to face the way it goes, the short way round
  ([ADR 0012](../adr/0012-the-body-faces-the-way-it-goes.md)); C crouches and Z lies down (each again stands);
  Shift sprints and Alt walks, or sneaks crouched, while held. The camera sits 4 m behind the right shoulder and
  above it, tilted down (`TILT`), lower and nearer for a body lying down, never under the ground; its field of
  view widens from 52° to 60° in a sprint.
- **Aiming** ([ADR 0013](../adr/0013-the-mouse-looks-and-the-right-button-aims.md)): while the right mouse button is held, standing or crouched, the body
  faces where the view looks and steps any way without turning (`Gait::AIM`, 1.8 m/s; crouched `Gait::AIM_LOW`,
  and still, it kneels); going sideways its feet step apart and together, never across. The rifle comes from the
  back to the right shoulder, pointed along the view, a hand at its grip and the other ahead on its guard, each
  arm solved from shoulder to hand; the camera closes to 1.9 m behind the shoulder and narrows to 38°; a dot
  marks the middle of the screen.
- **Unattended**: `--move RIGHT,FORWARD` (each −1 to 1) with `--stance`, `--pace`, `--aim` and `--orbit DEGREES`
  (the camera round the soldier: 90 from its right side) drives it instead of the keys and the mouse.
- **`--lineup`**: one soldier a captured clip, six a row, facing the camera; the log names each place.

An unattended run counts its ticks from when the character has loaded, so `--frames N --screenshot` pictures the
same moment every time.

## What is not built

- Other players' soldiers stand and never aim, and lying down is the server's crouch drawn lying
  ([the client](client.md#what-is-not-built)). Props do not block.
- No shot is fired: aiming points the rifle and nothing more (roadmap P2.4). No aiming lying down; the head does
  not come down to the sights; the rifle points along the view from the shoulder, not at what the dot is on.
- No vault, lean, takedown or carry ([animations](../plans/animations.md)); not aiming, the head does not turn
  to where the view looks.
- Computed motion has no weight shift or overshoot; feet stay level on a slope; the kneeling foot is not turned
  onto its toes.
- No fingers move: the hands rest on the rifle open.
- The captured clips are seen only in the lineup.

## Sources

- `crates/quiet/src/motion.rs`: `Gait`, `Rig`, `Moving`, `Pose`, `BONES`, `rifle_turn`; tests
  `a_planted_foot_stays_where_it_was_put`, `a_step_ends_where_the_next_begins`,
  `a_leg_keeps_its_bones_lengths_and_bends_forward`, `a_gait_eases_into_another`,
  `a_shouldered_rifle_points_along_the_sight_with_its_top_up`
- `crates/quiet/src/character.rs`: `read_clips`, `Stance`, `Pace`, `intend`, `carry`, `facing`, `turned`, `follow`, `STILL`,
  `EASE`, `TILT`, `PER_ROW`; tests `the_converted_soldiers_table_reads`,
  `every_stance_and_pace_has_a_gait_that_goes`, `a_body_faces_the_way_it_goes_and_turns_the_short_way`
- `tools/blender/character.py`, `assets/characters/soldier.ron`
- `/home2/quiet-research/shots/pm-sides.jpg`, `pm-crouch-side.jpg`, `pm-views.jpg`, `diag-after.jpg`, `aim-2.jpg`
  (2026-11-17)
