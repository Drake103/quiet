//! `quiet-engine`: the engine core, which the game runs on. A `bevy_ecs` world that only a fixed tick changes, 30
//! times a second whatever the frame rate ([`tick`]), in stages a game adds its systems to ([`Stage`]), whose only
//! input is each controlled entity's [`UserCommand`] ([`command`]) and the components a game gives it; a
//! [`Spectator`] that flies where its command says ([`spectator`]), and a [`Walker`] that walks on the level, as a
//! character controller ([`walker`]); a level as a mover collides with it ([`collision`]); what a tick did that is
//! told rather than kept ([`event`]); what a world is made of, which the replays' fingerprint covers and a server
//! sends to whom ([`registry`], [`replicate`]); and input replays ([`replay`]).
//!
//! It knows nothing of a game's rules, a window, a renderer, a clock or the network, and names no game thing
//! ([ADR 0004](../../../docs/adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md)). A game registers
//! its components and adds its resources and systems. A binary owns the platform: it turns its input into commands,
//! advances the [`Engine`] by each frame's time and draws.
//!
//! Ported from k23's `crates/engine` at commit 285263c
//! ([ADR 0014](../../../docs/adr/0014-the-engine-is-k23s-core-turned-to-bevys-axes-at-30-hz.md)); each module says
//! what of it changed.

// A library returns what it found; only the binaries print.
#![warn(clippy::print_stdout, clippy::print_stderr)]

mod collision;
mod command;
mod engine;
mod event;
mod fnv;
mod math;
mod registry;
mod replay;
mod replicate;
mod spectator;
mod tick;
mod walker;

pub use collision::{CollisionWorld, Hit, Level, UprightCapsule};
pub use command::{Buttons, MAX_PITCH, UserCommand, View};
pub use engine::{Engine, Stage, Successor, add_spectator};
pub use event::{Ears, Event, Events};
pub use fnv::Fnv;
pub use math::{eased, shortest_turn};
pub use registry::{Kept, Mapping, Replica, Replicated};
pub use replay::{Divergence, FINGERPRINT_EVERY, Input, Playback, Recording, Stamped};
pub use replicate::{ChangeTick, Predicted, Predictor, Revealer};
pub use spectator::{Position, PreviousPosition, SPRINT_FACTOR, Spectator};
pub use tick::{Clock, MAX_TICKS_PER_FRAME, TICK, TICK_RATE, Tick, ticks};
pub use walker::{Crowded, Gravity, Lowered, Motion, SKIN, Stance, Walker};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A level could not be made into a collision world.
    #[error("collision: {0}")]
    Collision(String),
    /// A replay could not be played.
    #[error("replay: {0}")]
    Replay(String),
    /// A server's snapshot, or a client's order, could not be made into a world.
    #[error("snapshot: {0}")]
    Snapshot(String),
}

pub type Result<T> = std::result::Result<T, Error>;
