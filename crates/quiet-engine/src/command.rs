//! What a player asks of the simulation: where they look, which way they move, what they hold down
//! ([ADR 0003](../../../docs/adr/0003-the-server-owns-the-world-on-k23s-netcode.md)). A command is the simulation's
//! only input; what a game asks besides (to use what is looked at, to change what is carried) is a component of its
//! own a controller sets (`Engine::give`). Commands come from clients over the network, so the simulation reads them
//! through [`UserCommand::sanitized`], never as they arrive.
//!
//! From k23, `crates/engine/src/command.rs`, commit 285263c. Changed: the view is in Bevy's right-handed axes (k23's
//! were Unity's left-handed ones: z is mirrored, so yaw turns the other way); movement is two axes, and what was a
//! field each (sprint, the stance, up for a jump) is a bit of [`Buttons`]; the shooter's fields (fire, the trigger's
//! count, vault, prone) are gone.

use bevy_ecs::prelude::Component;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Just short of straight up or down, where yaw stops meaning anything.
pub const MAX_PITCH: f32 = 1.55;

/// Which way something looks, in Bevy's right-handed, Y-up world: `yaw` turns about +Y, positive to the left
/// (counterclockwise seen from above, as `Quat::from_rotation_y`), and `pitch` is above the horizon, both in radians.
/// With both 0 it looks along −Z with +X to its right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct View {
    pub yaw: f32,
    pub pitch: f32,
}

impl View {
    pub fn forward(self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(-sy * cp, sp, -cy * cp)
    }

    /// Horizontal, to the right.
    pub fn right(self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        Vec3::new(cy, 0.0, -sy)
    }
}

/// What a command holds down, a bit each. A game's own buttons take the bits from [`Buttons::GAME`] up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Buttons(pub u32);

impl Buttons {
    /// Move faster: a walker's sprint, a spectator's boost.
    pub const SPRINT: Buttons = Buttons(1);
    /// A walker jumps; a spectator rises.
    pub const JUMP: Buttons = Buttons(1 << 1);
    /// A walker crouches; a spectator sinks.
    pub const CROUCH: Buttons = Buttons(1 << 2);
    /// A walker goes at its walk, slower and quieter than its run.
    pub const WALK: Buttons = Buttons(1 << 3);
    /// The lowest bit the engine leaves to its games.
    pub const GAME: Buttons = Buttons(1 << 8);

    /// Whether every bit of `buttons` is held.
    pub fn has(self, buttons: Buttons) -> bool {
        self.0 & buttons.0 == buttons.0
    }

    /// These and `buttons` held.
    #[must_use]
    pub fn with(self, buttons: Buttons) -> Buttons {
        Buttons(self.0 | buttons.0)
    }
}

/// A controlled entity's command, applied by every tick until the next one replaces it. Written as its view and then
/// the rest, unless the rest is all its defaults, bit for bit: others are sent a body's view alone (`Replicated`),
/// every tick, and the defaults are most of what they are sent.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(from = "Written", into = "Written")]
pub struct UserCommand {
    pub view: View,
    /// How much to move along the view's right (x) and its level forward (y): −1 to 1 each.
    pub movement: Vec2,
    pub buttons: Buttons,
    /// The tick whose world its sender was looking at when it made this command: what a reach that decides an
    /// outcome is checked against (lag compensation, ADR 0003 §2). `None` for the present: a local player, a bot.
    pub seen: Option<u64>,
}

/// How a [`UserCommand`] is written: its view, and the rest unless that is its defaults.
#[derive(Clone, Copy, Deserialize, Serialize)]
struct Written {
    view: View,
    rest: Option<Rest>,
}

/// A [`UserCommand`] but for its view.
#[derive(Clone, Copy, Default, Deserialize, Serialize)]
struct Rest {
    movement: Vec2,
    buttons: Buttons,
    seen: Option<u64>,
}

impl From<UserCommand> for Written {
    fn from(command: UserCommand) -> Written {
        let rest = Rest { movement: command.movement, buttons: command.buttons, seen: command.seen };
        // Bit for bit, so that a movement of -0.0 is written, and read back as it was.
        let default = (rest.movement.to_array().iter()).all(|axis| axis.to_bits() == 0)
            && rest.buttons == Buttons::default()
            && rest.seen.is_none();
        Written { view: command.view, rest: (!default).then_some(rest) }
    }
}

impl From<Written> for UserCommand {
    fn from(written: Written) -> UserCommand {
        let rest = written.rest.unwrap_or_default();
        UserCommand { view: written.view, movement: rest.movement, buttons: rest.buttons, seen: rest.seen }
    }
}

impl UserCommand {
    /// The command with what a client could send wrong made harmless: a number that is not finite is 0, pitch is
    /// within ±[`MAX_PITCH`], and each movement axis within −1 to 1.
    pub fn sanitized(self) -> UserCommand {
        let finite = |x: f32| if x.is_finite() { x } else { 0.0 };
        UserCommand {
            view: View { yaw: finite(self.view.yaw), pitch: finite(self.view.pitch).clamp(-MAX_PITCH, MAX_PITCH) },
            movement: Vec2::from_array((self.movement.to_array()).map(|axis| finite(axis).clamp(-1.0, 1.0))),
            buttons: self.buttons,
            seen: self.seen,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use glam::Quat;

    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-6
    }

    #[test]
    fn a_view_looks_along_minus_z_and_turns_left() {
        let ahead = View::default();
        assert!(close(ahead.forward(), Vec3::NEG_Z));
        assert!(close(ahead.right(), Vec3::X), "right-handed: +X is right of −Z");
        let turned = View { yaw: FRAC_PI_2, pitch: 0.0 };
        assert!(close(turned.forward(), Vec3::NEG_X), "a positive yaw turns left");
        assert!(close(turned.right(), Vec3::NEG_Z));
        let up = View { yaw: 0.0, pitch: FRAC_PI_2 };
        assert!(close(up.forward(), Vec3::Y));
    }

    /// The view is the rotation Bevy's camera has: yaw about +Y, then pitch about the turned +X.
    #[test]
    fn a_view_is_bevys_rotation_about_y_then_x() {
        let view = View { yaw: 0.7, pitch: -0.4 };
        let turn = Quat::from_rotation_y(view.yaw) * Quat::from_rotation_x(view.pitch);
        assert!(close(view.forward(), turn * Vec3::NEG_Z));
        assert!(close(view.right(), turn * Vec3::X));
        assert!(close(view.right().cross(view.forward()), turn * Vec3::Y), "right × forward is up");
    }

    #[test]
    fn a_command_from_a_client_is_made_harmless() {
        let held = Buttons::SPRINT.with(Buttons::CROUCH);
        let sent = UserCommand {
            view: View { yaw: f32::NAN, pitch: 3.0 },
            movement: Vec2::new(f32::INFINITY, -7.0),
            buttons: held,
            seen: Some(12),
        };
        let safe = sent.sanitized();
        assert_eq!(safe.view, View { yaw: 0.0, pitch: MAX_PITCH });
        assert_eq!(safe.movement, Vec2::new(0.0, -1.0));
        assert!(safe.buttons.has(Buttons::SPRINT) && safe.buttons.has(Buttons::CROUCH));
        assert!(!safe.buttons.has(Buttons::JUMP) && !safe.buttons.has(held.with(Buttons::JUMP)));
        assert_eq!((safe.buttons, safe.seen), (held, Some(12)));
    }

    #[test]
    fn a_command_is_its_view_alone_when_the_rest_is_its_defaults_and_reads_back_bit_for_bit() {
        let looking = UserCommand { view: View { yaw: 1.5, pitch: -0.25 }, ..UserCommand::default() };
        let written = postcard::to_stdvec(&looking).unwrap();
        assert_eq!(written.len(), 9, "two floats and the rest's absence");
        let bits = |c: &UserCommand| (c.movement.to_array().map(f32::to_bits), c.buttons, c.seen);
        for command in [
            looking,
            UserCommand { movement: Vec2::new(-0.0, 0.0), ..looking },
            UserCommand { buttons: Buttons::JUMP, seen: Some(9), ..looking },
            UserCommand { buttons: Buttons::GAME, ..looking },
        ] {
            let read: UserCommand = postcard::from_bytes(&postcard::to_stdvec(&command).unwrap()).unwrap();
            assert_eq!((read, bits(&read)), (command, bits(&command)));
        }
    }
}
