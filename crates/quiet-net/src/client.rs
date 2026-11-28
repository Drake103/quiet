//! A client ([ADR 0003](../../../docs/adr/0003-the-server-owns-the-world-on-k23s-netcode.md) §2): a world made only
//! from its server's snapshots. Everything but its own entity is shown as the server had it a little before the
//! newest snapshot (the view tick), so that a lost or late snapshot shows nothing it must take back; that is the
//! world its commands say it saw (`UserCommand::seen`). Its own entity moves at once by its own commands, its orders
//! set on it as its server sets them (predicted), and is put back where each newest snapshot says the server had
//! it, its commands since run again (reconciled).
//!
//! Its commands are for the server's ticks: each is stamped with the tick it is to run in, and the client keeps just
//! ahead of its server, by how early the server says its commands come, running its clock a little faster or slower
//! until they come [`MARGIN`] ticks early ([`WARP`]), or ticks more or fewer at once when they are far out.
//!
//! What its server tells of the ticks (the engine's events) it hands its driver once each, as its view reaches the
//! tick each happened in ([`Client::take_told`]).
//!
//! It asks to join until its first snapshot comes, in a session of its own that every packet it sends carries; a
//! server that turns it away, or lets it go once in, says why ([`Client::refused`]), and one silent for `TIMEOUT` is
//! given up ([`Client::lost`]). Its own entity is the one the newest snapshot names, which its server can change
//! within the session.
//!
//! From k23, `crates/net/src/client.rs`, commit 285263c. Changed: the constants counted in ticks keep their seconds
//! at 30 ticks a second (`MAX_SHIFT`, `WARP_MOST`, `HELLO_EVERY`), but those counted in snapshots or packets stand
//! ([`INTERPOLATION`], [`MARGIN`], `VIEW_SLACK`); its session is picked without the clock; what it was told is
//! handed on as the engine's events (`told.rs`), where k23's flew bullets and heard feet (`shots.rs`), and what its
//! prediction tells is dropped; the history a killcam replays and a demo's frames are not taken; its orders are
//! bounded, so its packets always fit; its body's animation is not part of what a correction compares; and it keeps how
//! far the furthest correction put it ([`Client::furthest`]), for the soak.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;
use std::time::Duration;

use bevy_ecs::prelude::{Component, Entity};
use quiet_engine::{Engine, Event, Motion, Position, PreviousPosition, Replica, TICK, TICK_RATE, UserCommand};
use serde::Serialize;

use crate::server::TIMEOUT;
use crate::state::{self, KEPT, State};
use crate::told::Inbox;
use crate::wire::{
    self, Command, Commands, Hello, MAX_NAME_BYTES, PROTOCOL_VERSION, REPEATED, Snapshot, ToClient, ToServer,
};

/// How many ticks behind the newest snapshot others are shown: two snapshots' worth, so that one lost or late is not
/// missed. Counted in snapshots, so k23's 2 stands: 67 ms at 30 ticks a second, where k23's were 31 ms.
pub const INTERPOLATION: u64 = 2;
/// How many ticks before it is to run a command should come at least: one, so that when a packet is lost the next,
/// which repeats its commands, still comes in time. Counted in packets, so k23's 1 stands: 33 ms, where k23's was
/// 16 ms.
pub const MARGIN: i64 = 1;
/// The view tick holds its pace unless it strays more than this from where it should be: as far as it is behind
/// ([`INTERPOLATION`]), as in k23.
const VIEW_SLACK: u64 = 2;
/// The most ticks one report makes a client run more or fewer: a second's (k23's 64 at 64 Hz).
const MAX_SHIFT: i64 = TICK_RATE as i64;
/// How much faster or slower than its clock a client runs to make up a shift of a few ticks: a tenth, so that a tick
/// takes 333 ms to make up and its own walker goes a tenth faster or slower meanwhile, where running or holding the
/// tick at once moved it a tick's way in one frame.
const WARP: f32 = 0.1;
/// The most ticks a shift is made up by running faster or slower: 67 ms of them (k23's 4 at 64 Hz were 62 ms); more
/// (joining, after a stall) are run or held at once.
const WARP_MOST: i64 = 2;
/// How many ticks apart a client asks to join, until it is let in: 267 ms, about four times a second (k23's 16 at
/// 64 Hz were 250 ms).
const HELLO_EVERY: u64 = 8;

/// A client: its world, the server's states it holds, and its commands.
pub struct Client {
    pub engine: Engine,
    /// How it asks to join: its protocol, build and session.
    hello: Hello,
    /// Why its server turned it away, or let it go once in, if it did.
    refused: Option<String>,
    /// Ticks run since its newest snapshot came, or since it began.
    silent: u64,
    /// The states it read the server's snapshots into, by tick: the newest [`KEPT`].
    received: BTreeMap<u64, State>,
    /// Its own entity, by its network ID, as the newest snapshot says.
    you: Option<u64>,
    /// The server's entities as its world has them, by network ID.
    shown: BTreeMap<u64, Shown>,
    /// The tick its next command is for; `None` until its first snapshot.
    next: Option<u64>,
    /// Its commands since the one the server last ran for it, by tick: as sent, and as run.
    commands: BTreeMap<u64, (Command, UserCommand)>,
    /// The tick others are shown as the server had them in.
    view: Option<u64>,
    /// The newest state its own entity was put back to.
    reconciled: Option<u64>,
    /// Ticks to run more (above 0) or fewer than its clock says, at once and by running its clock
    /// faster or slower, the time it has run so towards the next, and the first command a report
    /// must be about to shift it again.
    shift: i64,
    warp: i64,
    warped: Duration,
    shifted_at: u64,
    /// What its server told of the ticks, until its view reaches them and its driver takes them.
    told: Inbox,
    /// What its controller orders besides its commands: a game's components, by number, in postcard,
    /// sent with every command until replaced.
    orders: Replica,
    /// Times its own entity was put back elsewhere than it predicted, or moving otherwise, the furthest any of them
    /// put it from where it predicted, in metres, and components it could not read.
    pub corrections: u64,
    pub furthest: f32,
    pub unread: u64,
}

/// An entity of the server's as a client's world has it, and what it was last given.
struct Shown {
    entity: Entity,
    replica: Arc<Replica>,
}

impl Client {
    /// A client whose world is `engine`: what it loads from the level as its server did (what bodies
    /// collide with), with nothing on it yet; `content` says what it loaded, as its server's host
    /// says what that did (`wire::build`).
    pub fn new(engine: Engine, content: u64) -> Client {
        let hello = Hello {
            protocol: PROTOCOL_VERSION,
            build: wire::build(&engine, content),
            // Not a secret, only a number another session at the same address will not pick: the standard library's
            // hasher is keyed afresh from the system's randomness, and no clock is read.
            session: RandomState::new().hash_one(0_u8),
            name: String::new(),
        };
        Client {
            engine,
            hello,
            refused: None,
            silent: 0,
            received: BTreeMap::new(),
            you: None,
            shown: BTreeMap::new(),
            next: None,
            commands: BTreeMap::new(),
            view: None,
            reconciled: None,
            shift: 0,
            warp: 0,
            warped: Duration::ZERO,
            shifted_at: 0,
            told: Inbox::default(),
            orders: Replica::new(),
            corrections: 0,
            furthest: 0.0,
            unread: 0,
        }
    }

    /// The client, its hello saying its player is called `name`, as typed, as much of it as a hello
    /// carries (`MAX_NAME_BYTES`).
    pub fn named(mut self, name: &str) -> Client {
        self.hello.name = wire::clipped(name, MAX_NAME_BYTES).to_owned();
        self
    }

    /// Its world, every entity it was given taken away: what it was made with, to make another
    /// client with.
    pub fn into_engine(mut self) -> Engine {
        let shown = self.shown.values().map(|s| s.entity);
        for entity in shown.collect::<Vec<_>>() {
            let _ = self.engine.world.try_despawn(entity);
        }
        self.engine.forget_removals();
        self.engine
    }

    /// Its own entity in its world, once a snapshot has named and given it.
    pub fn own(&self) -> Option<Entity> {
        self.you.and_then(|id| self.entity(id))
    }

    /// The server's entity `id` (its network ID) as its world has it.
    pub fn entity(&self, id: u64) -> Option<Entity> {
        self.shown.get(&id).map(|s| s.entity)
    }

    /// Every entity of the server's its world has: its network ID, and its entity here.
    pub fn entities(&self) -> impl Iterator<Item = (u64, Entity)> + '_ {
        self.shown.iter().map(|(&id, s)| (id, s.entity))
    }

    /// The server's tick others are shown as it had them in.
    pub fn view(&self) -> Option<u64> {
        self.view
    }

    /// The newest snapshot it holds, by tick.
    pub fn newest(&self) -> Option<u64> {
        self.received.keys().next_back().copied()
    }

    /// The tick its next command is for.
    pub fn next(&self) -> Option<u64> {
        self.next
    }

    /// Has its own entity given `order`, a component its game registers as one (`Engine::order`), from
    /// its next command on, until another of its kind replaces it. Whether it is: not a component not
    /// registered, nor one that would make its orders more or longer than a command carries
    /// (`MAX_ORDERS`, `MAX_ORDERS_BYTES`).
    pub fn order<C: Component + Serialize>(&mut self, order: &C) -> bool {
        let (Some(number), Ok(value)) = (self.engine.number::<C>(), postcard::to_stdvec(order)) else {
            return false;
        };
        let mut orders = self.orders.clone();
        match orders.binary_search_by_key(&number, |&(n, _)| n) {
            Ok(at) => orders[at].1 = value,
            Err(at) => orders.insert(at, (number, value)),
        }
        let bounded = wire::orders_bounded(&orders);
        if bounded {
            self.orders = orders;
        }
        bounded
    }

    /// What its server told of ticks up to its view tick since this was last asked, the oldest first:
    /// the tick each happened in, and the event, its entity as this world has it. Each once.
    pub fn take_told(&mut self) -> Vec<(u64, Event)> {
        self.told.heard()
    }

    /// Why its server turned it away, or let it go once in, if it did.
    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    /// Whether it has gone `TIMEOUT` without a snapshot, since its newest or since it began: its
    /// server is gone, or never answered.
    pub fn lost(&self) -> bool {
        self.silent >= TIMEOUT
    }

    /// The packet that says it leaves. A server that never hears it lets it go after `TIMEOUT`.
    pub fn bye(&self) -> Vec<u8> {
        wire::encode(&ToServer::Bye { session: self.hello.session })
    }

    /// Takes a packet from its server: a snapshot, read into the state it changes, or why it was not
    /// let in or was let go. One that is not a whole packet, or a snapshot older than every state
    /// kept or that changes a state not held, is dropped. Nothing a packet holds can make it panic.
    pub fn receive(&mut self, bytes: &[u8]) {
        match wire::decode::<ToClient>(bytes) {
            Some(ToClient::Snapshot(snapshot)) => self.take(snapshot),
            Some(ToClient::Refused(why)) => self.refused = Some(why),
            None => {}
        }
    }

    /// Takes `snapshot`, read into the state it changes; dropped if it is older than every state
    /// kept, or changes a state not held.
    fn take(&mut self, snapshot: Snapshot) {
        let newest = self.newest();
        let too_old = newest.is_some_and(|n| snapshot.tick + KEPT as u64 <= n);
        if too_old || self.received.contains_key(&snapshot.tick) {
            return;
        }
        let empty = State::new();
        let base = match snapshot.baseline {
            None => &empty,
            Some(baseline) => match self.received.get(&baseline) {
                Some(base) => base,
                None => return,
            },
        };
        let state = state::apply(base, &snapshot.removed, &snapshot.changed);
        self.received.insert(snapshot.tick, state);
        self.told.hear(&snapshot.told);
        if newest.is_none_or(|n| snapshot.tick > n) {
            self.silent = 0;
            self.you = snapshot.you;
            if let Some((tick, early)) = snapshot.heard {
                self.hear(tick, early);
            }
            self.received.retain(|&t, _| t + KEPT as u64 > snapshot.tick);
        }
    }

    /// Notes that the server had its command for `tick` `early` ticks before it was to run: when that
    /// is too late or too early, and is about a command made since it last shifted, it runs as many
    /// ticks more or fewer as put the next [`MARGIN`] early: at once if its commands come too late
    /// to run or the shift is more than [`WARP_MOST`], or else by running its clock faster or
    /// slower ([`Client::warp`]).
    fn hear(&mut self, tick: u64, early: i32) {
        let Some(next) = self.next else {
            return;
        };
        let early = i64::from(early);
        let shifting = self.shift != 0 || self.warp != 0;
        if shifting || tick < self.shifted_at || (MARGIN..=MARGIN + 1).contains(&early) {
            return;
        }
        let shift = (MARGIN - early).clamp(-MAX_SHIFT, MAX_SHIFT);
        if early < 0 || shift.abs() > WARP_MOST {
            self.shift = shift;
            self.shifted_at = next + shift.max(0).unsigned_abs();
        } else {
            self.warp = shift;
        }
    }

    /// `frame` as its clock is to run it: a [`WARP`] longer or shorter while a shift is made up a
    /// tick at a time; once it is, the next command is the first a report about may shift it again.
    fn warp(&mut self, frame: Duration) -> Duration {
        if self.warp == 0 {
            return frame;
        }
        let by = frame.mul_f32(WARP);
        let warped = match self.warp > 0 {
            true => frame + by,
            false => frame.saturating_sub(by),
        };
        self.warped += by;
        if self.warped >= TICK {
            self.warped -= TICK;
            self.warp -= self.warp.signum();
            if self.warp == 0 {
                self.warped = Duration::ZERO;
                self.shifted_at = self.next.unwrap_or_default();
            }
        }
        warped
    }

    /// Advances by a frame's real time, by its engine's clock: runs the ticks due, more or fewer as
    /// it shifts, each with `command`, and returns the packet each made for the server; before its
    /// first snapshot, asks to join every so often instead.
    pub fn advance(&mut self, frame: Duration, command: UserCommand) -> Vec<Vec<u8>> {
        let frame = self.warp(frame);
        let mut due = i64::from(self.engine.due(frame));
        if self.shift > 0 {
            due += self.shift;
            self.shift = 0;
        } else if self.shift < 0 {
            let held = due.min(-self.shift);
            due -= held;
            self.shift += held;
        }
        let mut packets = Vec::new();
        for _ in 0..due {
            self.silent += 1;
            let asking = self.newest().is_none() && self.refused.is_none();
            if asking && self.silent % HELLO_EVERY == 1 {
                packets.push(wire::encode(&ToServer::Hello(self.hello.clone())));
            }
            packets.extend(self.step(command));
        }
        packets
    }

    /// One tick, by no clock of its own: others shown at the view tick, what the server told of ticks
    /// up to the view taken, its own entity put back to the newest snapshot and moved on by
    /// `command`, and the packet for its server. Nothing before its first snapshot.
    fn step(&mut self, command: UserCommand) -> Option<Vec<u8>> {
        let newest = self.newest()?;
        let tick = *self.next.get_or_insert(newest + 1);
        self.next = Some(tick + 1);
        self.engine.forget_removals();
        self.look(newest);
        self.show();
        if let Some(view) = self.view {
            let shown = &self.shown;
            self.told.take(view, |id| shown.get(&id).map(|s| s.entity));
        }
        self.reconcile(newest, tick);
        let sent = Command::new(&UserCommand { seen: self.view, ..command }, self.orders.clone(), tick);
        let run = sent.command(tick);
        self.commands.insert(tick, (sent, run));
        self.predict(tick);
        // The server ran the newest snapshot's command, or the last before it, and none before.
        if let Some((&held, _)) = self.commands.range(..=newest).next_back() {
            self.commands.retain(|&t, _| t >= held);
        }
        let first = self.commands.range(tick.saturating_sub(REPEATED - 1)..).next()?;
        let first = *first.0;
        Some(wire::encode(&ToServer::Commands(Commands {
            session: self.hello.session,
            ack: Some(newest),
            first,
            commands: (self.commands.range(first..)).map(|(_, (c, _))| c.clone()).collect(),
        })))
    }

    /// Moves the view tick on by one, [`INTERPOLATION`] behind `newest`, unless it strayed.
    fn look(&mut self, newest: u64) {
        let target = newest.saturating_sub(INTERPOLATION);
        self.view = Some(match self.view {
            Some(view) if (view + 1).abs_diff(target) <= VIEW_SLACK => (view + 1).min(newest),
            _ => target,
        });
    }

    /// Shows every entity but its own as the world was at the view tick ([`at`]): those it has no
    /// longer gone, those new added, and each one's components changed as they changed. What was
    /// drawn from is where each was before.
    fn show(&mut self) {
        let Some(view) = self.view else {
            return;
        };
        let Some(state) = at(&self.received, &self.engine, view) else {
            return;
        };
        let world = &mut self.engine.world;
        for (_, shown) in self.shown.iter().filter(|&(&id, _)| Some(id) != self.you) {
            if let Some(&Position(at)) = world.get::<Position>(shown.entity) {
                world.entity_mut(shown.entity).insert(PreviousPosition(at));
            }
        }
        let gone: Vec<u64> =
            (self.shown.keys()).filter(|&&id| Some(id) != self.you && !state.contains_key(&id)).copied().collect();
        for id in gone {
            if let Some(shown) = self.shown.remove(&id) {
                self.engine.world.despawn(shown.entity);
            }
        }
        for (&id, replica) in state.iter().filter(|&(&id, _)| Some(id) != self.you) {
            self.unread += give(&mut self.engine, &mut self.shown, id, replica, false);
        }
    }

    /// Puts its own entity back as the server had it in the newest snapshot, if that is new, and runs
    /// its commands since again, up to the one before `tick`. Both ends run the same numbers through
    /// the same code, so where that differs from what it predicted, the server ran another command
    /// than it did (one that came too late), or something else moved it.
    fn reconcile(&mut self, newest: u64, tick: u64) {
        if self.reconciled == Some(newest) {
            return;
        }
        self.reconciled = Some(newest);
        let Some(you) = self.you else {
            return;
        };
        let Some(replica) = self.received.get(&newest).and_then(|s| s.get(&you)).cloned() else {
            if let Some(shown) = self.shown.remove(&you) {
                self.engine.world.despawn(shown.entity);
            }
            return;
        };
        let predicted = self.moving();
        self.unread += give(&mut self.engine, &mut self.shown, you, &replica, true);
        for t in newest + 1..tick {
            self.predict(t);
        }
        let put = self.moving();
        if let (Some((predicted, _)), Some((put, _))) = (predicted, put) {
            self.furthest = self.furthest.max(predicted.0.distance(put.0));
        }
        if predicted.is_some() && put != predicted {
            self.corrections += 1;
        }
    }

    /// Where its own entity is and how it moves, if it is.
    fn moving(&self) -> Option<(Position, Option<Motion>)> {
        let own = self.own()?;
        let world = &self.engine.world;
        Some((*world.get::<Position>(own)?, world.get::<Motion>(own).copied()))
    }

    /// Moves its own entity on by its command for `tick`, or the last before it, as its server runs
    /// one that never came, the orders sent with it set on it first, as its server sets them: what
    /// the tick does to it ([`Engine::predict`]). What the prediction tells is dropped: its server
    /// tells it, and the client hears it then.
    fn predict(&mut self, tick: u64) {
        let Some(own) = self.own() else {
            return;
        };
        let Some((_, (sent, command))) = self.commands.range(..=tick).next_back() else {
            return;
        };
        for (number, value) in &sent.orders {
            // As its server: a component that is no order, or does not read, is no order at all.
            let _ = self.engine.take_order(own, *number, value);
        }
        self.engine.world.entity_mut(own).insert(*command);
        self.engine.predict(own, tick);
    }
}

/// The world at tick `view` as the states `received` show it: that tick's state; or, when there is
/// none of it, the state before with each component that blends `Engine::blend`ed toward the state
/// after, by how far the tick lies between theirs, so that a lost snapshot does not show the world a
/// tick late; or, with none after, the state before; or the first.
fn at<'a>(received: &'a BTreeMap<u64, State>, engine: &Engine, view: u64) -> Option<Cow<'a, State>> {
    let before = received.range(..=view).next_back();
    let after = received.range(view + 1..).next();
    let (from, early, late) = match (before, after) {
        (Some((&from, early)), Some((&to, late))) if from < view => (from, early, (to, late)),
        (Some((_, state)), _) => return Some(Cow::Borrowed(state)),
        (None, _) => return received.values().next().map(Cow::Borrowed),
    };
    let (to, late) = late;
    let t = (view - from) as f32 / (to - from) as f32;
    let blended = early.iter().map(|(&id, replica)| {
        let Some(next) = late.get(&id).filter(|next| *next != replica) else {
            return (id, Arc::clone(replica));
        };
        let components = replica.iter().map(|(number, value)| {
            let toward = next.iter().find(|(n, _)| n == number).map(|(_, v)| v);
            let value = (toward.filter(|v| *v != value))
                .and_then(|toward| engine.blend(*number, (value, toward), t))
                .unwrap_or_else(|| value.clone());
            (*number, value)
        });
        (id, Arc::new(components.collect()))
    });
    Some(Cow::Owned(blended.collect()))
}

/// Gives the server's entity `id` in `engine`'s world, made if it has none there yet, the components
/// `replica` says, taking off those it lost: those that changed since it was last given, or every one
/// when `all`. The server's entities they name are those `shown` has. Returns how many it could not
/// read.
fn give(engine: &mut Engine, shown: &mut BTreeMap<u64, Shown>, id: u64, replica: &Arc<Replica>, all: bool) -> u64 {
    let given =
        (shown.entry(id)).or_insert_with(|| Shown { entity: engine.world.spawn_empty().id(), replica: Arc::default() });
    if !all && (Arc::ptr_eq(&given.replica, replica) || given.replica == *replica) {
        return 0;
    }
    let (entity, was) = (given.entity, Arc::clone(&given.replica));
    let map = |server: Entity| shown.get(&wire::id(server)).map(|s| s.entity);
    let mut unread = 0;
    for &(number, _) in (was.iter()).filter(|(n, _)| replica.iter().all(|(m, _)| m != n)) {
        unread += u64::from(engine.receive(entity, number, (None, &map)).is_err());
    }
    for (number, value) in replica.iter() {
        let before = was.iter().find(|(n, _)| n == number).map(|(_, v)| v);
        if all || before != Some(value) {
            let received = engine.receive(entity, *number, (Some(value), &map));
            unread += u64::from(received.is_err());
        }
    }
    if let Some(given) = shown.get_mut(&id) {
        given.replica = Arc::clone(replica);
    }
    unread
}
