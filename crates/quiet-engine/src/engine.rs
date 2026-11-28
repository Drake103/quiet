//! The world and what advances it: a `bevy_ecs` [`World`], the systems every tick runs, in its [`Stage`]s, and the
//! [`Clock`] that says how many ticks a frame owes. Nothing changes the world's simulated state but a tick, and a
//! tick's only input is the commands on the world's entities, so the same commands make the same world at any frame
//! rate ([ADR 0004](../../../docs/adr/0004-the-simulation-is-a-bevy-ecs-world-apart-from-the-app.md)). Between ticks,
//! the world changes only by [`Input`]s: spectators and walkers coming and going, their commands, and the components
//! a game gives them, which a recording keeps and a playback makes again.
//!
//! A game adds its components (`Engine::keep`, `send`, `order`), its resources and its systems, each in a stage, and
//! what it predicts of a controlled entity (`Engine::predict_with`).
//!
//! From k23, `crates/engine/src/engine.rs`, commit 285263c. Changed: 30 ticks a second; what the engine's own stages
//! ran of k23's game is not here (doors, bullets and their wounds, ragdolls, things dropped and thrown, animation,
//! footfalls, the bodies' past), nor what was drawn of it (`drawn_doors`, `drawn_bullets`) or kept for a window
//! (`keep_shown`); `Successor` is here, k23's `body.rs` being left behind; a new walker is posed by no skeleton.

use std::time::Duration;

use bevy_ecs::prelude::{Component, Entity, IntoScheduleConfigs, Schedule, World};
use bevy_ecs::schedule::{SingleThreadedExecutor, SystemSet};
use bevy_ecs::system::ScheduleSystem;
use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::collision::CollisionWorld;
use crate::command::{UserCommand, View};
use crate::event::{self, Event, Events};
use crate::registry::Registry;
use crate::replay::{Input, Playback, Recording};
use crate::replicate::{self, Predictor, Revealer};
use crate::spectator::{self, Position, PreviousPosition, Spectator};
use crate::tick::{Clock, Tick};
use crate::walker::{self, Gravity, Motion, Walker};
use crate::{Error, Result};

/// A tick's stages, in the order they run ([`STAGES`]); a game adds its systems to them, and what it predicts of a
/// controlled entity ([`Engine::predict_with`]).
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    /// Where everything was is remembered, and spectators fly.
    Start,
    /// A mode's rules: who scores, and who comes in where, from what the last tick left.
    Rules,
    /// A game's decisions: what its characters do with what they see, hear, use and carry, the last tick's events
    /// among it.
    Decide,
    /// Walkers walk, and what else a game moves.
    Move,
    /// A game's choice of what each body plays, once it has moved.
    Animate,
    /// The last tick's events are forgotten; a game poses its bodies and tells what their moving did.
    Pose,
    /// A game's weapons fire.
    Fire,
    /// What was fired flies, and a game says what it does to what it meets.
    Fly,
}

/// A tick's stages in the order they run.
pub(crate) const STAGES: [Stage; 8] =
    [Stage::Start, Stage::Rules, Stage::Decide, Stage::Move, Stage::Animate, Stage::Pose, Stage::Fire, Stage::Fly];

/// The entity a controller passes to from this one: whoever controlled this one controls that one from the tick it
/// is set (a server hands its client over, a window follows). The server's alone.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Successor(pub Entity);

/// The simulation: its world, its tick's systems and its clock, and what is registered in it.
pub struct Engine {
    pub world: World,
    /// What one tick runs, on one thread, so that nothing depends on the order threads finish in.
    systems: Schedule,
    clock: Clock,
    pub(crate) registry: Registry,
    /// What each game predicts of a controlled entity, by the stage it does it in.
    pub(crate) predictors: Vec<(Stage, Predictor)>,
    pub(crate) revealers: Vec<Revealer>,
    /// What came in from outside the ticks since recording began, if it did.
    recording: Option<Recording>,
    /// A recording being played into the world, if one is.
    playback: Option<Playback>,
}

impl Default for Engine {
    fn default() -> Self {
        Engine::new()
    }
}

impl Engine {
    /// An empty world: nothing to collide with, and the Earth's gravity, until a binary inserts a level's
    /// [`CollisionWorld`] and [`Gravity`] as resources; and no game.
    pub fn new() -> Engine {
        let mut world = World::new();
        world.insert_resource(Tick(0));
        world.insert_resource(Events::default());
        world.insert_resource(CollisionWorld::default());
        world.insert_resource(Gravity::default());
        let mut systems = Schedule::default();
        systems.set_executor(SingleThreadedExecutor::new());
        use Stage::{Animate, Decide, Fire, Fly, Move, Pose, Rules, Start};
        systems.configure_sets((Start, Rules, Decide, Move, Animate, Pose, Fire, Fly).chain());
        systems.add_systems((spectator::remember, spectator::fly).chain().in_set(Start));
        systems.add_systems(walker::walk.in_set(Move));
        systems.add_systems(event::clear.in_set(Pose));
        let mut engine = Engine {
            world,
            systems,
            clock: Clock::default(),
            registry: Registry::default(),
            predictors: Vec::new(),
            revealers: Vec::new(),
            recording: None,
            playback: None,
        };
        replicate::register(&mut engine);
        engine
    }

    /// Adds a game's `systems` to `stage`, after those already in it.
    pub fn add_systems<M>(&mut self, stage: Stage, systems: impl IntoScheduleConfigs<ScheduleSystem, M>) {
        self.systems.add_systems(systems.in_set(stage));
    }

    /// Adds a spectator at `position`, looking along `view`, flying at `speed` metres per second. An input.
    pub fn spawn_spectator(&mut self, position: Vec3, view: View, speed: f32) -> Entity {
        let input = Input::Spectate { position, view, speed };
        let added = self.apply(&input);
        self.recorded(input, added);
        added.expect("a spectator is added")
    }

    /// Adds a walker in `walker`'s body standing with its feet at `feet`, looking along `view`, as
    /// [`Engine::spawn_walker`] does. An input; what a game gives it besides is too ([`Engine::give`]).
    pub fn enter(&mut self, feet: Vec3, view: View, walker: Walker) -> Entity {
        let input = Input::Enter { feet, view, walker };
        let added = self.apply(&input);
        self.recorded(input, added);
        added.expect("a walker is added")
    }

    /// Has spectator `entity` fly at `speed` metres a second. An input.
    pub fn set_speed(&mut self, entity: Entity, speed: f32) {
        self.input(Input::Speed { entity, speed });
    }

    /// Gives `entity` `command`, held from the next tick until the next command. An input, made only when it changes
    /// the entity's command.
    pub fn command(&mut self, entity: Entity, command: UserCommand) {
        if self.world.get::<UserCommand>(entity) != Some(&command) {
            self.input(Input::Command { entity, command });
        }
    }

    /// Gives `entity` `component`, a registered one: what a game gives what comes in, and a controller's orders. An
    /// input, made only when it changes the entity's component; nothing for a component not registered.
    pub fn give<C: Component + Serialize>(&mut self, entity: Entity, component: &C) {
        let (Some(number), Ok(value)) = (self.registry.number::<C>(), postcard::to_stdvec(component)) else {
            return;
        };
        self.give_value(entity, number, value);
    }

    /// Gives `entity` registered component `number` as `value` holds it, in postcard, when it is one a controller
    /// may set: a client's order, read from the network. An input, made only when it changes the entity's component.
    pub fn take_order(&mut self, entity: Entity, number: u8, value: &[u8]) -> Result<()> {
        if !self.registry.ordered(number) {
            return Err(Error::Snapshot(format!("component {number} is no order")));
        }
        self.give_value(entity, number, value.to_vec());
        Ok(())
    }

    fn give_value(&mut self, entity: Entity, number: u8, value: Vec<u8>) {
        let Ok(given) = self.world.get_entity(entity) else {
            return;
        };
        if self.registry.value(number, given).as_ref() != Some(&value) {
            self.input(Input::Give { entity, number, value });
        }
    }

    /// Takes `entity` out of the world. An input.
    pub fn leave(&mut self, entity: Entity) {
        self.input(Input::Leave { entity });
    }

    /// Makes `input`, recorded if the world is, and returns the entity it added, if any.
    fn input(&mut self, input: Input) -> Option<Entity> {
        let added = self.apply(&input);
        self.recorded(input, added);
        added
    }

    fn recorded(&mut self, input: Input, added: Option<Entity>) {
        let tick = self.tick();
        if let Some(recording) = &mut self.recording {
            recording.push(tick, input, added);
        }
    }

    /// Makes `input` and returns the entity it added, if any. An input naming an entity the world does not have, or
    /// a component that does not read, does nothing.
    fn apply(&mut self, input: &Input) -> Option<Entity> {
        match input {
            &Input::Spectate { position, view, speed } => {
                return Some(add_spectator(&mut self.world, position, view, speed));
            }
            &Input::Enter { feet, view, walker } => {
                return Some(self.spawn_walker(feet, view, walker));
            }
            &Input::Speed { entity, speed } => {
                if let Some(mut spectator) = self.world.get_mut::<Spectator>(entity) {
                    spectator.speed = speed;
                }
            }
            &Input::Command { entity, command } => {
                if let Ok(mut entity) = self.world.get_entity_mut(entity) {
                    entity.insert(command);
                }
            }
            Input::Give { entity, number, value } => {
                if let Ok(mut entity) = self.world.get_entity_mut(*entity) {
                    let _ = (self.registry).receive(&mut entity, *number, (Some(value), &Some));
                }
            }
            &Input::Leave { entity } => {
                let _ = self.world.try_despawn(entity);
            }
        }
        None
    }

    /// Adds a walker standing with its feet at `feet`, looking along `view`. It falls until it lands. A body that
    /// starts inside something stays stuck in it. Not an input: for starting a world.
    pub fn spawn_walker(&mut self, feet: Vec3, view: View, walker: Walker) -> Entity {
        walker.spawn(&mut self.world, feet, view)
    }
}

/// What [`Engine::spawn_spectator`] adds, added to `world`: a spectator at `position` looking along `view`, flying
/// at `speed`. Not an input: for a tick that makes one (a game's), or starting a world.
pub fn add_spectator(world: &mut World, position: Vec3, view: View, speed: f32) -> Entity {
    let command = UserCommand { view, ..UserCommand::default() };
    world.spawn((Position(position), PreviousPosition(position), Spectator { speed }, command)).id()
}

impl Engine {
    /// Advances by a frame's real time: runs the ticks due, each with the commands as they stand, and returns how
    /// many ran.
    pub fn advance(&mut self, frame: Duration) -> u32 {
        let ticks = self.due(frame);
        for _ in 0..ticks {
            self.step();
        }
        ticks
    }

    /// Adds a frame's real time to the clock and returns how many ticks are due, running none: for a session that
    /// runs its ticks itself, a server or a client. What is drawn between ticks goes by this clock.
    pub fn due(&mut self, frame: Duration) -> u32 {
        self.clock.advance(frame)
    }

    /// Runs one tick: first the inputs a playback recorded before it, then the tick; then the fingerprints due are
    /// kept and compared.
    pub fn step(&mut self) {
        self.feed();
        self.world.resource_mut::<Tick>().0 += 1;
        self.systems.run(&mut self.world);
        self.forget_removals();
        self.check();
    }

    /// Makes the inputs a playback recorded before the next tick.
    fn feed(&mut self) {
        let tick = self.tick();
        let Some(due) = self.playback.as_mut().map(|p| p.due(tick)) else {
            return;
        };
        for (input, recorded) in due {
            let left = match input {
                Input::Leave { entity } => Some(entity),
                _ => None,
            };
            let added = self.apply(&input);
            if let Some(playback) = &mut self.playback {
                playback.follow(recorded, added, left);
            }
        }
    }

    /// After a tick: the recording's fingerprint kept, or the playback's compared, when one is due.
    fn check(&mut self) {
        let tick = self.tick();
        let keep = (self.recording.as_ref()).is_some_and(|r| r.fingerprinted(tick));
        let compare = (self.playback.as_ref()).is_some_and(|p| p.fingerprinted(tick));
        let fingerprint = (keep || compare).then(|| self.fingerprint());
        if let Some(recording) = &mut self.recording {
            recording.to = tick;
            if let Some(fingerprint) = fingerprint.filter(|_| keep) {
                recording.fingerprints.push((tick, fingerprint));
            }
        }
        if let (Some(playback), Some(fingerprint)) = (&mut self.playback, fingerprint) {
            playback.check(tick, fingerprint);
        }
    }

    /// Starts recording what comes into the world from outside its ticks, the inputs, and its fingerprint now and
    /// once a second.
    pub fn record(&mut self) {
        let fingerprint = self.fingerprint();
        self.recording = Some(Recording::new(self.tick(), fingerprint));
    }

    /// What has been recorded so far, if the world is recorded.
    pub fn recording(&self) -> Option<&Recording> {
        self.recording.as_ref()
    }

    /// Stops recording, and returns what was recorded with the world's fingerprint now, the last.
    pub fn stop_recording(&mut self) -> Option<Recording> {
        let tick = self.tick();
        let fingerprint = self.fingerprint();
        let mut recording = self.recording.take()?;
        if recording.fingerprints.last().is_none_or(|&(t, _)| t != tick) {
            recording.fingerprints.push((tick, fingerprint));
        }
        Some(recording)
    }

    /// Plays `recording` into the world from the next tick: before each tick, the inputs recorded before it, and
    /// after it, the world's fingerprint compared with the recorded one when there is one. The world must have
    /// started as the recorded one did and have run as many ticks as it had when recording began; its fingerprint
    /// now is compared at once.
    pub fn play(&mut self, recording: Recording) -> Result<()> {
        let tick = self.tick();
        if recording.from != tick {
            return Err(Error::Replay(format!("recorded from tick {}, but the world has run {tick}", recording.from)));
        }
        let mut playback = Playback::new(recording);
        playback.check(tick, self.fingerprint());
        self.playback = Some(playback);
        Ok(())
    }

    /// The recording being played, if one is.
    pub fn playback(&self) -> Option<&Playback> {
        self.playback.as_ref()
    }

    /// A hash of the world's state now: the ticks run, the last tick's events, and every registered component with
    /// its entity.
    pub fn fingerprint(&mut self) -> u64 {
        self.registry.fingerprint(&mut self.world)
    }

    /// What the last tick did that is told rather than kept.
    pub fn events(&self) -> &[Event] {
        &self.world.resource::<Events>().0
    }

    /// How many ticks have run.
    pub fn tick(&self) -> u64 {
        self.world.resource::<Tick>().0
    }

    /// The entity whoever controls `entity` controls now: `entity`, or the last of the [`Successor`]s it was passed
    /// on through. A chain longer than a world's entities is one that loops, and stops where it began.
    pub fn successor(&self, entity: Entity) -> Entity {
        let mut now = entity;
        for _ in 0..self.world.entities().len() {
            match self.world.get::<Successor>(now) {
                Some(next) => now = next.0,
                None => return now,
            }
        }
        entity
    }

    /// Where `entity` is drawn now: between where it was when the last tick began and where that tick left it, as
    /// far as time has gone towards the next tick. `None` for an entity without a position.
    pub fn drawn_position(&self, entity: Entity) -> Option<Vec3> {
        let now = self.world.get::<Position>(entity)?.0;
        let before = self.world.get::<PreviousPosition>(entity).map_or(now, |p| p.0);
        Some(before.lerp(now, self.clock.alpha()))
    }

    /// Where `entity` looks from, drawn now: a walker's eye above its drawn position, as low as its stance has it,
    /// between where the last tick began and left it as its feet are; or anything else's drawn position.
    pub fn drawn_eye(&self, entity: Entity) -> Option<Vec3> {
        let ducked = (self.world.get::<Motion>(entity))
            .map_or(0.0, |m| m.was_ducked + (m.ducked - m.was_ducked) * self.clock.alpha());
        let eye = (self.world.get::<Walker>(entity)).map_or(0.0, |w| w.eye_ducked(ducked));
        Some(self.drawn_position(entity)? + Vec3::Y * eye)
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;
    use crate::command::Buttons;
    use crate::spectator::SPRINT_FACTOR;
    use crate::tick::{TICK, TICK_RATE};

    const LOOKING: View = View { yaw: 0.3, pitch: 0.2 };

    /// A spectator flying forward, right and up while sprinting, advanced by `frames` of `frame` each.
    fn fly(frame: Duration, frames: u32) -> Engine {
        let mut engine = Engine::new();
        let spectator = engine.spawn_spectator(Vec3::new(1.0, 2.0, 3.0), LOOKING, 10.0);
        engine.world.entity_mut(spectator).insert(UserCommand {
            view: LOOKING,
            movement: Vec2::new(1.0, 1.0),
            buttons: Buttons::SPRINT.with(Buttons::JUMP),
            ..UserCommand::default()
        });
        for _ in 0..frames {
            engine.advance(frame);
        }
        engine
    }

    #[test]
    fn a_body_is_passed_on_to_the_end_of_its_successors_and_a_loop_goes_nowhere() {
        let mut engine = Engine::new();
        let [a, b, c] = [(); 3].map(|()| engine.world.spawn_empty().id());
        assert_eq!(engine.successor(a), a);
        engine.world.entity_mut(a).insert(Successor(b));
        engine.world.entity_mut(b).insert(Successor(c));
        assert_eq!((engine.successor(a), engine.successor(b)), (c, c));
        engine.world.entity_mut(c).insert(Successor(a));
        assert_eq!(engine.successor(a), a, "a loop");
    }

    fn position(engine: &mut Engine) -> Vec3 {
        let mut positions = engine.world.query::<&Position>();
        positions.single(&engine.world).expect("one spectator").0
    }

    #[test]
    fn the_simulation_does_not_depend_on_the_frame_rate() {
        // A little under 2 s at 64, 30 and 144 frames a second: 59 ticks each, the rest owed.
        let mut runs =
            [fly(Duration::from_nanos(15_625_000), 127), fly(TICK, 59), fly(Duration::from_nanos(6_944_444), 288)];
        let ticks = runs.iter().map(Engine::tick).collect::<Vec<_>>();
        assert_eq!(ticks, [59, 59, 59]);
        let [a, b, c] = runs.each_mut().map(position);
        assert!(a == b && b == c, "{a} {b} {c}: not bit for bit the same");
        // 10 m/s, sprinting, for 59 ticks.
        let flown = (a - Vec3::new(1.0, 2.0, 3.0)).length();
        let expected = 10.0 * SPRINT_FACTOR * 59.0 / TICK_RATE as f32;
        assert!((flown - expected).abs() < 1e-3, "{flown} m, not {expected}");
    }

    #[test]
    fn drawing_interpolates_between_the_last_two_ticks() {
        let mut engine = Engine::new();
        let spectator = engine.spawn_spectator(Vec3::ZERO, View::default(), 30.0);
        engine.world.entity_mut(spectator).insert(UserCommand { movement: Vec2::Y, ..UserCommand::default() });
        // One tick at 30 m/s is 1 m forward, along −Z; then half a tick more of time.
        assert_eq!(engine.advance(TICK), 1);
        assert_eq!(engine.advance(TICK / 2), 0);
        let drawn = engine.drawn_position(spectator).expect("a position");
        assert!((drawn - Vec3::new(0.0, 0.0, -0.5)).length() < 1e-5, "{drawn}");
        assert_eq!(engine.tick(), 1);
    }
}
