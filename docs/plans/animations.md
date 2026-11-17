# Animations

_Drafted: 2026-11-17. Every clip a person in Quiet needs, from the [game design](game-design.md), with what each must
do for the engine to use it, and which exist. Status: **Have** (in `assets/characters/soldier.glb`, captured, or
posed live by the game, [ADR 0011](../adr/0011-the-body-is-posed-every-frame.md)), **Need**. Clips
come from Mixamo for now ([ADR 0006](../adr/0006-mixamo-clips-retargeted-onto-syntys-rig-at-conversion.md)); the
"search" column is what to look for there. Steps to add one: [make a character](../how-to/make-a-character.md)._

## Rules every clip follows

- **T-pose rest, 30 fps**, on the same skeleton as the others in its set.
- **Cycles loop**: the last frame meets the first. Each direction of a gait is its own clip; eight, 45° apart.
  Cycles of one gait are about the same length, so they blend in phase.
- **Travel is measured, not kept**: the converter takes the hips' travel out and records the speed. A gait's speed
  is the walker's speed for it ([game design](game-design.md#the-player): walk 1.8, run 4.0, sprint 6.0,
  crouch-walk 1.4, crouch-run 3.0, crawl 0.8 m/s, all [stand-in]); a clip far from its speed slides or is played
  faster or slower to match.
- **Paired clips** (a takedown: the attacker's and the victim's) are made together on two skeletons placed as they
  start, the same length, and played from the same tick.
- **Transitions** (standing to crouched, crouched to prone) are `once` clips that end in the next stance's idle pose.

## The list

| Group | Clip | Kind | Status | Search (Mixamo) | Built in |
|---|---|---|---|---|---|
| Standing | idle | idle | **Have** | "Idle" | P0.3 |
| | run ×8 directions | cycle | **Have** (posed live, 4.2 m/s; the captured jog plays in the lineup) | "Jog Forward/Backward/Strafe/Diagonal" | P0.6 |
| | walk ×8 | cycle | **Have** (posed live, 1.5 m/s) | or "Walking", "Walk Strafe", "Walk Backward" | P0.4 |
| | sprint forward | cycle | **Have** (posed live, 6.5 m/s) | or "Sprint" | P0.4 |
| | turn on the spot left/right | once | Need | "Left Turn", "Right Turn" | P2.1 |
| Crouched | idle | idle | **Have** (posed live) | or "Crouch Idle" | P0.4 |
| | walk ×8 | cycle | **Have** (posed live: run 3.2, sneak 1.3 m/s) | or "Crouched Walking", "Crouch Strafe" | P0.4 |
| | stand → crouch, crouch → stand | once | **Have** (the gait eases) | "Standing To Crouched", "Crouch To Stand" | P0.6 |
| Prone | idle | idle | **Have** (posed live) | or "Prone Idle" | P0.4 |
| | crawl forward, back | cycle | **Have** (posed live, 1.2 m/s); left, right Need | or "Crawling", "Prone Forward/Backward" | P0.4 |
| | crouch → prone, prone → crouch; a dive | once | **Have** (the gait eases: going prone is a dive) | "Crouch To Prone", "Prone To Crouch" | P0.6 |
| Obstacles | vault low wall | once | Need | "Vault", "Jump Over" | P2.1 |
| | climb up 1.2 m | once | Need | "Climbing", "Climb Up Wall" | P2.1 |
| | jump, fall, land | once | **Have** (jump up, fall to landing) | "Jumping Up", "Falling To Landing" | P0.3 |
| Lean and aim | lean left/right (standing, crouched) | idle | Need | "Lean Left/Right" (or made by turning the spine in code) | P2.1 |
| | aim rifle (standing, crouched) | idle | **Have** (posed live: the rifle shouldered, the arms solved onto it); pistol and prone Need | "Pistol Idle", "Rifle Aiming Idle", "Prone Aiming" | P0.7 |
| | fire, reload pistol and rifle | once | Need | "Shooting", "Reloading" | P2.4 |
| | throw (a stone) | once | Need | "Throw" | P2.6 |
| | binoculars | idle | Need | "Looking Through Binoculars" (or a pose) | P2.6 |
| Hands on people | takedown from behind (attacker + victim) | once, paired | Need | "Choke", "Neck Hold" (two skeletons) | P2.6 |
| | hold-up: hands up, kneel, lie down | once + idle | Need | "Surrender", "Kneeling", "Hands Up" | P2.6 |
| | pick up a body, carry (idle, walk ×4), drop | once + cycle | Need | "Fireman Carry" (carrier and carried) | P2.6 |
| | drag a body | cycle | Need | "Dragging" | P2.6 |
| Hurt | hit reactions front, back, left, right | once | Need | "Hit Reaction" | P2.4 |
| | fall asleep (dart), knocked out | once + idle | Need | "Falling Down", "Knocked Out", "Sleeping Idle" | P2.4 |
| | downed: crawl, idle; revive (reviver + downed) | cycle + idle + paired | Need | "Injured Crawl", "Injured Idle", "Helping Up" | P5.5 |
| | death front, back | once | **Have** (front) | "Dying", "Death From Back" | P0.3 |
| Guards | patrol walk, look around, smoke, talk, sit, sleep | cycle + idle | Need | "Walking", "Looking Around", "Smoking", "Talking", "Sitting Idle", "Sleeping" | P3.1 |
| | radio call, alarm press | once | Need | "Talking On Phone", "Button Pushing" | P3.3 |
| | search (sweep with rifle), investigate | cycle + idle | Need | "Rifle Walk", "Looking Around" | P3.3 |
| | wake a sleeper (waker + sleeper) | once, paired | Need | "Kicking", "Getting Up" | P3.4 |
| The target | walk restrained, escorted | cycle | Need | "Walking With Hands Tied" (or a pose) | P5.3 |
| Extraction | clip the balloon, lifted | once + idle | Need | "Kneeling Pick Up", "Hanging Idle" | P5.4 |

About 120 counting directions. Locomotion in every stance and the changes between stances are posed live; next,
for P2.1: the vault, the lean and turning on the spot, as pose functions; then the paired actions of P2.6
(takedown, carry), captured or posed.

## Sources

- [game design](game-design.md), [roadmap](roadmap.md)
- `assets/characters/soldier.ron`: what exists
