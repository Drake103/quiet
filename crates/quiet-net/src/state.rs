//! The world as a client is sent it ([`State`]), and how a snapshot changes one state into another: made by the
//! server against a state the client said it holds ([`delta`]), and read back into the state the server keeps as
//! sent ([`apply`]), so that both ends always agree on it. A snapshot is written to a budget in order: removals, the
//! client's own entity, what was told, then the rest round-robin from a cursor, so that every entity has its turn
//! however busy the world is. The entities near the client go before the rest, but leave the rest a share
//! ([`FAR_SHARE`]).
//!
//! From k23, `crates/net/src/state.rs`, commit 285263c. Changed: [`KEPT`] is 15 states for 32, the same half
//! second at 30 ticks a second; a snapshot tells at most `MAX_TOLD` events; the near that do not fit their share
//! take their turn with the rest, where k23 wrote them after the rest, which among 250 walkers was never (ADR 0015).

use std::cmp::Ordering;
use std::sync::Arc;

use quiet_engine::{ChangeTick, Engine, Replica};

use crate::wire::{self, Change, MAX_TOLD, Record, Told, varint};

/// The share of the room a snapshot has left once its removals, its client's own entity and what
/// was told are written, one part in this many, that the entities near the client leave the
/// round-robin over the rest, whatever is near: in k23, with a hundred bots about, what was near took
/// every snapshot, and the far things never came. What the rest leaves of it, the near take after
/// them.
pub const FAR_SHARE: usize = 4;

/// How many states each end keeps, the newest last: half a second of ticks (k23's 32 at 64 Hz). An
/// acknowledgement older than that is of a state the server no longer has, and its next snapshot
/// changes nothing.
pub const KEPT: usize = 15;

/// The world as a client is sent it: each entity it is sent by its network ID (its entity on the
/// server, `Entity::to_bits`), and its components as the engine replicates them. In one list in
/// order of ID, so that copying a state is copying the list, and two states are compared walking
/// both: kept as a tree, k23's server made each client's snapshot from 3,000 entities looked up one
/// at a time, and copied the trees, 0.5 ms a client a tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct State(Vec<(u64, Arc<Replica>)>);

impl State {
    pub(crate) fn new() -> State {
        State(Vec::new())
    }

    /// Where `id` is, or where it would go.
    fn find(&self, id: u64) -> Result<usize, usize> {
        self.0.binary_search_by_key(&id, |&(i, _)| i)
    }

    pub(crate) fn get(&self, id: &u64) -> Option<&Arc<Replica>> {
        self.find(*id).ok().map(|at| &self.0[at].1)
    }

    pub(crate) fn contains_key(&self, id: &u64) -> bool {
        self.find(*id).is_ok()
    }

    /// Gives `id` `replica`, in its place.
    pub(crate) fn insert(&mut self, id: u64, replica: Arc<Replica>) {
        match self.find(id) {
            Ok(at) => self.0[at].1 = replica,
            Err(at) => self.0.insert(at, (id, replica)),
        }
    }

    pub(crate) fn remove(&mut self, id: &u64) {
        if let Ok(at) = self.find(*id) {
            self.0.remove(at);
        }
    }

    /// Each entity and its replica, in order of ID.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&u64, &Arc<Replica>)> {
        self.0.iter().map(|(id, replica)| (id, replica))
    }

    pub(crate) fn keys(&self) -> impl Iterator<Item = &u64> {
        self.0.iter().map(|(id, _)| id)
    }
}

impl FromIterator<(u64, Arc<Replica>)> for State {
    /// The entities in order of ID; of two with one ID, the last.
    fn from_iter<I: IntoIterator<Item = (u64, Arc<Replica>)>>(entities: I) -> State {
        let mut entities: Vec<(u64, Arc<Replica>)> = entities.into_iter().collect();
        if !entities.is_sorted_by(|a, b| a.0 < b.0) {
            entities.reverse();
            entities.sort_by_key(|&(id, _)| id);
            entities.dedup_by_key(|&mut (id, _)| id);
        }
        State(entities)
    }
}

impl<const N: usize> From<[(u64, Arc<Replica>); N]> for State {
    fn from(entities: [(u64, Arc<Replica>); N]) -> State {
        entities.into_iter().collect()
    }
}

/// Each entity in either of two states, in order of ID: as it is in the first and as in the second.
fn both<'a>(
    first: &'a [(u64, Arc<Replica>)],
    second: &'a [(u64, Arc<Replica>)],
) -> impl Iterator<Item = (u64, Option<&'a Arc<Replica>>, Option<&'a Arc<Replica>>)> {
    let (mut a, mut b) = (first.iter().peekable(), second.iter().peekable());
    std::iter::from_fn(move || {
        let order = match (a.peek(), b.peek()) {
            (None, None) => return None,
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (Some(x), Some(y)) => x.0.cmp(&y.0),
        };
        Some(match order {
            Ordering::Less => a.next().map(|(id, r)| (*id, Some(r), None))?,
            Ordering::Greater => b.next().map(|(id, r)| (*id, None, Some(r)))?,
            Ordering::Equal => {
                let (id, r) = a.next()?;
                (*id, Some(r), b.next().map(|(_, s)| s))
            }
        })
    })
}

/// A component changed, by its number.
type Component = (u8, Change);

/// The world `engine` sends now, each entity as its owner is sent it or as anyone else is, each
/// entity's replica shared with `last`'s where it did not change. With the change tick `last` was
/// made at, only what changed since is made afresh (`Engine::replicas_since`).
pub(crate) fn now(engine: &Engine, owner: bool, (last, since): (&State, Option<ChangeTick>)) -> State {
    let kept = |entity| last.get(&wire::id(entity)).map(|replica| &**replica);
    let replicas = match since {
        Some(since) => engine.replicas_since(owner, (since, &kept)),
        None => (engine.replicas(owner).into_iter()).map(|(entity, replica)| (entity, Some(replica))).collect(),
    };
    let mut fresh: Vec<(u64, Option<Replica>)> =
        (replicas.into_iter()).map(|(entity, replica)| (wire::id(entity), replica)).collect();
    fresh.sort_unstable_by_key(|&(id, _)| id);
    let mut last = last.0.iter().peekable();
    let entities = fresh.into_iter().filter_map(|(id, replica)| {
        while last.next_if(|&&(was, _)| was < id).is_some() {}
        let was = last.next_if(|&&(was, _)| was == id).map(|(_, was)| was);
        Some(match (was, replica) {
            (Some(was), None) => (id, Arc::clone(was)),
            (Some(was), Some(replica)) if **was == replica => (id, Arc::clone(was)),
            (_, replica) => (id, Arc::new(replica?)),
        })
    });
    State(entities.collect())
}

/// `base` changed by a snapshot's removals and then its records. What a client reads a snapshot
/// into, and what its server keeps as what it sent: the same function, so the same state.
pub(crate) fn apply(base: &State, removed: &[u64], changed: &[Record]) -> State {
    apply_like(base, (removed, changed), &State::new())
}

/// [`apply`], an entity changed to as it is in `like` sharing its replica there: a server keeps
/// what it sent sharing the world's replicas, so that an entity sent and unchanged since is found
/// unchanged without comparing it.
pub(crate) fn apply_like(base: &State, (removed, changed): (&[u64], &[Record]), like: &State) -> State {
    let mut removed = removed.to_vec();
    removed.sort_unstable();
    // In order of entity, each entity's records in the order they came.
    let mut records: Vec<&Record> = changed.iter().collect();
    records.sort_by_key(|r| r.entity);
    let mut records = records.into_iter().peekable();
    let mut entities = Vec::with_capacity(base.0.len() + changed.len());
    let mut base = base.0.iter().peekable();
    loop {
        let id = match (base.peek(), records.peek()) {
            (None, None) => break,
            (Some(&(id, _)), None) => *id,
            (None, Some(r)) => r.entity,
            (Some(&(id, _)), Some(r)) => (*id).min(r.entity),
        };
        let was = (base.next_if(|&&(b, _)| b == id))
            .map(|(_, replica)| replica)
            .filter(|_| removed.binary_search(&id).is_err());
        if records.peek().is_none_or(|r| r.entity != id) {
            entities.extend(was.map(|was| (id, Arc::clone(was))));
            continue;
        }
        let mut replica: Replica = was.map_or_else(Vec::new, |r| (**r).clone());
        while let Some(record) = records.next_if(|r| r.entity == id) {
            for (number, change) in &record.components {
                match (replica.binary_search_by_key(number, |&(n, _)| n), change) {
                    (Ok(at), Change::Given(value)) => replica[at].1.clone_from(value),
                    (Err(at), Change::Given(value)) => {
                        replica.insert(at, (*number, value.clone()));
                    }
                    (Ok(at), &Change::Spliced { front, back, ref between }) => {
                        splice(&mut replica[at].1, (front, back), between);
                    }
                    (Ok(at), Change::Taken) => {
                        replica.remove(at);
                    }
                    (Err(_), Change::Spliced { .. } | Change::Taken) => {}
                }
            }
        }
        let replica = match like.get(&id) {
            Some(shared) if **shared == replica => Arc::clone(shared),
            _ => Arc::new(replica),
        };
        entities.push((id, replica));
    }
    State(entities)
}

/// `value` with its first `front` and last `back` bytes kept and `between` put between them; as it
/// was if it is shorter than both, which a state sent against never is.
fn splice(value: &mut Vec<u8>, (front, back): (u32, u32), between: &[u8]) {
    let (Ok(front), Ok(back)) = (usize::try_from(front), usize::try_from(back)) else {
        return;
    };
    let Some(end) = value.len().checked_sub(back).filter(|&end| end >= front) else {
        return;
    };
    value.splice(front..end, between.iter().copied());
}

/// How `now` changed from `was`: the bytes between what the two share at the front and the back,
/// spliced in, when that is smaller than `now` whole.
fn spliced(was: &[u8], now: &[u8]) -> Change {
    let front = (was.iter().zip(now)).take_while(|(a, b)| a == b).count();
    let most = was.len().min(now.len()) - front;
    let back = (was.iter().rev().zip(now.iter().rev())).take(most).take_while(|(a, b)| a == b).count();
    let between = &now[front..now.len() - back];
    let (Ok(f), Ok(b)) = (u32::try_from(front), u32::try_from(back)) else {
        return Change::Given(now.to_vec());
    };
    let splice = varint(f.into()) + varint(b.into()) + varint(between.len() as u64) + between.len();
    if splice < varint(now.len() as u64) + now.len() {
        Change::Spliced { front: f, back: b, between: between.to_vec() }
    } else {
        Change::Given(now.to_vec())
    }
}

/// What a snapshot changes, as much as fitted.
#[derive(Debug, Default)]
pub(crate) struct Delta {
    pub removed: Vec<u64>,
    pub changed: Vec<Record>,
    /// How many of the events offered it told, from the first.
    pub told: usize,
    /// The last entity the round-robin wrote: the next snapshot made against this one starts after it.
    pub cursor: u64,
    /// Whether anything was left for a later snapshot for want of room.
    pub truncated: bool,
    /// Components bigger than any snapshot's room, which are never sent.
    pub oversized: usize,
}

/// The order a snapshot is written in after its removals.
pub(crate) struct Order<'a> {
    /// The client's own entity, which it cannot predict or show a view from without.
    pub own: Option<u64>,
    /// What ticks told, the oldest first.
    pub told: &'a [Told],
    /// The entities near the client's own, the nearest first: what it may reach or shoot at, which it
    /// must show as the server had them, not as a state a round trip old did.
    pub near: &'a [u64],
    /// Where the round-robin over the rest starts after.
    pub cursor: u64,
}

/// How `now` differs from `base`, in at most `budget` bytes of removals, records and events: the
/// removals first, which nothing later puts right if they are lost; then as `order` says, as much as
/// fits: the client's own entity, what ticks told, the entities near it, the nearest first, in all
/// but the rest's share of the room, then every other entity that changed, the near that did not
/// fit among them, from the one after the cursor round to it, so that every entity has its turn.
pub(crate) fn delta((base, now): (&State, &State), order: &Order, budget: usize) -> Delta {
    let own = order.own;
    let mut writer = Writer { room: budget, budget, delta: Delta { cursor: order.cursor, ..Delta::default() } };
    let gone = both(&base.0, &now.0).filter(|(_, _, replica)| replica.is_none());
    for (id, _, _) in gone {
        if !writer.remove(id) {
            return writer.delta;
        }
    }
    if let Some(own) = own
        && let Some(replica) = now.get(&own)
        && !writer.change(own, base.get(&own), replica)
    {
        return writer.delta;
    }
    for event in order.told {
        if !writer.tell(event) {
            return writer.delta;
        }
    }
    let mut near = order.near.to_vec();
    near.sort_unstable();
    // From the entity after the cursor to the last, then from the first to it: those that changed, its own aside.
    let split = |s: &State| s.0.partition_point(|&(id, _)| id <= order.cursor);
    let (base_split, now_split) = (split(base), split(now));
    let round = || {
        let after = both(&base.0[base_split..], &now.0[now_split..]);
        let round = after.chain(both(&base.0[..base_split], &now.0[..now_split]));
        (round.filter(|&(id, _, _)| Some(id) != own))
            .filter_map(|(id, was, replica)| Some((id, was, replica?)))
            .filter(|&(_, was, replica)| !unchanged(was, replica))
    };
    // The rest's share of the room left, and room for all of the first of them up to half of it: a
    // record bigger than the share would otherwise start every round and never fit. Never more: a
    // share of the whole budget took all a busy tick's told events left, and in k23 the body a client
    // shot at went unsent.
    let first = round().find(|(id, _, _)| near.binary_search(id).is_err());
    let first = first.map_or(0, |(id, was, replica)| record_size(id, (was, replica), budget));
    let share = (writer.room / FAR_SHARE).max(first.min(writer.room / 2));
    writer.room -= share;
    // The near, the nearest first, up to the first that did not all fit.
    let mut written = Vec::new();
    for &id in order.near.iter().filter(|&&id| Some(id) != own) {
        let (Some(replica), was) = (now.get(&id), base.get(&id)) else {
            continue;
        };
        if unchanged(was, replica) {
            continue;
        }
        let all = writer.change(id, was, replica);
        // Written, if only in part: not again among the rest. One with no room at all takes its turn there.
        if writer.delta.changed.last().is_some_and(|record| record.entity == id) {
            written.push(id);
        }
        if !all {
            break;
        }
    }
    writer.room += share;
    written.sort_unstable();
    // Everything else in its turn: the far, and the near there was no room for.
    for (id, was, replica) in round().filter(|(id, _, _)| written.binary_search(id).is_err()) {
        if !writer.change(id, was, replica) {
            break;
        }
        writer.delta.cursor = id;
    }
    writer.delta
}

/// The bytes a record of how `id` changed from `was` to `now` takes, all of it, but for components
/// bigger than `budget`, which are never sent.
fn record_size(id: u64, (was, now): (Option<&Arc<Replica>>, &Replica), budget: usize) -> usize {
    let changes = changes(was.map(|r| r.as_slice()), now);
    let components = changes.iter().map(component_size).filter(|&size| size <= budget);
    varint(id) + varint(changes.len() as u64) + components.sum::<usize>()
}

/// Whether an entity was sent as `was` and is so still.
fn unchanged(was: Option<&Arc<Replica>>, now: &Arc<Replica>) -> bool {
    was.is_some_and(|was| Arc::ptr_eq(was, now) || was == now)
}

/// A [`Delta`] being written, and the room left for it.
struct Writer {
    room: usize,
    budget: usize,
    delta: Delta,
}

impl Writer {
    /// Writes that `id` is gone, if there is room.
    fn remove(&mut self, id: u64) -> bool {
        let cost = varint(id);
        if cost > self.room {
            self.delta.truncated = true;
            return false;
        }
        self.room -= cost;
        self.delta.removed.push(id);
        true
    }

    /// Writes `event`, if there is room and the snapshot tells fewer than [`MAX_TOLD`].
    fn tell(&mut self, event: &Told) -> bool {
        let cost = wire::encode(event).len();
        if cost > self.room || self.delta.told == MAX_TOLD {
            self.delta.truncated = true;
            return false;
        }
        self.room -= cost;
        self.delta.told += 1;
        true
    }

    /// Writes how `id` changed from `was` to `now`, as much of it as there is room for: whether all
    /// of it was. A component too big for any snapshot is left out, and counted.
    fn change(&mut self, id: u64, was: Option<&Arc<Replica>>, now: &Replica) -> bool {
        let changes = changes(was.map(|r| r.as_slice()), now);
        // The record's entity and its count of components, as if all fitted (a varint for a count
        // under 128 is a byte).
        let mut cost = varint(id) + varint(changes.len() as u64);
        if cost > self.room {
            self.delta.truncated = true;
            return false;
        }
        let mut components = Vec::with_capacity(changes.len());
        let mut all = true;
        for change in changes {
            let size = component_size(&change);
            if size > self.budget {
                self.delta.oversized += 1;
            } else if cost + size <= self.room {
                cost += size;
                components.push(change);
            } else {
                all = false;
            }
        }
        if components.is_empty() && (!all || was.is_some()) {
            self.delta.truncated |= !all;
            return all;
        }
        self.room -= cost;
        self.delta.changed.push(Record { entity: id, components });
        self.delta.truncated |= !all;
        all
    }
}

/// What a component's change takes in a record: its number, how it changed, and its bytes with their
/// length, after what a splice keeps.
fn component_size((_, change): &Component) -> usize {
    2 + match change {
        Change::Given(value) => varint(value.len() as u64) + value.len(),
        Change::Spliced { front, back, between } => {
            let kept = varint((*front).into()) + varint((*back).into());
            kept + varint(between.len() as u64) + between.len()
        }
        Change::Taken => 0,
    }
}

/// How an entity's components went from `was` (nothing, for an entity new to the client) to `now`,
/// by number: one it had spliced ([`spliced`]), one new given whole.
fn changes(was: Option<&[(u8, Vec<u8>)]>, now: &[(u8, Vec<u8>)]) -> Vec<Component> {
    fn find(of: &[(u8, Vec<u8>)], number: u8) -> Option<&Vec<u8>> {
        of.iter().find(|&&(n, _)| n == number).map(|(_, v)| v)
    }
    let was = was.unwrap_or_default();
    let mut changes: Vec<Component> = (now.iter())
        .filter_map(|(n, v)| match find(was, *n) {
            Some(old) if old == v => None,
            Some(old) => Some((*n, spliced(old, v))),
            None => Some((*n, Change::Given(v.clone()))),
        })
        .collect();
    changes.extend((was.iter()).filter(|&&(n, _)| find(now, n).is_none()).map(|&(n, _)| (n, Change::Taken)));
    changes.sort_by_key(|&(n, _)| n);
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{Event, MAX_PACKET_BYTES, Snapshot, ToClient, encode};

    /// A state of `n` entities, numbered from 1, each with a component 0 of `size` bytes saying
    /// `value`, and entity 1 a component 3 besides.
    fn state(n: u64, size: usize, value: u8) -> State {
        (1..=n)
            .map(|id| {
                let mut replica = vec![(0, vec![value; size])];
                if id == 1 {
                    replica.push((3, vec![7]));
                }
                (id, Arc::new(replica))
            })
            .collect()
    }

    /// The order with the client's own entity `own`, nothing told and nobody near.
    fn order(own: Option<u64>, cursor: u64) -> Order<'static> {
        Order { own, told: &[], near: &[], cursor }
    }

    fn snapshot(delta: &Delta) -> Vec<u8> {
        encode(&ToClient::Snapshot(Snapshot {
            tick: 1,
            baseline: Some(0),
            you: Some(1),
            heard: Some((3, -2)),
            told: Vec::new(),
            removed: delta.removed.clone(),
            changed: delta.changed.clone(),
        }))
    }

    #[test]
    fn a_change_read_back_is_the_state_it_was_made_from() {
        let base = state(5, 4, 1);
        let mut now = state(6, 4, 1);
        now.remove(&2);
        now.insert(3, Arc::new(vec![(0, vec![9; 4]), (5, vec![1])]));
        now.insert(1, Arc::new(vec![(0, vec![1; 4])]));
        let delta = delta((&base, &now), &order(Some(1), 0), 1000);
        assert!(!delta.truncated);
        assert_eq!(delta.removed, [2]);
        let ids: Vec<u64> = delta.changed.iter().map(|r| r.entity).collect();
        assert_eq!(ids, [1, 3, 6], "own, then the rest, unchanged ones not at all");
        assert_eq!(delta.changed[0].components, [(3, Change::Taken)]);
        assert_eq!(apply(&base, &delta.removed, &delta.changed), now);
    }

    #[test]
    fn a_snapshot_fits_its_packet_and_the_rest_comes_round_robin() {
        // 200 entities of 20 bytes each against nothing: about 4.6 KB, four or five packets' worth.
        let now = state(200, 20, 1);
        let header = snapshot(&Delta::default()).len() + 2;
        let budget = MAX_PACKET_BYTES - header;
        let mut sent = State::new();
        let mut cursor = 0;
        let mut snapshots = 0;
        while sent != now {
            let delta = delta((&sent, &now), &order(Some(150), cursor), budget);
            assert!(snapshot(&delta).len() <= MAX_PACKET_BYTES, "{}", snapshot(&delta).len());
            if snapshots == 0 {
                assert_eq!(delta.changed[0].entity, 150, "its own entity first");
            }
            sent = apply(&sent, &delta.removed, &delta.changed);
            cursor = delta.cursor;
            snapshots += 1;
            assert!(snapshots < 10, "it converges");
        }
        assert_eq!(snapshots, 5);
        assert!(sent.contains_key(&150));
        // Removals come first even when nothing else fits.
        let gone = State::new();
        let delta = delta((&sent, &gone), &order(None, cursor), 30);
        assert!(delta.truncated && delta.changed.is_empty());
        assert_eq!(delta.removed.len(), 30, "a byte each");
    }

    #[test]
    fn the_near_leave_the_rest_a_share_however_busy_they_are() {
        // 100 near entities of 20 bytes changing every snapshot, two packets' worth, and 100 far.
        // One far one bigger than the share, which must not hold up the rest.
        let near: Vec<u64> = (1..=100).collect();
        let header = snapshot(&Delta::default()).len() + 2;
        let budget = MAX_PACKET_BYTES - header;
        let mut sent = State::new();
        let mut cursor = 0;
        for k in 0..20 {
            let mut now = state(200, 20, 1);
            now.insert(120, Arc::new(vec![(0, vec![1; budget / 3])]));
            for &id in &near {
                now.insert(id, Arc::new(vec![(0, vec![k; 20])]));
            }
            let order = Order { own: None, told: &[], near: &near, cursor };
            let delta = delta((&sent, &now), &order, budget);
            assert!(delta.truncated);
            let near_ones = delta.changed.iter().filter(|r| r.entity <= 100).count();
            assert!(near_ones * 2 > delta.changed.len(), "the near the most");
            sent = apply(&sent, &delta.removed, &delta.changed);
            cursor = delta.cursor;
        }
        assert!((101..=200).all(|id| sent.contains_key(&id)), "the far all came");
    }

    /// More near entities changing every snapshot than a packet holds: the nearest go every time, and the rest of
    /// the near take their turn with the far, so that none is never sent. In k23 the near that did not fit waited
    /// for room the rest left, and with this many there was none.
    #[test]
    fn the_near_that_do_not_fit_take_their_turn_with_the_rest() {
        let near: Vec<u64> = (1..=150).collect();
        let budget = MAX_PACKET_BYTES - snapshot(&Delta::default()).len() - 2;
        let mut sent = State::new();
        let mut cursor = 0;
        let mut nearest = 0;
        for k in 0..40 {
            let mut now = state(200, 20, 1);
            for &id in &near {
                now.insert(id, Arc::new(vec![(0, vec![k; 20])]));
            }
            let order = Order { own: None, told: &[], near: &near, cursor };
            let delta = delta((&sent, &now), &order, budget);
            nearest += usize::from(delta.changed.iter().any(|r| r.entity == 1));
            let ids: Vec<u64> = delta.changed.iter().map(|r| r.entity).collect();
            assert!(ids.iter().all(|id| ids.iter().filter(|other| *other == id).count() == 1), "each once");
            sent = apply(&sent, &delta.removed, &delta.changed);
            cursor = delta.cursor;
        }
        assert_eq!(nearest, 40, "the nearest every time");
        let missing: Vec<u64> = (1..=200).filter(|id| !sent.contains_key(id)).collect();
        assert_eq!(missing, Vec::<u64>::new(), "none never sent");
    }

    #[test]
    fn the_nearest_goes_however_little_room_is_left() {
        // Its own entity leaves room for little more than one record; the far ones' first is
        // bigger than the near one's.
        let mut now = state(10, 20, 1);
        now.insert(1, Arc::new(vec![(0, vec![1; 1000])]));
        now.insert(3, Arc::new(vec![(0, vec![1; 60])]));
        let order = Order { own: Some(1), told: &[], near: &[2], cursor: 0 };
        let delta = delta((&State::new(), &now), &order, 1100);
        let written: Vec<u64> = delta.changed.iter().map(|r| r.entity).collect();
        assert!(written.contains(&2), "{written:?}");
    }

    #[test]
    fn a_component_too_big_for_any_snapshot_is_left_out_and_the_rest_goes() {
        let now: State = [(1, Arc::new(vec![(0, vec![1; 2000]), (1, vec![2; 8])]))].into();
        let delta = delta((&State::new(), &now), &order(Some(1), 0), 1100);
        assert_eq!(delta.oversized, 1);
        assert_eq!(delta.changed[0].components, [(1, Change::Given(vec![2; 8]))]);
    }

    #[test]
    fn a_component_changed_in_its_middle_goes_as_a_splice_and_reads_back_whole() {
        // Its own entity carries 1,000 bytes of which two change in its middle, and one
        // longer by a byte there too: each spliced in a few bytes, the near entity sent beside it.
        let mut held = vec![5; 1000];
        let base: State = [(1, Arc::new(vec![(0, held.clone())])), (2, Arc::new(vec![(0, vec![1; 60])]))].into();
        held[500] = 6;
        held[501] = 7;
        let mut longer = held.clone();
        longer.insert(502, 9);
        let order = Order { own: Some(1), told: &[], near: &[2], cursor: 0 };
        for value in [held, longer] {
            let mut now = base.clone();
            now.insert(1, Arc::new(vec![(0, value.clone())]));
            now.insert(2, Arc::new(vec![(0, vec![2; 60])]));
            let delta = delta((&base, &now), &order, 200);
            assert!(!delta.truncated);
            let own = delta.changed.iter().find(|r| r.entity == 1).expect("its own entity");
            let (number, change) = &own.components[0];
            assert!(matches!(change, Change::Spliced { .. }), "{change:?}");
            assert!(component_size(&(*number, change.clone())) < 12, "{change:?}");
            assert_eq!(delta.changed.len(), 2, "the near one too");
            assert_eq!(apply(&base, &delta.removed, &delta.changed), now);
        }
    }

    /// More events than a snapshot may tell are told as many as it may, the oldest first, and the rest left for
    /// the next; so are those there is no room for.
    #[test]
    fn a_snapshot_tells_as_many_events_as_it_may_and_has_room_for() {
        let event = Event { kind: 1, entity: None, at: glam::Vec3::ZERO, reach: 1.0, value: vec![0; 8] };
        let told: Vec<Told> = (0..40).map(|number| Told { number, tick: 3, event: event.clone() }).collect();
        let order = Order { own: None, told: &told, near: &[], cursor: 0 };
        let all = delta((&State::new(), &State::new()), &order, 10_000);
        assert_eq!((all.told, all.truncated), (MAX_TOLD, true));
        let each = encode(&told[0]).len();
        let some = delta((&State::new(), &State::new()), &order, each * 3 + 1);
        assert_eq!((some.told, some.truncated), (3, true));
    }

    #[test]
    fn a_change_of_most_of_a_component_goes_whole() {
        let base: State = [(1, Arc::new(vec![(0, vec![1, 2, 3])]))].into();
        let now: State = [(1, Arc::new(vec![(0, vec![4, 5, 6, 7])]))].into();
        let whole = delta((&base, &now), &order(Some(1), 0), 100);
        assert_eq!(whole.changed[0].components, [(0, Change::Given(vec![4, 5, 6, 7]))]);
        assert_eq!(apply(&base, &whole.removed, &whole.changed), now);
        let base: State = [(1, Arc::new(vec![(0, vec![1; 40])]))].into();
        let now: State = [(1, Arc::new(vec![(0, vec![1; 30])]))].into();
        let cut = delta((&base, &now), &order(Some(1), 0), 100);
        assert!(matches!(cut.changed[0].components[0].1, Change::Spliced { .. }));
        assert_eq!(apply(&base, &cut.removed, &cut.changed), now, "cut short");
    }
}
