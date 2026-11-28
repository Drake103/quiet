//! What a tick did that is told rather than kept as state: a noise, a strike, a burst. A server tells its clients of
//! them, each within its reach; a game's own listeners hear them the tick after; a window plays them. They are made
//! from the tick's `Stage::Pose` on, and kept until the next tick's, so they are part of the fingerprint.
//!
//! From k23, `crates/engine/src/event.rs`, commit 285263c. Changed: k23's `Event` was an enum of its shooter's
//! events (a shot, a bullet's stop, a footfall, a strike, a burst), each with its own fields; here an event is one
//! shape whose kind and value are its game's, so the engine names none. k23's `Shown`, the events kept for a window
//! across the ticks of a frame, is not carried: it was made of the bullets it showed.

use bevy_ecs::prelude::{Component, Entity, ResMut, Resource};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// How many times as far as an [`Event`]'s `reach` its entity hears it: a game's, by what it wears or does; as far as
/// its reach, without. A server tells a client what is told from within this times its reach. A game's own hearing
/// (its guards') goes by its own rules, never this.
#[derive(Component, Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Ears(pub f32);

impl Default for Ears {
    fn default() -> Self {
        Ears(1.0)
    }
}

/// The last tick's events, in the order they happened.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize)]
pub struct Events(pub Vec<Event>);

/// Something a tick did, told once.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Event {
    /// Which of its game's events it is: a game numbers its own.
    pub kind: u16,
    /// Whose it is, if anyone's: who made the noise, what struck.
    pub entity: Option<Entity>,
    /// Where it happened.
    pub at: Vec3,
    /// How far off it is told, in metres, at most; `f32::INFINITY` for everywhere.
    pub reach: f32,
    /// What its game says of it besides, in postcard, as its game reads it.
    pub value: Vec<u8>,
}

/// Forgets the last tick's events, before this tick's posing makes its own.
pub(crate) fn clear(mut events: ResMut<Events>) {
    events.0.clear();
}
