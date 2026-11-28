//! What crosses the network: what a client sends its server ([`ToServer`]: a [`Hello`] to join, its [`Commands`], a
//! goodbye) and what the server sends back ([`ToClient`]: [`Snapshot`]s, or why it was not let in), each one packet
//! in postcard of at most [`MAX_PACKET_BYTES`], under any path's MTU and so never fragmented. What is read from the
//! network is untrusted: anything but exactly one whole packet of its kind, every list within its bound, decodes to
//! nothing, and is dropped ([`decode`]).
//!
//! From k23, `crates/net/src/wire.rs`, commit 285263c. Changed: a [`Command`] carries the engine's command as Quiet
//! has it (two movement axes, the buttons as bits; no fire, trigger, stance or vault); an [`Event`] is the engine's
//! one shape, where k23's was an enum of its shooter's events; every list has a `MAX_*` bound and every tick a
//! ceiling ([`MAX_TICK`]), checked as a packet is read, where k23 relied on the packet's length alone; the build
//! ([`build`]) covers the code too ([`BUILD`], berlin's); the protocol starts again at 1.

use std::f32::consts::TAU;

use bevy_ecs::prelude::Entity;
use glam::{Vec2, Vec3};
use quiet_engine::{Buttons, Engine, Fnv, MAX_PITCH, Replica, UserCommand, View};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// The most bytes a packet holds: under any path's MTU, so a datagram is never fragmented.
pub const MAX_PACKET_BYTES: usize = 1200;
/// The version of what crosses the network, raised whenever a packet's layout changes: a server and a client that
/// speak another refuse each other. How components are numbered and read is the registry's, checked with the build
/// ([`build`]). 1: k23's protocol 44 with Quiet's command and event.
pub const PROTOCOL_VERSION: u32 = 1;
/// This build of the simulation and the wire: a hash of the engine's sources, this crate's and the lock file, made
/// by `build.rs`. Only the same build plays together ([`build`]).
pub const BUILD: u64 = include!(concat!(env!("OUT_DIR"), "/build.txt"));
/// How many commands each of a client's packets carries, the newest last: a command is lost only when this many
/// packets in a row are. Counted in packets, so k23's 4 stands at 30 Hz, where it is 133 ms of commands (k23: 62 ms).
pub const REPEATED: u64 = MAX_COMMANDS as u64;
/// The most commands a packet may carry: what a client sends ([`REPEATED`]).
pub const MAX_COMMANDS: usize = 4;
/// The most orders a command may carry, and the most bytes they may hold together: four commands of them fit a
/// packet with room to spare.
pub const MAX_ORDERS: usize = 8;
pub const MAX_ORDERS_BYTES: usize = 200;
/// The most bytes of a player's name in a hello.
pub const MAX_NAME_BYTES: usize = 64;
/// The most bytes of why a server refused or let go.
pub const MAX_REASON_BYTES: usize = 256;
/// The most events a snapshot tells, and the most bytes of an event's value: a bigger one is never told.
pub const MAX_TOLD: usize = 32;
pub const MAX_EVENT_BYTES: usize = 256;
/// The most entities a snapshot removes (a byte each at least) and changes (two bytes each at least), and the most
/// components of one entity it changes (a component's number is a byte).
pub const MAX_REMOVED: usize = MAX_PACKET_BYTES;
pub const MAX_CHANGED: usize = MAX_PACKET_BYTES / 2;
pub const MAX_COMPONENTS: usize = 255;
/// The last tick a packet may name: 2⁴⁰, a thousand years of ticks. Sums of ticks read from the network cannot
/// overflow below it.
pub const MAX_TICK: u64 = 1 << 40;
/// An angle's step on the wire: 1/65536 of a turn, in radians.
const ANGLE: f32 = TAU / 65536.0;
/// A movement axis' step on the wire: 1/127.
const AXIS: f32 = 127.0;

/// A packet of one of the two kinds, which says whether every list it holds is within its bound.
pub trait Packet: DeserializeOwned {
    fn bounded(&self) -> bool;
}

/// What a client sends its server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToServer {
    /// Asking to join, until a snapshot comes. First, so that a client of another protocol is still read this far
    /// and told.
    Hello(Hello),
    Commands(Commands),
    /// Leaving, from the session that joined.
    Bye {
        session: u64,
    },
}

/// A client asking to join: the protocol it speaks, its build ([`build`]), which must be its server's, the session
/// it picked, which every packet it sends after carries (a packet from its address without it is not its), and what
/// its player is called, as typed, for its host to show as it will. The protocol first: a hello of any protocol
/// begins with it ([`asked_protocol`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
    pub build: u64,
    pub session: u64,
    pub name: String,
}

/// What a server sends a client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToClient {
    Snapshot(Snapshot),
    /// Not let in, or let go once in, and why.
    Refused(String),
}

/// What an end must have built and loaded to talk to another: this build of the code ([`BUILD`]), its engine's
/// registry (`Engine::layout`) and `content`, a hash of what both ends load besides the code, a level and a game's
/// data, which the host makes.
pub fn build(engine: &Engine, content: u64) -> u64 {
    build_of(BUILD, engine.layout(), content)
}

/// [`build`], of the code `code`, a registry's `layout` and `content`.
fn build_of(code: u64, layout: u64, content: u64) -> u64 {
    let mut hash = Fnv::default();
    // Writing to a hash cannot fail.
    let _ = postcard::to_io(&(code, layout, content), &mut hash);
    hash.0
}

/// What a client sends each of its ticks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Commands {
    /// The session it joined with.
    pub session: u64,
    /// The newest snapshot it holds, by its tick: what the server's next is a change to.
    pub ack: Option<u64>,
    /// The tick the first command is for; each after it is for the tick after.
    pub first: u64,
    pub commands: Vec<Command>,
}

/// A [`UserCommand`] as sent: quantized, so that the client predicts with the very numbers its server runs. View
/// angles in 1/65536 of a turn, movement axes in 1/127, its buttons, what it saw as how many ticks before the tick
/// the command is for; and the controller's orders, a game's components it sets on its entity
/// (`Engine::take_order`), by number, in postcard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Command {
    yaw: u16,
    pitch: i16,
    movement: [i8; 2],
    buttons: u32,
    behind: u8,
    pub orders: Replica,
}

impl Command {
    /// `command` for tick `tick`, quantized, with `orders`; a world seen more than 255 ticks before is 255 before.
    pub fn new(command: &UserCommand, orders: Replica, tick: u64) -> Command {
        let command = command.sanitized();
        let behind = command.seen.map_or(0, |seen| tick.saturating_sub(seen));
        Command {
            yaw: yaw(command.view.yaw),
            pitch: pitch(command.view.pitch),
            movement: command.movement.to_array().map(axis),
            buttons: command.buttons.0,
            behind: u8::try_from(behind).unwrap_or(u8::MAX),
            orders,
        }
    }

    /// The command for tick `tick`, as both a client and its server run it.
    pub fn command(&self, tick: u64) -> UserCommand {
        UserCommand {
            view: View { yaw: f32::from(self.yaw) * ANGLE, pitch: f32::from(self.pitch) * ANGLE },
            movement: Vec2::from_array(self.movement.map(|axis| f32::from(axis) / AXIS)),
            buttons: Buttons(self.buttons),
            seen: Some(tick.saturating_sub(u64::from(self.behind))),
        }
    }

    /// Whether its orders are within [`MAX_ORDERS`] and [`MAX_ORDERS_BYTES`].
    fn bounded(&self) -> bool {
        orders_bounded(&self.orders)
    }
}

/// Whether `orders` are few and small enough for a command to carry.
pub(crate) fn orders_bounded(orders: &Replica) -> bool {
    orders.len() <= MAX_ORDERS && orders.iter().map(|(_, value)| value.len()).sum::<usize>() <= MAX_ORDERS_BYTES
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a whole number of steps, wrapped into 0..65536"
)]
fn yaw(radians: f32) -> u16 {
    (radians / ANGLE).round().rem_euclid(65536.0) as u16
}

#[expect(clippy::cast_possible_truncation, reason = "within ±MAX_PITCH, ±16164 steps")]
fn pitch(radians: f32) -> i16 {
    (radians.clamp(-MAX_PITCH, MAX_PITCH) / ANGLE).round() as i16
}

#[expect(clippy::cast_possible_truncation, reason = "within −1 to 1, ±127 steps")]
fn axis(axis: f32) -> i8 {
    (axis.clamp(-1.0, 1.0) * AXIS).round() as i8
}

/// What a server sends a client after each tick: how the world it may see changed since a state it said it holds,
/// as far as a packet's room allows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// How many ticks the server had run when it made it.
    pub tick: u64,
    /// The snapshot this changes, by its tick, one the client said it holds; `None`, nothing.
    pub baseline: Option<u64>,
    /// The client's own entity, by its network ID.
    pub you: Option<u64>,
    /// The newest command the server had from the client, by the tick it is for, and how many ticks before that
    /// tick it came: below 0, too late to run.
    pub heard: Option<(u64, i32)>,
    /// What ticks did that the client has not yet acknowledged a snapshot telling it of, the oldest first.
    pub told: Vec<Told>,
    /// Entities gone, by network ID.
    pub removed: Vec<u64>,
    pub changed: Vec<Record>,
}

/// An entity's components changed, by its network ID, each by its number in the engine's list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub entity: u64,
    pub components: Vec<(u8, Change)>,
}

/// How a component changed: given anew, whole; changed from what the state it is sent against holds, its first
/// `front` bytes and its last `back` kept and `between` put between them; or taken off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    Given(Vec<u8>),
    Spliced { front: u32, back: u32, between: Vec<u8> },
    Taken,
}

/// Something a tick did, told by the server: numbered in the order it told them, so that a client takes each once,
/// and the tick it happened in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Told {
    pub number: u64,
    pub tick: u64,
    pub event: Event,
}

/// A tick's event, as `quiet_engine::Event` with its entity by network ID.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub kind: u16,
    pub entity: Option<u64>,
    pub at: Vec3,
    pub reach: f32,
    pub value: Vec<u8>,
}

impl Event {
    /// The engine's `event` as told, its entity by its network ID ([`id`]).
    pub fn new(event: &quiet_engine::Event) -> Event {
        Event {
            kind: event.kind,
            entity: event.entity.map(id),
            at: event.at,
            reach: event.reach,
            value: event.value.clone(),
        }
    }

    /// The event as a client's world has it, its entity what `entity` makes of its network ID.
    pub fn heard(&self, entity: impl Fn(u64) -> Option<Entity>) -> quiet_engine::Event {
        quiet_engine::Event {
            kind: self.kind,
            entity: self.entity.and_then(entity),
            at: self.at,
            reach: self.reach,
            value: self.value.clone(),
        }
    }
}

/// An entity's network ID: the server's entity, its index in the low 32 bits and its generation above.
/// `Entity::to_bits` keeps the index inverted, which made a world's first entities five bytes as varints; turned
/// back, they are two.
pub fn id(entity: Entity) -> u64 {
    entity.to_bits() ^ u64::from(u32::MAX)
}

/// The server's entity a network ID names, if any can be: what a host does to its world for a client that names an
/// entity by its ID.
pub fn entity(id: u64) -> Option<Entity> {
    Entity::try_from_bits(id ^ u64::from(u32::MAX))
}

impl Packet for ToServer {
    fn bounded(&self) -> bool {
        match self {
            ToServer::Hello(hello) => hello.name.len() <= MAX_NAME_BYTES,
            ToServer::Commands(packet) => {
                packet.commands.len() <= MAX_COMMANDS
                    && packet.first <= MAX_TICK
                    && packet.ack.is_none_or(|ack| ack <= MAX_TICK)
                    && packet.commands.iter().all(Command::bounded)
            }
            ToServer::Bye { .. } => true,
        }
    }
}

impl Packet for ToClient {
    fn bounded(&self) -> bool {
        match self {
            ToClient::Snapshot(snapshot) => {
                let ticks = [Some(snapshot.tick), snapshot.baseline, snapshot.heard.map(|(tick, _)| tick)];
                ticks.iter().flatten().all(|&tick| tick <= MAX_TICK)
                    && snapshot.told.len() <= MAX_TOLD
                    && snapshot.told.iter().all(|t| t.tick <= MAX_TICK && t.event.value.len() <= MAX_EVENT_BYTES)
                    && snapshot.removed.len() <= MAX_REMOVED
                    && snapshot.changed.len() <= MAX_CHANGED
                    && snapshot.changed.iter().all(|record| record.components.len() <= MAX_COMPONENTS)
            }
            ToClient::Refused(why) => why.len() <= MAX_REASON_BYTES,
        }
    }
}

/// `text`, cut at the last whole character within `most` bytes.
pub(crate) fn clipped(text: &str, most: usize) -> &str {
    let mut end = text.len().min(most);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// `packet`'s bytes.
pub fn encode<T: Serialize>(packet: &T) -> Vec<u8> {
    postcard::to_stdvec(packet).expect("plain data serializes")
}

/// The protocol a packet that is a hello of any protocol asks in: a hello is the first of what a client sends
/// ([`ToServer`]), and its protocol its first field, however the rest of it is shaped. `None` for a packet that does
/// not begin so.
pub(crate) fn asked_protocol(bytes: &[u8]) -> Option<u32> {
    match postcard::take_from_bytes::<(u32, u32)>(bytes) {
        Ok(((0, protocol), _)) if bytes.len() <= MAX_PACKET_BYTES => Some(protocol),
        _ => None,
    }
}

/// The packet `bytes` hold, if they are exactly one, no longer than [`MAX_PACKET_BYTES`], every list in it within
/// its bound.
pub fn decode<T: Packet>(bytes: &[u8]) -> Option<T> {
    if bytes.len() > MAX_PACKET_BYTES {
        return None;
    }
    match postcard::take_from_bytes::<T>(bytes) {
        Ok((packet, [])) if packet.bounded() => Some(packet),
        _ => None,
    }
}

/// How many bytes postcard writes `n` in, as a varint.
pub(crate) fn varint(n: u64) -> usize {
    (64 - n.leading_zeros()).max(1).div_ceil(7) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command() -> UserCommand {
        UserCommand {
            view: View { yaw: -0.3, pitch: 0.2 },
            movement: Vec2::new(0.5, -1.0),
            buttons: Buttons::SPRINT.with(Buttons::CROUCH).with(Buttons::GAME),
            seen: Some(95),
        }
    }

    #[test]
    fn a_command_is_quantized_once_and_runs_the_same_on_both_sides() {
        let sent = Command::new(&command(), Replica::new(), 100);
        let run = sent.command(100);
        assert!((run.view.yaw - (TAU - 0.3)).abs() < ANGLE, "{}", run.view.yaw);
        assert!((run.view.pitch - 0.2).abs() < ANGLE);
        assert!((run.movement - Vec2::new(0.5, -1.0)).length() < 1.0 / AXIS);
        assert_eq!((run.buttons, run.seen), (command().buttons, Some(95)));
        // What the server decodes is what the client ran, bit for bit, and quantizing it again changes nothing.
        let packet = ToServer::Commands(Commands { session: 1, ack: None, first: 100, commands: vec![sent.clone()] });
        let Some(ToServer::Commands(received)) = decode::<ToServer>(&encode(&packet)) else {
            panic!("it decodes");
        };
        assert_eq!(received.commands[0].command(100), run);
        assert_eq!(Command::new(&run, Replica::new(), 100), sent);
        let far = Command::new(&command(), Replica::new(), 1000).command(1000);
        assert_eq!(far.seen, Some(1000 - 255));
    }

    #[test]
    fn only_a_whole_packet_decodes() {
        let packet = ToServer::Commands(Commands {
            session: 5,
            ack: Some(7),
            first: 8,
            commands: vec![Command::new(&command(), vec![(3, vec![1, 2])], 8)],
        });
        let bytes = encode(&packet);
        assert_eq!(decode::<ToServer>(&bytes), Some(packet));
        assert_eq!(decode::<ToServer>(&bytes[..bytes.len() - 1]), None);
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(decode::<ToServer>(&longer), None);
        assert_eq!(decode::<ToServer>(&[0xff; MAX_PACKET_BYTES + 1]), None);
        assert_eq!(decode::<ToClient>(&[0xff; 40]), None);
    }

    /// Each list a packet holds past its bound, and each tick past the last, makes the packet no packet, though it
    /// is whole and fits.
    #[test]
    fn a_packet_with_a_list_past_its_bound_or_a_tick_past_the_last_is_no_packet() {
        let plain = Command::new(&command(), Replica::new(), 8);
        let commands = |first, ack, commands| ToServer::Commands(Commands { session: 5, ack, first, commands });
        let ordered = |orders| Command { orders, ..plain.clone() };
        let hello = |name: String| ToServer::Hello(Hello { protocol: PROTOCOL_VERSION, build: 1, session: 2, name });
        let to_server = [
            (commands(8, None, vec![plain.clone(); MAX_COMMANDS]), true),
            (commands(8, None, vec![plain.clone(); MAX_COMMANDS + 1]), false),
            (commands(MAX_TICK + 1, None, vec![plain.clone()]), false),
            (commands(8, Some(u64::MAX), vec![plain.clone()]), false),
            (commands(8, None, vec![ordered(vec![(0, vec![0; MAX_ORDERS_BYTES])])]), true),
            (commands(8, None, vec![ordered(vec![(0, vec![0; MAX_ORDERS_BYTES + 1])])]), false),
            (commands(8, None, vec![ordered(vec![(0, Vec::new()); MAX_ORDERS + 1])]), false),
            (hello("n".repeat(MAX_NAME_BYTES)), true),
            (hello("n".repeat(MAX_NAME_BYTES + 1)), false),
        ];
        for (packet, good) in to_server {
            let bytes = encode(&packet);
            assert!(bytes.len() <= MAX_PACKET_BYTES);
            assert_eq!(decode::<ToServer>(&bytes).is_some(), good, "{packet:?}");
        }
        let snapshot = Snapshot {
            tick: 9,
            baseline: Some(8),
            you: None,
            heard: Some((10, 1)),
            told: Vec::new(),
            removed: Vec::new(),
            changed: Vec::new(),
        };
        let told = |value: Vec<u8>, tick| Told {
            number: 0,
            tick,
            event: Event { kind: 1, entity: None, at: Vec3::ZERO, reach: 1.0, value },
        };
        let to_client = [
            (ToClient::Snapshot(snapshot.clone()), true),
            (ToClient::Snapshot(Snapshot { tick: MAX_TICK + 1, ..snapshot.clone() }), false),
            (ToClient::Snapshot(Snapshot { baseline: Some(u64::MAX), ..snapshot.clone() }), false),
            (ToClient::Snapshot(Snapshot { heard: Some((u64::MAX, 0)), ..snapshot.clone() }), false),
            (ToClient::Snapshot(Snapshot { told: vec![told(vec![0; MAX_EVENT_BYTES], 9)], ..snapshot.clone() }), true),
            (
                ToClient::Snapshot(Snapshot { told: vec![told(vec![0; MAX_EVENT_BYTES + 1], 9)], ..snapshot.clone() }),
                false,
            ),
            (ToClient::Snapshot(Snapshot { told: vec![told(Vec::new(), u64::MAX)], ..snapshot.clone() }), false),
            (ToClient::Snapshot(Snapshot { told: vec![told(Vec::new(), 9); MAX_TOLD + 1], ..snapshot.clone() }), false),
            (ToClient::Snapshot(Snapshot { removed: vec![1; MAX_CHANGED + 1], ..snapshot.clone() }), true),
            (ToClient::Refused("n".repeat(MAX_REASON_BYTES)), true),
            (ToClient::Refused("n".repeat(MAX_REASON_BYTES + 1)), false),
        ];
        for (packet, good) in to_client {
            let bytes = encode(&packet);
            assert!(bytes.len() <= MAX_PACKET_BYTES, "{}", bytes.len());
            assert_eq!(decode::<ToClient>(&bytes).is_some(), good, "{packet:?}");
        }
    }

    /// The fullest commands a client can send, every number at its longest, fit a packet.
    #[test]
    fn the_fullest_commands_fit_a_packet() {
        let orders: Replica =
            (0..MAX_ORDERS).map(|n| (255, vec![0xff; if n == 0 { MAX_ORDERS_BYTES } else { 0 }])).collect();
        let full =
            Command { yaw: u16::MAX, pitch: i16::MIN, movement: [-127; 2], buttons: u32::MAX, behind: 255, orders };
        assert!(full.bounded());
        let packet = ToServer::Commands(Commands {
            session: u64::MAX,
            ack: Some(MAX_TICK),
            first: MAX_TICK,
            commands: vec![full; MAX_COMMANDS],
        });
        let bytes = encode(&packet);
        assert!(bytes.len() <= MAX_PACKET_BYTES, "{} bytes", bytes.len());
        assert!(decode::<ToServer>(&bytes).is_some());
    }

    #[test]
    fn a_build_is_its_code_its_registry_and_what_it_loaded() {
        let engine = Engine::new();
        assert_eq!(build(&engine, 7), build_of(BUILD, engine.layout(), 7));
        let same = build_of(1, 2, 3);
        assert_eq!(same, build_of(1, 2, 3));
        for other in [build_of(9, 2, 3), build_of(1, 9, 3), build_of(1, 2, 9)] {
            assert_ne!(same, other);
        }
    }

    #[test]
    fn text_is_clipped_at_a_whole_character() {
        assert_eq!(clipped("abc", 8), "abc");
        assert_eq!(clipped("abc", 2), "ab");
        assert_eq!(clipped("aé", 2), "a", "é is two bytes");
        assert_eq!(clipped("é", 0), "");
    }

    #[test]
    fn a_varint_is_as_long_as_postcard_writes_it() {
        for n in [0, 1, 127, 128, 16_383, 16_384, u64::from(u32::MAX), u64::MAX] {
            assert_eq!(varint(n), encode(&n).len(), "{n}");
        }
    }
}
