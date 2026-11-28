//! A client's life with its server, on a floor 60 m square: asking to join and let in by its host, turned away for
//! another build or protocol and told why, let go when it says goodbye or falls silent, and let in anew when it
//! starts again at the same address; handed another entity in its session; let go, and told why, when its server
//! ends; two clients over UDP sockets on this machine each seeing the other walk where the server had it; and a
//! client through a [`Connection`]'s thread and faulty links, its packets stamped.
//!
//! From k23, `crates/net/tests/sessions.rs`, commit 285263c. Changed: walkers join as the engine's (k23's were its
//! shooter's players); counts of ticks keep their seconds; the sockets are berlin's. Not carried: the tests of a
//! demo and of a dead body staying. New: the connection's.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::time::Duration;

use bevy_ecs::entity::Entity;
use glam::{Vec2, Vec3};
use quiet_engine::{CollisionWorld, Engine, Level, Position, Successor, TICK, TICK_RATE, UserCommand, View, Walker};
use quiet_net::{
    Client, Connection, Heard, Hello, Link, Loopback, PROTOCOL_VERSION, Server, Socket, TIMEOUT, ToClient, ToServer,
    wire,
};

/// One second, in ticks.
const SECOND: u64 = TICK_RATE as u64;

/// A world with a floor 60 m square, its top at y = 0.
fn test_floored() -> Engine {
    let mut engine = Engine::new();
    let mut level = Level::default();
    level.add_box(Vec3::new(0.0, -0.5, 0.0), Vec3::new(60.0, 1.0, 60.0));
    engine.world.insert_resource(CollisionWorld::new(&level).expect("the floor builds"));
    engine
}

/// A walker joining at `feet`.
fn join(engine: &mut Engine, feet: Vec3) -> Entity {
    engine.enter(feet, View::default(), Walker::STAND_IN)
}

/// Walking forward and turning, each client its own way.
fn walking(client: usize, frame: u64) -> UserCommand {
    UserCommand {
        view: View { yaw: frame as f32 * 0.04 + client as f32, pitch: 0.0 },
        movement: Vec2::Y,
        ..UserCommand::default()
    }
}

/// A server whose host lets in whoever asks, each as a walker joining at its own place, over a network in one
/// process; and the clients, by address.
struct Hosted {
    network: Loopback,
    server: Server,
    clients: BTreeMap<SocketAddr, Client>,
    /// Who the host let in, by the names they gave, and who left, in order.
    joined: Vec<SocketAddr>,
    names: Vec<String>,
    left: Vec<SocketAddr>,
}

impl Hosted {
    fn new(content: u64) -> Hosted {
        Hosted {
            network: Loopback::new(Duration::from_millis(30), Duration::ZERO, 0.0, 1),
            server: Server::new(test_floored(), content),
            clients: BTreeMap::new(),
            joined: Vec::new(),
            names: Vec::new(),
            left: Vec::new(),
        }
    }

    /// A client at `port` that loaded what `content` says, not yet asking.
    fn client(&mut self, port: u16, content: u64) -> SocketAddr {
        let address = Loopback::address(port);
        self.clients.insert(address, Client::new(test_floored(), content));
        address
    }

    /// A tick's time: the host answers whoever asks and hears who left, the server runs a tick, and every client
    /// but those `quiet` takes what came and runs its ticks.
    fn tick(&mut self, quiet: &[SocketAddr]) {
        let server = Loopback::address(1);
        self.network.advance(TICK);
        for (from, bytes) in self.network.receive(server) {
            match self.server.receive(from, &bytes) {
                Some(Heard::Joining) => {
                    let name = self.server.asked_as(from).expect("asking");
                    self.names.push(name.to_owned());
                    let feet = Vec3::new(self.joined.len() as f32 * 3.0, 0.05, 0.0);
                    let entity = join(&mut self.server.engine, feet);
                    self.server.connect(from, entity);
                    self.joined.push(from);
                }
                Some(Heard::Left) => self.left.push(from),
                None => {}
            }
        }
        for (to, bytes) in self.server.step() {
            self.network.send(server, to, bytes);
        }
        self.left.extend(self.server.timed_out());
        let frame = self.server.engine.tick();
        for (i, (&address, client)) in self.clients.iter_mut().enumerate() {
            let arrived = self.network.receive(address);
            if quiet.contains(&address) {
                continue;
            }
            for (_, bytes) in arrived {
                client.receive(&bytes);
            }
            for packet in client.advance(TICK, walking(i, frame)) {
                self.network.send(address, server, packet);
            }
        }
    }

    fn run(&mut self, ticks: u64, quiet: &[SocketAddr]) {
        for _ in 0..ticks {
            self.tick(quiet);
        }
    }
}

/// `docs/specs/network.md#joining`: a client asks until it is let in, once, and then walks its own walker.
#[test]
fn a_client_asks_to_join_and_its_host_lets_it_in_once() {
    let mut game = Hosted::new(7);
    let address = game.client(2, 7);
    let named = game.clients.remove(&address).expect("a client").named("Ana");
    game.clients.insert(address, named);
    game.run(SECOND, &[]);
    assert_eq!(game.joined, [address], "let in once, its later hellos unheard");
    assert_eq!(game.names, ["Ana"], "by the name it gave");
    let client = &game.clients[&address];
    let own = client.own().expect("its own walker, as its snapshots say");
    let entity = game.server.entity(address).expect("a client");
    assert_eq!(client.entities().count(), 1);
    assert_eq!(client.entity(quiet_net::id(entity)), Some(own));
    let at = game.server.engine.world.get::<Position>(entity).expect("placed").0;
    assert!(at.with_y(0.0).length() > 1.0, "it walked: {at}");
    assert!(client.refused().is_none() && !client.lost());
}

/// `docs/specs/network.md#joining`: whoever loaded something else, or speaks another protocol, is told why it is
/// not let in, and is never heard as joining.
#[test]
fn another_build_or_protocol_is_turned_away_and_told_why() {
    let mut game = Hosted::new(7);
    let address = game.client(2, 8);
    game.run(SECOND, &[]);
    assert!(game.joined.is_empty());
    let client = &game.clients[&address];
    let why = client.refused().expect("told");
    assert!(why.contains("another build"), "{why}");
    assert!(client.own().is_none());

    let hello = Hello { protocol: PROTOCOL_VERSION + 1, build: 0, session: 1, name: String::new() };
    // A hello of another protocol, shaped otherwise: no name.
    let older = wire::encode(&(0_u32, 27_u32, 0_u64, 1_u64));
    for (n, bytes) in [wire::encode(&ToServer::Hello(hello)), older].iter().enumerate() {
        let stranger = Loopback::address(9 + u16::try_from(n).expect("two"));
        assert_eq!(game.server.receive(stranger, bytes), None);
        let told = game.server.step();
        let (to, bytes) = told.first().expect("a refusal");
        assert_eq!(*to, stranger);
        match wire::decode::<ToClient>(bytes) {
            Some(ToClient::Refused(why)) => assert!(why.contains("protocol"), "{why}"),
            other => panic!("{other:?}"),
        }
    }
}

/// `docs/specs/network.md#joining`: a client that says goodbye is let go at once, one that falls silent after
/// `TIMEOUT`, its walker leaving the world either way; a silent server is given up by its client as long after;
/// another session at a client's address is not heard as it, but one that asks to join there is let in in place of
/// the old.
#[test]
fn a_client_that_leaves_or_falls_silent_is_let_go() {
    let mut game = Hosted::new(7);
    let (going, falling, restarting) = (game.client(2, 7), game.client(3, 7), game.client(4, 7));
    game.run(SECOND, &[]);
    assert_eq!(game.joined.len(), 3);

    let bye = game.clients[&going].bye();
    let entity = game.server.entity(going).expect("a client");
    let stranger = Client::new(test_floored(), 7).bye();
    assert_eq!(game.server.receive(going, &stranger), None, "not its session");
    assert_eq!(game.server.receive(going, &bye), Some(Heard::Left));
    assert!(game.server.entity(going).is_none());
    assert!(game.server.engine.world.get_entity(entity).is_err(), "its walker left");

    game.clients.insert(restarting, Client::new(test_floored(), 7));
    let walker = game.server.entity(falling).expect("a client");
    game.run(TIMEOUT - 1, &[falling, going]);
    assert!(game.server.entity(falling).is_some(), "not yet");
    assert!(!game.clients[&falling].lost());
    assert_eq!(game.joined.len(), 4, "started again at its address: let in anew");
    assert_eq!(game.joined[3], restarting);
    game.run(2, &[falling, going]);
    assert_eq!(game.left, [falling], "timed out; the goodbye was heard above");
    assert!(game.server.entity(falling).is_none());
    assert!(game.server.engine.world.get_entity(walker).is_err(), "its walker left");
    assert_eq!(game.server.clients().count(), 1, "only the one started again");

    let mut unanswered = Client::new(test_floored(), 7);
    let asked: usize = (1..TIMEOUT).map(|_| unanswered.advance(TICK, UserCommand::default()).len()).sum();
    assert_eq!(asked, 19, "asking every 267 ms of five seconds");
    assert!(!unanswered.lost());
    unanswered.advance(TICK, UserCommand::default());
    assert!(unanswered.lost(), "nothing heard from the server for TIMEOUT");
}

/// `docs/specs/network.md#transports`: over UDP on this machine, two clients let in by their host each show the
/// other's walker where the server had it at the tick they show others at.
#[test]
fn two_clients_over_udp_show_each_other_where_the_server_had_them() {
    let mut udp = Socket::bind("127.0.0.1:0").expect("a socket for the server");
    let server_address = udp.local_addr().expect("bound");
    let mut server = Server::new(test_floored(), 7);
    let mut clients: Vec<(Socket, Client)> = (0..2)
        .map(|_| (Socket::bind("127.0.0.1:0").expect("a socket for a client"), Client::new(test_floored(), 7)))
        .collect();
    let mut feet: BTreeMap<u64, BTreeMap<u64, Vec3>> = BTreeMap::new();
    for frame in 0..3 * SECOND {
        for (from, bytes) in udp.drain().expect("the server's socket reads") {
            if server.receive(from, &bytes) == Some(Heard::Joining) {
                let at = Vec3::new(server.clients().count() as f32 * 3.0, 0.05, 0.0);
                let entity = join(&mut server.engine, at);
                server.connect(from, entity);
            }
        }
        for (to, bytes) in server.step() {
            udp.send(to, &bytes).expect("the server's socket sends");
        }
        let placed = (server.clients())
            .filter_map(|a| server.entity(a))
            .filter_map(|e| Some((quiet_net::id(e), server.engine.world.get::<Position>(e)?.0)));
        feet.insert(server.engine.tick(), placed.collect());
        // Long enough for this machine to carry the datagrams sent.
        std::thread::sleep(Duration::from_millis(1));
        for (i, (socket, client)) in clients.iter_mut().enumerate() {
            for (_, bytes) in socket.drain().expect("a client's socket reads") {
                client.receive(&bytes);
            }
            for packet in client.advance(TICK, walking(i, frame)) {
                socket.send(server_address, &packet).expect("a client's socket sends");
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(server.clients().count(), 2);
    for (_, client) in &clients {
        let own = client.own().expect("its own walker");
        let view = client.view().expect("a view tick");
        let others: Vec<(u64, Entity)> = client.entities().filter(|&(_, e)| e != own).collect();
        assert_eq!(others.len(), 1, "the other client's walker");
        let (id, other) = others[0];
        let shown = client.engine.world.get::<Position>(other).expect("placed").0;
        assert_eq!(Some(&shown), feet[&view].get(&id), "as the server had it at {view}");
    }
}

/// `docs/specs/network.md#transports`: a client whose socket is on a connection's thread, through links that
/// delay, jitter, lose and duplicate its packets each way, joins a server on this machine and walks; every packet
/// comes stamped, no stamp before the one before it nor after the time it is taken.
#[test]
fn a_client_through_a_connections_thread_and_faulty_links_joins_and_walks() {
    let mut udp = Socket::bind("127.0.0.1:0").expect("a socket for the server");
    let mut server = Server::new(test_floored(), 7);
    let link = Link { latency: Duration::from_millis(4), jitter: Duration::from_millis(3), loss: 50, duplicate: 100 };
    let connection = Connection::open(udp.local_addr().expect("bound"), link, 5).expect("a connection");
    let mut client = Client::new(test_floored(), 7);
    let (mut stamped, mut last) = (0, Duration::ZERO);
    for frame in 0..4 * SECOND {
        for (from, bytes) in udp.drain().expect("the server's socket reads") {
            if server.receive(from, &bytes) == Some(Heard::Joining) {
                let entity = join(&mut server.engine, Vec3::new(0.0, 0.05, 0.0));
                server.connect(from, entity);
            }
        }
        for (to, bytes) in server.step() {
            udp.send(to, &bytes).expect("the server's socket sends");
        }
        // A tick's worth of this machine's time, a few times faster than the game's.
        std::thread::sleep(Duration::from_millis(5));
        for (at, bytes) in connection.received().expect("the connection lives") {
            assert!(last <= at && at <= connection.now(), "stamped {at:?} after {last:?}");
            (stamped, last) = (stamped + 1, at);
            client.receive(&bytes);
        }
        for packet in client.advance(TICK, walking(0, frame)) {
            connection.send(packet);
        }
    }
    assert_eq!(server.clients().count(), 1, "let in once, through loss and duplicates");
    assert!(stamped > 2 * SECOND, "{stamped} packets came");
    let entity = server.clients().next().and_then(|a| server.entity(a)).expect("its walker");
    let own = client.own().expect("its own walker");
    assert_eq!(client.entity(quiet_net::id(entity)), Some(own));
    let at = server.engine.world.get::<Position>(entity).expect("placed").0;
    assert!(at.with_y(0.0).length() > 1.0, "it walked: {at}");
    assert!(client.refused().is_none() && !client.lost());
}

/// `docs/specs/network.md#joining`: a client its host hands another entity follows it in the same session, as its
/// own from the next snapshot, walking it by its commands; the one it had stays in the world, shown as another's,
/// and nothing it held is sent again from nothing.
#[test]
fn a_client_handed_another_entity_follows_it_in_its_session() {
    let mut game = Hosted::new(7);
    let (handed, other) = (game.client(2, 7), game.client(3, 7));
    game.run(SECOND, &[]);
    let had = game.server.entity(handed).expect("a client");
    let new = join(&mut game.server.engine, Vec3::new(20.0, 0.05, 0.0));
    assert!(game.server.hand(handed, new));
    assert!(!game.server.hand(Loopback::address(9), new), "no client there");
    game.run(SECOND, &[]);

    assert_eq!(game.server.entity(handed), Some(new));
    assert!(game.server.engine.world.get_entity(had).is_ok(), "it stays");
    let client = &game.clients[&handed];
    let own = client.own().expect("its own");
    assert_eq!(client.entity(quiet_net::id(new)), Some(own));
    let shown = client.entity(quiet_net::id(had)).expect("shown, as another's");
    assert_ne!(shown, own);
    assert_eq!(client.entities().count(), 3, "both others and its own");
    let at = game.server.engine.world.get::<Position>(new).expect("placed").0;
    let walked = (at - Vec3::new(20.0, 0.0, 0.0)).with_y(0.0).length();
    assert!(walked > 1.0, "its commands walk the new one: {walked} m");
    assert!(client.refused().is_none() && !client.lost());
    assert_eq!(game.joined, [handed, other], "nobody asked again");
}

/// `docs/specs/network.md#joining`: a client whose entity a tick passes on to another (its `Successor`) follows
/// that one from the tick it is set, as one its host hands it does, to the end of a chain of them.
#[test]
fn a_client_follows_the_entity_its_own_passed_on_to() {
    let mut game = Hosted::new(7);
    let passing = game.client(2, 7);
    game.run(SECOND, &[]);
    let had = game.server.entity(passing).expect("a client");
    let first = join(&mut game.server.engine, Vec3::new(20.0, 0.05, 0.0));
    let last = join(&mut game.server.engine, Vec3::new(-20.0, 0.05, 0.0));
    let world = &mut game.server.engine.world;
    world.entity_mut(had).insert(Successor(first));
    world.entity_mut(first).insert(Successor(last));
    game.run(SECOND, &[]);

    assert_eq!(game.server.entity(passing), Some(last));
    let client = &game.clients[&passing];
    let own = client.own().expect("its own");
    assert_eq!(client.entity(quiet_net::id(last)), Some(own));
    assert!(client.refused().is_none() && !client.lost());
}

/// `docs/specs/network.md#joining`: a server that ends lets every client go and tells each why, which a client let
/// in hears as it would a refusal.
#[test]
fn a_server_that_ends_lets_its_clients_go_saying_why() {
    let mut game = Hosted::new(7);
    let clients = [game.client(2, 7), game.client(3, 7)];
    game.run(SECOND, &[]);
    let walkers = clients.map(|a| game.server.entity(a).expect("a client"));
    let told = game.server.end("the host ended the round");
    assert_eq!(told.len(), 2);
    assert_eq!(game.server.clients().count(), 0);
    for walker in walkers {
        assert!(game.server.engine.world.get_entity(walker).is_err(), "it left");
    }
    for (to, bytes) in told {
        game.network.send(Loopback::address(1), to, bytes);
    }
    game.run(3, &[]);
    for address in clients {
        let why = game.clients[&address].refused().expect("told");
        assert_eq!(why, "the host ended the round");
    }
}
