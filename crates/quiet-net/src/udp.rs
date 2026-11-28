//! [`Socket`]: a UDP socket for a server and for a client, never blocking. The sessions do not care how packets
//! travel; this is how they travel between machines, one datagram a packet. What arrives is whatever anyone sent:
//! the sessions read it as untrusted.
//!
//! A driver's loop: [`drain`](Socket::drain) every datagram waiting and hand each in, run, [`send`](Socket::send)
//! what comes out, sleep a millisecond or until the next tick, again.
//!
//! From berlin, `crates/net/src/udp.rs`, commit 9cf07c3, as it is but for these words (berlin's spoke of its relay).

use std::io::{self, ErrorKind};
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};

/// The largest datagram UDP carries: big enough that no datagram is cut short on receipt (Windows refuses one larger
/// than the buffer outright); [`decode`](crate::wire::decode) then refuses whatever is larger than a packet.
const DATAGRAM_BYTES: usize = 65_536;

pub struct Socket {
    socket: UdpSocket,
    buffer: Vec<u8>,
}

impl Socket {
    pub fn bind(address: impl ToSocketAddrs) -> io::Result<Socket> {
        let socket = UdpSocket::bind(address)?;
        socket.set_nonblocking(true)?;
        Ok(Socket { socket, buffer: vec![0; DATAGRAM_BYTES] })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    /// Lets the socket send to the local network's broadcast address (a lobby's).
    pub fn allow_broadcast(&self) -> io::Result<()> {
        self.socket.set_broadcast(true)
    }

    /// Every datagram waiting, and who sent it.
    pub fn drain(&mut self) -> io::Result<Vec<(SocketAddr, Vec<u8>)>> {
        let mut datagrams = Vec::new();
        loop {
            match self.socket.recv_from(&mut self.buffer) {
                Ok((length, from)) => datagrams.push((from, self.buffer[..length].to_vec())),
                Err(error) if error.kind() == ErrorKind::WouldBlock => return Ok(datagrams),
                Err(error) if passing(&error) => {}
                Err(error) => return Err(error),
            }
        }
    }

    /// Sends a packet, once. A packet the system cannot take now is lost, as the network may lose it; the sessions
    /// repeat what matters.
    pub fn send(&self, to: SocketAddr, packet: &[u8]) -> io::Result<()> {
        match self.socket.send_to(packet, to) {
            Ok(_) => Ok(()),
            Err(error) if error.kind() == ErrorKind::WouldBlock || passing(&error) => Ok(()),
            Err(error) => Err(error),
        }
    }
}

/// Errors that say something about one packet or one peer, not the socket. Windows reports a peer's closed port (an
/// ICMP "port unreachable" for an earlier packet) as a reset of the next receive.
fn passing(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::ConnectionReset | ErrorKind::ConnectionRefused | ErrorKind::Interrupted)
}
