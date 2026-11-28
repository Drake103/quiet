//! A [`Host`]: the valley's [`Server`] on a UDP socket, and who is let in where. It lets in whoever of the same
//! build asks, each as a walker at the spawn point of the first free seat, up to [`MOST_PLAYERS`]; runs the ticks
//! as they come due and sends their snapshots; and lets go of those who leave or fall silent, freeing their seats.
//! What it has to say of who came and went it returns as lines, for a binary to print.
//!
//! From k23, `crates/server/src/lib.rs` (`Host`), commit 285263c. Changed: the world is Quiet's valley, not a raid
//! made from a map's cache; a player is a walker at a seat's spawn point at once, where k23's match placed a
//! spectator in its next tick, and there is no match, so no scoreboard, no body left behind and no player brought
//! in again; a hosting window joins as any client does, so k23's `enter` and `own` are gone; no demo is kept; the
//! socket is berlin's, whose errors are returned where k23's counted them; and it tallies its ticks' times and
//! each client's bytes, and can keep where everything was for the last ticks, for the soak to measure by.

use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::net::{SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

use bevy_ecs::prelude::Entity;
use glam::Vec3;
use quiet_engine::{Position, View, Walker};
use quiet_net::{Heard, Server, Socket};

use crate::timing::TickTimes;
use crate::world::{MOST_PLAYERS, spawn, valley};

/// The port a server listens on unless told another.
pub const PORT: u16 = 28_770;
/// How many times a client is told the host has ended: a datagram may be lost, and no tick follows to say it again.
const ENDINGS: usize = 3;

/// What a host carried for one client since it joined.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    /// The server's tick when it joined.
    pub joined: u64,
    /// Bytes and datagrams sent to it, and bytes taken from it.
    pub down: u64,
    pub snapshots: u64,
    pub up: u64,
}

/// Where every placed entity was after a tick, by network ID.
pub type Places = BTreeMap<u64, Vec3>;

/// The valley served on a socket, and who is let in where.
pub struct Host {
    pub server: Server,
    socket: Socket,
    /// Who sits where: a seat's number is its spawn point's ([`spawn`]).
    seats: [Option<SocketAddr>; MOST_PLAYERS],
    /// How long each tick took, its snapshots made: read off the machine's clock, and nothing it does goes by it.
    pub ticks: TickTimes,
    traffic: BTreeMap<SocketAddr, Traffic>,
    /// The last ticks' places, the newest last, and how many are kept: none unless asked ([`Host::keep_places`]).
    places: VecDeque<(u64, Places)>,
    kept: usize,
}

impl Host {
    /// Serves the valley on `address` (`0.0.0.0:<port>` for every network the machine is on), with nobody in it.
    pub fn new(address: impl ToSocketAddrs) -> io::Result<Host> {
        let (engine, content) = valley();
        let mut server = Server::new(engine, content);
        server.describe("the valley");
        Ok(Host {
            server,
            socket: Socket::bind(address)?,
            seats: [None; MOST_PLAYERS],
            ticks: TickTimes::default(),
            traffic: BTreeMap::new(),
            places: VecDeque::new(),
            kept: 0,
        })
    }

    /// The address it serves on.
    pub fn address(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    /// How many play: its clients.
    pub fn players(&self) -> usize {
        self.server.clients().count()
    }

    /// What it carried for each client now in, by address.
    pub fn traffic(&self) -> impl Iterator<Item = (SocketAddr, Traffic)> + '_ {
        self.traffic.iter().map(|(&address, &traffic)| (address, traffic))
    }

    /// Keeps where every placed entity was after each of the last `ticks` ticks ([`Host::places`]), from the next
    /// tick on: what a measurement compares a client's view with. None are kept unless asked.
    pub fn keep_places(&mut self, ticks: usize) {
        self.kept = ticks;
        self.places.truncate(ticks);
    }

    /// Where everything was after each of the last ticks kept, by tick, the oldest first.
    pub fn places(&self) -> impl Iterator<Item = (u64, &Places)> + '_ {
        self.places.iter().map(|(tick, places)| (*tick, places))
    }

    /// Takes what came: lets in whoever asks as a walker, or says why not, and hears who left. Returns a line for
    /// each who came or went; an error is the socket's, not a packet's.
    pub fn listen(&mut self) -> io::Result<Vec<String>> {
        let mut said = Vec::new();
        for (from, bytes) in self.socket.drain()? {
            if let Some(traffic) = self.traffic.get_mut(&from) {
                traffic.up += bytes.len() as u64;
            }
            match self.server.receive(from, &bytes) {
                Some(Heard::Joining) => said.push(self.join(from)),
                Some(Heard::Left) => {
                    self.free(from);
                    said.push(format!("{from} left"));
                }
                None => {}
            }
        }
        Ok(said)
    }

    /// Lets the client at `from` in at the first free seat, or turns it away and tells it why: the server is
    /// full. What to say of it. One asking again from an address that sat (a new session there, which the server
    /// let the old one go for) gives its seat up first.
    fn join(&mut self, from: SocketAddr) -> String {
        self.free(from);
        let Some(seat) = self.seats.iter().position(Option::is_none) else {
            let why = format!("the server is full, {MOST_PLAYERS} players");
            self.server.refuse(from, &why);
            return format!("{from} turned away: {why}");
        };
        // A name is whatever its client typed: shown escaped.
        let name = self.server.asked_as(from).unwrap_or_default().to_owned();
        let walker = self.server.engine.enter(spawn(seat), View::default(), Walker::STAND_IN);
        self.server.connect(from, walker);
        self.seats[seat] = Some(from);
        self.traffic.insert(from, Traffic { joined: self.server.engine.tick(), ..Traffic::default() });
        format!("{from} joined as {name:?}, seat {seat}")
    }

    /// Forgets the client that was at `address`: its seat is free, its tally gone.
    fn free(&mut self, address: SocketAddr) {
        for seat in self.seats.iter_mut().filter(|seat| **seat == Some(address)) {
            *seat = None;
        }
        self.traffic.remove(&address);
    }

    /// The walker of the client in `seat`, if one sits there.
    pub fn seated(&self, seat: usize) -> Option<Entity> {
        self.server.entity((*self.seats.get(seat)?)?)
    }

    /// Advances by a frame's real time: runs the ticks due by the engine's clock, sending each tick's snapshots,
    /// then lets go of those silent too long. Returns a line for each let go; an error is the socket's.
    pub fn advance(&mut self, frame: Duration) -> io::Result<Vec<String>> {
        for _ in 0..self.server.engine.due(frame) {
            let begun = Instant::now();
            let packets = self.server.step();
            self.ticks.record(begun.elapsed());
            for (to, bytes) in packets {
                if let Some(traffic) = self.traffic.get_mut(&to) {
                    traffic.down += bytes.len() as u64;
                    traffic.snapshots += 1;
                }
                self.socket.send(to, &bytes)?;
            }
            self.remember();
        }
        let silent = self.server.timed_out();
        for &address in &silent {
            self.free(address);
        }
        Ok(silent.iter().map(|address| format!("{address} timed out")).collect())
    }

    /// Keeps the last tick's places, if places are kept.
    fn remember(&mut self) {
        if self.kept == 0 {
            return;
        }
        let engine = &mut self.server.engine;
        let mut placed = engine.world.query::<(Entity, &Position)>();
        let places = placed.iter(&engine.world).map(|(entity, at)| (quiet_net::id(entity), at.0)).collect();
        if self.places.len() == self.kept {
            self.places.pop_front();
        }
        self.places.push_back((engine.tick(), places));
    }

    /// Ends serving: lets every client go, telling each `why`, [`ENDINGS`] times; a client that hears none gives
    /// the host up in time.
    pub fn end(&mut self, why: &str) -> io::Result<()> {
        for (to, bytes) in self.server.end(why) {
            self.free(to);
            for _ in 0..ENDINGS {
                self.socket.send(to, &bytes)?;
            }
        }
        Ok(())
    }
}
