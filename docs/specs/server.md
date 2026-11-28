# Server

_Drafted: 2026-11-17. `quiet-server` as it stands: the world a server and its clients both make, the host that lets
players in, its serving thread, the dummies and bots that stand in for guards and players, and the soak that
measures them over real UDP. The host and its thread are ported from k23's server
([ADR 0016](../adr/0016-one-valley-for-both-ends-hosted-by-k23s-host.md)). The window is not joined to
it yet: the client half of roadmap P1.4._

**The verdict of the soak (2026-11-17):** sixteen bots and 250 roaming dummies over UDP for ten minutes: nobody was
dropped and no client was sent over 36,000 B/s (35,784 at most). The server's tick took 7.1 ms on average and
18.7 ms at its 99th percentile, **over the 10 ms asked**, on a machine busy with another project's builds
throughout, which by the loopback's test doubles a tick's time. So Phase 1's done test (1) is two parts passed and
one not judged: the soak is to be run again on an idle machine. With 200 of the 250 dummies standing, as most
guards will, the same busy machine gave 2.6 ms and 7.4 ms, and nothing was shown late ([Measured](#measured)).

## The crate

`crates/quiet-server` depends on `quiet-engine`, `quiet-net`, `quiet-world`, `bevy_ecs`, glam and serde, and on clap
for its binary. It names no guard, squad or mode, and its library prints nothing: a host returns lines for a binary
to print.

| Module | Holds | From |
|---|---|---|
| `world.rs` | `valley`, `level`, `spawn`, `MOST_PLAYERS` | new |
| `host.rs` | `Host`, `Traffic`, `PORT` | k23 |
| `serving.rs` | `Serving` | k23 |
| `dummies.rs` | `Dummy`, `dummies::spawn` | after the network's capacity test |
| `bot.rs` | `Bot` | new |
| `soak.rs` | `Soak`, `Measured`, `soak::run`, `DOWN_MOST`, `TICK_P99_MOST` | after the network's capacity test |
| `timing.rs` | `TickTimes` | new |
| `src/bin/quiet-soak.rs` | the binary `quiet-soak` | new |

```mermaid
flowchart LR
    valley["valley(): the engine, the dummies registered, the ground to collide with"]
    host["Host: a Server on a Socket; seats, spawn points"]
    serving["Serving: the host on its thread, 30 ticks a second"]
    bot["Bot: a Client on a Connection, walking a route"]
    soak["soak::run: a Serving, dummies, bots; what it cost"]
    valley --> host
    valley --> bot
    host --> serving
    serving --> soak
    bot --> soak
```

## The world both ends make

`valley` returns the engine a server runs and a client predicts in, and a number for what it loaded. Both ends call
it, so they cannot differ:

- **The registry.** The engine's own components in its order ([engine](engine.md#what-a-world-is-made-of)): a
  walker's `Position`, `Walker` and view are sent to everyone and its `Motion` to its owner. After them `Dummy`,
  kept on the server and never sent; a client registers it too, since the order is part of the build
  (`Engine::layout`).
- **The ground.** `level` is `quiet_world::height` over the playable square (`PLAYABLE`, 480 m, centred on the
  origin) as a height field on the grid the client draws (`CELL`, 2 m; 240 squares a side, 115,200 triangles, each
  square cut as the drawn mesh cuts it), baked into the engine's collision world. A wall 2 m thick and 400 m tall
  stands along each edge, its inner face a metre inside it, so nobody walks or falls off the ground.
- **What it loaded.** The number is FNV-1a over every corner, triangle and box of the level, bit for bit. A
  `Server` and a `Client` fold it into the build a hello carries (`quiet_net::build`), so a client whose ground
  differs anywhere is turned away ([network](network.md#joining)).

`MOST_PLAYERS` is 16. `spawn` gives the place the player in a seat comes in: four in a row from x −3, z 14, on the
road south of the outpost's gate, 2 m apart, the rows going south; 5 cm above the ground, so a walker lands in its
first ticks.

## The host

A `Host` owns the valley's `Server` ([network](network.md)) and a `Socket`. `Host::new` binds an address and makes
the world with nobody in it; a driver then calls, in turn:

- **`Host::listen`** takes every datagram waiting and hands it to the server. Someone of the same build asking to
  join is let in at the first free seat: a walker (`Walker::STAND_IN`) entered at that seat's spawn point and
  connected to the asker's address. With every seat taken it is refused: "the server is full, 16 players". A client
  that says goodbye frees its seat. One asking again from an address that already sits (a new session there) gives
  its seat up first.
- **`Host::advance`** takes a frame's real time, runs the ticks due by the engine's clock (`Server::step`), sends
  each tick's snapshots, then lets go of clients silent for `TIMEOUT`, freeing their seats. A client's walker
  leaves the world with it.
- **`Host::end`** lets every client go and tells each why, three times, since no tick follows to say it again.

`listen` and `advance` return a line for each who came or went (`<address> joined as "<name>", seat <n>`, `left`,
`timed out`, `turned away: <why>`), a name shown escaped as its client typed it; an error is the socket's, never a
packet's. A client of another build or another world is refused by the server itself, told what this one plays:
"the valley".

A host also keeps, for whoever measures it:

- `ticks`, a `TickTimes`: how long each `Server::step` took, tallied in tenths of a millisecond up to 100 ms, for
  the mean, the worst and the time a share of the ticks were within.
- `Host::traffic`: for each client in, a `Traffic`: the tick it joined, the bytes and datagrams sent to it, the
  bytes taken from it.
- `Host::places`, once `keep_places` asked for them: where every placed entity was after each of the last ticks.
- `Host::seated`: the walker of the client in a seat.

`PORT` (28770) is the port a server listens on unless told another.

## Serving

`Serving::spawn` moves a host onto a thread of its own, `quiet host`: each turn it listens, makes the changes asked
of it, advances by the time since its last turn, and sleeps a millisecond, so a tick runs within a millisecond of
when it is due. This is what `quiet --host` and the dedicated server are to run.

| | |
|---|---|
| `Serving::address`, `Serving::players` | where it serves, and how many play as of its last turn |
| `Serving::said` | the lines the host returned since last asked |
| `Serving::change` | has the host do something to itself between ticks |
| `Serving::ask` | the same, and waits (2 s at most) for what it answers |
| `Serving::end` | ends it, telling its clients why, and joins the thread: what its end came to. Dropping it ends it |

A socket that fails ends the thread, and `end` returns the error.

## What a client does

A client makes the same world and drives a `Client` over a `Connection`; `Bot::advance` is that loop, whole:

1. Once: `valley`, then `Client::new` with its engine and number, `named`; `Connection::open` to the server's
   address through a `Link` (`Link::steady` of 0 for none).
2. Every frame: hand each packet of `Connection::received` to `Client::receive`; call `Client::advance` with the
   frame's time and the player's command; send each packet it returns.
3. To draw: `Client::own` is its walker, `Client::entities` everything it is shown, `Engine::drawn_position` and
   `Engine::drawn_eye` where each is between ticks. `Client::refused` says why it was turned away or let go,
   `Client::lost` that its server went silent.
4. Leaving: send `Client::bye`, and keep the connection a moment, or the packet never leaves.

## Dummies

A `Dummy` is a walker no client controls, with a post, a seed, and whether it roams. `dummies::spawn` stands a
number of them on a square grid of posts over the middle 360 m of the valley, some of them (spread evenly) standing
for good. A system in `Stage::Decide` (`wander`) moves the rest: every two seconds, each at its own tick, a roaming
dummy turns some way at random and stands (one time in four), walks (one) or runs (two); 25 m from its post it runs
back. Their commands are made in the tick from the run's seed, so the same seed gives the same world
(`Engine::fingerprint`).

They load the tick and the snapshots as guards will, before there are guards. A dummy that stands does not change
place ([engine](engine.md#the-walker)), so it is sent once.

## Bots

A `Bot` is a client with no window: `Bot::join` makes the valley, a `Client` named `bot <seed>` and a `Connection`
through a `Link`; `Bot::advance` is one turn of the loop above, its command from its route. The route is drawn from
its seed: a place within 40 m of where it came in, a pace (walk one time in four, sprint one, run two); it looks at
the place and walks forward until it is 1.5 m from it, or has tried for 20 s, then draws the next. `Bot::feet` is
where it predicts itself, `Bot::playing` whether it is in, `Bot::leave` its goodbye.

## The soak

`soak::run` serves the valley on a port of the machine's choosing with its dummies, joins the bots over UDP, each
through its own faulty `Link`, turns every bot on one thread with a millisecond's sleep between rounds, and after
the seconds asked returns what it cost, `Measured`. The binary prints it, a line a measure:

```bash
cargo run --release -p quiet-server --bin quiet-soak -- --bots 16 --dummies 250 --seconds 600 --link 25/10/20/0
```

`--link` is `latency/jitter/loss/duplicate` each way: milliseconds, milliseconds, per thousand, per thousand
([network](network.md#transports)). `25/10/20/0` is a 50 ms round trip, up to 10 ms more each way, 2% lost: Phase
1's done test, and what the loopback's capacity test simulates. `--still N` makes that many of the dummies stand for
good; `--seed` changes every draw.

| Line | Measured how |
|---|---|
| bots still connected | bots that are in by their own account (`Bot::playing`), and no more than the host's clients |
| server tick, ms | each `Server::step` timed by the host: the mean (and the server's own split of it into the tick and the snapshots), the time 99 in 100 were within (to the next 0.1 ms), the worst |
| down, up per client, B/s | the bytes the host sent to and took from each client, over the ticks since it joined |
| snapshots cut short | the share of snapshots that left something for the next for want of room (`truncated`) |
| entities | what the server sends, and the fewest any bot held at the end |
| others shown, ticks old | every 5 s from 10 s in, and at the end: for every bot and every other entity, how many ticks before the bot's view tick the server last had that entity where the bot shows it (the capacity test's measure); and the share shown where the server never had them in the last 10 s (between two ticks after a lost snapshot, or older) |
| prediction corrections per bot | `corrections`, the mean and the most; and `furthest`, the largest in metres |

It exits 0 when the soak passed, 1 when it failed, 2 when it could not run. **A soak fails** (`Measured::failures`)
when any bot was dropped, any client was sent more than `DOWN_MOST` (36,000 B/s: a datagram a tick,
[ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md) §7), or 99 ticks in 100 were not within
`TICK_P99_MOST` (10 ms). `crates/quiet-server/tests/soak.rs` runs four bots and twenty dummies for six seconds with
the tests and asserts the same three.

## Measured

2026-11-17, an Intel i7-9700K (8 cores), a release build, the server and its bots in one process over UDP on the
machine itself.

**The machine was never idle.** Another project's builds and unattended runs took two to six cores on and off
all evening; the load is logged every 30 s beside each run. That alone doubles a tick's time: the loopback's
capacity test, 4.4 ms a tick at load 5.8 ([network](network.md#measured)), read 8.9 ms at load 17 the same
evening. The tick's times below are a busy host's, not the code's alone; the bytes, the ages and the corrections
do not depend on the load unless a thread stalls.

### Ten minutes, sixteen bots, 250 dummies roaming

`quiet-soak --bots 16 --dummies 250 --seconds 600`: every dummy roams, about 190 of them moving at any time, the
loopback test's mix.

| | `--link 25/10/20/0`: a 50 ms round trip, up to 10 ms more each way, 2% lost (the done test's) | `--link 50/10/2/0`: a 100 ms round trip, up to 10 ms more each way, 0.2% lost |
|---|---|---|
| Bots still connected | **16 of 16** | **16 of 16** |
| Server tick, ms: mean (tick + snapshots) | 7.10 (5.55 + 1.54) | 7.35 (5.76 + 1.59) |
| Server tick, ms: p99, worst | **18.7**, 51.4 | **15.9**, 28.9 |
| Ticks run | 18,027 in 601 s | 18,033 in 601 s |
| Down a client, B/s: mean, most | 35,777, **35,779** | 35,782, **35,784** |
| Up a client, B/s | 1,517 | 1,544 |
| Snapshots cut short | 100% | 100% |
| Entities sent, the fewest a bot held | 266, 266 | 266, 266 |
| Others shown, ticks old: mean, oldest | 18.1, 106 | 27.4, 291 |
| Shown between ticks or older than 10 s | 0.7% | 0.1% |
| Corrections a bot: mean, most; the largest | 117, 188; 0.86 m | 134, 279; 0.82 m |
| Load through it (one-minute average) | 1.8 to 12.8 | 3.4 to 10.7 |
| Exit | 1: the tick's p99 | 1: the tick's p99 |

A second ten minutes at the done test's link, the machine busier (load 2.8 to 20.6), read the same: 16 of 16;
8.12 ms a tick (6.33 + 1.78), 20.4 ms at p99, 40.4 ms at worst; 35,774 B/s down a client, 35,780 at most; others
shown 16.9 ticks old on average and 101 at worst; 137 corrections a bot, 0.79 m the largest. Through one minute of
it the host's thread used 5.35 ms of CPU a tick and the bots' thread 3.71 ms for all sixteen (read from `/proc`):
what a tick took beyond that, it spent waiting for a core.

- **Nobody is dropped, and the budget holds.** Sixteen clients stayed for ten minutes through 2% loss, and none
  was sent over 36,000 B/s: a datagram a tick is the cap, and the snapshots fill it.
- **The tick is not judged.** 5.6 ms of tick and 1.5 ms of snapshots on a busy machine, where the loopback measured
  3.3 and 1.2 on a less busy one and a ground a quarter the triangles. The host's thread spends some 5.4 ms of CPU
  a tick; a tick that long is cut into by other programs whenever the machine has more to run than cores, and its
  p99 goes past 10 ms. Whether an idle machine keeps it under is not measured.
- **The budget is full, and a longer round trip makes it worse.** With 190 walkers moving every snapshot is cut
  short. At a 50 ms round trip a client shows another entity 0.6 s old on average and 3.5 s at worst; at 100 ms,
  0.9 s and 9.7 s. A snapshot changes a state a round trip old ([network](network.md#measured)), so a longer trip
  spends the far entities' share more times over. And by the code, a client whose acknowledgements stall past
  half a second (`KEPT`) is sent the world from nothing again; whether that happened here was not measured. Both
  are P4.7's.
- **A crowd corrects its members.** A bot alone is corrected four times as it joins, by 0.09 m at most, and never
  again (30 s, the same link). Sixteen bots crossing each other within 40 m of where they came in, among roaming
  dummies, are each corrected once every five seconds, by up to 0.86 m. Walkers block each other, and a client
  predicts its own against the others where it shows them, a round trip and two ticks in the past; that this is
  the cause is inferred from the bot alone, not isolated by a test.

### Standing and roaming

90 s each, `--bots 16 --dummies 250 --link 25/10/20/0`, before and after a walker standing still stayed where it
stood ([engine](engine.md#the-walker), ADR 0016 §6). `--still 200` leaves 50 roaming, about 37 of them moving.

| Dummies | A standing walker | Tick, ms: mean (tick + snapshots), p99 | Down a client, B/s | Snapshots cut short | Others shown, ticks old: mean, oldest | Load at the start |
|---|---|---|---|---|---|---|
| 250 roaming | changes place each look | 8.14, 15.0 | 35,751 | 100% | 18.2, 146 | 9.0 |
| 200 standing, 50 roaming | changes place each look | 4.10, 8.4 | 35,728 | **100%** | 1.0, **84** | 6.6 |
| 250 roaming | stays put | 6.85 (5.45 + 1.39), 21.3 | 35,746 | 100% | 16.4, 66 | 7.5 |
| 200 standing, 50 roaming | stays put | **2.56** (1.56 + 0.99), **7.4** | 32,264 | **6.1%** | **0.0, 0** | 6.5 |

- **Standing walkers were not free, and now are.** As ported, 173 of 250 standing walkers changed place by a hair
  at every look for their ground, so 200 standing dummies still filled every snapshot. Staying put, they are sent
  once: 6% of snapshots are cut short and every bot shows every other entity as of its view tick.
- **About fifty moving walkers fill a client's snapshots**: 37 dummies and 15 bots moving are 1,075 B a snapshot,
  some 20 B each. More than that, and the far ones wait their turn.
- With guards mostly standing the tick is 2.6 ms and its p99 7.4 ms even on the busy machine.
- The first two rows kept 5 s of the server's places, not 10: their oldest may be older than shown.

### A bot alone

`--bots 1 --dummies 0 --seconds 30`: the server's tick 0.05 ms, 1,087 B/s down and 1,525 B/s up, 4 corrections as
it joined, 0.09 m the largest.

### The tests

`cargo test -p quiet-server` runs 16 tests in about 13 s, most of it the two served in real time: 10 beside the
code, 4 of the host (2 of them k23's carried, rewritten for a world with no match), 2 soaks. Each of these was
broken once and a test seen to fail: a seat not freed; a seventeenth player let in; the host ignoring what the
world loaded; no wall at the edge; the ground collided on a coarser grid than it is drawn on; dummies with no
leash; a dummy's draws ignoring the seed; an ended host telling nobody; a silent client never let go; a bot that
never draws another place; a bot that sends no commands; the soak counting a refused bot as connected; and, in the
engine, a standing walker taking where each look for its ground ended.

## What is not built

- **The window is not joined to it.** `quiet --host`, `--join` and the headless dedicated server, the client's
  world mirrored into Bevy, and keys made commands are the client half of roadmap P1.4. Nothing but the tests and
  the soak starts a `Serving` yet.
- **No game.** A host lets in whoever asks, as a walker, at once: no squads, no round, no spectating while one
  waits, no names kept past the line that says who joined, no body left behind, nobody brought in again. k23's
  match layer is roadmap P5.2.
- **No props to collide with**: walkers pass through the outpost. Collision is baked with the props in P2.5.
- **One process.** The soak's bots are sixteen clients in the soak's own process on one thread, not sixteen
  processes or machines, and its server is on the same machine: nothing has crossed a real network.
- **Bots only walk.** They do not crouch, jump, stop, or look anywhere but where they go; they crowd where they
  came in, which is what corrects them (see Measured).
- **The edge is a wall**, unseen by a client: the drawn ground goes on past it.
- **No dedicated server binary, no command line for a host, no `paths.toml`, no log of who came and went** but the
  lines a driver takes; no demo of a session (k23's is not ported, [network](network.md#what-is-not-built)).
- **No reading of the host from outside its process**: its tallies are reached through `Serving::ask` alone.
- Relevancy is the network's: nearest first within 100 m, the rest in turn. What a client cannot perceive is still
  sent (P4.7).

## Sources

- `crates/quiet-server/src/world.rs`: `valley`, `level`, `spawn`; tests `both_ends_make_the_same_world`,
  `players_come_in_apart_south_of_the_gate_and_land_on_the_ground`,
  `a_walker_stands_on_the_ground_as_it_is_drawn_and_the_wall_keeps_it_in`
- `crates/quiet-server/src/host.rs`, `serving.rs`, `timing.rs`: `Host`, `Serving`, `TickTimes`; test
  `a_tally_gives_the_mean_the_worst_and_a_shares_bound`
- `crates/quiet-server/src/dummies.rs`: `wander`, `heading`; tests
  `dummies_roam_about_their_posts_on_the_ground_and_the_still_ones_stand`,
  `the_same_seed_gives_the_same_world_and_another_seed_another`
- `crates/quiet-server/src/bot.rs`: test `a_route_is_drawn_from_its_seed_and_keeps_within_reach_of_where_it_began`
- `crates/quiet-server/src/soak.rs`, `crates/quiet-server/src/bin/quiet-soak.rs`: tests
  `a_soak_fails_for_a_bot_dropped_a_client_sent_too_much_or_a_slow_tick_and_for_nothing_else`,
  `what_was_measured_prints_a_line_a_measure`
- `crates/quiet-server/tests/host.rs`: tests
  `whoever_asks_is_let_in_as_a_walker_at_its_seat_and_told_when_the_host_ends`,
  `a_client_that_leaves_or_falls_silent_is_let_go_and_its_seat_given_to_the_next`,
  `a_player_past_the_most_or_of_another_world_is_turned_away_and_told_why`,
  `a_host_served_on_its_thread_lets_bots_in_through_faulty_links_and_they_walk_their_routes`
- `crates/quiet-server/tests/soak.rs`: `a_small_soak_drops_nobody_and_keeps_within_the_budget_and_the_tick`
- `~/workplace/k23/crates/server/src/lib.rs`, `~/workplace/k23/crates/server/tests/host.rs`,
  `~/workplace/k23/docs/specs/net.md`, commit 285263c: what was ported
- `/home2/quiet-research/traces/soak/` (2026-11-17): `soak-600-done-test.txt` and `soak-600-as-asked.txt`, the
  ten-minute soaks, and `soak-600-done-test-again.txt`, each with the machine's load beside it (`.load`); `before.txt` and `after.txt`, 90 s runs
  before and after a standing walker stayed put; `cargo test --release -p quiet-net --test capacity -- --nocapture`
  at load 17, the same evening
- [ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md),
  [ADR 0016](../adr/0016-one-valley-for-both-ends-hosted-by-k23s-host.md), [engine](engine.md),
  [network](network.md), [the look](look.md#the-ground)
