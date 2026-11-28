//! How many players and guards a valley carries: a server running a crowd of dummies, walkers that wander by a
//! seeded rule on the server, and players who walk about in four squads, each player a client over a [`Loopback`]
//! network with a 50 ms round trip, 10 ms of jitter and one packet in fifty lost, timed tick by tick. It prints, for
//! each mix of dummies and players, the server's milliseconds a tick, mean and worst, ticking and making
//! snapshots, the bytes a second each client is sent and sends, how many snapshots were cut short, and one
//! client's milliseconds a tick. The target is sixteen players and 250 dummies in one world
//! (`docs/plans/roadmap.md`, Phase 1); the numbers of a release build are in `docs/specs/network.md#measured`:
//! `cargo test --release -p quiet-net --test capacity -- --nocapture`.
//!
//! From k23, `crates/net/tests/capacity.rs`, commit 285263c. Changed: the world is the test's own rolling ground,
//! 480 m square, and its crowd the test's dummies (k23's were a map and its bots, read from an install); every
//! client loads the ground and predicts; the worst tick and the bytes a second are measured too; the network loses
//! and jitters as Phase 1's done test asks; it runs unasked, since it needs nothing installed.

use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use bevy_ecs::prelude::{Component, Entity, Query, Res, With};
use glam::{Vec2, Vec3};
use quiet_engine::{
    Buttons, CollisionWorld, Engine, Level, Position, Stage, TICK, TICK_RATE, Tick, UserCommand, View, Walker,
};
use quiet_net::{Client, Loopback, MAX_PACKET_BYTES, Random, Server};
use serde::{Deserialize, Serialize};

const SECOND: u64 = TICK_RATE as u64;
/// How long each mix runs, and how long of it is not timed while the clients fill their worlds.
const RUNS: u64 = 20 * SECOND;
const SETTLING: u64 = 5 * SECOND;
/// The ground is this far across, in metres, in squares 4 m across.
const ACROSS: f32 = 480.0;

/// A walker no client controls, which wanders: what loads the server's tick and its snapshots as guards will.
#[derive(Component, Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
struct Dummy;

/// The ground's height at `x` and `z`: hills 3 m high, 60 m apart.
fn height(x: f32, z: f32) -> f32 {
    1.5 * ((x * TAU / 60.0).sin() + (z * TAU / 60.0).cos())
}

/// A world of rolling ground [`ACROSS`] square, its dummies wandering.
fn test_valley() -> Engine {
    let mut engine = Engine::new();
    engine.keep::<Dummy>();
    engine.add_systems(Stage::Decide, wander);
    let mut level = Level::default();
    level.add_heightfield((-ACROSS / 2.0, -ACROSS / 2.0), 4.0, (120, 120), height);
    engine.world.insert_resource(CollisionWorld::new(&level).expect("the ground builds"));
    engine
}

/// Every two seconds, each dummy at its own tick, a dummy turns another way, and walks, runs or stands, as its
/// number and the tick say.
fn wander(tick: Res<Tick>, mut dummies: Query<(Entity, &mut UserCommand), With<Dummy>>) {
    for (dummy, mut command) in &mut dummies {
        let number = u64::from(dummy.index_u32());
        if !(tick.0 + number * 7).is_multiple_of(2 * SECOND) {
            continue;
        }
        let mut random = Random::new((number << 32) | tick.0);
        let yaw = random.below(628) as f32 / 100.0;
        let (movement, buttons) = match random.below(4) {
            0 => (Vec2::ZERO, Buttons::default()),
            1 => (Vec2::Y, Buttons::WALK),
            _ => (Vec2::Y, Buttons::default()),
        };
        *command = UserCommand { view: View { yaw, pitch: 0.0 }, movement, buttons, seen: None };
    }
}

/// Where the `k`th of `of` stands: on a square grid over the middle 300 m of the ground, just above it.
fn standing(k: usize, of: usize) -> Vec3 {
    let side = (1..).find(|side| side * side >= of).expect("a side");
    let step = 300.0 / side as f32;
    let (x, z) = ((k % side) as f32 * step - 150.0 + step / 2.0, (k / side) as f32 * step - 150.0 + step / 2.0);
    Vec3::new(x, height(x, z) + 0.3, z)
}

/// Where player `k` comes in: four squads of four, 150 m apart, each player 2 m from the next.
fn squad(k: usize) -> Vec3 {
    let (x, z) = ([-75.0, 75.0][k / 4 % 2] + (k % 4) as f32 * 2.0, [-75.0, 75.0][k / 8 % 2] + 1.0);
    Vec3::new(x, height(x, z) + 0.3, z)
}

/// Walking about where it came in, turning, three seconds in four; player `k` a little apart from the rest.
fn walking(frame: u64, k: usize) -> UserCommand {
    let seconds = frame as f32 / TICK_RATE as f32 + k as f32;
    UserCommand {
        view: View { yaw: seconds * 0.4, pitch: 0.0 },
        movement: Vec2::new(0.0, f32::from(u8::from(frame % (4 * SECOND) < 3 * SECOND))),
        ..UserCommand::default()
    }
}

/// What a mix of dummies and players cost, a tick, once it settled.
struct Measured {
    dummies: usize,
    players: usize,
    /// Milliseconds a tick: the server's tick and its snapshots, their worst together, and one client's.
    ticking: f64,
    snapshots: f64,
    worst: f64,
    client: f64,
    /// Bytes a second each client is sent and sends, on average; the most any was sent; the longest packet either
    /// way; and the share of snapshots cut short for want of room.
    down: f64,
    most_down: f64,
    up: f64,
    longest: usize,
    cut: f64,
    /// Entities the server sends, the fewest any client held at the end, and the clients that gave up.
    entities: usize,
    fewest: usize,
    lost: usize,
    /// How many ticks before its view tick a client shows another's place as of, at the end: the mean over every
    /// client and entity, and the worst.
    stale: f64,
    stalest: u64,
}

/// How many ticks before `client`'s view tick each entity it shows, its own aside, was where it shows it, by what
/// the server `had` each tick; none for one shown between two ticks, a snapshot having been lost.
fn staleness(client: &Client, had: &BTreeMap<u64, BTreeMap<u64, Vec3>>) -> Vec<u64> {
    let (Some(view), Some(own)) = (client.view(), client.own()) else {
        return Vec::new();
    };
    let behind = |(id, entity): (u64, Entity)| {
        let shown = client.engine.world.get::<Position>(entity)?.0;
        let as_of = had.range(..=view).rev().find(|(_, places)| places.get(&id) == Some(&shown))?;
        Some(view - as_of.0)
    };
    client.entities().filter(|&(_, entity)| entity != own).filter_map(behind).collect()
}

/// Runs a valley with `dummies` dummies and `players` players for [`RUNS`].
fn run(dummies: usize, players: usize) -> Measured {
    let mut server = Server::new(test_valley(), 0);
    for k in 0..dummies {
        let dummy = server.engine.spawn_walker(standing(k, dummies), View::default(), Walker::STAND_IN);
        server.engine.world.entity_mut(dummy).insert(Dummy);
    }
    let server_address = Loopback::address(0);
    let mut clients: Vec<(SocketAddr, Client)> = Vec::new();
    for k in 0..players {
        let entity = server.engine.enter(squad(k), View::default(), Walker::STAND_IN);
        let address = Loopback::address(u16::try_from(k + 1).expect("a port"));
        server.connect(address, entity);
        clients.push((address, Client::new(test_valley(), 0)));
    }
    let mut network = Loopback::new(Duration::from_millis(25), Duration::from_millis(10), 0.02, 7);
    let (mut client_time, mut up, mut longest) = (Duration::ZERO, 0usize, 0usize);
    let mut down = vec![0usize; players];
    let (mut ticking, mut snapshots, mut cut) = (Duration::ZERO, Duration::ZERO, 0);
    let (mut worst, mut packets) = (Duration::ZERO, 0usize);
    let mut had: BTreeMap<u64, BTreeMap<u64, Vec3>> = BTreeMap::new();
    for frame in 0..RUNS {
        let timed = frame >= SETTLING;
        if frame == SETTLING {
            (ticking, snapshots, cut) = (server.ticking, server.snapshotting, server.truncated);
        }
        network.advance(TICK);
        for (from, packet) in network.receive(server_address) {
            server.receive(from, &packet);
        }
        let begun = Instant::now();
        let made = server.step();
        if timed {
            worst = worst.max(begun.elapsed());
        }
        if frame + 2 * SECOND >= RUNS {
            let mut placed = server.engine.world.query::<(Entity, &Position)>();
            let places = placed.iter(&server.engine.world).map(|(entity, at)| (quiet_net::id(entity), at.0));
            had.insert(server.engine.tick(), places.collect());
        }
        for (k, (to, packet)) in made.into_iter().enumerate() {
            if timed {
                down[k] += packet.len();
                packets += 1;
            }
            longest = longest.max(packet.len());
            network.send(server_address, to, packet);
        }
        for (k, (address, client)) in clients.iter_mut().enumerate() {
            let begun = Instant::now();
            for (_, packet) in network.receive(*address) {
                client.receive(&packet);
            }
            for packet in client.advance(TICK, walking(frame, k)) {
                up += if timed { packet.len() } else { 0 };
                longest = longest.max(packet.len());
                network.send(*address, server_address, packet);
            }
            if k == 0 && timed {
                client_time += begun.elapsed();
            }
        }
    }
    let ticks = (RUNS - SETTLING) as f64;
    let seconds = ticks / f64::from(TICK_RATE);
    let ms = |d: Duration| d.as_secs_f64() * 1000.0 / ticks;
    let behind: Vec<u64> = clients.iter().flat_map(|(_, client)| staleness(client, &had)).collect();
    Measured {
        dummies,
        players,
        ticking: ms(server.ticking - ticking),
        snapshots: ms(server.snapshotting - snapshots),
        worst: worst.as_secs_f64() * 1000.0,
        client: ms(client_time),
        down: down.iter().sum::<usize>() as f64 / players as f64 / seconds,
        most_down: down.iter().copied().max().unwrap_or(0) as f64 / seconds,
        up: up as f64 / players as f64 / seconds,
        longest,
        cut: (server.truncated - cut) as f64 / packets.max(1) as f64,
        entities: server.engine.replicas(false).len(),
        fewest: (clients.iter().map(|(_, c)| c.entities().count()).min()).unwrap_or(0),
        lost: clients.iter().filter(|(_, c)| c.lost() || c.refused().is_some()).count(),
        stale: behind.iter().sum::<u64>() as f64 / behind.len().max(1) as f64,
        stalest: behind.iter().copied().max().unwrap_or(0),
    }
}

/// `docs/plans/roadmap.md` (Phase 1): the server's tick and snapshots for a crowd of dummies and of players, each
/// printed. A tick is due every 33.3 ms; a client may be sent 36 KB a second (ADR 0003 §7).
#[test]
fn how_many_players_and_dummies_a_valley_carries() {
    let mut measured = Vec::new();
    for (dummies, players) in [(0, 1), (250, 1), (0, 16), (250, 16)] {
        let m = run(dummies, players);
        eprintln!(
            "{:>3} dummies, {:>2} players: server {:.2} ms a tick ({:.2} ticking, {:.2} snapshots), worst {:.2} ms; \
             client {:.2} ms; {:.0} B/s down a client (the most {:.0}), {:.0} B/s up, the longest packet {} B, \
             {:.1}% cut short; {} entities, the fewest a client held {}; others shown {:.1} ticks old, the oldest {}",
            m.dummies,
            m.players,
            m.ticking + m.snapshots,
            m.ticking,
            m.snapshots,
            m.worst,
            m.client,
            m.down,
            m.most_down,
            m.up,
            m.longest,
            m.cut * 100.0,
            m.entities,
            m.fewest,
            m.stale,
            m.stalest,
        );
        // Nobody dropped, every packet within a datagram, every client holding the whole world, and so no client
        // sent more than a datagram a tick.
        assert_eq!(m.lost, 0);
        assert!(m.longest <= MAX_PACKET_BYTES, "{} bytes", m.longest);
        assert_eq!(m.fewest, m.entities, "a client is missing entities");
        assert!(m.most_down <= (MAX_PACKET_BYTES * TICK_RATE as usize) as f64, "{} B/s", m.most_down);
        measured.push(m);
    }
    // Quiet's target keeps up with the tick, on average, even in a build that is not optimised.
    let target = measured.iter().find(|m| (m.dummies, m.players) == (250, 16)).expect("the target is measured");
    assert_eq!(target.entities, 266);
    let tick = TICK.as_secs_f64() * 1000.0;
    assert!(target.ticking + target.snapshots < tick, "behind the tick");
}
