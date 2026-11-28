//! `quiet-server`: the valley hosted over UDP
//! ([ADR 0016](../../../docs/adr/0016-one-valley-for-both-ends-hosted-by-k23s-host.md),
//! [server](../../../docs/specs/server.md)). [`valley`] makes the world a server and each of its clients start
//! from, the same on both ends. A [`Host`] runs that world's [`Server`](quiet_net::Server) on a socket: it lets in
//! whoever of the same build asks, up to [`MOST_PLAYERS`], each as a walker at a spawn point, runs the ticks as
//! they come due, sends their snapshots, and lets go of those who leave or fall silent. A [`Serving`] is a host on
//! a thread of its own, which `quiet --host` and the dedicated server run.
//!
//! Beside them, what proves the netcode before a game is built on it: [`dummies`], walkers the server moves by a
//! seed to load its tick and its snapshots as guards will; a [`Bot`], a client with no window that walks a seeded
//! route; and the [`soak`], a served host and its bots over real UDP through faulty links, measured.
//!
//! It names no guard, squad or mode: the game's rules come with their own crates.
//!
//! The host and its thread are k23's `crates/server/src/lib.rs` at commit 285263c; each module says what of it
//! changed.

// A library returns what it found; only the binaries print.
#![warn(clippy::print_stdout, clippy::print_stderr)]

mod bot;
pub mod dummies;
mod host;
mod serving;
pub mod soak;
mod timing;
mod world;

pub use bot::Bot;
pub use dummies::{Dummy, spawn as dummies};
pub use host::{Host, PORT, Traffic};
pub use serving::Serving;
pub use timing::TickTimes;
pub use world::{MOST_PLAYERS, level, spawn, valley};
