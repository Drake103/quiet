//! A [`Connection`]: a client's socket on a thread of its own, which stamps each packet with when it arrived. The
//! game's thread, which may draw a frame only every 16 ms, never decides when a packet arrived
//! (`docs/guidelines/coding.md#the-network`).
//!
//! From berlin, `crates/net/src/client.rs` (`Connection`, `carry`), commit 9cf07c3. Changed: the far end is a
//! server, not berlin's relay; berlin's lockstep `Client`, which stepped its simulation through one, is not copied.

use std::io;
use std::net::SocketAddr;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use crate::fault::{Line, Link};
use crate::udp::Socket;

/// The longest the connection's thread sleeps between looks at its socket.
const NAP: Duration = Duration::from_millis(1);

/// A packet from the server and when it arrived, or why the connection stopped.
type Arrival = io::Result<(Duration, Vec<u8>)>;

/// A socket to a server, on its own thread. The thread looks at the socket every millisecond and stamps every packet
/// taken at one look with the same time; the game's thread then takes the packets with their own times. Optionally a
/// faulty [`Link`] each way stands between the socket and the game.
pub struct Connection {
    epoch: Instant,
    /// Behind a lock only so that a connection can be shared between threads, as a Bevy resource is.
    received: Mutex<Receiver<Arrival>>,
    outgoing: Sender<Vec<u8>>,
}

impl Connection {
    /// Opens a socket to `server`, its packets each way through `link`, whose faults `seed` draws.
    /// `Link::steady(0)` passes everything through at once.
    pub fn open(server: SocketAddr, link: Link, seed: u64) -> io::Result<Connection> {
        let any = if server.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
        let socket = Socket::bind(any)?;
        let epoch = Instant::now();
        let (received_in, received) = mpsc::channel();
        let (outgoing, outgoing_out) = mpsc::channel();
        let lines = (Line::new(link, seed), Line::new(link, seed ^ u64::MAX));
        thread::Builder::new()
            .name("quiet connection".into())
            .spawn(move || carry(socket, server, epoch, lines, &outgoing_out, &received_in))?;
        Ok(Connection { epoch, received: Mutex::new(received), outgoing })
    }

    /// The time on the connection's clock, which the stamps are on.
    pub fn now(&self) -> Duration {
        self.epoch.elapsed()
    }

    /// The packets that have arrived since the last call, each with when it arrived, in order.
    pub fn received(&self) -> io::Result<Vec<(Duration, Vec<u8>)>> {
        let received = self.received.lock().map_err(|_| io::Error::other("a thread failed holding the connection"))?;
        let mut packets = Vec::new();
        loop {
            match received.try_recv() {
                Ok(packet) => packets.push(packet?),
                Err(TryRecvError::Empty) => return Ok(packets),
                Err(TryRecvError::Disconnected) => {
                    return Err(io::Error::other("the connection's thread stopped"));
                }
            }
        }
    }

    /// Sends a packet to the server within the millisecond.
    pub fn send(&self, packet: Vec<u8>) {
        // A send fails only once the thread has stopped, which `received` reports.
        let _ = self.outgoing.send(packet);
    }
}

/// The connection's thread: moves packets between the socket, the links and the channels until the [`Connection`]
/// is dropped, or the socket fails.
fn carry(
    mut socket: Socket,
    server: SocketAddr,
    epoch: Instant,
    (mut up, mut down): (Line<Vec<u8>>, Line<Vec<u8>>),
    outgoing: &Receiver<Vec<u8>>,
    received: &Sender<Arrival>,
) {
    loop {
        let now = epoch.elapsed();
        loop {
            match outgoing.try_recv() {
                Ok(packet) => up.send(now, packet),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let carried = (|| {
            for packet in up.arrived(now) {
                socket.send(server, &packet)?;
            }
            for (from, packet) in socket.drain()? {
                if from == server {
                    down.send(now, packet);
                }
            }
            Ok(())
        })();
        if let Err(error) = carried {
            let _ = received.send(Err(error));
            return;
        }
        for packet in down.arrived(now) {
            if received.send(Ok((now, packet))).is_err() {
                return;
            }
        }
        thread::sleep(NAP);
    }
}
