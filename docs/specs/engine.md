# Engine

_Drafted: 2026-11-17. `quiet-engine` as it stands: the simulation's world and its tick, commands, events, what a game
registers, what a server sends and a client predicts, input recordings, collision and the walker. Ported from k23's
engine core ([ADR 0014](../adr/0014-the-engine-is-k23s-core-turned-to-bevys-axes-at-30-hz.md)). The network's
sessions run on it ([network](network.md)); the client is hooked to it in roadmap P1.4._

_Updated: 2026-11-17. A walker standing still stays where it stood to the bit (`SETTLED`), so a server sends it
once ([ADR 0016](../adr/0016-one-valley-for-both-ends-hosted-by-k23s-host.md)); the server runs on the
engine ([server](server.md))._

## The crate

`crates/quiet-engine` depends on `bevy_ecs`, glam, parry3d, postcard, serde and thiserror, and not on Bevy's app
([ADR 0004](../adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md)). It names no game thing, prints
nothing, and reads no clock, window, device or socket.

| Module | Holds |
|---|---|
| `engine.rs` | `Engine`, `Stage`, the inputs' entry points, `Successor`, what is drawn between ticks |
| `tick.rs` | `TICK_RATE`, `TICK`, `Clock`, `Tick`, `ticks` |
| `command.rs` | `View`, `Buttons`, `UserCommand` |
| `spectator.rs` | `Position`, `PreviousPosition`, `Spectator` |
| `event.rs` | `Event`, `Events`, `Ears` |
| `registry.rs` | `Replicated`, `Replica`, the registry behind `Engine::keep`, `send` and `order` |
| `replicate.rs` | What a server reads to send, `Engine::receive`, `Engine::predict` |
| `replay.rs` | `Input`, `Recording`, `Playback`, `Divergence` |
| `collision.rs` | `Level`, `CollisionWorld`, `Hit`, `UprightCapsule` |
| `walker.rs` | `Walker`, `Motion`, `Stance`, `Gravity`, `Crowded` |
| `math.rs`, `fnv.rs` | `eased`, `shortest_turn`; `Fnv`, the fingerprint's hash, which the network hashes a build with |

## Space

Bevy's: right-handed, Y up, metres, forward −Z, right +X. A `View` is a yaw about +Y, positive to the left as
`Quat::from_rotation_y` turns, and a pitch above the horizon, in radians; with both 0 it looks along −Z.
`View::forward` and `View::right` are the only place a yaw becomes a direction. k23's code was turned to these axes
when it was copied; nothing converts at run time.

## The tick

An `Engine` owns a `bevy_ecs` `World` (public, as `world`), one schedule on the single-threaded executor, and a
`Clock`. `TICK_RATE` is 30 ([ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md)); a `TICK` is
33,333,333 ns.

- `Engine::advance` takes a frame's real time and runs the ticks due, at most `MAX_TICKS_PER_FRAME` (4, 133 ms); time
  owed beyond them is dropped. `Engine::due` only counts them, for a session that runs its own; `Engine::step` runs
  one.
- A step makes the inputs a playback has for it, adds one to `Tick`, runs the schedule, forgets bevy's removal
  records (`forget_removals`), then keeps or compares the fingerprint when one is due.
- The schedule is eight stages in one chain. A game adds its systems to a stage with `Engine::add_systems`:

| `Stage` | The engine runs | Meant for a game's |
|---|---|---|
| `Start` | `PreviousPosition` takes each `Position`; spectators fly | |
| `Rules` | | mode rules |
| `Decide` | | decisions, reading the last tick's events |
| `Move` | walkers walk | other movers |
| `Animate` | | choice of what bodies play |
| `Pose` | the last tick's `Events` are cleared | poses, and what moving told |
| `Fire` | | weapons |
| `Fly` | | what was fired |

Between ticks, `Engine::drawn_position` is an entity's place between its last two ticks by the clock's share of a
tick, and `Engine::drawn_eye` a walker's eye above it.

## Commands and inputs

A `UserCommand` is a component: a `View`, a movement of two axes (x to the view's right, y along its level forward,
−1 to 1), `Buttons` and `seen`, the tick whose world its sender was looking at (for lag compensation, not yet read).
`Buttons` are bits: `SPRINT`, `JUMP`, `CROUCH`, `WALK`, and from `Buttons::GAME` up a game's own. Every system reads
a command through `UserCommand::sanitized`: a number that is not finite is 0, pitch stays within `MAX_PITCH`, movement
within −1 to 1. In postcard a command whose rest is its defaults is its view alone, 9 bytes.

The world changes from outside its ticks only through an `Input`: `Spectate` (`Engine::spawn_spectator`), `Enter` a
walker (`Engine::enter`), `Speed` (`set_speed`), `Command` (`Engine::command`), `Give` a registered component
(`Engine::give`, and `Engine::take_order` for one a controller may set, from bytes), `Leave` (`Engine::leave`). An
input that names an entity the world has not, or bytes that do not read, does nothing. `Engine::spawn_walker` and
`add_spectator` add without an input, for starting a world.

## Recordings

`Engine::record` starts a `Recording`: every input with the ticks run when it came, and the world's fingerprint
then, every `FINGERPRINT_EVERY` ticks (a second) and at the end (`stop_recording`). A command or a gift replaced
before a tick saw it is recorded once. `Engine::play` feeds a recording into a world started the same way and
compares fingerprints; the first that differs is the playback's `Divergence`. `Engine::fingerprint` is an FNV-1a
hash of the ticks run, the last tick's events and every registered component with its entity. The same inputs give
the same world bit for bit on the same build and machine.

## What a world is made of

Every component a tick reads or changes is registered, in order, which numbers it (a `u8`):

- `Engine::keep`: the server's alone; in the fingerprint, never sent.
- `Engine::send`: sent to clients as its `Replicated` says: `to_owner` and `to_others` (what each is sent of it, or
  nothing), `mapped` (the server's entities it names made the client's), `blended` (its value between two ticks, if
  it blends).
- `Engine::order`: kept, and set by its entity's controller.
- `Engine::send_entities_with`: entities with that component are sent at all.

Registering also makes the component known to the `World`, so a client's world, which never runs a tick, can be
queried for it. The engine registers its own first: `Position` (sent, blends), `PreviousPosition` (kept),
`Spectator` (sent), `Walker` (sent), `Motion` (sent to its owner alone), `Crowded` (kept), `UserCommand` (sent to
others as its view alone, which blends; to its owner not at all), `Successor` (kept), `Ears` (kept). Spectators and
walkers are sent. `Engine::layout` hashes the names and kinds in order, for two builds to compare;
`Engine::unregistered` names components in the world that were not registered.

## Sending and receiving

A `Replica` is one entity's sent components, each its number and its postcard bytes.

- `Engine::replica` and `Engine::replicas` give them as the owner or as anyone else is sent them.
- `Engine::change_tick` marks now; `Engine::replicas_since` with that mark and the replicas kept from then gives
  `None` for every entity none of whose sent components changed, came or went since, by bevy's change ticks.
- `Engine::receive` gives an entity a component from a snapshot's bytes, or takes it off, mapping the entities it
  names; an entity first placed is drawn from there.
- `Engine::blend` is a component's bytes part of the way between two ticks'.
- `Engine::reveal_with` adds a game's say on which entities an owner is sent as their own owners are;
  `Engine::revealed` asks.
- `Engine::successor` follows `Successor` to the entity a controller controls now.

## Prediction

`Engine::predict` moves one entity a tick along its command as the tick would, and nothing else: stage by stage,
the engine's part (in `Move` a spectator flies and a walker walks, among the other walkers where the world has
them), then each `Predictor` a game gave for that stage (`Engine::predict_with`). It returns the events told,
taken out of the world. A walker predicted lands where the tick puts it, bit for bit, given the same world.

## Events

An `Event` is told once: a `kind` its game numbers, the entity it is of, where, a `reach` in metres
(`f32::INFINITY` for everywhere) and a `value` in postcard its game reads. `Events` holds the last tick's, from
`Stage::Pose` of one tick to `Stage::Pose` of the next, so a game's `Decide` reads the tick before's. The engine
makes none. `Ears` is how many times an event's reach an entity hears it from, for a server to send by.

## Collision

A `Level` is static geometry in world space: `vertices` and `triangles` over them, and `boxes`, each the unit cube
placed by a transform. `Level::add_box` adds one along the axes; `Level::add_heightfield` adds ground from a height
function as a grid of squares, two triangles each. Triangles are wound anticlockwise seen from outside.

`CollisionWorld::new` bakes a level into one parry3d triangle mesh; a triangle that names a missing vertex is an
`Error::Collision`. It is a resource, empty until a binary inserts one.

- `CollisionWorld::cast_ray`: the first surface along a ray, from either side, as a `Hit` (distance, point, normal
  facing the caster).
- `CollisionWorld::cast_capsule`: how far an `UprightCapsule` moves before it comes within a margin of the world. A
  capsule already within the margin is stopped only going closer.

## The walker

A `Walker` is a kinematic character controller: a pure function (`step` in `walker.rs`) of the collision world, the
other walkers' bodies, gravity, its body, its feet, its `Motion` and its command. `Walker::STAND_IN` holds the
design's numbers, each a stand-in ([game design](../plans/game-design.md)):

| | Standing | Crouched |
|---|---|---|
| Height | 1.8 m (capsule radius 0.35 m) | 1.1 m |
| Eye | 1.6 m | 0.9 m |
| Walk (`Buttons::WALK`) | 1.8 m/s | 1.4 m/s |
| Run | 4.0 m/s | 3.0 m/s |
| Sprint (`Buttons::SPRINT`) | 6.0 m/s | — |

Acceleration 20 m/s², a 0.6 m jump (standing only), a 0.3 m step, a 45° slope, gravity 9.81 m/s² (`Gravity`).

- On the ground its velocity goes toward its pace along the command, level whatever the pitch, and turns with the
  view. In the air it keeps the velocity it left with and falls.
- It moves by capsule sweeps: it stops `SKIN` (10 mm) from what it meets and slides along it, along the crease of
  two surfaces, nowhere in a corner of three.
- Stopped, it tries the same move from as high as it climbs and back down (`Walker::climb`: its step, and what its
  round bottom rides up an edge). It keeps to ground a step below it, and falls off more. Coming down from a jump it
  steps onto an edge whose top is ground.
- Ground steeper than `max_slope` stops it as a wall does.
- `Buttons::CROUCH` lowers its body at once; it stands again only where the taller body fits. Its eye goes down and
  up at 1.25 m/s, eased (`Walker::eye_ducked`).
- Walkers block each other as upright cylinders, without pushing; two that overlap walk apart; two `Crowded` ones
  pass through each other.
- A walker standing still looks for its ground again every 4 ticks (`STILL_PROBE`). Finding it within `SETTLED`
  (1 mm) of where it stood, it stays exactly where it stood: its `Position` does not change, so its server has
  nothing to send of it. (As ported, each look moved it by under a tenth of a millimetre on sloping ground: 173 of 250
  walkers standing in the valley changed place every look, one of them by 0.2 mm, and were sent again every
  snapshot.)

## Measured

2026-11-17: `cargo test -p quiet-engine` runs 39 tests in 0.02 s, 36 of them k23's carried over. The crate is 3,608
lines, 1,161 of them tests. A walker sliding along a wall stays 10 to 15 mm from it and loses up to 0.015 m/s: the
sweep stops early at times, as k23's did at 64 ticks a second.

## What is not built

- **The server runs on it, the window does not** ([server](server.md), [network](network.md)). The client still
  moves its soldier itself ([characters](characters.md)); the client's mirror is the rest of roadmap P1.4.
- No prone, vault, climb or ladder (P2.1); no noise from steps; the stand-in numbers are untuned.
- No dead or downed body: every walker blocks and walks. No hit boxes, no shots, no lag compensation: `seen` is
  carried and unread (P2.4).
- The collision world is one triangle mesh: no doors, no shapes shared between placements, no spheres or capsules,
  no layers, no parry3d height field for terrain tiles (P2.5), and a ray does not say what it hit.
- No navigation mesh, ragdolls, thrown or dropped things, animation or footsteps: k23's modules for them are not
  ported.
- Events are kept one tick; nothing collects them across the ticks of a frame for a window.
- Recordings replay on the same build and machine; across machines is unverified. The measurements above are of the
  tests, not of a server's tick: [the network's capacity test](network.md#measured) measures one over the loopback.

## Sources

- `crates/quiet-engine/src/engine.rs`: `Engine`, `Stage`, `Successor`, `add_spectator`; tests
  `the_simulation_does_not_depend_on_the_frame_rate`, `drawing_interpolates_between_the_last_two_ticks`
- `crates/quiet-engine/src/tick.rs`, `command.rs`, `spectator.rs`, `event.rs`: the names above; tests
  `a_view_is_bevys_rotation_about_y_then_x`, `a_command_from_a_client_is_made_harmless`
- `crates/quiet-engine/src/registry.rs`, `replicate.rs`: `Replicated`, `register`; tests
  `an_owner_and_the_others_are_sent_what_each_may_see`, `what_is_sent_is_made_afresh_only_where_it_changed`,
  `a_tick_predicted_moves_its_entity_and_runs_its_games_predictors_as_the_tick_does`
- `crates/quiet-engine/src/replay.rs`: tests `a_recorded_session_plays_back_bit_for_bit`,
  `a_playback_tells_the_first_second_that_differs`
- `crates/quiet-engine/src/collision.rs`: tests `a_ray_meets_the_nearest_surface_facing_it`,
  `a_capsule_stops_where_it_first_touches`, `triangles_are_wound_anticlockwise_seen_from_outside`
- `crates/quiet-engine/src/walker.rs`, `crates/quiet-engine/src/walker/tests.rs`: tests
  `it_lands_stands_and_goes_at_its_speeds`, `a_wall_stops_it_and_it_slides_along`,
  `it_walks_over_ground_made_from_a_height_function`, `walkers_block_each_other`,
  `a_walker_standing_on_a_slope_stays_where_it_stood_to_the_bit`
- `~/workplace/k23/crates/engine/src`, `~/workplace/k23/docs/specs/engine.md`, commit 285263c: what was ported
- `cargo test -p quiet-engine`, 2026-11-17: the test count and time
