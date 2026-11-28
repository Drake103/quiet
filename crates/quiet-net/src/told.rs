//! What a client was told that ticks did (the engine's events), kept until its view reaches the tick each happened
//! in, and then handed to its driver once each, however many snapshots told it: a server tells an event in every
//! snapshot until one that told it is acknowledged.
//!
//! After k23's `crates/net/src/shots.rs` (`hear`, `take`), commit 285263c: the keeping and the taking once are its;
//! the bullets a client flew for show, its own shots matched with its server's, and its own feet heard as it
//! predicted them are not here (roadmap P2.1, P2.4).

use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::prelude::Entity;
use quiet_engine::{Event, TICK_RATE};

use crate::wire::Told;

/// How many of what it was told it remembers having taken, so as not to take one twice.
const TAKEN_KEPT: u64 = 4096;
/// How many ticks past its own an event waits for its client to have the entity it is of, before it is taken of
/// nobody: a second (k23's 64 at 64 Hz).
const NAMING_WAIT: u64 = TICK_RATE as u64;
/// The most events kept waiting for the view to reach them, and the most kept for a driver that does not take them:
/// the oldest go first, so that nothing a server sends can fill a client.
const WAITING_KEPT: usize = 4096;
const HEARD_KEPT: usize = 1024;

/// What a client was told and has not handed on, and what it has.
#[derive(Default)]
pub(crate) struct Inbox {
    /// What the server told and it has not taken yet, by number, and the numbers it took lately.
    told: BTreeMap<u64, Told>,
    taken: BTreeSet<u64>,
    /// What it took, for its driver: the tick each happened in, and the event as its world has it.
    heard: Vec<(u64, Event)>,
}

impl Inbox {
    /// Keeps what a snapshot told that it has not taken.
    pub fn hear(&mut self, told: &[Told]) {
        for told in told.iter().filter(|t| !self.taken.contains(&t.number)) {
            self.told.insert(told.number, told.clone());
        }
        while self.told.len() > WAITING_KEPT {
            self.told.pop_first();
        }
    }

    /// Takes what was told of ticks up to `view`, in the order told, its entity what `entity` makes of its network
    /// ID. An event waits for the entity it is of to be in the client's world, [`NAMING_WAIT`] ticks at most: taken
    /// before, it would be of nobody.
    pub fn take(&mut self, view: u64, entity: impl Fn(u64) -> Option<Entity>) {
        let named = |t: &Told| t.event.entity.is_none_or(|id| entity(id).is_some());
        let due: Vec<u64> = (self.told.values())
            .filter(|t| t.tick <= view && (named(t) || view >= t.tick + NAMING_WAIT))
            .map(|t| t.number)
            .collect();
        for number in due {
            if let Some(told) = self.told.remove(&number) {
                self.taken.insert(number);
                self.heard.push((told.tick, told.event.heard(&entity)));
            }
        }
        let newest = self.taken.last().copied().unwrap_or(0);
        self.taken = self.taken.split_off(&newest.saturating_sub(TAKEN_KEPT));
        let extra = self.heard.len().saturating_sub(HEARD_KEPT);
        self.heard.drain(..extra);
    }

    /// What it took since this was last asked, the oldest first.
    pub fn heard(&mut self) -> Vec<(u64, Event)> {
        std::mem::take(&mut self.heard)
    }
}
