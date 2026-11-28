//! A server and its clients in one process over a [`Loopback`] network, on a floor 60 m square: a client's world
//! made from snapshots alone and following the server's, under a 100 ms round trip, jitter and 1% loss; its own
//! walker predicted, reconciled, and corrected when the server moves it; a world bigger than a packet sent a packet
//! at a time; packets that are not packets dropped; what one entity carries shown to the client that searches it
//! alone; an order reaching the server; and every event within its reach of a client heard by it once, under heavy
//! loss, and none far beyond.
//!
//! From k23, `crates/net/tests/loopback.rs`, commit 285263c. Changed: the game is the tests' own (a [`Thing`], a
//! [`Purse`], a [`Searching`], a [`Chosen`]) where k23's was its shooter's; every count of ticks keeps its seconds
//! at 30 ticks a second; z is mirrored into Bevy's axes. Not carried: the tests of bullets, a body's killer, a
//! match, the killcam's history, and a client's own feet heard as it predicts them.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::time::Duration;

use bevy_ecs::prelude::{Component, Entity, Query, Res, ResMut, With, World};
use glam::{Vec2, Vec3};
use quiet_engine::{
    Buttons, CollisionWorld, Engine, Event, Events, Level, Mapping, Position, Replica, Replicated, Stage, TICK,
    TICK_RATE, Tick, UserCommand, View, Walker,
};
use quiet_net::{Client, Loopback, MAX_PACKET_BYTES, Server, ToClient, ToServer, wire};
use serde::{Deserialize, Serialize};

/// One second, in ticks.
const SECOND: u64 = TICK_RATE as u64;

/// The tests' game. Something lying about, which everyone is sent: entities with one are sent.
#[derive(Component, Clone, Debug, PartialEq, Deserialize, Serialize)]
struct Thing(u32);

impl Replicated for Thing {}

/// What an entity carries: its owner's to know, and whoever searches it.
#[derive(Component, Clone, Debug, PartialEq, Deserialize, Serialize)]
struct Purse(Vec<u8>);

impl Replicated for Purse {
    fn to_others(&self) -> Option<Self> {
        None
    }
}

/// The entity its entity searches: its owner's to know, by its own entity for the one searched.
#[derive(Component, Clone, Debug, PartialEq, Deserialize, Serialize)]
struct Searching(Entity);

impl Replicated for Searching {
    fn to_others(&self) -> Option<Self> {
        None
    }

    fn mapped(self, map: Mapping) -> Option<Self> {
        map(self.0).map(Searching)
    }
}

/// An order: what a controller chose.
#[derive(Component, Clone, Debug, PartialEq, Deserialize, Serialize)]
struct Chosen(u8);

/// A component the tests' game never registers.
#[derive(Component, Serialize)]
struct Unregistered;

/// What an entity searches is shown to its owner as its own owner is.
fn searched(world: &World, entity: Entity) -> Vec<Entity> {
    world.get::<Searching>(entity).map(|s| vec![s.0]).unwrap_or_default()
}

fn server_address() -> SocketAddr {
    Loopback::address(1)
}

/// 50 ms each way and up to 5 ms more, a packet in a hundred lost.
fn wan(seed: u64) -> Loopback {
    Loopback::new(Duration::from_millis(50), Duration::from_millis(5), 0.01, seed)
}

/// A world of the tests' game with a floor 60 m square, its top at y = 0.
fn test_floored() -> Engine {
    let mut engine = Engine::new();
    engine.send::<Thing>();
    engine.send::<Purse>();
    engine.send::<Searching>();
    engine.order::<Chosen>();
    engine.send_entities_with::<Thing>();
    engine.reveal_with(searched);
    let mut level = Level::default();
    level.add_box(Vec3::new(0.0, -0.5, 0.0), Vec3::new(60.0, 1.0, 60.0));
    engine.world.insert_resource(CollisionWorld::new(&level).expect("the floor builds"));
    engine
}

/// A walker joining at `feet`, a purse on it.
fn join(engine: &mut Engine, feet: Vec3) -> Entity {
    let entity = engine.enter(feet, View::default(), Walker::STAND_IN);
    engine.give(entity, &Purse(vec![1, 2, 3]));
    entity
}

/// Walking forward, turning slowly, sprinting for a second in every three and jumping every two.
fn walking(frame: u64) -> UserCommand {
    let held = |held: bool, button: Buttons| if held { button } else { Buttons::default() };
    UserCommand {
        view: View { yaw: frame as f32 * 0.028, pitch: 0.1 },
        movement: Vec2::new(0.3, 1.0),
        buttons: held(frame % 90 < 30, Buttons::SPRINT).with(held(frame % 60 == 47, Buttons::JUMP)),
        ..UserCommand::default()
    }
}

/// A server and its clients, the network between them, and what the server had each tick.
struct Game {
    network: Loopback,
    server: Server,
    /// Each client's address, the client, and its entity on the server.
    clients: Vec<(SocketAddr, Client, Entity)>,
    frame: u64,
    /// After each tick, by tick: every entity as anyone but its owner is sent it, and each client's entity's feet.
    replicas: BTreeMap<u64, BTreeMap<u64, Replica>>,
    feet: BTreeMap<u64, Vec<Vec3>>,
    /// Each client's prediction of its own feet, by the tick it predicted last.
    predicted: Vec<BTreeMap<u64, Vec3>>,
    /// The longest packet the server made, and the longest a client did.
    longest: usize,
    longest_up: usize,
}

impl Game {
    fn new(network: Loopback) -> Game {
        Game {
            network,
            server: Server::new(test_floored(), 0),
            clients: Vec::new(),
            frame: 0,
            replicas: BTreeMap::new(),
            feet: BTreeMap::new(),
            predicted: Vec::new(),
            longest: 0,
            longest_up: 0,
        }
    }

    /// A client at `port` playing a walker that joins at `feet`.
    fn connect(&mut self, port: u16, feet: Vec3) {
        let address = Loopback::address(port);
        let entity = join(&mut self.server.engine, feet);
        self.server.connect(address, entity);
        self.clients.push((address, Client::new(test_floored(), 0), entity));
        self.predicted.push(BTreeMap::new());
    }

    /// A tick's time: the server takes what came, runs a tick and sends its snapshots; each client takes what came
    /// and runs its ticks with `command`'s for it.
    fn tick(&mut self, command: impl Fn(usize, u64) -> UserCommand) {
        self.network.advance(TICK);
        for (from, bytes) in self.network.receive(server_address()) {
            self.server.receive(from, &bytes);
        }
        for (to, bytes) in self.server.step() {
            self.longest = self.longest.max(bytes.len());
            self.network.send(server_address(), to, bytes);
        }
        let tick = self.server.engine.tick();
        let replicas =
            (self.server.engine.replicas(false).into_iter()).map(|(entity, replica)| (quiet_net::id(entity), replica));
        self.replicas.insert(tick, replicas.collect());
        let feet = (self.clients.iter())
            .map(|&(_, _, entity)| self.server.engine.world.get::<Position>(entity).expect("a walker").0)
            .collect();
        self.feet.insert(tick, feet);
        for (i, (address, client, _)) in self.clients.iter_mut().enumerate() {
            for (_, bytes) in self.network.receive(*address) {
                client.receive(&bytes);
            }
            for packet in client.advance(TICK, command(i, self.frame)) {
                self.longest_up = self.longest_up.max(packet.len());
                self.network.send(*address, server_address(), packet);
            }
            if let (Some(next), Some(own)) = (client.next(), client.own()) {
                let at = client.engine.world.get::<Position>(own).expect("its walker").0;
                self.predicted[i].insert(next - 1, at);
            }
        }
        self.frame += 1;
    }

    fn run(&mut self, ticks: u64, command: impl Fn(usize, u64) -> UserCommand) {
        for _ in 0..ticks {
            self.tick(&command);
        }
    }

    /// How client `i`'s world differs from the server's at the client's view tick: the entities either has that the
    /// other does not, and those both have that differ, its own aside.
    fn differences(&self, i: usize) -> (Vec<u64>, Vec<u64>) {
        let (_, client, own) = &self.clients[i];
        let view = client.view().expect("a view");
        let server = &self.replicas[&view];
        let own = quiet_net::id(*own);
        let shown: BTreeMap<u64, Replica> = (client.entities())
            .filter(|&(id, _)| id != own)
            .map(|(id, entity)| (id, client.engine.replica(entity, false).expect("sent")))
            .collect();
        let missing = (server.keys().filter(|&&id| id != own))
            .chain(shown.keys())
            .filter(|&id| shown.contains_key(id) != server.contains_key(id))
            .copied()
            .collect();
        let differ = (shown.iter())
            .filter(|&(id, replica)| server.get(id).is_some_and(|s| s != replica))
            .map(|(&id, _)| id)
            .collect();
        (missing, differ)
    }

    /// The ticks from `from` at which client `i` predicted its feet otherwise than the server put them.
    fn mispredicted(&self, i: usize, from: u64) -> Vec<u64> {
        (self.predicted[i].range(from..))
            .filter(|&(tick, at)| self.feet.get(tick).is_some_and(|feet| feet[i] != *at))
            .map(|(&tick, _)| tick)
            .collect()
    }
}

fn walk(_: usize, frame: u64) -> UserCommand {
    walking(frame)
}

/// A thing lying at `at`.
fn lying(engine: &mut Engine, at: Vec3, thing: u32) -> Entity {
    engine.world.spawn((Position(at), Thing(thing))).id()
}

#[test]
fn a_clients_world_is_made_from_snapshots_alone_and_follows_the_servers() {
    let mut game = Game::new(wan(1));
    let lamp = lying(&mut game.server.engine, Vec3::new(4.0, 0.0, -4.0), 0);
    // Something with no place: sent to everyone all the same, as a round's clock would be.
    let placeless = game.server.engine.world.spawn(Thing(1000)).id();
    let things: Vec<Entity> =
        (0..20u8).map(|i| lying(&mut game.server.engine, Vec3::new(f32::from(i), 0.0, 3.0), u32::from(i))).collect();
    game.connect(2, Vec3::new(0.0, 0.05, 0.0));
    game.connect(3, Vec3::new(10.0, 0.05, -10.0));
    let other = quiet_net::id(game.clients[1].2);
    let mut differing = 0;
    for tick in 0..4 * SECOND {
        match tick {
            // A thing changes, things go and come, while both walk.
            t if t == SECOND => {
                game.server.engine.world.entity_mut(lamp).insert(Thing(90));
            }
            t if t == 2 * SECOND => {
                for &thing in &things[..5] {
                    game.server.engine.leave(thing);
                }
                lying(&mut game.server.engine, Vec3::new(-5.0, 0.0, -5.0), 99);
            }
            _ => {}
        }
        game.tick(walk);
        if tick >= SECOND {
            let (missing, differ) = game.differences(0);
            // What exists changes only at tick 2 s, and the view shows it within a round trip.
            let settling = (2 * SECOND..2 * SECOND + SECOND / 4).contains(&tick);
            assert!(missing.is_empty() || settling, "at {tick}: {missing:?} on one side only");
            differing += u64::from(!differ.is_empty());
        }
    }
    // Two walkers, a lamp, something with no place, 16 things: as the server has them at the view tick, but when
    // the snapshot for that tick was lost and the one before is shown.
    let (missing, differ) = game.differences(0);
    assert_eq!((missing, differ), (vec![], vec![]));
    let client = &game.clients[0].1;
    assert_eq!(client.entities().count(), 2 + 1 + 1 + 16);
    let shown = |entity: Entity| client.entity(quiet_net::id(entity)).and_then(|e| client.engine.world.get::<Thing>(e));
    assert_eq!(shown(lamp), Some(&Thing(90)), "the lamp changed");
    assert_eq!(shown(placeless), Some(&Thing(1000)));
    assert!(differing < 3 * SECOND / 20, "{differing} ticks differed");
    // The other walker is seen walking, but not what it carries.
    let seen = client.entity(other).expect("the other walker");
    assert!(client.engine.world.get::<Purse>(seen).is_none());
    assert!(client.engine.world.get::<Position>(seen).is_some());
    let own = client.own().expect("its own");
    assert_eq!(client.engine.world.get::<Purse>(own), Some(&Purse(vec![1, 2, 3])), "its own only");
    assert!(game.longest <= MAX_PACKET_BYTES && game.longest_up <= MAX_PACKET_BYTES);
}

/// At a 100 ms round trip with one packet in twenty lost, another walker is shown where the server had it at the
/// view tick: exactly when the client was sent that tick, and blended between the ticks either side when it was
/// not, nearer than the tick before would show it, and within two centimetres across the ground (a landing between
/// the two ticks is cut short, up to half a tick's fall).
#[test]
fn a_walker_another_client_was_sent_no_tick_of_is_shown_between_the_ticks_either_side() {
    let mut game = Game::new(wan(13));
    game.network.loss = 0.05;
    game.connect(2, Vec3::new(0.0, 0.05, 0.0));
    game.connect(3, Vec3::new(8.0, 0.05, 0.0));
    let other = quiet_net::id(game.clients[1].2);
    game.run(SECOND, walk);
    let (mut exact, mut blended, mut across) = (0, 0, 0.0_f32);
    for _ in 0..20 * SECOND {
        game.tick(walk);
        let client = &game.clients[0].1;
        let (Some(view), Some(shown)) = (client.view(), client.entity(other)) else {
            continue;
        };
        let at = client.engine.world.get::<Position>(shown).expect("a walker").0;
        let had = |tick: u64| game.feet.get(&tick).map(|feet| feet[1]);
        let (Some(there), Some(before)) = (had(view), had(view - 1)) else {
            continue;
        };
        match at.distance(there) {
            0.0 => exact += 1,
            off => {
                blended += 1;
                assert!(off < before.distance(there), "{off} m off at {view}");
                across = across.max((at - there).with_y(0.0).length());
            }
        }
    }
    assert!(blended >= 10, "{blended} ticks shown blended, {exact} as sent");
    assert!(exact > 10 * blended, "{blended} ticks shown blended, {exact} as sent");
    assert!(across < 0.02, "blended {across} m off across the ground");
}

#[test]
fn a_walker_is_predicted_bit_for_bit_under_a_round_trip_and_loss() {
    let mut game = Game::new(wan(2));
    game.connect(2, Vec3::new(0.0, 0.05, 0.0));
    // Until its clock is ahead of the server's, a round trip after it joins, its commands come too late to run, and
    // the server walks it otherwise.
    game.run(SECOND, walk);
    let joining = game.clients[0].1.corrections;
    assert!((1..=8).contains(&joining), "{joining} corrections joining");
    game.run(5 * SECOND, walk);
    let client = &game.clients[0].1;
    // From then on every tick it predicted is where the server put it, jumps and all, and its commands are stamped
    // with the world it saw: a round trip (4 ticks, each way rounded up to a tick), the interpolation (2 or 3) and
    // the margin (1 or 2), so 6 to 8 ticks before the tick each is for, 200 to 267 ms.
    assert_eq!(game.mispredicted(0, SECOND), Vec::<u64>::new());
    assert_eq!(client.corrections, joining);
    let (next, view) = (client.next().expect("ahead"), client.view().expect("a view"));
    let lead = next - game.server.engine.tick();
    assert!((3..=4).contains(&lead), "{lead} ticks ahead");
    assert!((7..=9).contains(&(next - view)), "it saw {} ticks back", next - view);
    let feet: Vec<Vec3> = game.feet.values().map(|feet| feet[0]).collect();
    let walked: f32 = feet.windows(2).map(|w| w[0].distance(w[1])).sum();
    assert!(walked > 15.0, "it walked {walked} m");
}

#[test]
fn a_walker_the_server_moves_is_put_where_the_server_has_it() {
    let mut game = Game::new(wan(3));
    game.connect(2, Vec3::new(0.0, 0.05, 0.0));
    game.run(2 * SECOND, walk);
    let before = game.clients[0].1.corrections;
    let entity = game.clients[0].2;
    game.server.engine.world.get_mut::<Position>(entity).expect("a walker").0.x += 2.0;
    let pushed = game.server.engine.tick();
    game.run(2 * SECOND, walk);
    assert!(game.clients[0].1.corrections > before, "corrected");
    let furthest = game.clients[0].1.furthest;
    assert!((1.9..2.3).contains(&furthest), "put back {furthest} m, pushed 2 m");
    assert_eq!(game.mispredicted(0, pushed + SECOND / 2), Vec::<u64>::new());
}

#[test]
fn after_a_stall_a_client_catches_up() {
    let mut game = Game::new(wan(4));
    for i in 0..10u8 {
        lying(&mut game.server.engine, Vec3::new(f32::from(i), 0.0, -3.0), u32::from(i));
    }
    game.connect(2, Vec3::new(0.0, 0.05, 0.0));
    game.run(2 * SECOND, walk);
    // A second with nothing getting through either way: every state the client acknowledged ages out, so the server
    // starts again from nothing.
    game.network.loss = 1.0;
    game.run(SECOND, walk);
    game.network.loss = 0.01;
    for thing in 10..15u8 {
        lying(&mut game.server.engine, Vec3::new(f32::from(thing), 0.0, -6.0), u32::from(thing));
    }
    let resumed = game.server.engine.tick();
    game.run(2 * SECOND, walk);
    assert_eq!(game.differences(0), (vec![], vec![]));
    // Its view strayed, and is put back as far behind the newest snapshot as others are shown.
    let client = &game.clients[0].1;
    assert_eq!(client.newest().expect("a snapshot") - client.view().expect("a view"), quiet_net::INTERPOLATION);
    assert_eq!(game.mispredicted(0, resumed + SECOND), Vec::<u64>::new());
}

#[test]
fn a_world_bigger_than_a_packet_comes_a_packet_at_a_time_its_own_entity_first() {
    let mut game = Game::new(Loopback::new(Duration::ZERO, Duration::ZERO, 0.0, 5));
    let things: Vec<Entity> = (0..400u16)
        .map(|i| {
            let at = Vec3::new(f32::from(i % 20), 0.0, 25.0 - f32::from(i / 20));
            lying(&mut game.server.engine, at, u32::from(i))
        })
        .collect();
    game.connect(2, Vec3::new(0.0, 0.05, 0.0));
    game.tick(walk);
    game.tick(walk);
    assert!(game.clients[0].1.own().is_some(), "its own entity in the first snapshot");
    let mut ticks = 2;
    while game.clients[0].1.entities().count() < 401 {
        game.tick(walk);
        ticks += 1;
        assert!(ticks < 2 * SECOND, "all 400 things in two seconds");
    }
    assert!(game.longest <= MAX_PACKET_BYTES, "{}", game.longest);
    assert!(game.server.truncated > 0);
    // About 7 KB of things, a packet a tick.
    assert!((6..=20).contains(&ticks), "{ticks} ticks");
    for thing in things {
        game.server.engine.leave(thing);
    }
    game.run(SECOND / 2, walk);
    assert_eq!(game.clients[0].1.entities().count(), 1, "the removals came");
}

/// How far the events [`tap`] makes are heard, in metres, and their kinds.
const TAPPED: f32 = 20.0;
const STEP: u16 = 1;
const STRIKE: u16 = 2;

/// Each walker's foot lands every fourth tick, its own: a step heard [`TAPPED`] metres off. And every eighth,
/// something strikes the ground at its feet, heard as far, its value the tick's number.
fn tap(tick: Res<Tick>, mut events: ResMut<Events>, walkers: Query<(Entity, &Position), With<Walker>>) {
    for (walker, at) in &walkers {
        let beat = tick.0 + u64::from(walker.index_u32());
        let event = |kind| Event {
            kind,
            entity: Some(walker),
            at: at.0,
            reach: TAPPED,
            value: postcard::to_stdvec(&tick.0).expect("a number"),
        };
        if beat.is_multiple_of(4) {
            events.0.push(event(STEP));
        }
        if beat.is_multiple_of(8) {
            events.0.push(event(STRIKE));
        }
    }
}

/// Under a 100 ms round trip, jitter and one packet in five lost, every event the server tells of within its reach
/// of a client, its own entity's and another's, comes to that client once, by the client's own entity for it and
/// with its value, nearly all as its view reaches the tick they were made in; none told of more than its reach and
/// how far a client may go ([`quiet_net::MOVED`]) from a client comes to it.
#[test]
fn every_event_within_its_reach_of_a_client_is_heard_by_it_once() {
    let lossy = Loopback::new(Duration::from_millis(50), Duration::from_millis(5), 0.2, 21);
    let mut game = Game::new(lossy);
    game.server.engine.add_systems(Stage::Fly, tap);
    game.connect(2, Vec3::new(0.0, 0.05, 0.0));
    game.connect(3, Vec3::new(-27.0, 0.05, -25.0));
    let by = join(&mut game.server.engine, Vec3::new(8.0, 0.05, 0.0));
    let standing = |_: usize, _: u64| UserCommand::default();
    // What the server told, and what each client heard: by kind, entity and the tick it was made in; and how many
    // each heard late, after its view passed that tick.
    let mut told: Vec<((u16, u64, u64), Vec3)> = Vec::new();
    let mut heard: Vec<Vec<(u16, u64, u64)>> = vec![Vec::new(); 2];
    let mut late = [0; 2];
    for _ in 0..10 * SECOND {
        game.tick(standing);
        let tick = game.server.engine.tick();
        for event in game.server.engine.events() {
            told.push(((event.kind, quiet_net::id(event.entity.expect("a walker's")), tick), event.at));
        }
        for (i, (_, client, _)) in game.clients.iter_mut().enumerate() {
            let ids: BTreeMap<Entity, u64> = client.entities().map(|(id, e)| (e, id)).collect();
            let view = client.view();
            for (made, event) in client.take_told() {
                let of = event.entity.and_then(|e| ids.get(&e).copied()).unwrap_or(u64::MAX);
                assert_eq!(postcard::from_bytes::<u64>(&event.value), Ok(made), "its value came whole");
                heard[i].push((event.kind, of, made));
                late[i] += usize::from(view.is_some_and(|view| view > made));
            }
        }
    }
    // A second's: what was told last has not all come yet.
    let settled = game.server.engine.tick() - SECOND;
    for (i, (_, _, entity)) in game.clients.iter().enumerate() {
        let here = game.feet[&settled][i];
        let should: Vec<(u16, u64, u64)> = (told.iter())
            .filter(|&&((_, _, tick), at)| tick <= settled && at.distance(here) <= TAPPED)
            .map(|&(event, _)| event)
            .collect();
        let count = |e: &(u16, u64, u64)| heard[i].iter().filter(|h| *h == e).count();
        let lost: Vec<_> = should.iter().filter(|e| count(e) != 1).collect();
        assert!(late[i] * 10 < heard[i].len(), "client {i}: {} of {} heard late", late[i], heard[i].len());
        assert!(lost.is_empty(), "client {i} heard otherwise than once: {lost:?}");
        assert!(should.len() >= 90, "{} events", should.len());
        let own = should.iter().filter(|e| e.1 == quiet_net::id(*entity)).count();
        assert!(own > 80, "client {i} heard {own} of its own");
        let far = |event: &(u16, u64, u64)| {
            (told.iter()).any(|(e, at)| e == event && at.distance(here) > TAPPED + quiet_net::MOVED)
        };
        assert!(!heard[i].iter().any(far), "client {i} heard an event too far off");
    }
    // The walker 8 m off is heard by the near client, never by the far one; steps and strikes alike.
    let theirs = |i: usize, kind: u16| heard[i].iter().filter(|e| e.0 == kind && e.1 == quiet_net::id(by)).count();
    assert!(theirs(0, STEP) > 60 && theirs(0, STRIKE) > 30, "{} and {}", theirs(0, STEP), theirs(0, STRIKE));
    assert_eq!(theirs(1, STEP) + theirs(1, STRIKE), 0);
}

/// How many events [`burst`] makes in one tick, and their kind: three snapshots' worth.
const BURST: u16 = 100;
const BURSTING: u16 = 3;

/// At the end of the second second, [`BURST`] things happen at once at the origin, each its own number.
fn burst(tick: Res<Tick>, mut events: ResMut<Events>) {
    if tick.0 == 2 * SECOND {
        let event =
            |n: u16| Event { kind: BURSTING, entity: None, at: Vec3::ZERO, reach: 50.0, value: n.to_le_bytes().into() };
        events.0.extend((0..BURST).map(event));
    }
}

/// More events in one tick than a snapshot tells, under a 100 ms round trip and one packet in five lost: the client
/// hears every one, once, the rest in the snapshots after.
#[test]
fn a_tick_of_more_events_than_a_snapshot_tells_is_all_heard() {
    let lossy = Loopback::new(Duration::from_millis(50), Duration::from_millis(5), 0.2, 22);
    let mut game = Game::new(lossy);
    game.server.engine.add_systems(Stage::Fly, burst);
    game.connect(2, Vec3::new(0.0, 0.05, 0.0));
    let mut heard: Vec<u16> = Vec::new();
    for _ in 0..3 * SECOND {
        game.tick(|_, _| UserCommand::default());
        for (made, event) in game.clients[0].1.take_told() {
            assert_eq!((made, event.kind), (2 * SECOND, BURSTING));
            heard.push(u16::from_le_bytes([event.value[0], event.value[1]]));
        }
    }
    assert_eq!(heard, (0..BURST).collect::<Vec<u16>>(), "each once, in the order told");
    assert!(game.server.truncated > 0, "they did not fit one snapshot");
}

/// A component nearly as big as a packet reaches each client joining within a second as walkers move; and a client's
/// order reaches its entity on the server, and is set on its own as it predicts.
#[test]
fn a_big_component_reaches_a_client_joining_and_its_order_reaches_its_server() {
    let mut game = Game::new(wan(11));
    let big = Purse((0..1000u16).map(|n| n.to_le_bytes()[0]).collect());
    game.connect(2, Vec3::new(0.0, 0.05, 0.0));
    game.connect(3, Vec3::new(4.0, 0.05, 0.0));
    for (_, _, entity) in &game.clients {
        game.server.engine.give(*entity, &big);
    }
    game.run(SECOND, walk);
    for (_, client, _) in &game.clients {
        let own = client.own().expect("its own");
        assert_eq!(client.engine.world.get::<Purse>(own), Some(&big), "within a second");
    }
    assert_eq!(game.server.oversized, 0);
    assert!(game.longest <= MAX_PACKET_BYTES);

    let chose = Chosen(4);
    assert!(game.clients[0].1.order(&chose));
    assert!(!game.clients[0].1.order(&Purse(vec![0; 300])), "longer than a command carries");
    assert!(!game.clients[0].1.order(&Unregistered), "not registered");
    game.run(SECOND / 4, walk);
    let entity = game.clients[0].2;
    assert_eq!(game.server.engine.world.get::<Chosen>(entity), Some(&chose));
    let client = &game.clients[0].1;
    assert_eq!(client.engine.world.get::<Chosen>(client.own().expect("its own")), Some(&chose), "predicted");
    assert_eq!(game.server.engine.world.get::<Chosen>(game.clients[1].2), None);
    assert!(game.longest_up <= MAX_PACKET_BYTES);
}

#[test]
fn packets_that_are_not_packets_are_dropped() {
    let mut game = Game::new(wan(6));
    game.connect(2, Vec3::new(0.0, 0.05, 0.0));
    game.run(SECOND, walk);
    let stranger = Loopback::address(9);
    let mut noise = 0x1234_5678_u64;
    for length in [0, 1, 7, 40, 300, MAX_PACKET_BYTES, MAX_PACKET_BYTES + 1, 5000] {
        let bytes: Vec<u8> = (0..length)
            .map(|_| {
                noise = noise.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                noise.to_be_bytes()[0]
            })
            .collect();
        game.server.receive(game.clients[0].0, &bytes);
        game.server.receive(stranger, &bytes);
        game.clients[0].1.receive(&bytes);
    }
    let from = game.server.engine.tick();
    game.run(2 * SECOND, walk);
    assert_eq!(game.mispredicted(0, from + SECOND / 2), Vec::<u64>::new());
    assert_eq!(game.differences(0), (vec![], vec![]));
    assert_eq!(game.server.clients().count(), 1, "a stranger is no client");
}

/// Packets that decode but say what no honest end would: ticks at the end of the numbers, a splice of what is not
/// held, entities that cannot be, a session that is not the client's. Neither end panics, and the game goes on.
#[test]
fn packets_that_say_what_no_honest_end_would_are_survived() {
    let mut game = Game::new(wan(7));
    game.connect(2, Vec3::new(0.0, 0.05, 0.0));
    game.run(SECOND, walk);
    let (address, entity) = (game.clients[0].0, game.clients[0].2);
    let Some(ToServer::Bye { session }) = wire::decode::<ToServer>(&game.clients[0].1.bye()) else {
        panic!("a goodbye says its session");
    };
    // Orders that are none: a component not registered, and one that is no order.
    let command = wire::Command::new(&walking(0), vec![(250, vec![9; 40]), (0, vec![1])], 5);
    let commands = |session, ack, first| {
        let commands = vec![command.clone(); 4];
        wire::encode(&ToServer::Commands(wire::Commands { session, ack, first, commands }))
    };
    let next = game.server.engine.tick() + 1;
    for bytes in [
        commands(session ^ 1, Some(wire::MAX_TICK), wire::MAX_TICK),
        commands(session, Some(wire::MAX_TICK), 0),
        commands(session, Some(0), next),
        commands(session, Some(u64::MAX), u64::MAX - 1),
        wire::encode(&ToServer::Bye { session: session ^ 1 }),
    ] {
        assert_eq!(game.server.receive(address, &bytes), None);
        assert_eq!(game.server.receive(Loopback::address(9), &bytes), None);
    }
    assert_eq!(game.server.entity(address), Some(entity), "still its client");
    // Its orders were none. The commands it never made ran, and said it was further ahead than it is, so it held
    // back and then caught up: it is put right within two seconds.
    let from = game.server.engine.tick();
    game.run(4 * SECOND, walk);
    assert_eq!(game.server.engine.world.get::<Chosen>(entity), None);
    assert_eq!(game.mispredicted(0, from + 2 * SECOND), Vec::<u64>::new());
    assert_eq!(game.differences(0), (vec![], vec![]));

    let record =
        |entity: u64, change| wire::Record { entity, components: vec![(0, change), (250, wire::Change::Taken)] };
    let spliced = wire::Change::Spliced { front: u32::MAX, back: u32::MAX, between: vec![1; 30] };
    let event = wire::Event { kind: 9, entity: Some(u64::MAX), at: Vec3::NAN, reach: f32::INFINITY, value: vec![1] };
    let snapshot = |tick: u64, baseline| {
        wire::encode(&ToClient::Snapshot(wire::Snapshot {
            tick,
            baseline,
            you: Some(u64::MAX),
            heard: Some((tick, i32::MIN)),
            told: vec![wire::Told { number: u64::MAX, tick, event: event.clone() }],
            removed: vec![0, u64::MAX],
            changed: vec![
                record(u64::MAX, wire::Change::Given(vec![0xff; 40])),
                record(0, spliced.clone()),
                record(quiet_net::id(entity), wire::Change::Given(vec![1])),
            ],
        }))
    };
    // A server is trusted for what it says, never for how: one that lies leaves its client a wrong world, not a
    // panic. Driven alone from here: the true server's snapshots no longer change what it holds.
    let client = &mut game.clients[0].1;
    let newest = client.newest().expect("a snapshot");
    let (held, unread) = (client.entities().count(), client.unread);
    for bytes in
        [snapshot(wire::MAX_TICK + 1, None), snapshot(newest, Some(newest)), snapshot(newest - 1, Some(wire::MAX_TICK))]
    {
        client.receive(&bytes);
        client.advance(TICK, walking(0));
    }
    assert_eq!(
        (client.newest(), client.entities().count(), client.unread),
        (Some(newest), held, unread),
        "all dropped"
    );
    client.receive(&snapshot(newest + 1, Some(newest)));
    client.receive(&snapshot(wire::MAX_TICK, None));
    for frame in 0..2 * SECOND {
        client.advance(TICK, walking(frame));
    }
    assert!(client.unread > unread, "what did not read was counted");
    assert_eq!(client.newest(), Some(wire::MAX_TICK));
    assert_eq!(client.take_told().len(), 1, "told once, of nobody");
}

/// A client's walker searches another that stands by, at a 100 ms round trip. It is told what it searches, by its
/// own entity for it, and is sent what the other carries while it searches, which another client is not; and when
/// the search ends the other's things are no longer sent.
#[test]
fn what_an_entity_carries_is_shown_to_the_client_that_searches_it_alone() {
    let mut game = Game::new(wan(11));
    game.connect(2, Vec3::new(0.0, 0.05, 0.0));
    game.connect(3, Vec3::new(6.0, 0.05, 0.0));
    let body = join(&mut game.server.engine, Vec3::new(0.0, 0.05, -1.0));
    game.server.engine.give(body, &Purse(vec![7; 5]));
    let standing = |_: usize, _: u64| UserCommand::default();
    game.run(SECOND, standing);
    let searcher = game.clients[0].2;
    let shown_body = |client: &Client| client.entity(quiet_net::id(body)).expect("sent to everyone");
    for (_, client, _) in &game.clients {
        assert_eq!(client.engine.world.get::<Purse>(shown_body(client)), None, "nobody's yet");
    }
    game.server.engine.world.entity_mut(searcher).insert(Searching(body));
    game.run(SECOND / 2, standing);

    let client = &game.clients[0].1;
    let (own, shown) = (client.own().expect("its own"), shown_body(client));
    let world = &client.engine.world;
    assert_eq!(world.get::<Searching>(own), Some(&Searching(shown)), "by its own entity for the body");
    assert_eq!(world.get::<Purse>(shown), Some(&Purse(vec![7; 5])));
    let other = &game.clients[1].1;
    let world = &other.engine.world;
    let searcher_there = other.entity(quiet_net::id(searcher)).expect("sent");
    assert_eq!(world.get::<Searching>(searcher_there), None, "nobody else's");
    assert_eq!(world.get::<Purse>(shown_body(other)), None, "nobody else's");
    assert_eq!(game.differences(1), (vec![], vec![]));

    game.server.engine.world.entity_mut(searcher).remove::<Searching>();
    game.run(SECOND / 2, standing);
    let world = &game.clients[0].1.engine.world;
    assert_eq!(world.get::<Searching>(own), None);
    assert_eq!(world.get::<Purse>(shown), None, "no longer sent");
}
