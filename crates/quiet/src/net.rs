//! This program's end of the network (`docs/specs/client.md`): it hosts the valley for itself alone or for
//! friends, or joins someone's, and either way plays through a client session over UDP: the server owns the
//! world (ADR 0003), this end predicts its own soldier and is shown the rest.

use std::io;
use std::net::{SocketAddr, ToSocketAddrs};
use std::time::Duration;

use bevy::prelude::*;
use quiet_engine::{Motion, Stance, UserCommand};
use quiet_net::{Client, Connection, Link};
use quiet_server::{Host, PORT, Serving, valley};

/// What this program is in a game.
#[derive(Clone, Debug)]
pub enum Role {
    /// It hosts for itself alone, on a port of this machine nobody else is told of.
    Alone,
    /// It hosts for whoever joins, on every network the machine is on.
    Host(u16),
    /// It joins a host: an address, with the usual port unless it names one.
    Join(String),
}

/// A game being played: the client's session and its socket, and the server too if this program hosts.
pub struct Session {
    client: Client,
    connection: Connection,
    /// The connection's clock when the session was last advanced.
    at: Duration,
    serving: Option<Serving>,
}

/// A walker as this end sees it now.
pub struct Seen {
    /// Which walker, in the client's world.
    pub key: Entity,
    pub own: bool,
    /// Where its feet are, drawn between ticks.
    pub at: Vec3,
    /// Its velocity and whether it crouches, known of this end's own alone: others are sent as places.
    pub moving: Option<(Vec3, bool)>,
    /// Where it looks, radians about the upright.
    pub yaw: f32,
}

impl Session {
    /// Starts hosting if the role hosts, with `dummies` wandering walkers for company, and asks to join.
    pub fn open(role: &Role, name: &str, dummies: usize, link: Link) -> io::Result<Session> {
        let serving = match role {
            Role::Alone => Some(Serving::spawn(Host::new(("127.0.0.1", 0))?)?),
            Role::Host(port) => Some(Serving::spawn(Host::new(("0.0.0.0", *port))?)?),
            Role::Join(_) => None,
        };
        let server = match (role, &serving) {
            (Role::Join(address), _) => resolve(address)?,
            // A host joins itself over the machine's own loopback.
            (_, Some(serving)) => SocketAddr::from(([127, 0, 0, 1], serving.address().port())),
            (_, None) => unreachable!("every role but joining serves"),
        };
        if let Some(serving) = &serving {
            serving.change(move |host| {
                quiet_server::dummies(&mut host.server.engine, dummies, 0, 1);
            });
        }
        let (engine, content) = valley();
        let client = Client::new(engine, content).named(name);
        let connection = Connection::open(server, link, 1)?;
        Ok(Session { client, at: connection.now(), connection, serving })
    }

    /// A frame: takes what the server sent, advances the client by the time since the last frame with this
    /// frame's command, and sends what that made. An error is why the game is over.
    pub fn advance(&mut self, command: UserCommand) -> Result<(), String> {
        for (_, packet) in self.connection.received().map_err(|e| format!("the connection failed: {e}"))? {
            self.client.receive(&packet);
        }
        let now = self.connection.now();
        let frame = now.saturating_sub(self.at);
        self.at = now;
        for packet in self.client.advance(frame, command) {
            self.connection.send(packet);
        }
        if let Some(why) = self.client.refused() {
            return Err(format!("the server refused: {why}"));
        }
        if self.client.lost() {
            return Err("the server stopped answering".into());
        }
        Ok(())
    }

    /// Every walker this end is shown, its own among them once it is in.
    pub fn seen(&self) -> Vec<Seen> {
        let world = &self.client.engine.world;
        let own = self.client.own();
        let others = self.client.entities().map(|(_, entity)| entity).filter(|entity| Some(*entity) != own);
        own.into_iter()
            .chain(others)
            .filter_map(|key| {
                let at = self.client.engine.drawn_position(key)?;
                let is_own = Some(key) == own;
                let moving = world.get::<Motion>(key).filter(|_| is_own);
                Some(Seen {
                    key,
                    own: is_own,
                    at,
                    moving: moving.map(|motion| (motion.velocity, motion.stance == Stance::Crouch)),
                    yaw: world.get::<UserCommand>(key).map_or(0.0, |command| command.view.yaw),
                })
            })
            .collect()
    }

    /// What the server this program hosts has said since last asked: who came and went.
    pub fn said(&mut self) -> Vec<String> {
        self.serving.as_mut().map(Serving::said).unwrap_or_default()
    }
}

impl Drop for Session {
    /// Leaving says so, so the host frees the seat at once rather than after its timeout.
    fn drop(&mut self) {
        self.connection.send(self.client.bye());
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A host's address from what was typed: `host`, `host:port`, an IP either way.
fn resolve(address: &str) -> io::Result<SocketAddr> {
    let named = if address.contains(':') { address.to_owned() } else { format!("{address}:{PORT}") };
    let unknown = || io::Error::new(io::ErrorKind::NotFound, format!("no such host: {address}"));
    named.to_socket_addrs()?.next().ok_or_else(unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_without_a_port_gets_the_usual_one() {
        assert_eq!(resolve("127.0.0.1").expect("an address").port(), PORT);
        assert_eq!(resolve("127.0.0.1:4000").expect("an address").port(), 4000);
        assert!(resolve("no such host.invalid").is_err());
    }

    #[test]
    fn a_program_alone_joins_its_own_host_and_is_shown_its_soldier() {
        let mut session = Session::open(&Role::Alone, "test", 3, Link::steady(0)).expect("a session");
        let mut own = None;
        for _ in 0..200 {
            session.advance(UserCommand::default()).expect("a game going on");
            let seen = session.seen();
            own = seen.iter().find(|walker| walker.own).map(|walker| (walker.at, walker.moving.is_some(), seen.len()));
            if matches!(own, Some((_, true, 4))) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let (at, known, walkers) = own.expect("its own walker, within two seconds");
        assert!(known && walkers == 4, "its own walker's motion and three dummies: {walkers} walkers");
        assert!(at.z > 5.0 && at.y.abs() < 1.0, "south of the outpost, on the ground: {at}");
    }
}
