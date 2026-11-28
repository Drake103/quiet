# Network

_Drafted: 2026-11-17. `quiet-net` as it stands: what crosses the network, a server and a predicting client as state
machines over the engine, snapshots written to a datagram's budget, events, the clock, and the transports: a network
in one process, the UDP socket, its thread and its faults. Ported from k23's net and berlin's sockets
([ADR 0015](../adr/0015-the-network-is-k23s-sessions-with-berlins-socket-and-faults.md))._

_Updated: 2026-11-17. `quiet-server` drives it: a host on a socket, its serving thread, bots, and the soak over real
UDP, whose numbers are in [the server's spec](server.md#measured)
([ADR 0016](../adr/0016-one-valley-for-both-ends-hosted-by-k23s-host.md)). A client keeps how far its
furthest correction put it (`furthest`). The window is not joined to it yet: the client half of roadmap P1.4._

**The verdict of its measurements:** sixteen players and 250 wandering walkers cost the server 4.4 ms of a 33.3 ms
tick, and no client is ever sent more than 36 KB a second. That budget is full: with 190 walkers moving at once a
client is shown the nearest few dozen every tick and the others 0.3 s old on average ([Measured](#measured)); over
real UDP, with every player in one place, 0.6 s ([the soak](server.md#measured)).

## The crate

`crates/quiet-net` depends on `quiet-engine`, `bevy_ecs`, glam, postcard and serde, and on the standard library's
sockets and threads. It names no game thing and prints nothing. Which components replicate, and to whom, is the
engine's to say ([engine](engine.md#what-a-world-is-made-of)): this crate moves bytes it does not look into.

| Module | Holds | From |
|---|---|---|
| `wire.rs` | `ToServer`, `ToClient`, `Hello`, `Commands`, `Command`, `Snapshot`, `Record`, `Change`, `Told`, `Event`, the bounds, `wire::build`, `wire::decode` | k23 |
| `state.rs` | The world as a client is sent it, how a snapshot changes it (`delta`, `apply`), `KEPT`, `FAR_SHARE` | k23 |
| `server.rs` | `Server`, `Heard`, `AHEAD`, `TOLD_FOR`, `MOVED`, `NEAR`, `TIMEOUT` | k23 |
| `client.rs` | `Client`, `INTERPOLATION`, `MARGIN` | k23 |
| `told.rs` | What a client was told, handed on once each | after k23's `shots.rs` |
| `loopback.rs` | `Loopback` | k23 |
| `udp.rs` | `Socket` | berlin |
| `connection.rs` | `Connection` | berlin |
| `fault.rs`, `random.rs` | `Link`, `Line`, `Stats`; `Random` | berlin |
| `build.rs` (the crate's build script) | `BUILD` | berlin |

The `Server` and the `Client` are state machines: they read no socket and hold no thread, and nothing they do goes
by a clock. A driver hands in packets and time and carries away what they return, so the tests run them over a
simulated network from a seed, faster than real time. (A `Server` reads the machine's clock only to report how long
its ticks took, `ticking` and `snapshotting`.)

```mermaid
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: Hello (protocol, build, session, name), every 8 ticks
    S->>C: Refused (why), or from the next tick a Snapshot a tick
    C->>S: Commands (session, the newest snapshot held, the last 4 commands), a tick
    S->>C: Snapshot (changes to the state acknowledged, events not yet acknowledged)
    C->>S: Bye (session)
```

## The wire

Every packet is one datagram in postcard of at most `MAX_PACKET_BYTES` (1,200), so none is fragmented. The
protocol is `PROTOCOL_VERSION` (now 1); a change to what a packet holds raises it.

A client sends `ToServer`: a `Hello`, its `Commands`, or `Bye`. A server sends `ToClient`: a `Snapshot`, or
`Refused` with why.

- **`Commands`**: the session, the newest snapshot held (the acknowledgement), the tick of the first command, and
  the last `REPEATED` (4) commands, the newest last: a command is lost only when four packets in a row are.
- **`Command`**: a `UserCommand` quantized once, so that the client predicts with the very numbers its server runs:
  yaw and pitch in 1/65,536 of a turn, the two movement axes in 1/127, the buttons, how many ticks before its own
  tick the world it saw was (at most 255), and its orders, a game's components its controller sets, by number.
- **`Snapshot`**: the server's tick, the tick of the state it changes (or none), the client's own entity, the
  newest command the server has from the client and how many ticks early it came, the events not yet acknowledged
  (`Told`: a number, a tick, an `Event`), the entities gone, and a `Record` for each entity changed: each component
  by number as a `Change`, given whole, spliced into what the client holds (the bytes that differ between a shared
  front and back), or taken off.
- An entity is named by its network ID (`wire::id`, `wire::entity`): the server's entity, never the client's.

**Packets are untrusted.** `wire::decode` gives a packet only when the bytes are exactly one whole packet of the
kind, no longer than a datagram, with every list within its bound; anything else is dropped. Ticks read from the
network are at most `MAX_TICK`, so sums of them cannot overflow. Nothing received panics either end: the tests feed
both noise and packets that decode but lie.

| Bound | Is | Of |
|---|---|---|
| `MAX_COMMANDS` | 4 | commands in a packet |
| `MAX_ORDERS`, `MAX_ORDERS_BYTES` | 8, 200 | a command's orders, and their bytes together |
| `MAX_NAME_BYTES` | 64 | a hello's name |
| `MAX_REASON_BYTES` | 256 | why a server refused |
| `MAX_TOLD`, `MAX_EVENT_BYTES` | 32, 256 | events in a snapshot, and an event's value |
| `MAX_REMOVED`, `MAX_CHANGED`, `MAX_COMPONENTS` | 1,200, 600, 255 | entities gone, entities changed, components of one |
| `MAX_TICK` | 2⁴⁰ | any tick |

The fullest commands a client can make are under a datagram (a test encodes them), because `Client::order` refuses
an order that would take its orders past their bounds.

## Joining

- A `Hello` carries the protocol, the build, a session the client picked, and the player's name. The build is
  `wire::build`: a hash of `BUILD`, the engine's registry (`Engine::layout`) and a number the host gives for what
  both ends load besides the code. `BUILD` is made by the crate's build script from every source file of
  `quiet-net` and `quiet-engine`, their manifests and the lock file, so two different builds refuse each other.
- `Server::receive` answers a hello of the same protocol and build with `Heard::Joining`; its host gives the asker
  an entity (`Server::connect`) or turns it away (`Server::refuse`). The name it gave is `Server::asked_as`.
- Another build is told "the server is another build, or loaded another level or game data", and what the server
  plays if its host said (`Server::describe`). Another protocol is told both versions, however its hello is shaped:
  a hello of any protocol begins with its protocol.
- A client is one session at one address. Commands or a goodbye from there with another session are dropped; a new
  hello from there with another session starts again, the old client let go.
- A client asks every 8 ticks until its first snapshot (`Client::advance`). `Bye` (`Client::bye`) lets it go at
  once, `Heard::Left`; either end gives the other up after `TIMEOUT` (150 ticks, five seconds) without a word:
  `Server::timed_out`, `Client::lost`.
- A host hands a client another entity in the same session (`Server::hand`); a client whose entity a tick passes
  on (`Successor`) follows it. A server that ends tells every client why (`Server::end`), heard as a refusal
  (`Client::refused`).
- A client's entity leaves the world with it.

## The server's tick

`Server::step` runs one tick and returns the packets it makes, refusals first:

1. Each client's command for the tick is given to its entity, and its orders (`Engine::take_order`); with none for
   the tick, the engine runs the last again. Commands are kept for ticks up to `AHEAD` (30, a second) ahead.
2. The engine steps.
3. The world as anyone but an owner is sent it is made afresh only where it changed (`Engine::replicas_since`).
4. Each client is sent one `Snapshot`: that world with its own entity, and those its game reveals to it
   (`Engine::revealed`), as their owners are sent them.

## A snapshot's budget

A snapshot is a change to the newest state the client acknowledged that the server still keeps (`KEPT`, 15 states,
half a second), or to nothing. Both ends make the state it leaves with the same function, so they agree on it. It
is written into what a datagram leaves, in this order, until the room runs out:

1. Entities gone.
2. The client's own entity.
3. Events not yet acknowledged, the oldest first, at most `MAX_TOLD`.
4. The entities within `NEAR` (100 m) of the client's own, the nearest first, in all but the rest's share of the
   room.
5. Everything else that changed, round-robin from where the snapshot it changes stopped: the far, and the near
   there was no room for. Their share is a `FAR_SHARE`th (a quarter) of the room left after 1 to 3, and whatever the
   near leave.

A component bigger than any snapshot is never sent, and counted (`oversized`); a snapshot that left something for
the next is counted (`truncated`). A record that does not all fit is sent a component at a time.

## Events

The engine's events ([engine](engine.md#events)) are told, not kept as state. After each tick the server numbers
them; a client is told those within their reach times its `Ears` of its own entity, plus `MOVED` (10 m), or all of
them if its entity has no place. Each is sent in every snapshot until the client acknowledges a snapshot that told
it, or for `TOLD_FOR` (30 ticks, a second) at most. An event whose value is longer than `MAX_EVENT_BYTES` is never
told.

A client keeps what it is told until its view reaches the tick it happened in, and hands each to its driver once
(`Client::take_told`): the tick, and the event with its entity as the client's world has it. An event of an entity
the client does not have yet waits for it, a second at most.

## The client

A `Client` owns an `Engine` whose world is made from snapshots alone.

- **Others** are shown as the server had them at the view tick, `INTERPOLATION` (2 ticks, 67 ms) behind the
  newest snapshot, so one lost or late is not missed. The view moves a tick a tick and is put back when it strays
  more than 2 ticks. A tick the client was sent nothing of is shown between the ticks either side, each component
  that blends blended (`Engine::blend`).
- **Its own entity** is predicted: each tick its command is quantized, kept, and run on its entity
  (`Engine::predict`), its orders set first as the server sets them. On each newer snapshot the entity is put back
  as the server had it and the commands since are run again. A walker so predicted lands where the server puts
  it, bit for bit, while the server runs the commands the client made (`corrections` counts when it did not, and
  `furthest` is the most metres any correction put it from where it predicted).
- **Its clock** keeps its commands `MARGIN` (1) or 2 ticks early. Each snapshot says how early the newest came:
  when that is off by a tick or two the client runs a tenth faster or slower until it is made up; when its commands
  come too late to run, or it is off by more, it runs or holds the ticks at once, 30 at most.
- `Client::advance` takes a frame's time and the player's command, and returns the packets to send. `Client::own`,
  `Client::entity` and `Client::entities` name its world's entities for the server's; `Client::view`,
  `Client::newest` and `Client::next` are its three ticks.

## Thirty ticks a second

k23 ticks 64 times a second. Every constant counted in ticks keeps its length in seconds; those counted in
snapshots or packets keep their count, and so are longer in time.

| Constant | k23 (64 Hz) | Quiet (30 Hz) |
|---|---|---|
| `AHEAD`, `TOLD_FOR` | 64 (1 s) | 30 (1 s) |
| `TIMEOUT` | 320 (5 s) | 150 (5 s) |
| `KEPT` | 32 (0.5 s) | 15 (0.5 s) |
| The most ticks shifted at once, an event's wait for its entity | 64 (1 s) | 30 (1 s) |
| The most ticks made up by running faster or slower | 4 (62 ms) | 2 (67 ms) |
| Ticks between hellos | 16 (250 ms) | 8 (267 ms) |
| `INTERPOLATION` | 2 snapshots (31 ms) | 2 snapshots (67 ms) |
| `MARGIN` | 1 packet (16 ms) | 1 packet (33 ms) |
| `REPEATED` | 4 packets (62 ms) | 4 packets (133 ms) |

## Transports

- **`Loopback`**: a network in one process. Datagrams between addresses, each delayed by a latency and up to a
  jitter more, lost at a rate, all drawn from a seed; time goes on only when told. For tests.
- **`Socket`**: a UDP socket that never blocks: `bind`, `local_addr`, `drain` (every datagram waiting and who sent
  it), `send`. Errors that are about one packet or one peer (Windows reports a closed port as a reset) pass.
- **`Connection`**: a client's socket on its own thread, which looks at it every millisecond and stamps each
  packet with when it arrived; the game's thread takes them with their stamps (`received`) and sends through it.
  A `Link` each way can delay, jitter, lose and duplicate the packets, from a seed.
- **`Link`** reads from text, `latency/jitter/loss/duplicate`: milliseconds, milliseconds, per thousand, per
  thousand. A `Line` carries packets through one; `Random` is the SplitMix64 both simulated networks draw from.

## Measured

2026-11-17, `cargo test --release -p quiet-net --test capacity -- --nocapture`, on an Intel i7-9700K busy with other
work (load 5.8): a server and its clients in one process over a `Loopback` with a 50 ms round trip, up to 10 ms of
jitter each way and 2% loss, on rolling ground 480 m square of 28,800 triangles, for 20 s, the first 5 s not
counted. Dummies are walkers the server moves: every two seconds each turns and walks, runs or stands (three in
four moving). Players walk in four squads 150 m apart.

| Dummies, players | Server, ms a tick (tick + snapshots) | Worst tick, ms | Down a client, B/s | Up a client, B/s | Snapshots cut short | Others shown, ticks old (mean, oldest) |
|---|---|---|---|---|---|---|
| 0, 1 | 0.01 | 0.09 | 1,645 | 1,558 | 0% | 0, 0 |
| 250, 1 | 3.09 (2.91 + 0.18) | 3.42 | 35,744 | 1,558 | 100% | 7.5, 26 |
| 0, 16 | 0.29 (0.16 + 0.12) | 0.56 | 11,534 | 1,537 | 0% | 0, 0 |
| **250, 16** | **4.42** (3.27 + 1.15) | **7.11** | **35,739** (the most 35,754) | 1,547 | 100% | 9.8, 40 |

The milliseconds are of a run at load 5.8, before a standing walker stayed where it stood
([engine](engine.md#the-walker)). The bytes and the ages, which the seed fixes whatever the machine does, are of a
run after it: one dummy in four stands at any time and is no longer sent, so the others come round sooner (12.0
and 43 ticks before). That second run, at load 17, read 8.91 ms a tick (6.68 + 2.23) and 25.8 ms at worst: the
machine's doing, and the measure of how much another program's work costs a tick.

- **The tick fits**: 4.4 ms of 33.3 ms at Quiet's target, 7.1 ms at worst. One client costs 0.18 ms a tick. In a
  build that is not optimised (`cargo test`) the same run is 4.8 ms, 8.1 ms at worst.
- **The budget holds, and is full**: no datagram is over 1,200 B (the longest 1,197 B), so no client is sent over
  36,000 B/s ([ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md) §7). With 190 walkers moving,
  every snapshot is cut short. A client is shown the nearest few dozen as of its view tick; over all the others it
  is shown them 9.8 ticks (0.3 s) older than that on average, the oldest 40 ticks (1.3 s). Every client holds all
  266 entities.
- **Why far ones are that old**: a snapshot changes the state the client acknowledged, a round trip (4 ticks) old,
  and the snapshots of that round trip each write the same far entities. That keeps every state a client holds
  alike, and spends the far entities' share four times over.
- **What a command sees**: at a 100 ms round trip with 5 ms of jitter a client's command is for the tick 3 after
  the server's newest, and says it saw the world 8 ticks (267 ms) before the tick it is for: 4 for the round trip,
  each way rounded up to a tick, 2 or 3 behind the newest snapshot, 1 or 2 of margin
  (`a_walker_is_predicted_bit_for_bit_under_a_round_trip_and_loss` allows 6 to 8). k23's were 9 or 10 of its ticks,
  about 150 ms.
- `cargo test -p quiet-net` runs 42 tests in about 9 s, all but one of them the capacity test's: 21 beside the code, 12 over the
  loopback, 8 of sessions, 1 of capacity. 28 are k23's carried, 5 berlin's, 9 new.
- Each of these was broken once on purpose and a test seen to fail: commands sent once instead of four times;
  events told once instead of until acknowledged; events told whatever their reach; an event taken each time it is
  told; events that did not fit a snapshot taken as told; a lost tick shown as the tick before; unacknowledged
  commands not run again; the clock never shifted; the server not saying how early commands come; another build let
  in; a hello of another protocol not answered; a refusal never sent; a silent client kept; a silent server not
  given up; another session's commands and goodbye taken; a list past its bound decoded; removals not written; a
  client's own entity not written; snapshots never against an acknowledged state; the view not behind the newest
  snapshot; the near that do not fit left for after the rest.

## What is not built

- **The window is not on it.** A host, its serving thread and bots are ([server](server.md)), and the soak ran
  sixteen bots against one server over UDP for ten minutes ([its numbers](server.md#measured)); the client's
  window still moves its soldier itself: the client half of P1.4. The numbers above are from one process over the
  loopback.
- **No relevancy beyond distance.** Every sent entity reaches every client: no squad filter, no line of sight, no
  leaving far guards out, no quantized places. With 250 walkers moving the budget is full and far ones are shown
  late; P4.7 is that work. A walker that stands still costs nothing meanwhile: it stays where it stood to the bit
  ([engine](engine.md#the-walker)), so nothing of it changes.
- **No lag compensation and no shots**: a command's `seen` is carried and unread (P2.4). A reach checked 200 ms
  back, k23's cap, would not cover what a command sees at a 100 ms round trip (267 ms).
- **A client's predicted events are dropped**: it hears what its own entity did when its server tells it, a round
  trip late. k23 heard its own feet as predicted and matched them with the server's (its `shots.rs`); that comes
  with footsteps (P2.1).
- **Corrections snap**: nothing smooths the client's own entity when it is put back.
- **The arrival stamps of a `Connection` are not read by the sessions**: a client takes a packet when its driver
  hands it in.
- **No fragmentation**: a component bigger than a datagram is never sent. No encryption, no authentication, no NAT
  traversal: a server is trusted by its clients for what it says, and a forged snapshot leaves a client a wrong
  world (never a panic).
- No demos and no history for a replay (k23's `demo.rs` and `history.rs` are not ported). A body that stays when its
  client leaves is the game's to add.
- Sessions on two machines have not been run: bit-for-bit prediction across machines is unverified, as in k23.

## Sources

- `crates/quiet-net/src/wire.rs`: the packets, the bounds, `PROTOCOL_VERSION`, `BUILD`; tests
  `a_command_is_quantized_once_and_runs_the_same_on_both_sides`, `only_a_whole_packet_decodes`,
  `a_packet_with_a_list_past_its_bound_or_a_tick_past_the_last_is_no_packet`, `the_fullest_commands_fit_a_packet`
- `crates/quiet-net/src/state.rs`: `delta`, `apply`; tests `a_snapshot_fits_its_packet_and_the_rest_comes_round_robin`,
  `the_near_leave_the_rest_a_share_however_busy_they_are`, `the_near_that_do_not_fit_take_their_turn_with_the_rest`
- `crates/quiet-net/src/server.rs`, `client.rs`, `told.rs`: the sessions
- `crates/quiet-net/src/loopback.rs`, `udp.rs`, `connection.rs`, `fault.rs`, `random.rs`, `crates/quiet-net/build.rs`
- `crates/quiet-net/tests/loopback.rs`: tests `a_walker_is_predicted_bit_for_bit_under_a_round_trip_and_loss`,
  `every_event_within_its_reach_of_a_client_is_heard_by_it_once`, `after_a_stall_a_client_catches_up`,
  `packets_that_say_what_no_honest_end_would_are_survived`
- `crates/quiet-net/tests/sessions.rs`: tests `another_build_or_protocol_is_turned_away_and_told_why`,
  `two_clients_over_udp_show_each_other_where_the_server_had_them`,
  `a_client_through_a_connections_thread_and_faulty_links_joins_and_walks`
- `crates/quiet-net/tests/capacity.rs`: `how_many_players_and_dummies_a_valley_carries`, the measurements above
  (2026-11-17, release and unoptimised)
- `~/workplace/k23/crates/net/src`, `~/workplace/k23/crates/net/tests`, `~/workplace/k23/docs/specs/net.md`, commit
  285263c; `~/workplace/berlin/crates/net/src/{udp,fault,client}.rs`, `~/workplace/berlin/crates/sim/src/random.rs`,
  `~/workplace/berlin/crates/sim/build.rs`, commit 9cf07c3: what was ported
- [ADR 0003](../adr/0003-the-server-owns-the-world-on-k23s-netcode.md),
  [ADR 0015](../adr/0015-the-network-is-k23s-sessions-with-berlins-socket-and-faults.md),
  [ADR 0016](../adr/0016-one-valley-for-both-ends-hosted-by-k23s-host.md), [engine](engine.md),
  [server](server.md)
