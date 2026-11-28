//! A spectator: flies where its command looks, through everything.
//!
//! From k23, `crates/engine/src/spectator.rs`, commit 285263c. Changed: it rises and sinks by the command's jump and
//! crouch buttons, where k23's command had an axis for up; its forward and right are the view's, in Bevy's axes.

use bevy_ecs::prelude::{Component, Query};
use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::command::{Buttons, UserCommand};
use crate::tick::TICK;

/// How much faster a spectator flies while its command sprints.
pub const SPRINT_FACTOR: f32 = 5.0;

/// Where an entity is, in metres in world space: a spectator's eye, a body's feet.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Position(pub Vec3);

/// Where it was when the last tick began: drawing interpolates from here to its [`Position`].
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct PreviousPosition(pub Vec3);

/// Flies, rather than walks.
#[derive(Component, Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Spectator {
    /// Metres per second before sprinting. A spectator's own setting, not part of its command.
    pub speed: f32,
}

/// Remembers where everything was before the tick moves it.
pub(crate) fn remember(mut moved: Query<(&Position, &mut PreviousPosition)>) {
    for (position, mut previous) in &mut moved {
        previous.0 = position.0;
    }
}

/// Moves each spectator one tick along its command: forward where it looks, sideways level, up and down along the
/// world's Y.
pub(crate) fn fly(mut spectators: Query<(&mut Position, &Spectator, &UserCommand)>) {
    for (mut position, spectator, command) in &mut spectators {
        position.0 = flown(position.0, spectator, command);
    }
}

/// Where one tick of `command` takes a spectator at `position`: what [`fly`] does to each, and a client predicts of
/// its own (`Engine::predict`).
pub(crate) fn flown(position: Vec3, spectator: &Spectator, command: &UserCommand) -> Vec3 {
    let command = command.sanitized();
    let held = |button: Buttons| f32::from(u8::from(command.buttons.has(button)));
    let up = held(Buttons::JUMP) - held(Buttons::CROUCH);
    let direction =
        command.view.right() * command.movement.x + Vec3::Y * up + command.view.forward() * command.movement.y;
    let sprint = if command.buttons.has(Buttons::SPRINT) { SPRINT_FACTOR } else { 1.0 };
    position + direction.normalize_or_zero() * spectator.speed * sprint * TICK.as_secs_f32()
}
