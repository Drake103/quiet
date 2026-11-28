//! `quiet-net`: the netcode over `quiet-engine`
//! ([ADR 0003](../../../docs/adr/0003-the-server-owns-the-world-on-k23s-netcode.md),
//! [ADR 0015](../../../docs/adr/0015-the-network-is-k23s-sessions-with-berlins-socket-and-faults.md)). One
//! authority, the [`Server`]: its engine runs the world, each tick with every client's command for that tick, and
//! after it sends each client a [`Snapshot`] of the world as that client may see it, a change to a state the client
//! said it holds, written to a packet's budget. A [`Client`]'s world is made from those snapshots alone, others
//! drawn a little behind the newest, its own entity moved ahead of them by its own commands (predicted) and put
//! back where the server had it whenever a snapshot says (reconciled).
//!
//! A client asks to join with a [`Hello`] of its protocol and build; the server's host lets it in by giving it an
//! entity, or turns it away. Either end gives the other up after [`TIMEOUT`] without a word from it.
//!
//! The sessions do no input or output and hold no thread: a server takes packets with [`Server::receive`] and
//! returns the snapshots a tick makes, and a client takes packets and returns its commands. A transport carries
//! them: a [`Socket`], the network, alone or on a [`Connection`]'s thread, which stamps each arrival and can put a
//! faulty [`Link`] each way; or a [`Loopback`], a network in one process with latency, jitter and loss from a seed,
//! for tests. What crosses the network is in [`wire`], read as untrusted: a packet that does not decode, or holds a
//! list past its bound, is dropped, never a panic.
//!
//! Which components replicate, and to whom, is the engine's to say (`quiet_engine::Replica`), not this crate's: it
//! moves bytes it does not look into. It names no game thing.
//!
//! The sessions, the wire and the loopback are k23's `crates/net` at commit 285263c; the socket, its thread, the
//! faults and the build's hash are berlin's at commit 9cf07c3. Each module says what of it changed.

// A library returns what it found; only the binaries print.
#![warn(clippy::print_stdout, clippy::print_stderr)]

mod client;
mod connection;
mod fault;
mod loopback;
mod random;
mod server;
mod state;
mod told;
mod udp;
pub mod wire;

pub use client::{Client, INTERPOLATION, MARGIN};
pub use connection::Connection;
pub use fault::{Line, Link, Stats};
pub use loopback::Loopback;
pub use random::Random;
pub use server::{AHEAD, Heard, MOVED, NEAR, Server, TIMEOUT, TOLD_FOR};
pub use state::{FAR_SHARE, KEPT};
pub use udp::Socket;
pub use wire::{
    BUILD, Change, Command, Commands, Event, Hello, MAX_PACKET_BYTES, PROTOCOL_VERSION, REPEATED, Record, Snapshot,
    ToClient, ToServer, Told, build, entity, id,
};
