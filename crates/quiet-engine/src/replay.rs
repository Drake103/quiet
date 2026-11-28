//! Input replays: what came into a world from outside its ticks, recorded tick by tick, and played back into a world
//! started the same way. A tick's only input is the commands on the world's entities, and the rest that changes a
//! world between ticks, spectators and walkers entering and leaving, and the components a game gives them, comes in
//! as the same few [`Input`]s, so a world started the same way and given the same inputs before the same ticks comes
//! out bit for bit the same, on the same build and machine. A recording keeps the world's fingerprint
//! (`Engine::fingerprint`) when it begins and once a second, and a playback compares its own with them. A game's
//! replay file says how its world was started besides.
//!
//! These replays are for tests, run as fast as ticks go.
//!
//! From k23, `crates/engine/src/replay.rs`, commit 285263c. Changed: a second between fingerprints is 30 ticks for
//! 64.

use std::collections::HashMap;

use bevy_ecs::prelude::Entity;
use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::command::{UserCommand, View};
use crate::tick::TICK_RATE;
use crate::walker::Walker;

/// The ticks between a recording's fingerprints: a second's, as k23's 64 were.
pub const FINGERPRINT_EVERY: u64 = TICK_RATE as u64;

/// Something that changes a world from outside its ticks, made between two ticks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Input {
    /// A spectator comes in at `position`, looking along `view`, flying at `speed` metres a second.
    Spectate { position: Vec3, view: View, speed: f32 },
    /// A walker comes in, in `walker`'s body with its feet at `feet`, looking along `view`.
    Enter { feet: Vec3, view: View, walker: Walker },
    /// A spectator flies at another speed.
    Speed { entity: Entity, speed: f32 },
    /// An entity's command, held until the next.
    Command { entity: Entity, command: UserCommand },
    /// An entity is given a registered component, its number and its value in postcard: what a game gives what
    /// comes in, and a controller's orders.
    Give { entity: Entity, number: u8, value: Vec<u8> },
    /// An entity leaves the world.
    Leave { entity: Entity },
}

/// An input as recorded: how many ticks had run when it came, and the entity it added, if any.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stamped {
    pub tick: u64,
    pub input: Input,
    pub added: Option<Entity>,
}

/// What came into a world from outside its ticks while it was recorded, and its fingerprints.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Recording {
    /// The ticks that had run when recording began, and when it was last added to.
    pub from: u64,
    pub to: u64,
    pub inputs: Vec<Stamped>,
    /// The world's fingerprint when recording began and after every [`FINGERPRINT_EVERY`] ticks from then, by the
    /// ticks that had run.
    pub fingerprints: Vec<(u64, u64)>,
}

impl Recording {
    /// A recording beginning after `tick` ticks, the world's fingerprint then `fingerprint`.
    pub(crate) fn new(tick: u64, fingerprint: u64) -> Recording {
        Recording { from: tick, to: tick, inputs: Vec::new(), fingerprints: vec![(tick, fingerprint)] }
    }

    /// Adds `input`, made after `tick` ticks. A command or a component given replaces one of its kind for the same
    /// entity made since the last tick, which no tick saw.
    pub(crate) fn push(&mut self, tick: u64, input: Input, added: Option<Entity>) {
        if let Some(last) = self.inputs.last_mut()
            && last.tick == tick
            && replaces(&input, &last.input)
        {
            last.input = input;
            return;
        }
        self.inputs.push(Stamped { tick, input, added });
    }

    /// Whether a fingerprint is kept after `tick` ticks.
    pub(crate) fn fingerprinted(&self, tick: u64) -> bool {
        (tick - self.from).is_multiple_of(FINGERPRINT_EVERY)
    }
}

/// Whether `input` replaces `last`, made since the same tick: a command for the same entity, or the same component
/// given to it.
fn replaces(input: &Input, last: &Input) -> bool {
    match (input, last) {
        (Input::Command { entity: a, .. }, Input::Command { entity: b, .. }) => a == b,
        (Input::Give { entity: a, number: m, .. }, Input::Give { entity: b, number: n, .. }) => a == b && m == n,
        _ => false,
    }
}

/// A tick after which a playback's world differed from the recorded one: the ticks that had run, and both
/// fingerprints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Divergence {
    pub tick: u64,
    pub recorded: u64,
    pub played: u64,
}

/// A recording being played into a world: its next input, the entities its inputs added as the world has them, and
/// how its fingerprints compared.
#[derive(Debug)]
pub struct Playback {
    recording: Recording,
    next: usize,
    /// The recorded entities and the played ones, looked up only.
    entities: HashMap<Entity, Entity>,
    /// The entity the last input that added one added, while it stays: what a player recorded controlled.
    pub joined: Option<Entity>,
    /// The fingerprints compared so far, and the first that differed.
    pub checked: usize,
    pub diverged: Option<Divergence>,
}

impl Playback {
    pub(crate) fn new(recording: Recording) -> Playback {
        Playback { recording, next: 0, entities: HashMap::new(), joined: None, checked: 0, diverged: None }
    }

    pub fn recording(&self) -> &Recording {
        &self.recording
    }

    /// Whether every recorded tick has run, after `tick` ticks. Inputs recorded after the last tick no tick saw.
    pub fn ended(&self, tick: u64) -> bool {
        tick >= self.recording.to
    }

    /// The inputs recorded after `tick` ticks not yet made, their entities as the world has them, and the entity
    /// each recorded as added.
    pub(crate) fn due(&mut self, tick: u64) -> Vec<(Input, Option<Entity>)> {
        let mut due = Vec::new();
        while let Some(stamped) = self.recording.inputs.get(self.next)
            && stamped.tick <= tick
        {
            due.push((self.played(&stamped.input), stamped.added));
            self.next += 1;
        }
        due
    }

    /// `input` with its entity as the world has it.
    fn played(&self, input: &Input) -> Input {
        let entity = |e: &Entity| self.entities.get(e).copied().unwrap_or(*e);
        match input {
            Input::Speed { entity: e, speed } => Input::Speed { entity: entity(e), speed: *speed },
            Input::Command { entity: e, command } => Input::Command { entity: entity(e), command: *command },
            Input::Give { entity: e, number, value } => {
                Input::Give { entity: entity(e), number: *number, value: value.clone() }
            }
            Input::Leave { entity: e } => Input::Leave { entity: entity(e) },
            Input::Spectate { .. } | Input::Enter { .. } => input.clone(),
        }
    }

    /// Notes that an input recorded as adding `recorded` added `played`, or that `left` left.
    pub(crate) fn follow(&mut self, recorded: Option<Entity>, played: Option<Entity>, left: Option<Entity>) {
        if let (Some(recorded), Some(played)) = (recorded, played) {
            self.entities.insert(recorded, played);
            self.joined = Some(played);
        }
        if left.is_some() && left == self.joined {
            self.joined = None;
        }
    }

    /// Compares `played`, the world's fingerprint after `tick` ticks, with the recorded one, if any.
    pub(crate) fn check(&mut self, tick: u64, played: u64) {
        let Ok(at) = (self.recording.fingerprints).binary_search_by_key(&tick, |&(t, _)| t) else {
            return;
        };
        self.checked += 1;
        let recorded = self.recording.fingerprints[at].1;
        if recorded != played && self.diverged.is_none() {
            self.diverged = Some(Divergence { tick, recorded, played });
        }
    }

    /// Whether a fingerprint was recorded after `tick` ticks.
    pub(crate) fn fingerprinted(&self, tick: u64) -> bool {
        (self.recording.fingerprints).binary_search_by_key(&tick, |&(t, _)| t).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;
    use crate::collision::{CollisionWorld, Level};
    use crate::command::Buttons;
    use crate::engine::Engine;
    use crate::spectator::Position;
    use crate::walker::Motion;

    /// A world with a floor 40 m square, its top at y = 0.
    fn floored() -> Engine {
        let mut level = Level::default();
        level.add_box(Vec3::new(0.0, -0.5, 0.0), Vec3::new(40.0, 1.0, 40.0));
        let mut engine = Engine::new();
        engine.world.insert_resource(CollisionWorld::new(&level).expect("the floor builds"));
        engine
    }

    fn moving(yaw: f32, forward: f32, up: bool) -> UserCommand {
        UserCommand {
            view: View { yaw, pitch: 0.0 },
            movement: Vec2::new(0.0, forward),
            buttons: if up { Buttons::JUMP } else { Buttons::default() },
            ..UserCommand::default()
        }
    }

    /// A recorded session on `engine`: a spectator flies and leaves, then a walker comes in, is given a motion, and
    /// walks about, turning, jumping after 24 ticks of every 25, and stopping, over a little under 3 s (86 ticks;
    /// k23's ran the same seconds as 181 of its own). Returns the recording, and the world's fingerprint and the
    /// walker's feet at its end.
    fn session(engine: &mut Engine) -> (Recording, u64, Vec3) {
        engine.record();
        let spectator = engine.spawn_spectator(Vec3::new(0.0, 3.0, 0.0), View::default(), 5.0);
        for _ in 0..14 {
            engine.command(spectator, moving(0.4, 1.0, false));
            engine.step();
        }
        engine.set_speed(spectator, 20.0);
        engine.step();
        engine.leave(spectator);
        let walker = engine.enter(Vec3::new(1.0, 0.3, 2.0), View::default(), Walker::STAND_IN);
        // A component given no tick sees, replaced before the next.
        engine.give(walker, &Motion::default());
        let pushed = Motion { velocity: Vec3::X, grounded: false, ..Motion::default() };
        engine.give(walker, &pushed);
        for tick in 0..71u16 {
            let yaw = f32::from(tick) * 0.04;
            // A command no tick sees, replaced before the next.
            engine.command(walker, moving(-yaw, 0.0, false));
            engine.command(walker, moving(yaw, 1.0, tick % 25 == 24));
            if tick % 20 == 19 {
                engine.command(walker, UserCommand::default());
            }
            engine.step();
        }
        let feet = engine.world.get::<Position>(walker).expect("the walker").0;
        let fingerprint = engine.fingerprint();
        let recording = engine.stop_recording().expect("recorded");
        (recording, fingerprint, feet)
    }

    /// Plays `recording` into a new floored world until it ends: the playback's checks and divergence, and the
    /// world's fingerprint and the last entered entity's feet at the end.
    fn played(recording: Recording) -> (usize, Option<Divergence>, u64, Vec3) {
        let mut engine = floored();
        engine.play(recording).expect("played from the start");
        while !(engine.playback().expect("playing")).ended(engine.tick()) {
            engine.step();
        }
        let playback = engine.playback().expect("playing");
        let (checked, diverged, joined) = (playback.checked, playback.diverged, playback.joined);
        let feet = (joined.and_then(|j| engine.world.get::<Position>(j))).map(|p| p.0);
        (checked, diverged, engine.fingerprint(), feet.expect("the walker"))
    }

    #[test]
    fn a_recorded_session_plays_back_bit_for_bit() {
        let mut engine = floored();
        let (recording, fingerprint, feet) = session(&mut engine);
        assert_eq!(engine.unregistered(), Vec::<String>::new());
        assert_eq!((recording.from, recording.to), (0, 86));
        // At the start, after each second, and at the end.
        let ticks: Vec<u64> = recording.fingerprints.iter().map(|&(t, _)| t).collect();
        assert_eq!(ticks, [0, 30, 60, 86]);
        let fingerprints = recording.fingerprints.len();
        let (checked, diverged, played, played_feet) = played(recording);
        assert_eq!(diverged, None);
        assert_eq!(checked, fingerprints);
        assert_eq!(played, fingerprint);
        assert_eq!(played_feet, feet, "bit for bit");
        assert!(feet.distance(Vec3::new(1.0, 0.0, 2.0)) > 3.0, "it walked: {feet}");
    }

    #[test]
    fn an_input_is_recorded_only_when_a_tick_would_see_a_change() {
        let mut engine = floored();
        let (recording, ..) = session(&mut engine);
        let commands = (recording.inputs.iter()).filter(|s| matches!(s.input, Input::Command { .. })).count();
        // The spectator's first command, then one a tick for the walker, its replaced commands dropped, and the
        // stops.
        assert_eq!(commands, 1 + 71);
        let kinds: Vec<&str> = (recording.inputs.iter())
            .filter_map(|s| match s.input {
                Input::Command { .. } => None,
                Input::Spectate { .. } => Some("spectate"),
                Input::Enter { .. } => Some("enter"),
                Input::Give { .. } => Some("give"),
                Input::Speed { .. } => Some("speed"),
                Input::Leave { .. } => Some("leave"),
            })
            .collect();
        assert_eq!(kinds, ["spectate", "speed", "leave", "enter", "give"]);
    }

    #[test]
    fn a_playback_tells_the_first_second_that_differs() {
        let mut engine = floored();
        let (mut recording, ..) = session(&mut engine);
        // The walker's command before tick 29, walking on the floor, turns the other way.
        let changed = (recording.inputs.iter_mut())
            .find(|s| s.tick == 28 && matches!(s.input, Input::Command { .. }))
            .expect("a command before tick 29");
        if let Input::Command { command, .. } = &mut changed.input {
            command.view.yaw = -command.view.yaw;
        }
        let (checked, diverged, ..) = played(recording);
        let diverged = diverged.expect("it diverged");
        assert_eq!(diverged.tick, 30, "the first fingerprint after the change");
        assert_ne!(diverged.recorded, diverged.played);
        assert_eq!(checked, 4);
    }

    #[test]
    fn a_playback_starts_where_the_recording_began() {
        let mut engine = floored();
        let (recording, ..) = session(&mut engine);
        let mut late = floored();
        late.step();
        assert!(late.play(recording).is_err());
    }
}
