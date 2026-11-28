//! A host's players over UDP on this machine, in the valley: whoever asks let in as a walker at its seat's spawn
//! point and shown to the others; a client that leaves or falls silent let go and its seat given to the next; one
//! past the most players, and one that made another world, turned away and told why; every client told when the
//! host ends; and a host served on its own thread, with bots joined through faulty links walking their routes.
//!
//! From k23, `crates/server/tests/host.rs`, commit 285263c. Changed: the world is the valley and a player a walker
//! at once, where k23's tests made a raid's match on a floor and waited for it to bring players in; what was of
//! the match (names on a scoreboard, the dead brought in again, bodies left) is gone with it; seats, silence,
//! another world, the serving thread and bots are tested here, which k23's tests left to its viewer.

use std::time::{Duration, Instant};

use glam::Vec3;
use quiet_engine::{Position, TICK, UserCommand, Walker};
use quiet_net::{Client, Link, Socket, TIMEOUT};
use quiet_server::{Bot, Host, MOST_PLAYERS, Serving, spawn, valley};

/// A client of the valley called `name`, and a socket for it.
fn client(name: &str) -> (Socket, Client) {
    let (engine, loaded) = valley();
    (Socket::bind("127.0.0.1:0").expect("a socket for the client"), Client::new(engine, loaded).named(name))
}

/// `ticks` of the host and of each of `clients` on its socket, a tick's time each; what the host said.
fn run(host: &mut Host, clients: &mut [&mut (Socket, Client)], ticks: u64) -> Vec<String> {
    let server = host.address().expect("bound");
    let mut said = Vec::new();
    for _ in 0..ticks {
        said.extend(host.listen().expect("the host's socket"));
        said.extend(host.advance(TICK).expect("the host's socket"));
        // Long enough for this machine to carry the datagrams sent.
        std::thread::sleep(Duration::from_millis(1));
        for (socket, client) in clients.iter_mut() {
            for (_, bytes) in socket.drain().expect("the client's socket") {
                client.receive(&bytes);
            }
            for packet in client.advance(TICK, UserCommand::default()) {
                socket.send(server, &packet).expect("sent");
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    said
}

/// Where the walker in `seat` stands on the host.
fn seated_at(host: &Host, seat: usize) -> Option<Vec3> {
    Some(host.server.engine.world.get::<Position>(host.seated(seat)?)?.0)
}

#[test]
fn whoever_asks_is_let_in_as_a_walker_at_its_seat_and_told_when_the_host_ends() {
    let mut host = Host::new("127.0.0.1:0").expect("a socket");
    let (mut ana, mut bea) = (client(" Ana "), client("Bea"));
    let said = run(&mut host, &mut [&mut ana], 30);
    let said = [said, run(&mut host, &mut [&mut ana, &mut bea], 30)].concat();
    assert!(said.iter().any(|line| line.ends_with("joined as \" Ana \", seat 0")), "{said:?}");
    assert!(said.iter().any(|line| line.ends_with("joined as \"Bea\", seat 1")), "{said:?}");
    assert_eq!(host.players(), 2);
    for (seat, (_, client)) in [&ana, &bea].into_iter().enumerate() {
        let walker = host.seated(seat).expect("seated");
        assert!(host.server.engine.world.get::<Walker>(walker).is_some(), "seat {seat} is a walker");
        let (at, came_in) = (seated_at(&host, seat).expect("placed"), spawn(seat));
        assert_eq!((at.x, at.z), (came_in.x, came_in.z), "seat {seat} stands where it came in");
        assert!((at.y - quiet_world::height(at.x, at.z)).abs() < 0.02, "seat {seat} landed: {at}");
        // Its own walker, predicted, is where the server has it; and it is shown the other.
        let own = client.own().expect("let in");
        assert_eq!(client.engine.world.get::<Position>(own).expect("placed").0, at);
        assert_eq!(client.entities().count(), 2);
        assert_eq!(client.entity(quiet_net::id(walker)), Some(own));
    }
    let traffic: Vec<_> = host.traffic().map(|(_, traffic)| traffic).collect();
    assert!(traffic.iter().all(|t| t.down > 0 && t.up > 0 && t.snapshots >= 25), "{traffic:?}");

    host.end("the host ended").expect("sent");
    std::thread::sleep(Duration::from_millis(5));
    for (socket, client) in [&mut ana, &mut bea] {
        for (_, bytes) in socket.drain().expect("the client's socket") {
            client.receive(&bytes);
        }
        assert_eq!(client.refused(), Some("the host ended"));
    }
    assert_eq!((host.players(), host.seated(0), host.seated(1)), (0, None, None));
}

#[test]
fn a_client_that_leaves_or_falls_silent_is_let_go_and_its_seat_given_to_the_next() {
    let mut host = Host::new("127.0.0.1:0").expect("a socket");
    let (mut ana, mut bea, mut cy) = (client("Ana"), client("Bea"), client("Cy"));
    run(&mut host, &mut [&mut ana], 20);
    run(&mut host, &mut [&mut ana, &mut bea], 20);
    let (hers, his) = (host.seated(0).expect("Ana's"), host.seated(1).expect("Bea's"));

    // Ana says goodbye: gone at once, her walker with her.
    ana.0.send(host.address().expect("bound"), &ana.1.bye()).expect("sent");
    let said = run(&mut host, &mut [&mut bea], 10);
    assert!(said.iter().any(|line| line.ends_with("left")), "{said:?}");
    assert_eq!((host.players(), host.seated(0)), (1, None));
    assert!(host.server.engine.world.get_entity(hers).is_err(), "her walker stayed");
    assert_eq!(bea.1.entities().count(), 1, "Bea still shows her");

    // Bea falls silent: let go after the timeout, not before.
    let said = run(&mut host, &mut [], TIMEOUT - 5);
    assert_eq!((said, host.players()), (Vec::new(), 1));
    let said = run(&mut host, &mut [], 10);
    assert!(said.iter().any(|line| line.ends_with("timed out")), "{said:?}");
    assert_eq!((host.players(), host.seated(1)), (0, None));
    assert!(host.server.engine.world.get_entity(his).is_err(), "his walker stayed");
    assert_eq!(host.traffic().count(), 0);

    // The first seat is the next player's.
    let said = run(&mut host, &mut [&mut cy], 20);
    assert!(said.iter().any(|line| line.ends_with("joined as \"Cy\", seat 0")), "{said:?}");
    assert_eq!(seated_at(&host, 0).map(|at| (at.x, at.z)), Some((spawn(0).x, spawn(0).z)));
}

#[test]
fn a_player_past_the_most_or_of_another_world_is_turned_away_and_told_why() {
    let mut host = Host::new("127.0.0.1:0").expect("a socket");
    let (engine, loaded) = valley();
    let mut stranger = (Socket::bind("127.0.0.1:0").expect("a socket"), Client::new(engine, loaded ^ 1));
    run(&mut host, &mut [&mut stranger], 20);
    assert_eq!(host.players(), 0);
    let why = "the server is another build, or loaded another level or game data: it plays the valley";
    assert_eq!(stranger.1.refused(), Some(why));

    let mut players: Vec<(Socket, Client)> = (0..MOST_PLAYERS).map(|k| client(&format!("player {k}"))).collect();
    run(&mut host, &mut players.iter_mut().collect::<Vec<_>>(), 30);
    assert_eq!(host.players(), MOST_PLAYERS);
    assert!(players.iter().all(|(_, client)| client.own().is_some()), "the sixteenth of sixteen is let in");
    let mut late = client("late");
    let said = run(&mut host, &mut [&mut late], 20);
    assert!(late.1.own().is_none());
    assert_eq!(late.1.refused(), Some("the server is full, 16 players"));
    assert!(said.iter().any(|line| line.contains("turned away")), "{said:?}");
    assert_eq!(host.players(), MOST_PLAYERS);
}

/// Turns of `bots` for `time`, in real time.
fn play(bots: &mut [&mut Bot], time: Duration) {
    let begun = Instant::now();
    while begun.elapsed() < time {
        for bot in bots.iter_mut() {
            bot.advance().expect("the bot's connection");
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_host_served_on_its_thread_lets_bots_in_through_faulty_links_and_they_walk_their_routes() {
    let mut serving = Serving::spawn(Host::new("127.0.0.1:0").expect("a socket")).expect("a thread");
    // A 40 ms round trip, up to 5 ms more each way, 2% lost.
    let link: Link = "20/5/20/0".parse().expect("a link");
    let mut one = Bot::join(serving.address(), link, 1).expect("a connection");
    let mut two = Bot::join(serving.address(), link, 2).expect("a connection");
    play(&mut [&mut one, &mut two], Duration::from_secs(4));
    assert_eq!(serving.players(), 2);
    let joined = serving.said();
    assert_eq!(joined.iter().filter(|line| line.contains("joined as \"bot ")).count(), 2, "{joined:?}");
    let walked = serving.ask(|host| [0, 1].map(|seat| seated_at(host, seat))).expect("the host answers");
    for (seat, bot) in [&one, &two].into_iter().enumerate() {
        assert!(bot.playing(), "bot {seat} is not in");
        let (had, predicted) = (walked[seat].expect("seated"), bot.feet().expect("its walker"));
        let gone = had.distance(spawn(seat));
        // Three seconds or so on its route, at a walk at least.
        assert!(gone > 3.0, "bot {seat} walked {gone} m on the server");
        // Where it predicts itself is where the server has it, give or take what it walked in the round trip
        // and this thread's turn since: under half a second's sprint.
        assert!(predicted.distance(had) < 3.0, "bot {seat} predicts {predicted}, the server had {had}");
        assert_eq!(bot.client.entities().count(), 2, "bot {seat} is shown the other");
    }

    // One says goodbye; the other plays on.
    one.leave();
    play(&mut [&mut two], Duration::from_millis(500));
    assert_eq!(serving.players(), 1);
    assert!(serving.said().iter().any(|line| line.ends_with("left")));

    // Stopped, the host tells who is left, and its thread ends.
    serving.end("the evening is over").expect("the host's thread ended well");
    play(&mut [&mut two], Duration::from_millis(500));
    assert_eq!(two.client.refused(), Some("the evening is over"));
    assert!(!two.playing());
    assert!(serving.ask(|host| host.players()).is_err(), "an ended host answers nothing");
}
