//! What a server sends its clients of its world, and a client's world made from it
//! ([ADR 0003](../../../docs/adr/0003-the-server-owns-the-world-on-k23s-netcode.md)). What is sent, and what of it
//! to whom, is the registry's (`registry`); this module registers the engine's own components, and holds what a
//! server reads to send and what a client does with it. Others see a body's command only as where it looks, and
//! nothing of its motion; a game registers what of its components others may not see.
//!
//! A client's world is made from snapshots alone ([`Engine::receive`]); it moves its own entity ahead of them
//! ([`Engine::predict`]). What is made from what is sent is not sent: where an entity was drawn from.
//!
//! From k23, `crates/engine/src/replicate.rs`, commit 285263c. Changed: a [`Predictor`] returns nothing, where
//! k23's returned the bullets its entity fired, and tells what it has to tell as events; what was k23's game is not
//! here (the bullets a client flies for show, `show_feet` and its like, the components of doors, bodies, ragdolls,
//! animation and things dropped), so `receive` poses no body and turns no door.

use bevy_ecs::prelude::{Entity, World};

use crate::collision::CollisionWorld;
use crate::command::{UserCommand, View};
use crate::engine::{Engine, STAGES, Stage, Successor};
use crate::event::{Ears, Event, Events};
use crate::registry::{Kept, Mapping, Replica, Replicated};
use crate::spectator::{self, Position, PreviousPosition, Spectator};
use crate::walker::{self, Crowded, Gravity, Motion, Walker};
use crate::{Error, Result};

/// What a game predicts of its controlled entity in a stage of tick `tick` (`Engine::predict`). What it has to tell
/// of it, it adds to the world's [`Events`].
pub type Predictor = fn(&mut World, Entity, u64);

/// What a client's prediction of a tick did that it shows ([`Engine::predict`]): what the tick told of its entity.
#[derive(Debug, Default)]
pub struct Predicted {
    pub events: Vec<Event>,
}

/// A world's change tick, after which what changed is found ([`Engine::change_tick`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChangeTick(bevy_ecs::change_detection::Tick);

/// The entities a game shows an entity's owner as their own owners are shown them, because of what it does to them:
/// `Engine::revealed`.
pub type Revealer = fn(&World, Entity) -> Vec<Entity>;

/// Between two ticks, along the line from one place to the other.
impl Replicated for Position {
    fn blended(&self, next: &Self, t: f32) -> Option<Self> {
        Some(Position(self.0.lerp(next.0, t)))
    }
}

impl Replicated for Spectator {}
impl Replicated for Walker {}

/// How it moves on is its owner's to know, which predicts with it.
impl Replicated for Motion {
    fn to_others(&self) -> Option<Self> {
        None
    }
}

/// Others see where it looks. Its owner makes its commands, so is sent none.
impl Replicated for UserCommand {
    fn to_owner(&self) -> Option<Self> {
        None
    }

    fn to_others(&self) -> Option<Self> {
        Some(UserCommand { view: self.view, ..UserCommand::default() })
    }

    /// Between two ticks, its view turned the shorter way round from one to the other.
    fn blended(&self, next: &Self, t: f32) -> Option<Self> {
        let turn = crate::shortest_turn(self.view.yaw, next.view.yaw);
        Some(UserCommand {
            view: View {
                yaw: self.view.yaw + turn * t,
                pitch: self.view.pitch + (next.view.pitch - self.view.pitch) * t,
            },
            ..*self
        })
    }
}

/// The engine's own components, in their order, and the entities of its that are sent: spectators and walkers.
pub(crate) fn register(engine: &mut Engine) {
    engine.send::<Position>();
    engine.keep::<PreviousPosition>();
    engine.send::<Spectator>();
    engine.send::<Walker>();
    engine.send::<Motion>();
    engine.keep::<Crowded>();
    engine.send::<UserCommand>();
    engine.keep::<Successor>();
    engine.keep::<Ears>();
    engine.send_entities_with::<Spectator>();
    engine.send_entities_with::<Walker>();
}

/// What a server reads of its world to send, and how a client's world is made from what it is sent and moved ahead
/// of it. Outside the ticks and not inputs: a client's world is not recorded.
impl Engine {
    /// `entity` as a server sends it to its owner, the client that controls it, or to anyone else; `None` when it is
    /// not sent.
    pub fn replica(&self, entity: Entity, owner: bool) -> Option<Replica> {
        self.registry.replica(self.world.get_entity(entity).ok()?, owner)
    }

    /// Component `number` `t` of the way (0 to 1) from `from` to `to`, each as a server sent it, if it blends
    /// ([`Replicated::blended`]): what a client shows of a tick it was sent nothing of.
    pub fn blend(&self, number: u8, (from, to): (&[u8], &[u8]), t: f32) -> Option<Vec<u8>> {
        self.registry.blend(number, (from, to), t)
    }

    /// Has `revealer` say which entities an entity's owner is sent as their own owners are.
    pub fn reveal_with(&mut self, revealer: Revealer) {
        self.revealers.push(revealer);
    }

    /// The entities `entity`'s owner is sent as their own owners are, besides its own: what each game's
    /// [`Revealer`] says, `entity` aside.
    pub fn revealed(&self, entity: Entity) -> Vec<Entity> {
        let mut revealed: Vec<Entity> =
            (self.revealers.iter()).flat_map(|reveal| reveal(&self.world, entity)).filter(|&e| e != entity).collect();
        revealed.sort_unstable();
        revealed.dedup();
        revealed
    }

    /// Every entity a server sends its clients, each as its owner is sent it, or as anyone else is.
    pub fn replicas(&self, owner: bool) -> Vec<(Entity, Replica)> {
        (self.registry.replicas(&self.world, owner, None).into_iter())
            .filter_map(|(entity, replica)| Some((entity, replica?)))
            .collect()
    }

    /// The world's change tick now: given back to [`Engine::replicas_since`] with what was made from the world now,
    /// it finds what changed after.
    pub fn change_tick(&self) -> ChangeTick {
        ChangeTick(self.world.read_change_tick())
    }

    /// [`Engine::replicas`], but `None` for an entity whose replica `kept` holds as made at `since` and none of
    /// whose sent components has changed, come or gone since: what a server sends each tick made afresh only of what
    /// changed.
    pub fn replicas_since(&self, owner: bool, (since, kept): (ChangeTick, Kept)) -> Vec<(Entity, Option<Replica>)> {
        (self.registry).replicas(&self.world, owner, Some((since.0, kept)))
    }

    /// Forgets which components were taken off which entities, and which entities were despawned, since the last
    /// time: bevy keeps a message of each for a schedule to read until its world is told, and an engine's world,
    /// apart from any app, is told only here. Each tick does it, and a client each tick it runs.
    pub fn forget_removals(&mut self) {
        self.world.clear_trackers();
    }

    /// Gives `entity` component `number` as a server's snapshot carries it, or takes it off (`None`): how a
    /// client's world is made from its server's. The server's entities it names are what `map` makes of them, and
    /// it is taken off if `map` has none for one. An entity is first drawn from where it is first placed.
    pub fn receive(&mut self, entity: Entity, number: u8, (value, map): (Option<&[u8]>, Mapping)) -> Result<()> {
        let mut received = (self.world.get_entity_mut(entity))
            .map_err(|_| Error::Snapshot(format!("the world has no entity {entity}")))?;
        self.registry.receive(&mut received, number, (value, map))?;
        if let (Some(&Position(at)), false) = (received.get::<Position>(), received.contains::<PreviousPosition>()) {
            received.insert(PreviousPosition(at));
        }
        Ok(())
    }

    /// Has `predictor` predict what a game's tick does to a controlled entity in `stage`, after the predictors
    /// given before it for that stage.
    pub fn predict_with(&mut self, stage: Stage, predictor: Predictor) {
        self.predictors.push((stage, predictor));
    }

    /// Moves `entity` one tick along its command for tick `tick` as that tick would, and nothing else, stage by
    /// stage as the tick runs them: in each, the engine's part, then each game's [`Predictor`] for it. In `Move` a
    /// spectator flies and a walker walks. What a client does to its own entity ahead of its server. Returns what it
    /// shows of the tick ([`Predicted`]).
    pub fn predict(&mut self, entity: Entity, tick: u64) -> Predicted {
        let mut predicted = Predicted::default();
        let world = &self.world;
        if world.get::<Position>(entity).is_none() || world.get::<UserCommand>(entity).is_none() {
            return predicted;
        }
        (self.world.get_resource_or_insert_with(Events::default).0).clear();
        let predictors = self.predictors.clone();
        for stage in STAGES {
            if stage == Stage::Move {
                self.move_predicted(entity, tick);
            }
            for &(_, predict) in predictors.iter().filter(|&&(s, _)| s == stage) {
                predict(&mut self.world, entity, tick);
            }
        }
        predicted.events = std::mem::take(&mut self.world.resource_mut::<Events>().0);
        predicted
    }

    /// Flies `entity` a tick along its command if it is a spectator, or walks it if it is a walker: as the tick's
    /// `Start` and `Move` do.
    fn move_predicted(&mut self, entity: Entity, tick: u64) {
        let world = &self.world;
        let (Some(&Position(from)), Some(&command)) = (world.get::<Position>(entity), world.get::<UserCommand>(entity))
        else {
            return;
        };
        let mut to = from;
        if let Some(spectator) = world.get::<Spectator>(entity) {
            to = spectator::flown(to, spectator, &command);
        }
        let mut motion = world.get::<Motion>(entity).copied();
        if let (Some(walker), Some(moving)) = (world.get::<Walker>(entity), motion) {
            let others = walker::blockers(world);
            let among = (world.resource::<CollisionWorld>(), (others.as_slice(), entity));
            let gravity = world.resource::<Gravity>().0;
            let (feet, moved) = walker::step(among, gravity, walker, (to, moving), (&command, tick));
            (to, motion) = (feet, Some(moved));
        }
        let mut moved = self.world.entity_mut(entity);
        moved.insert((PreviousPosition(from), Position(to)));
        if let Some(motion) = motion {
            moved.insert(motion);
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::prelude::Component;
    use glam::{Vec2, Vec3};

    use super::*;
    use crate::collision::Level;
    use crate::command::{Buttons, View};
    use crate::tick::TICK_RATE;

    /// Where a predictor deciding found its entity.
    #[derive(Component)]
    struct Decided(Vec3);

    /// Where a predictor firing found its entity.
    #[derive(Component, Debug, PartialEq)]
    struct Fired(Vec3);

    /// A game's event: its entity fired.
    const FIRED: u16 = 7;

    fn decided(world: &mut World, entity: Entity, _: u64) {
        let at = world.get::<Position>(entity).expect("placed").0;
        world.entity_mut(entity).insert(Decided(at));
    }

    fn fired(world: &mut World, entity: Entity, tick: u64) {
        let at = world.get::<Position>(entity).expect("placed").0;
        world.entity_mut(entity).insert(Fired(at));
        if tick.is_multiple_of(10) {
            let event = Event { kind: FIRED, entity: Some(entity), at, reach: 50.0, value: Vec::new() };
            world.resource_mut::<Events>().0.push(event);
        }
    }

    /// A spectator in `engine` flying forward and to the right, turned and looking up a little.
    fn flying(engine: &mut Engine) -> Entity {
        let view = View { yaw: 0.6, pitch: 0.2 };
        let spectator = engine.spawn_spectator(Vec3::new(0.0, 2.0, 0.0), view, 6.0);
        let command = UserCommand { view, movement: Vec2::new(0.5, 1.0), ..UserCommand::default() };
        engine.command(spectator, command);
        spectator
    }

    /// A walker in `engine`, on a floor with a wall 3 m ahead of it and another walker standing in its way,
    /// dropped and sprinting towards both, a little to the right.
    fn walking(engine: &mut Engine) -> Entity {
        let mut level = Level::default();
        level.add_box(Vec3::new(0.0, -0.5, 0.0), Vec3::new(40.0, 1.0, 40.0));
        level.add_box(Vec3::new(0.0, 1.5, -3.5), Vec3::new(40.0, 3.0, 1.0));
        engine.world.insert_resource(CollisionWorld::new(&level).expect("the level builds"));
        engine.spawn_walker(Vec3::new(1.2, 0.0, -1.2), View::default(), Walker::STAND_IN);
        let view = View { yaw: -0.5, pitch: 0.0 };
        let walker = engine.spawn_walker(Vec3::new(0.0, 0.5, 0.0), view, Walker::STAND_IN);
        let command = UserCommand { view, movement: Vec2::Y, buttons: Buttons::SPRINT, ..UserCommand::default() };
        engine.command(walker, command);
        walker
    }

    /// A tick predicted runs as the tick does, stage by stage, for a spectator and for a walker that lands, meets
    /// another's body and slides along a wall: a game's predictor deciding finds its entity where it was, one
    /// firing where it went; where it is and how it moves are the tick's, bit for bit; and what its game tells is
    /// what the prediction shows.
    #[test]
    fn a_tick_predicted_moves_its_entity_and_runs_its_games_predictors_as_the_tick_does() {
        for enter in [flying, walking] {
            let (mut ticked, mut predicted) = (Engine::new(), Engine::new());
            let moved = enter(&mut ticked);
            let own = enter(&mut predicted);
            predicted.predict_with(Stage::Fire, fired);
            predicted.predict_with(Stage::Decide, decided);
            let mut told = 0;
            for tick in 1..=2 * u64::from(TICK_RATE) {
                let was = predicted.world.get::<Position>(own).expect("placed").0;
                ticked.step();
                // What a snapshot does: the others are in the client's world where the server's tick left them.
                let mut others = ticked.world.query::<(Entity, &Position)>();
                let left: Vec<(Entity, Position)> = others.iter(&ticked.world).map(|(e, p)| (e, *p)).collect();
                for (other, at) in left.into_iter().filter(|&(other, _)| other != moved) {
                    predicted.world.entity_mut(other).insert(at);
                }
                let shown = predicted.predict(own, tick);
                assert!(shown.events.iter().all(|e| e.kind == FIRED && e.entity == Some(own)));
                told += shown.events.len();
                let (a, b) = (ticked.world.entity(moved), predicted.world.entity(own));
                let at = a.get::<Position>().expect("placed").0;
                assert_eq!(b.get::<Position>().map(|p| p.0), Some(at), "tick {tick}: bit for bit");
                assert_eq!(b.get::<PreviousPosition>(), a.get::<PreviousPosition>());
                assert_eq!(b.get::<Motion>(), a.get::<Motion>(), "tick {tick}");
                assert_eq!(b.get::<Decided>().map(|d| d.0), Some(was));
                assert_eq!(b.get::<Fired>(), Some(&Fired(at)));
            }
            assert_eq!(told, 6, "one every ten ticks of two seconds");
            assert!(predicted.events().is_empty(), "taken, not left for the next tick");
            let went = ticked.world.get::<Position>(moved).expect("placed").0;
            let walks = ticked.world.get::<Walker>(moved).is_some();
            assert!(!walks || went.x > 3.0, "past the other walker, along the wall: {went}");
        }
    }

    #[test]
    fn an_owner_and_the_others_are_sent_what_each_may_see() {
        let mut engine = Engine::new();
        let command = UserCommand {
            view: View { yaw: 0.5, pitch: 0.1 },
            movement: Vec2::Y,
            buttons: Buttons::SPRINT,
            seen: Some(3),
        };
        let walker = engine.spawn_walker(Vec3::ONE, command.view, Walker::STAND_IN);
        engine.command(walker, command);
        let unsent = engine.world.spawn((Position(Vec3::ZERO), Ears(2.0))).id();
        let numbers = |owner| -> Vec<u8> {
            let replica = engine.replica(walker, owner).expect("a walker is sent");
            replica.iter().map(|&(n, _)| n).collect()
        };
        let number = |n: Option<u8>| n.expect("registered");
        let (position, walking, motion, looking) = (
            number(engine.number::<Position>()),
            number(engine.number::<Walker>()),
            number(engine.number::<Motion>()),
            number(engine.number::<UserCommand>()),
        );
        assert_eq!(numbers(true), [position, walking, motion]);
        assert_eq!(numbers(false), [position, walking, looking]);
        assert_eq!(engine.replica(unsent, false), None, "nothing of it makes it an entity that is sent");

        let others = engine.replica(walker, false).expect("sent");
        let copy = engine.world.spawn_empty().id();
        for (n, bytes) in &others {
            engine.receive(copy, *n, (Some(bytes), &Some)).expect("received");
        }
        let seen = *engine.world.get::<UserCommand>(copy).expect("a command");
        assert_eq!(seen.view, command.view);
        assert_eq!((seen.movement, seen.buttons, seen.seen), (Vec2::ZERO, Buttons::default(), None));
        assert_eq!(engine.world.get::<PreviousPosition>(copy), Some(&PreviousPosition(Vec3::ONE)));
        engine.receive(copy, position, (None, &Some)).expect("taken off");
        assert!(engine.world.get::<Position>(copy).is_none());
        assert!(engine.receive(copy, position, (Some(&[1, 2]), &Some)).is_err(), "too short");
        assert!(engine.receive(copy, 250, (None, &Some)).is_err(), "no such component");
    }

    #[test]
    fn what_is_sent_is_made_afresh_only_where_it_changed() {
        let mut engine = Engine::new();
        let walker = |engine: &mut Engine, x: f32| engine.spawn_walker(Vec3::X * x, View::default(), Walker::STAND_IN);
        let [turned, unplaced, still, gone] = [0.0, 1.0, 2.0, 3.0].map(|x| walker(&mut engine, x));
        // As a tick ends: what it wrote is before the change tick after it.
        engine.forget_removals();
        let kept: std::collections::HashMap<Entity, Replica> = engine.replicas(false).into_iter().collect();
        let since = engine.change_tick();

        // Changed at once, at the change tick itself; taken off; despawned; come.
        let view = View { yaw: 1.0, pitch: 0.0 };
        let command = UserCommand { view, ..UserCommand::default() };
        engine.command(turned, command);
        engine.world.entity_mut(unplaced).remove::<Position>();
        engine.world.despawn(gone);
        engine.forget_removals();
        let came = walker(&mut engine, 4.0);

        let fresh: std::collections::HashMap<Entity, Replica> = engine.replicas(false).into_iter().collect();
        let since_then = engine.replicas_since(false, (since, &|e| kept.get(&e)));
        let made: Vec<Entity> =
            (since_then.iter()).filter_map(|(entity, replica)| replica.as_ref().map(|_| *entity)).collect();
        assert_eq!(made.len(), 3, "{made:?}");
        assert!([turned, unplaced, came].iter().all(|e| made.contains(e)));
        assert_eq!(since_then.len(), 4, "the despawned one is not sent");
        for (entity, replica) in &since_then {
            let as_sent = replica.as_ref().or_else(|| kept.get(entity));
            assert_eq!(as_sent, fresh.get(entity), "{entity}");
        }
        assert_ne!(kept.get(&turned), fresh.get(&turned));
        assert_ne!(kept.get(&unplaced), fresh.get(&unplaced));
        assert_eq!(kept.get(&still), fresh.get(&still));

        engine.forget_removals();
        let since = engine.change_tick();
        let again = engine.replicas_since(false, (since, &|e| fresh.get(&e)));
        assert!(again.iter().all(|(_, replica)| replica.is_none()));
    }
}
