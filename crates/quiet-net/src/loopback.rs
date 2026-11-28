//! A network in one process: datagrams between addresses, each delayed by a latency and up to a jitter more, so that
//! some overtake others, and lost at a rate, all drawn from a seed, so that a test under latency and loss goes the
//! same way every time it runs.
//!
//! From k23, `crates/net/src/loopback.rs`, commit 285263c. Changed: its draws are berlin's SplitMix64 (`random.rs`),
//! where k23's were its cache crate's.

use std::net::SocketAddr;
use std::time::Duration;

use crate::random::Random;
use crate::wire::MAX_PACKET_BYTES;

/// Datagrams in flight between addresses, and the time.
pub struct Loopback {
    now: Duration,
    /// Each way.
    pub latency: Duration,
    /// At most this much more, evenly.
    pub jitter: Duration,
    /// The share of datagrams lost, 0 to 1.
    pub loss: f64,
    random: Random,
    flying: Vec<Datagram>,
    sent: u64,
}

struct Datagram {
    at: Duration,
    order: u64,
    from: SocketAddr,
    to: SocketAddr,
    bytes: Vec<u8>,
}

impl Loopback {
    pub fn new(latency: Duration, jitter: Duration, loss: f64, seed: u64) -> Loopback {
        Loopback { now: Duration::ZERO, latency, jitter, loss, random: Random::new(seed), flying: Vec::new(), sent: 0 }
    }

    /// The address of a socket here, by number.
    pub fn address(port: u16) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], port))
    }

    /// Sends `bytes` from `from` to `to`; lost at the network's rate, and dropped if longer than
    /// [`MAX_PACKET_BYTES`], as a path would drop what it cannot carry whole.
    pub fn send(&mut self, from: SocketAddr, to: SocketAddr, bytes: Vec<u8>) {
        let lost = self.random.unit() < self.loss;
        let late = self.jitter.mul_f64(self.random.unit());
        if lost || bytes.len() > MAX_PACKET_BYTES {
            return;
        }
        self.sent += 1;
        self.flying.push(Datagram { at: self.now + self.latency + late, order: self.sent, from, to, bytes });
    }

    /// Lets time go on by `by`.
    pub fn advance(&mut self, by: Duration) {
        self.now += by;
    }

    /// The datagrams that have reached `at` by now, in the order they arrived, and who sent each.
    pub fn receive(&mut self, at: SocketAddr) -> Vec<(SocketAddr, Vec<u8>)> {
        let (mut arrived, flying): (Vec<Datagram>, Vec<Datagram>) =
            (self.flying.drain(..)).partition(|d| d.to == at && d.at <= self.now);
        self.flying = flying;
        arrived.sort_by_key(|d| (d.at, d.order));
        arrived.into_iter().map(|d| (d.from, d.bytes)).collect()
    }
}
