//! The authority ([ADR 0003](../../../docs/adr/0003-the-server-owns-the-world-on-k23s-netcode.md)): the engine's
//! world, the clients connected to it, and for each the commands it sent for ticks to come and the states it was
//! sent. Each tick runs every client's command for that tick, the one it sent for it, or, when that never came, the
//! last it ran again, as the engine holds a command until replaced; then each client is sent a snapshot of the world
//! as it may see it, and what the ticks told (the engine's events) until it acknowledges a snapshot that told it.
//!
//! Who joins is its host's to say: someone of the same protocol and build asking ([`Heard::Joining`], by the name it
//! gave, [`Server::asked_as`]) is given an entity by the host ([`Server::connect`]) or turned away
//! ([`Server::refuse`]); anyone else is told why not, a hello of another protocol however it is shaped. A client is
//! one session at one address: a packet from there without its session is dropped, and a client silent for
//! [`TIMEOUT`] is let go. A client's entity leaves the world with it. Its host can hand it another entity in the
//! same session ([`Server::hand`]), and lets every client go, saying why, when it ends ([`Server::end`]).
//!
//! From k23, `crates/net/src/server.rs`, commit 285263c. Changed: the constants counted in ticks keep their seconds
//! at 30 ticks a second ([`AHEAD`], [`TOLD_FOR`]); every event has a place and a reach, so every one is told by
//! them, where k23 told every shot; an event whose value is too long is never told; a dead body is the game's, so a
//! client's entity always leaves with it (k23's `left_behind` is gone); the history a killcam replays is not kept;
//! a command's tick cannot overflow.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bevy_ecs::prelude::Entity;
use glam::Vec3;
use quiet_engine::{ChangeTick, Ears, Engine, Position, Replica, TICK_RATE, UserCommand};

use crate::state::{self, KEPT, Order, State};
use crate::wire::{
    self, Commands, Hello, MAX_EVENT_BYTES, MAX_PACKET_BYTES, MAX_REASON_BYTES, PROTOCOL_VERSION, Snapshot, ToClient,
    ToServer, Told,
};

/// How many ticks ahead a client's commands are kept for: a second's (k23's 64 at 64 Hz). Commands for later ticks
/// are dropped, so a client cannot fill the server with them.
pub const AHEAD: u64 = TICK_RATE as u64;
/// How many ticks what a tick told is told for, at most: a second's (k23's 64 at 64 Hz). A client that has not
/// acknowledged it by then, stalled, goes without.
pub const TOLD_FOR: u64 = TICK_RATE as u64;
/// How far a client's own entity may go, in metres, while what a tick told is told: past a second's sprint (6 m).
/// An event is told to a client within its reach of it and this.
pub const MOVED: f32 = 10.0;
/// How near a client's own entity, in metres, others are written into its snapshots before the rest, the nearest
/// first: k23's, a **[stand-in]** until the valley is measured (roadmap P4.7).
pub const NEAR: f32 = 100.0;
/// How many ticks either end goes without hearing from the other before it gives the other up: five
/// seconds'.
pub const TIMEOUT: u64 = 5 * TICK_RATE as u64;
/// How many askers a server keeps the sessions of until its host answers them, and how many
/// refusals it sends a tick, at most: so that packets from many addresses cannot fill it.
const PENDING: usize = 64;

/// What a packet said that a server's host acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Someone of the server's protocol and build asks to join: the host gives it an entity
    /// ([`Server::connect`]) or turns it away ([`Server::refuse`]). Heard again with each of its
    /// hellos until it is answered.
    Joining,
    /// A client said goodbye: it is let go, and its entity has left the world.
    Left,
}

/// A server: its engine, and the clients it takes commands from and sends snapshots to.
pub struct Server {
    pub engine: Engine,
    /// What a client's hello must say it built and loaded ([`wire::build`]), and what its host says
    /// it plays, for a client of another to be told ([`Server::describe`]).
    build: u64,
    plays: Option<String>,
    clients: Vec<Remote>,
    /// The sessions of those asking to join that its host has not answered, and the names they
    /// gave, by address.
    asking: HashMap<SocketAddr, (u64, String)>,
    /// Refusals to send with the next tick's snapshots.
    refusals: Vec<(SocketAddr, Vec<u8>)>,
    /// The world as anyone but an entity's owner is sent it, after the last tick, and where each of
    /// its entities that has a place is.
    public: State,
    /// The engine's change tick when `public` was made: what changed after it is made afresh.
    public_at: Option<ChangeTick>,
    placed: Vec<(u64, Vec3)>,
    /// What the last [`TOLD_FOR`] ticks told, numbered from `next_told` back, the oldest first.
    told: VecDeque<Told>,
    next_told: u64,
    /// Snapshots cut short for want of room, and components and events too big for any, since it began.
    pub truncated: u64,
    pub oversized: u64,
    /// How long its ticks took since it began, and the snapshots made after them: read off the machine's clock for
    /// its host to report, and nothing it does goes by them.
    pub ticking: Duration,
    pub snapshotting: Duration,
}

/// A client as its server knows it.
struct Remote {
    address: SocketAddr,
    /// The session it joined with; `None` for one its host connected unasked, until its first
    /// commands say.
    session: Option<u64>,
    /// The tick the server last heard from it in.
    heard_at: u64,
    /// The entity its commands control.
    entity: Entity,
    /// The commands it sent for ticks not yet run, by tick, and the orders sent with each.
    commands: BTreeMap<u64, (UserCommand, Replica)>,
    /// The newest snapshot it said it holds, by tick.
    acked: Option<u64>,
    /// The last [`KEPT`] snapshots it was sent, the newest last: each as the client reads it.
    sent: VecDeque<Sent>,
    /// The newest command it sent, by the tick it is for, and how many ticks early it came.
    heard: Option<(u64, i32)>,
    /// The first of what ticks told that it has not acknowledged, by number.
    told: u64,
}

/// A snapshot as sent: its tick, the state the client reads it into, where its round-robin stopped,
/// and the first number after what it told.
struct Sent {
    tick: u64,
    state: State,
    cursor: u64,
    told: u64,
}

impl Server {
    /// A server running `engine`'s world, for clients of the same build that loaded what `content`
    /// says: a hash its host makes of what both ends load besides the code ([`wire::build`]).
    pub fn new(engine: Engine, content: u64) -> Server {
        Server {
            build: wire::build(&engine, content),
            plays: None,
            engine,
            clients: Vec::new(),
            asking: HashMap::new(),
            refusals: Vec::new(),
            public: State::new(),
            public_at: None,
            placed: Vec::new(),
            told: VecDeque::new(),
            next_told: 0,
            truncated: 0,
            oversized: 0,
            ticking: Duration::ZERO,
            snapshotting: Duration::ZERO,
        }
    }

    /// Takes commands from `address` for `entity` (one the host added, by `Engine::enter` or
    /// `Engine::spawn_spectator` or a game's own), and sends it a snapshot
    /// after every tick from the next: from the session that asked to join from there, or, unasked,
    /// from the first that sends commands. A client already at `address` is replaced.
    pub fn connect(&mut self, address: SocketAddr, entity: Entity) {
        self.clients.retain(|c| c.address != address);
        self.clients.push(Remote {
            address,
            session: self.asking.remove(&address).map(|(session, _)| session),
            heard_at: self.engine.tick(),
            entity,
            commands: BTreeMap::new(),
            acked: None,
            sent: VecDeque::with_capacity(KEPT),
            heard: None,
            told: self.next_told,
        });
    }

    /// Turns away whoever asked to join from `address`, telling it `why`.
    pub fn refuse(&mut self, address: SocketAddr, why: &str) {
        self.asking.remove(&address);
        if self.refusals.len() < PENDING {
            let why = wire::clipped(why, MAX_REASON_BYTES).to_owned();
            let refusal = wire::encode(&ToClient::Refused(why));
            self.refusals.push((address, refusal));
        }
    }

    /// Stops serving the client at `address`. Its entity leaves the world.
    pub fn disconnect(&mut self, address: SocketAddr) {
        if let Some(at) = self.clients.iter().position(|c| c.address == address) {
            let gone = self.clients.remove(at);
            self.engine.leave(gone.entity);
        }
    }

    /// What whoever asks to join from `address` is called, as its hello typed it.
    pub fn asked_as(&self, address: SocketAddr) -> Option<&str> {
        self.asking.get(&address).map(|(_, name)| name.as_str())
    }

    /// Gives the client at `address` `entity` to control from the next tick, in place of the one it
    /// had, which stays in the world for the host to keep or take out. Its session and the
    /// snapshots it acknowledged stay, so the next is made against what it holds and names `entity`
    /// its own, and the commands it sends go to `entity`. Whether there is such a client.
    pub fn hand(&mut self, address: SocketAddr, entity: Entity) -> bool {
        let client = self.clients.iter_mut().find(|c| c.address == address);
        client.map(|c| c.entity = entity).is_some()
    }

    /// Ends serving: lets every client go, as [`Server::disconnect`] does, and returns the packets
    /// that tell each it is let go and `why`, to send at once, since no tick follows.
    pub fn end(&mut self, why: &str) -> Vec<(SocketAddr, Vec<u8>)> {
        let why = wire::clipped(why, MAX_REASON_BYTES).to_owned();
        let told = wire::encode(&ToClient::Refused(why));
        let clients: Vec<SocketAddr> = self.clients().collect();
        for &address in &clients {
            self.disconnect(address);
        }
        clients.into_iter().map(|to| (to, told.clone())).collect()
    }

    /// Lets go of every client not heard from for [`TIMEOUT`], its entity leaving the world, and
    /// returns their addresses.
    pub fn timed_out(&mut self) -> Vec<SocketAddr> {
        let tick = self.engine.tick();
        let silent: Vec<SocketAddr> =
            (self.clients.iter()).filter(|c| tick.saturating_sub(c.heard_at) >= TIMEOUT).map(|c| c.address).collect();
        for &address in &silent {
            self.disconnect(address);
        }
        silent
    }

    /// The clients' addresses, in the order they connected.
    pub fn clients(&self) -> impl Iterator<Item = SocketAddr> + '_ {
        self.clients.iter().map(|c| c.address)
    }

    /// The entity the client at `address` controls.
    pub fn entity(&self, address: SocketAddr) -> Option<Entity> {
        let client = self.clients.iter().find(|c| c.address == address)?;
        Some(client.entity)
    }

    /// Takes a packet from `from`, and says what its host is to act on: someone asking to join, or a
    /// client leaving. A client's commands are kept for their ticks. A packet that is not whole, or
    /// that is a client's from an address that is not its or without its session, is dropped; whoever
    /// asks in another protocol or build is told why not. Nothing a packet holds can make it panic.
    pub fn receive(&mut self, from: SocketAddr, bytes: &[u8]) -> Option<Heard> {
        let Some(packet) = wire::decode::<ToServer>(bytes) else {
            // A hello of another protocol may be shaped otherwise, but begins with its protocol.
            if let Some(protocol) = wire::asked_protocol(bytes).filter(|&p| p != PROTOCOL_VERSION) {
                self.refuse_protocol(from, protocol);
            }
            return None;
        };
        match packet {
            ToServer::Hello(hello) => self.hello(from, hello),
            ToServer::Commands(commands) => {
                self.commands(from, commands);
                None
            }
            ToServer::Bye { session } => {
                let client = self.clients.iter().find(|c| c.address == from)?;
                if client.session.is_some_and(|s| s != session) {
                    return None;
                }
                self.disconnect(from);
                Some(Heard::Left)
            }
        }
    }

    /// Someone asking to join from `from`: heard as joining if it speaks this protocol and build and
    /// is not a client yet. A client asking again from a new session started again there: the old
    /// one is let go.
    fn hello(&mut self, from: SocketAddr, hello: Hello) -> Option<Heard> {
        if let Some(client) = self.clients.iter().find(|c| c.address == from) {
            if client.session.is_none_or(|s| s == hello.session) {
                return None;
            }
            self.disconnect(from);
        }
        if hello.protocol != PROTOCOL_VERSION {
            self.refuse_protocol(from, hello.protocol);
            return None;
        }
        if hello.build != self.build {
            let mut why = "the server is another build, or loaded another level or game data".to_owned();
            if let Some(plays) = &self.plays {
                why.push_str(&format!(": it plays {plays}"));
            }
            self.refuse(from, &why);
            return None;
        }
        if self.asking.len() >= PENDING && !self.asking.contains_key(&from) {
            return None;
        }
        self.asking.insert(from, (hello.session, hello.name));
        Some(Heard::Joining)
    }

    /// Says what this server plays (a level and a mode), told to a client of another build or data so
    /// that it knows what to choose.
    pub fn describe(&mut self, plays: impl Into<String>) {
        self.plays = Some(plays.into());
    }

    /// Turns away whoever asked to join from `from` in `protocol`, another than this one.
    fn refuse_protocol(&mut self, from: SocketAddr, protocol: u32) {
        let why = format!("the server speaks protocol {PROTOCOL_VERSION}, the client {protocol}");
        self.refuse(from, &why);
    }

    /// A client's commands and acknowledgement, kept for the ticks they are for.
    fn commands(&mut self, from: SocketAddr, packet: Commands) {
        let tick = self.engine.tick();
        let Some(client) = self.clients.iter_mut().find(|c| c.address == from) else {
            return;
        };
        if *client.session.get_or_insert(packet.session) != packet.session {
            return;
        }
        client.heard_at = tick;
        let next = tick + 1;
        if let Some(ack) = packet.ack
            && ack < next
            && client.acked.is_none_or(|acked| ack > acked)
        {
            client.acked = Some(ack);
        }
        let mut newest = None;
        // A first tick is at most `MAX_TICK`, and the commands few: their ticks cannot overflow.
        for (tick, command) in (packet.first..).zip(&packet.commands) {
            if (next..=next + AHEAD).contains(&tick) {
                (client.commands.entry(tick)).or_insert_with(|| (command.command(tick), command.orders.clone()));
            }
            newest = Some(tick);
        }
        if let Some(newest) = newest
            && client.heard.is_none_or(|(heard, _)| newest > heard)
        {
            let early = i128::from(newest) - i128::from(next);
            let early = i32::try_from(early).unwrap_or(if early < 0 { i32::MIN } else { i32::MAX });
            client.heard = Some((newest, early));
        }
    }

    /// Runs a tick, each client's entity with its command for it, and returns the snapshot made for
    /// each client after it, by address, after any refusals. A client whose entity the tick passed
    /// on ([`Engine::successor`]) is handed the one it passed to, as [`Server::hand`] hands it.
    pub fn step(&mut self) -> Vec<(SocketAddr, Vec<u8>)> {
        let next = self.engine.tick() + 1;
        for client in &mut self.clients {
            client.commands.retain(|&tick, _| tick >= next);
            if let Some((command, orders)) = client.commands.remove(&next) {
                self.engine.command(client.entity, command);
                for (number, value) in &orders {
                    // A component that is no order, or does not read, is no order at all.
                    let _ = self.engine.take_order(client.entity, *number, value);
                }
            }
        }
        let ticked = Instant::now();
        self.engine.step();
        for client in &mut self.clients {
            client.entity = self.engine.successor(client.entity);
        }
        let snapshots = Instant::now();
        self.ticking += snapshots - ticked;
        // The public state is made only while a client takes it: with none it cost k23 0.5 to 1.1 ms a tick for
        // nobody. Made again after a tick it was not, it is made of the whole world, since what changed meanwhile
        // is forgotten.
        if !self.clients.is_empty() {
            let since = self.public_at.replace(self.engine.change_tick());
            self.public = state::now(&self.engine, false, (&self.public, since));
            self.placed = (self.public.keys())
                .filter_map(|&id| {
                    let at = self.engine.world.get::<Position>(wire::entity(id)?)?;
                    Some((id, at.0))
                })
                .collect();
        } else {
            self.public_at = None;
        }
        let tick = self.engine.tick();
        for event in self.engine.events() {
            // One too long for a packet's bound is never told.
            if event.value.len() > MAX_EVENT_BYTES {
                self.oversized += 1;
                continue;
            }
            self.told.push_back(Told { number: self.next_told, tick, event: wire::Event::new(event) });
            self.next_told += 1;
        }
        while (self.told.front()).is_some_and(|t| t.tick + TOLD_FOR <= tick) {
            self.told.pop_front();
        }
        let mut packets = std::mem::take(&mut self.refusals);
        for client in &mut self.clients {
            let here = (self.engine.world.get::<Position>(client.entity)).map(|p| p.0);
            let ears = self.engine.world.get::<Ears>(client.entity).copied();
            let told =
                (self.told.iter()).filter(|t| t.number >= client.told && hears(t, here, ears.unwrap_or_default()));
            let told: Vec<Told> = told.cloned().collect();
            let near = near(&self.engine, client.entity, &self.placed);
            let (bytes, truncated, oversized) =
                client.snapshot(&self.engine, &self.public, (&told, self.next_told), &near);
            self.truncated += u64::from(truncated);
            self.oversized += oversized as u64;
            packets.push((client.address, bytes));
        }
        self.snapshotting += snapshots.elapsed();
        packets
    }
}

/// Whether a client whose entity is `here`, hearing as far as its `ears` say, is told `told`: within its reach
/// times its ears of it, and [`MOVED`]; everything, if it has no place.
fn hears(told: &Told, here: Option<Vec3>, Ears(ears): Ears) -> bool {
    here.is_none_or(|here| told.event.at.distance(here) <= told.event.reach * ears + MOVED)
}

/// The entities of `placed` within [`NEAR`] of `entity`, the nearest first; none for an entity with no
/// place.
fn near(engine: &Engine, entity: Entity, placed: &[(u64, Vec3)]) -> Vec<u64> {
    let Some(&Position(here)) = engine.world.get::<Position>(entity) else {
        return Vec::new();
    };
    let mut near: Vec<(f32, u64)> =
        (placed.iter()).map(|&(id, at)| (at.distance_squared(here), id)).filter(|&(d, _)| d <= NEAR * NEAR).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    near.into_iter().map(|(_, id)| id).collect()
}

impl Remote {
    /// The snapshot for this client after the engine's last tick: the world as it may see it, its
    /// own entity, and those the game reveals to it (`Engine::revealed`), as their owners, against the newest state it said it holds that is still kept, or
    /// nothing, with as much of `told` as fits (what it is told of what the server's ticks told, up
    /// to the number `next`), the entities `near` it written first. Kept as sent. With whether it was
    /// cut short, and how many components were too big for it.
    fn snapshot(
        &mut self,
        engine: &Engine,
        public: &State,
        (told, next): (&[Told], u64),
        near: &[u64],
    ) -> (Vec<u8>, bool, usize) {
        let own = wire::id(self.entity);
        let mut now = public.clone();
        match engine.replica(self.entity, true) {
            Some(replica) => now.insert(own, Arc::new(replica)),
            None => now.remove(&own),
        };
        for revealed in engine.revealed(self.entity) {
            if let Some(replica) = engine.replica(revealed, true) {
                now.insert(wire::id(revealed), Arc::new(replica));
            }
        }
        let you = now.contains_key(&own).then_some(own);
        let empty = State::new();
        let base = (self.acked).and_then(|acked| self.sent.iter().find(|s| s.tick == acked));
        // What a snapshot it acknowledged told, it has.
        let has = base.map_or(self.told, |s| s.told).max(self.told);
        // The round-robin goes on from where the snapshot this changes stopped, not from where the newest sent did:
        // the snapshots of a round trip then each write the same far entities, a round trip's ticks times as often
        // as they need, but every state a client holds has them alike. Going on from the newest was tried here
        // (2026-11-17): a far walker then went back and forth between the states, and was shown no newer.
        let (base_state, baseline, cursor) = base.map_or((&empty, None, 0), |s| (&s.state, Some(s.tick), s.cursor));
        let told = &told[told.iter().take_while(|t| t.number < has).count()..];
        let mut snapshot = Snapshot {
            tick: engine.tick(),
            baseline,
            you,
            heard: self.heard,
            told: Vec::new(),
            removed: Vec::new(),
            changed: Vec::new(),
        };
        // The three lists' lengths grow from a byte to two past 127 entries, and the packet's kind
        // takes one.
        let budget = MAX_PACKET_BYTES - wire::encode(&snapshot).len() - 4;
        let order = Order { own: you, told, near, cursor };
        let delta = state::delta((base_state, &now), &order, budget);
        // What it is not told it need not be: the first number it has not had is that of the first
        // that did not fit.
        let sent = Sent {
            tick: snapshot.tick,
            state: state::apply_like(base_state, (&delta.removed, &delta.changed), &now),
            cursor: delta.cursor,
            told: told.get(delta.told).map_or(next, |t| t.number),
        };
        self.told = has;
        if self.sent.len() == KEPT {
            self.sent.pop_front();
        }
        self.sent.push_back(sent);
        snapshot.told = told[..delta.told].to_vec();
        (snapshot.removed, snapshot.changed) = (delta.removed, delta.changed);
        let bytes = wire::encode(&ToClient::Snapshot(snapshot));
        (bytes, delta.truncated, delta.oversized)
    }
}
