//! A [`Bot`]: a client with no window. It joins a server over a [`Connection`], optionally through a faulty
//! [`Link`], makes the valley as any client does, predicts its own walker, and walks a route drawn from a seed by
//! sending commands: toward a place within reach of where it came in, at a pace, then toward the next. For tests
//! and the soak, which need players that move without anyone at the keys.
//!
//! New in Quiet. k23's tests drove a `Client` over a socket by hand with one fixed command; its bots were its
//! game's, on the server.

use std::f32::consts::TAU;
use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use glam::{Vec2, Vec3};
use quiet_engine::{Buttons, Position, TICK_RATE, UserCommand, View};
use quiet_net::{Client, Connection, Link, Random};

use crate::dummies::heading;
use crate::world::valley;

/// How far from where it came in a bot's route goes, metres.
const ROAMS: f32 = 40.0;
/// How near a place on its route counts as there, metres.
const ARRIVED: f32 = 1.5;
/// How many ticks a bot walks toward one place before it gives it up for the next: twenty seconds', enough to
/// cross its whole reach at a walk, so only a bot held up (steep ground, a crowd) gives up.
const GIVES_UP: u64 = 20 * TICK_RATE as u64;

/// A client that plays by itself.
pub struct Bot {
    pub client: Client,
    connection: Connection,
    route: Route,
    /// The connection's clock when it last advanced.
    at: Duration,
}

impl Bot {
    /// A bot asking to join the server at `server`, its packets each way through `link` (`Link::steady(0)` for
    /// none), its route and the link's faults drawn from `seed`.
    pub fn join(server: SocketAddr, link: Link, seed: u64) -> io::Result<Bot> {
        let (engine, content) = valley();
        let client = Client::new(engine, content).named(&format!("bot {seed}"));
        let connection = Connection::open(server, link, seed)?;
        Ok(Bot { client, at: connection.now(), connection, route: Route::new(seed) })
    }

    /// A turn: takes what came from the server, advances its client by the time since its last turn with the
    /// command its route gives where it now stands, and sends what that made. An error is the connection's.
    pub fn advance(&mut self) -> io::Result<()> {
        for (_, packet) in self.connection.received()? {
            self.client.receive(&packet);
        }
        let now = self.connection.now();
        let frame = now.saturating_sub(self.at);
        self.at = now;
        let command = match (self.feet(), self.client.next()) {
            (Some(feet), Some(tick)) => self.route.command(feet, tick),
            _ => UserCommand::default(),
        };
        for packet in self.client.advance(frame, command) {
            self.connection.send(packet);
        }
        Ok(())
    }

    /// Where its own walker stands in its world, as it predicts it; nowhere until it is let in.
    pub fn feet(&self) -> Option<Vec3> {
        let own = self.client.own()?;
        Some(self.client.engine.world.get::<Position>(own)?.0)
    }

    /// Whether it is in: let in, not let go, and its server not given up.
    pub fn playing(&self) -> bool {
        self.client.own().is_some() && self.client.refused().is_none() && !self.client.lost()
    }

    /// Says goodbye. The packet leaves within the link's delay: a bot dropped sooner never said it, and its server
    /// lets it go when it has been silent long enough.
    pub fn leave(&self) {
        self.connection.send(self.client.bye());
    }
}

/// Where a bot walks: toward `goal` at `pace` until it is there or `until`, then toward another drawn from its
/// seed, each within [`ROAMS`] of `home`, where it first stood.
struct Route {
    random: Random,
    home: Option<Vec2>,
    goal: Vec2,
    pace: Buttons,
    until: u64,
}

impl Route {
    fn new(seed: u64) -> Route {
        Route { random: Random::new(seed), home: None, goal: Vec2::ZERO, pace: Buttons::default(), until: 0 }
    }

    /// The command for `tick` of a walker whose feet are at `feet`: forward, looking at the place it walks toward.
    fn command(&mut self, feet: Vec3, tick: u64) -> UserCommand {
        let here = Vec2::new(feet.x, feet.z);
        let home = *self.home.get_or_insert(here);
        if tick >= self.until || here.distance(self.goal) < ARRIVED {
            // The square root of an even draw spreads the places evenly over the circle.
            let (turn, out) = (self.random.below(1000) as f32 / 1000.0, self.random.below(1000) as f32 / 1000.0);
            self.goal = home + Vec2::from_angle(turn * TAU) * ROAMS * out.sqrt();
            self.pace = match self.random.below(4) {
                0 => Buttons::WALK,
                1 => Buttons::SPRINT,
                _ => Buttons::default(),
            };
            self.until = tick + GIVES_UP;
        }
        let view = View { yaw: heading(self.goal - here), pitch: 0.0 };
        UserCommand { view, movement: Vec2::Y, buttons: self.pace, seen: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_is_drawn_from_its_seed_and_keeps_within_reach_of_where_it_began() {
        let walk = |seed| {
            // A walker that goes where its commands look, 4 m/s, with no ground to hold it up.
            let (mut route, mut feet) = (Route::new(seed), Vec3::new(100.0, 0.0, -50.0));
            let mut goals = Vec::new();
            for tick in 0..120 * u64::from(TICK_RATE) {
                let command = route.command(feet, tick);
                assert_eq!(command.movement, Vec2::Y);
                feet += command.view.forward() * 4.0 / TICK_RATE as f32;
                let from_home = Vec2::new(feet.x - 100.0, feet.z + 50.0).length();
                assert!(from_home <= ROAMS + ARRIVED, "{from_home} m from where it began");
                if goals.last() != Some(&route.goal) {
                    goals.push(route.goal);
                }
            }
            goals
        };
        let goals = walk(3);
        assert!(goals.len() >= 8, "it reached only {} places in two minutes", goals.len());
        assert_eq!(goals, walk(3));
        assert_ne!(goals, walk(4));
    }
}
