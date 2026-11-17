# Quiet — the game

_Drafted: 2026-11-17. The game Quiet is built toward: its modes, a round, the player's means, the garrison, the
valley, and the numbers the build is held to. A target, not a description of the code: what is built is in the
specs, and its state in [`milestones.md`](milestones.md). Numbers marked **[stand-in]** are first guesses, there to
be built with and tuned by play (k23's practice, the user, 2026-10-09)._

**TL;DR.** An original open-world tactical stealth game for 1 to 16 players ([ADR 0002](../adr/0002-quiet-is-an-original-game.md)).
Squads cross a guarded valley — outposts, roads, a walled compound — by day or by night. The garrison sees, hears,
reports to its command posts, raises the alarm, sends reinforcements and searches. The flagship mode is
**Extraction**: up to four squads of four race to find, capture and extract one person held in the valley, the
garrison everyone's obstacle (the user, 2026-11-17: "4 of 4 player teams trying to extract a certain person on the
map"). **Operation** is the same valley played together against the garrison alone.

## Pillars

1. **Every detection has a reason the player can read.** Light, stance, motion, sound, distance and line of sight
   decide whether a guard sees you; the game shows which guard is noticing, from where, and how close he is to
   certain.
2. **The garrison is a system, not a script.** Guards report to a command post by radio; a post that stops answering
   is checked; the alarm spreads by radio and siren, not by telepathy; cut the radio and it does not spread.
3. **Four squads, one target.** Rival squads share the valley and its guards. A loud squad makes the valley harder
   for everyone near it, and a carried target can be taken.
4. **Friends first.** Host from the menu or run a server, join by address, talk on the squad radio or out loud to
   whoever stands near — rivals included.

## Modes

| Mode | Players | Goal | Built in |
|---|---|---|---|
| **Operation** | 1–16, one side | Objectives against the garrison: extract the target, free prisoners, destroy the radio mast or fuel, take documents, mark every guard in an outpost | Phase 3 (one outpost), Phase 4 (the valley) |
| **Extraction** | 2–4 squads of 1–4 | The first squad to extract the target wins | Phase 5 |
| Later: Rescue race, Defend | — | In the roadmap's last phase | Phase 8 |

## A round of Extraction

1. **The lobby.** Up to sixteen players pick squads A to D. The host sets the time of day the round starts at
   (dawn, day, dusk, night), the round's length (40 minutes **[stand-in]**), and whether the fallen come back.
2. **Insertion.** Each squad starts at its own edge of the valley, on foot, at the same moment.
3. **Intel.** The target is held in one of three to five buildings, and nobody knows which. Squads narrow it down by
   making a guard talk (held up, or woken from a takedown), by reading a command post's documents, or by watching:
   the target is moved under escort between buildings at set hours.
4. **Capture.** The target is subdued like a guard, then restrained, and either carried (slow, quiet) or walked at
   gunpoint (faster, but he shouts when guards are near). The target cannot die: what would kill him downs him,
   and he can be stabilised and carried on. Nobody wins by denying everybody.
5. **Extraction.** Two ways out:
   - **The landing zone.** Call the helicopter from a radio — a command post's, or the long-range set one of the
     squad carries — to one of the valley's landing zones. It lands 90 s later **[stand-in]** and waits 30 s. It is
     loud: guards near it are drawn to it and every squad sees it coming.
   - **The lift balloon.** Clip it to a restrained target under open sky; it inflates (5 s) and climbs (10 s) to be
     snatched by a passing plane **[stand-in]**. It is seen from a kilometre away. Guards on alarm and rival squads
     can shoot it down, and the target falls where it was.
6. **The end.** The first squad to extract the target wins. At time-out nobody does: the garrison held him.

**Falling and coming back.** At zero health a player is downed: crawling, able to call for help. A squadmate
revives in 10 s **[stand-in]**. Left 60 s, the downed player is out; out players come back at their squad's
insertion point after 90 s, a whole squad out at once after 120 s together **[stand-in]**. The host can turn coming
back off. A downed player carrying the target drops him.

**Squad against squad.** Rivals can be shot, taken down, held up and robbed of the target. Friendly fire within a
squad is on by default.

## The player

**Moving.** Three stances, each with a walk, a run and (standing only) a sprint, from silent to loud:

| Stance | Height | Speeds (m/s) **[stand-in]** | Heard |
|---|---|---|---|
| Standing | 1.8 m | walk 1.8, run 4.0, sprint 6.0 | walk on grass silent; run and sprint loud on gravel, metal, boards |
| Crouched | 1.1 m | walk 1.4, run 3.0 | walk silent; run quiet |
| Prone | 0.4 m | crawl 0.8 | silent |

Vault and climb up to 1.2 m, drop 3 m unhurt **[stand-in]**. Lean out from a corner from any stance. No sticky
cover.

**Being seen and heard.** A small eye on the HUD fills with how visible the player is right now (light, stance,
motion, concealment); an arrow at the screen's edge shows each guard who is noticing, filling toward certain. Steps
make noise by speed and surface; rain masks it.

**Hands.**

- **Takedown** from behind within 1.5 m of a guard who has not seen you: a hold, then choke him out (asleep for
  5 minutes **[stand-in]**) or make him talk.
- **Hold-up**: aim at an unaware guard from behind within 8 m and he puts his hands up; make him lie down, or talk.
- **Carry** one body (a guard or the target) at a walk; drop it; hide it in tall grass, a bush, a container.
- **Throw** a stone (any number, picked up from the ground) to draw a guard to where it lands.
- **Mark** a guard by looking through binoculars or aiming at him for a second: the squad sees him outlined, through
  walls, for 10 minutes **[stand-in]**. Marks belong to the squad.

**Kit.** A tranquilliser pistol (a dart sleeps a guard 2 s after it hits, at once in the head), a suppressed pistol,
a rifle (loud unless suppressed), binoculars, a squad radio, two lift balloons, smoke grenades, a medkit, a
flashlight. Everyone starts with the same kit in Phases 2–5; loadouts are a later choice.

## The garrison

**Size.** 150 to 250 guards in the first valley: six to eight outposts of 6 to 12, the compound of 20 to 30, posts
of two or three on the roads, patrols of two to four between them.

**Routines.** Guards stand posts, walk patrol routes (each stop an action: look, smoke, talk), change shift at dawn
and dusk, and sleep at night, when fewer are awake and more lights are on.

**The command post.** Each outpost has one, with a radio. Guards radio what they find to it, with the delay of
someone speaking; it calls each guard every five minutes **[stand-in]**, and a guard who does not answer is gone to
look for. It raises the outpost's alarm, tells the neighbours and calls reinforcements. Destroy the radio and the
outpost can only shout.

**The alert ladder,** per outpost:

```mermaid
stateDiagram-v2
    Calm --> Suspicious: a glimpse, a noise, a missing guard
    Suspicious --> Calm: nothing found
    Suspicious --> Alarm: an intruder identified, a body found
    Calm --> Alarm: an intruder identified, a body found
    Alarm --> Search: contact lost
    Search --> Alarm: contact again
    Search --> Wary: three minutes without contact
    Wary --> Alarm: an intruder identified
    Wary --> Calm: ten minutes without an incident
```

- **Calm**: routines.
- **Suspicious**: one or more guards go to look at what they glimpsed or heard; the rest carry on.
- **Alarm**: a siren; every guard armed and moving on the threat; the post calls its neighbours; reinforcements come
  by road.
- **Search**: guards sweep outward from the last place the intruder was known to be, in pairs.
- **Wary**: routines again, with doubled attention, more guards awake, flashlights at night.

**Seeing.** Each guard has a view cone (wide and short for the edge of vision, narrow and long ahead) and a belief
per intruder that fills by a sight score — distance, place in the cone, light falling on the intruder, stance,
motion, concealment (grass, bushes, shadow), weather — and drains when nothing is seen. At a third he turns to look;
at two thirds he walks over; full, he is certain, and the outpost goes to alarm **[stand-in]**. A standing, moving
person in daylight is certain at 25 m in a second; in the dark, unlit and prone, a guard walks past at 3 m
**[stand-in]**.

**Hearing.** A noise has a loudness that is its reach in metres; walls between muffle it, and a sound can be heard
the way round a building. A guard hears roughly where a noise came from, never exactly, and goes to look there.
Hearing alone makes a guard suspicious, never certain.

**Noticing.** Guards also notice: a body, a sleeping colleague (whom they wake), an open door that was shut, a light
shot out, a missing colleague at the radio check, a rising lift balloon, gunfire far away (its direction), squads
fighting each other.

**The valley's readiness.** Each alarm raises the valley's readiness by a step, from 0 to 3: more patrols, helmets,
floodlights at night, and at 2 the target is moved by convoy to another building — an event every squad can see and
intercept. It falls a step for every 15 minutes without an alarm **[stand-in]**.

## The valley

The first region is a 2 × 2 km valley ringed by mountains: a river bed, farms and a village, roads linking six to
eight outposts and the compound, landing zones in the open, cliffs and woods. Most buildings are closed shells; the
command posts and the compound's main buildings can be entered. Its terrain is generated and then authored, its
buildings and props from the user's own asset packs ([ADR 0005](../adr/0005-the-first-art-and-sound-are-the-users-own-packs.md)).

**Time.** The round's start time is the lobby's choice; time then runs at an hour of the valley's every ten minutes
**[stand-in]**, so a round that starts at dusk ends at night. Sun and moon are where the date and latitude put them.

**Weather** (Phase 7): clear, overcast, fog (sight halved), rain (hearing halved, sight down by a third)
**[stand-in]**.

## What the player sees and hears

Third person over the shoulder, shoulders swapped by a key, the camera closing in to aim. A minimal HUD: the eye,
the noticing arrows, the squad's health, the kit in hand. A map screen: the valley, the squad, marks and pins.
Guards speak their state aloud ("Did you hear that?", "Contact!", "All clear") and over the radio, in the valley's
own words. Music follows the nearest outpost's alert.

## Numbers the build is held to

| Measure | Target |
|---|---|
| Players | 16, in four squads of four |
| Guards | 250 in the 2 × 2 km valley |
| Server tick | 30 Hz ([ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md)); p99 ≤ 12 ms a tick at full load, so a player can host and play |
| Down a client | ≤ 36 KB/s, one ≤ 1,200 B datagram a tick |
| Up a host serving fifteen | ≤ 4.3 Mbit/s, voice besides |
| Playable at | 150 ms round trip, 2% loss |
| Client | 60 fps at 1440p on an RTX 3060-class GPU |
| A round | 40 minutes by default |

## Not in the game

- No story campaign; Operation alone is the practice ground.
- No base to build, no economy, no persistent unlocks before Phase 8.
- No vehicles before Phase 8; no companions — the squad is the companion.
- No matchmaking or public servers: friends host, or run a server.

## Sources

- The user's request, 2026-11-17
- [ADR 0002](../adr/0002-quiet-is-an-original-game.md), [ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md),
  [ADR 0005](../adr/0005-the-first-art-and-sound-are-the-users-own-packs.md)
- `/home2/quiet-research/notes/harvest-hlk.md`, `harvest-k23.md`: the perception, hearing and match code the design
  leans on
