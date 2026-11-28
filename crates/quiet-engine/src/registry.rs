//! What a world is made of, as far as the engine keeps track of it: every component a tick reads or changes,
//! registered once, in order, first by the engine and then by each game, each as kept (the server's alone), sent to
//! clients (`Replicated` says what of it to whom), or set by a controller (an order, `Engine::give`). The order
//! numbers them. The replays' fingerprint covers them in that order (`Engine::fingerprint`); a snapshot carries a
//! component by its number; and a client's world is made by receiving them. Which entities are sent at all is
//! registered too.
//!
//! From k23, `crates/engine/src/registry.rs`, commit 285263c. Changed: the hash is the engine's own copy of k23's
//! (`fnv.rs`); `bevy_ecs` 0.20.1 for 0.19.1, whose `World::inspect_entity` gives each component's ID beside what
//! is known of it; and registering a component makes it known to the world at once (`known`), which k23 left to the
//! first tick.

use std::any::TypeId;
use std::collections::HashMap;

use bevy_ecs::archetype::ArchetypeId;
use bevy_ecs::change_detection::Tick as ChangeTick;
use bevy_ecs::component::ComponentId;
use bevy_ecs::prelude::{Component, Entity, EntityRef, EntityWorldMut, World};
use bevy_ecs::resource::IsResource;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::engine::Engine;
use crate::event::Events;
use crate::fnv::Fnv;
use crate::tick::Tick;
use crate::{Error, Result};

/// One entity's components as a client is sent them: each one's number and its value in postcard, in
/// the registry's order.
pub type Replica = Vec<(u8, Vec<u8>)>;

/// What a client's world makes of an entity its server named: the client's entity for it, if it has
/// one.
pub type Mapping<'a> = &'a dyn Fn(Entity) -> Option<Entity>;

/// A component a client is sent: all of it, to its owner (the client that controls its entity) and to
/// everyone else, unless it says otherwise.
pub trait Replicated: Component + Clone + Serialize + DeserializeOwned {
    /// What the entity's owner is sent of it; `None`, nothing.
    fn to_owner(&self) -> Option<Self> {
        Some(self.clone())
    }

    /// What everyone else is sent of it; `None`, nothing.
    fn to_others(&self) -> Option<Self> {
        Some(self.clone())
    }

    /// It as a client has it, each entity it names (the server's, as sent) made the client's by
    /// `map`; `None` when the client has none of them, and so no such component. Only a component
    /// that names entities says otherwise than itself.
    fn mapped(self, map: Mapping) -> Option<Self> {
        let _ = map;
        Some(self)
    }

    /// It `t` of the way (0 to 1) to `next`: what a client shows of a tick it was sent nothing of,
    /// between one before and one after. `None` for a component that does not blend, which shows as
    /// it was until it changes.
    fn blended(&self, next: &Self, t: f32) -> Option<Self> {
        let _ = (next, t);
        None
    }
}

/// The sent components an archetype's entities have, each with its number and ID; `None` where
/// they are not sent at all.
type Sending = Option<Vec<(u8, ComponentId, Sent)>>;

/// What an entity was sent as, kept: its replica, if one is kept for it.
pub type Kept<'a> = &'a dyn Fn(Entity) -> Option<&'a Replica>;

/// How a component sent to clients is written for them, and blended on one between two ticks.
#[derive(Clone, Copy)]
struct Sent {
    /// What a client is sent of it on an entity, as its owner or not, in postcard.
    sent: fn(EntityRef, bool) -> Option<Vec<u8>>,
    /// Its value part of the way from one tick's bytes to another's, if it blends.
    blend: Blend,
}

/// A component's value `t` of the way from one tick's bytes to another's, if it blends.
type Blend = fn((&[u8], &[u8]), f32) -> Option<Vec<u8>>;

/// Gives an entity a component as its bytes hold it, the entities it names mapped, or takes it off.
type Receive = fn(&mut EntityWorldMut, Option<&[u8]>, Mapping) -> Result<()>;

/// How the registry treats one component.
struct Row {
    component: TypeId,
    name: &'static str,
    feed: fn(&mut World, &mut Fnv),
    value: fn(EntityRef) -> Option<Vec<u8>>,
    receive: Receive,
    /// What a client is sent of it, as its owner or not; `None` for one never sent.
    sent: Option<Sent>,
    /// Whether a controller may set it.
    ordered: bool,
}

/// The components registered, and those whose entities are sent.
#[derive(Default)]
pub(crate) struct Registry {
    rows: Vec<Row>,
    kinds: Vec<TypeId>,
}

impl Registry {
    fn add<C: Component + Clone + Serialize + DeserializeOwned>(
        &mut self,
        (sent, receive): (Option<Sent>, Receive),
        ordered: bool,
    ) {
        let component = TypeId::of::<C>();
        if self.rows.iter().any(|r| r.component == component) {
            return;
        }
        assert!(self.rows.len() < usize::from(u8::MAX), "a component's number is a byte");
        self.rows.push(Row {
            component,
            name: std::any::type_name::<C>(),
            feed: feed::<C>,
            value: value::<C>,
            receive,
            sent,
            ordered,
        });
    }

    fn row(&self, number: u8) -> Result<&Row> {
        (self.rows.get(usize::from(number))).ok_or_else(|| Error::Snapshot(format!("there is no component {number}")))
    }

    /// The number of component `C`.
    pub fn number<C: 'static>(&self) -> Option<u8> {
        let at = (self.rows.iter()).position(|r| r.component == TypeId::of::<C>())?;
        u8::try_from(at).ok()
    }

    /// Whether a controller may set component `number`.
    pub fn ordered(&self, number: u8) -> bool {
        self.row(number).is_ok_and(|r| r.ordered)
    }

    /// Component `number`'s value on `entity`, in postcard, if it has one.
    pub fn value(&self, number: u8, entity: EntityRef) -> Option<Vec<u8>> {
        (self.row(number).ok()?.value)(entity)
    }

    /// Component `number` `t` of the way from `from` to `to`, as each is sent, if it blends.
    pub fn blend(&self, number: u8, (from, to): (&[u8], &[u8]), t: f32) -> Option<Vec<u8>> {
        (self.row(number).ok()?.sent?.blend)((from, to), t)
    }

    /// Gives `entity` component `number` as `value` holds it, each entity it names made what `map`
    /// makes of it, or takes it off (`None`).
    pub fn receive(
        &self,
        entity: &mut EntityWorldMut,
        number: u8,
        (value, map): (Option<&[u8]>, Mapping),
    ) -> Result<()> {
        (self.row(number)?.receive)(entity, value, map)
    }

    /// `entity` as its owner, or anyone else, is sent it; `None` when it is not sent at all.
    pub fn replica(&self, entity: EntityRef, owner: bool) -> Option<Replica> {
        if !self.kinds.iter().any(|&kind| entity.contains_type_id(kind)) {
            return None;
        }
        let sent = (self.rows.iter().enumerate())
            .filter_map(|(n, row)| Some((u8::try_from(n).ok()?, (row.sent?.sent)(entity, owner)?)));
        Some(sent.collect())
    }

    /// Every entity of `world` a server sends, as its owner or anyone else is sent it, each with its
    /// replica; or `None` where `kept` holds its replica as made at change tick `since` and none of
    /// the components it is sent has changed, come or gone since. Which components an entity has is
    /// its archetype's, so it is found once an archetype.
    pub fn replicas(
        &self,
        world: &World,
        owner: bool,
        kept: Option<(ChangeTick, Kept)>,
    ) -> Vec<(Entity, Option<Replica>)> {
        let components = world.components();
        let kinds: Vec<ComponentId> = (self.kinds.iter()).filter_map(|&kind| components.get_valid_id(kind)).collect();
        let rows: Vec<(u8, ComponentId, Sent)> = (self.rows.iter().enumerate())
            .filter_map(|(n, row)| {
                let id = components.get_valid_id(row.component)?;
                Some((u8::try_from(n).ok()?, id, row.sent?))
            })
            .collect();
        let now = world.read_change_tick();
        let mut sending: HashMap<ArchetypeId, Sending> = HashMap::new();
        let mut replicas = Vec::new();
        for entity in world.iter_entities() {
            let archetype = entity.archetype();
            let sent = sending.entry(archetype.id()).or_insert_with(|| {
                let has = |&&(_, id, _): &&(u8, ComponentId, Sent)| archetype.contains(id);
                (kinds.iter().any(|&kind| archetype.contains(kind))).then(|| rows.iter().filter(has).copied().collect())
            });
            let Some(sent) = sent else {
                continue;
            };
            let was = kept.and_then(|(since, kept)| Some((since, kept(entity.id())?)));
            let unchanged = was.is_some_and(|(since, was)| {
                // Changed at `since` or after: what changed in the world after the replica was made.
                let before = ChangeTick::new(since.get().wrapping_sub(1));
                let changed = |&(_, id, _): &(u8, ComponentId, Sent)| {
                    (entity.get_change_ticks_by_id(id)).is_none_or(|ticks| ticks.changed.is_newer_than(before, now))
                };
                let gone = |(number, _): &(u8, Vec<u8>)| sent.binary_search_by_key(number, |&(n, _, _)| n).is_err();
                !sent.iter().any(changed) && !was.iter().any(gone)
            });
            let replica = (!unchanged)
                .then(|| (sent.iter()).filter_map(|&(n, _, row)| Some((n, (row.sent)(entity, owner)?))).collect());
            replicas.push((entity.id(), replica));
        }
        replicas
    }

    /// A hash of a world's state: the ticks run, the last tick's events, and every registered
    /// component with its entity, in the registry's order, each after its name. The world's resources
    /// made from its level (what it collides with) are not in it: a world is started from the same
    /// level or not at all.
    pub fn fingerprint(&self, world: &mut World) -> u64 {
        let mut hash = Fnv::default();
        // Writing to a hash cannot fail, and every component serializes.
        let _ = postcard::to_io(world.resource::<Tick>(), &mut hash);
        let _ = postcard::to_io(&world.get_resource::<Events>(), &mut hash);
        for row in &self.rows {
            (row.feed)(world, &mut hash);
        }
        hash.0
    }

    /// A hash of what is registered: each component's name, in order, and whether it is sent or
    /// ordered. Two builds whose layouts differ number components differently or read them
    /// differently, so cannot talk.
    pub fn layout(&self) -> u64 {
        let mut hash = Fnv::default();
        for row in &self.rows {
            let _ = postcard::to_io(&(row.name, row.sent.is_some(), row.ordered), &mut hash);
        }
        hash.0
    }

    /// The components on `world`'s entities, its resources aside, that are not registered, by name:
    /// none, or a replay would miss what they hold.
    pub fn unregistered(&self, world: &World) -> Vec<String> {
        let resource = TypeId::of::<IsResource>();
        let mut missed: Vec<String> = Vec::new();
        for entity in world.iter_entities() {
            let Ok(components) = world.inspect_entity(entity.id()) else {
                continue;
            };
            // bevy_ecs 0.20 gives each component's ID with what is known of it; 0.19 gave the latter alone.
            let components: Vec<_> = components.map(|(_, info)| info).collect();
            if components.iter().any(|c| c.type_id() == Some(resource)) {
                continue;
            }
            for c in components {
                let name = c.name().to_string();
                let known = c.type_id().is_some_and(|t| self.rows.iter().any(|r| r.component == t));
                if !known && !missed.contains(&name) {
                    missed.push(name);
                }
            }
        }
        missed
    }
}

/// Feeds every `C` in `world` after its name, each with its entity, in the entities' order.
fn feed<C: Component + Serialize>(world: &mut World, hash: &mut Fnv) {
    let _ = postcard::to_io(std::any::type_name::<C>(), &mut *hash);
    let mut query = world.query::<(Entity, &C)>();
    let mut all: Vec<(Entity, &C)> = query.iter(world).collect();
    all.sort_by_key(|&(entity, _)| entity);
    for entity_and_component in all {
        let _ = postcard::to_io(&entity_and_component, &mut *hash);
    }
}

fn value<C: Component + Serialize>(entity: EntityRef) -> Option<Vec<u8>> {
    postcard::to_stdvec(entity.get::<C>()?).ok()
}

/// `entity`'s `C` as its owner, or anyone else, is sent it, if it has one and they are sent any.
fn sent<C: Replicated>(entity: EntityRef, owner: bool) -> Option<Vec<u8>> {
    let component = entity.get::<C>()?;
    let sent = match owner {
        true => component.to_owner(),
        false => component.to_others(),
    }?;
    // Plain data always serializes.
    postcard::to_stdvec(&sent).ok()
}

/// The `C` `t` of the way from the one `from` holds to the one `to` does, if both read and it blends.
fn blend<C: Replicated>((from, to): (&[u8], &[u8]), t: f32) -> Option<Vec<u8>> {
    let blended = read::<C>(from).ok()?.blended(&read::<C>(to).ok()?, t)?;
    postcard::to_stdvec(&blended).ok()
}

/// Gives `entity` the `C` in `value`, or takes its `C` off (`None`): a component never sent, which
/// names no entity of a server's.
fn receive<C: Component + DeserializeOwned>(
    entity: &mut EntityWorldMut,
    value: Option<&[u8]>,
    _: Mapping,
) -> Result<()> {
    match value.map(read::<C>).transpose()? {
        Some(component) => entity.insert(component),
        None => entity.remove::<C>(),
    };
    Ok(())
}

/// Gives `entity` the `C` in `value`, the entities it names mapped by `map`, or takes its `C` off:
/// when `value` is `None`, or names an entity `map` has none for.
fn receive_sent<C: Replicated>(entity: &mut EntityWorldMut, value: Option<&[u8]>, map: Mapping) -> Result<()> {
    let read = value.map(read::<C>).transpose()?;
    match read.and_then(|component| component.mapped(map)) {
        Some(component) => entity.insert(component),
        None => entity.remove::<C>(),
    };
    Ok(())
}

/// The `C` that `bytes` holds, all of them.
fn read<C: DeserializeOwned>(bytes: &[u8]) -> Result<C> {
    let why = |why: &str| Error::Snapshot(format!("{}: {why}", std::any::type_name::<C>()));
    match postcard::take_from_bytes::<C>(bytes) {
        Ok((component, [])) => Ok(component),
        Ok(_) => Err(why("bytes after it")),
        Err(e) => Err(why(&e.to_string())),
    }
}

/// Registering what a world is made of: the engine's own components when it is made
/// (`replicate::register`), then each game's.
impl Engine {
    /// Registers `C`, kept by the server alone: a tick reads or changes it, so the fingerprint covers
    /// it, but no client is sent it.
    pub fn keep<C: Component + Clone + Serialize + DeserializeOwned>(&mut self) {
        self.known::<C>();
        self.registry.add::<C>((None, receive::<C>), false);
    }

    /// Registers `C`, sent to clients as [`Replicated`] says.
    pub fn send<C: Replicated>(&mut self) {
        self.known::<C>();
        self.registry.add::<C>((Some(Sent { sent: sent::<C>, blend: blend::<C> }), receive_sent::<C>), false);
    }

    /// Registers `C`, an order: kept by the server, and set on its entity by its controller.
    pub fn order<C: Component + Clone + Serialize + DeserializeOwned>(&mut self) {
        self.known::<C>();
        self.registry.add::<C>((None, receive::<C>), true);
    }

    /// Makes `C` known to the world before any entity has one. A query made of a world it may not change
    /// (`walker::blockers`) is refused while the world has yet to hear of a component it names, and a client's world,
    /// which runs no tick, would hear of one never sent only by this: without it, a walker is predicted through the
    /// others' bodies.
    fn known<C: Component>(&mut self) {
        self.world.register_component::<C>();
    }

    /// Has a server send every entity with a `C`; an entity with none of these is the server's alone.
    pub fn send_entities_with<C: Component>(&mut self) {
        let kind = TypeId::of::<C>();
        if !self.registry.kinds.contains(&kind) {
            self.registry.kinds.push(kind);
        }
    }

    /// The number registered component `C` goes by in snapshots and orders.
    pub fn number<C: 'static>(&self) -> Option<u8> {
        self.registry.number::<C>()
    }

    /// The registered components on the world's entities, its resources aside, that are not
    /// registered, by name: none, or a replay would miss what they hold.
    pub fn unregistered(&self) -> Vec<String> {
        self.registry.unregistered(&self.world)
    }

    /// A hash of what is registered, in order: the same on two engines that number and read their
    /// components alike, as a server and its clients must.
    pub fn layout(&self) -> u64 {
        self.registry.layout()
    }
}
