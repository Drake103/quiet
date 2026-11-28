//! A [`Serving`]: a [`Host`] on a thread of its own, listening, running its ticks 30 times a second and sending
//! their snapshots until it is ended. A hosting window joins it as any client does, over the machine's own
//! network, so a frame never waits for a tick; the dedicated server is one and nothing else.
//!
//! From k23, `crates/server/src/lib.rs` (`Serving`, `serve`), commit 285263c. Changed: no demo is written out at
//! the end; a socket that fails ends the thread with its error, where k23's socket counted what it dropped; and
//! [`Serving::ask`] brings an answer back from the host, where k23's window could only tell it things.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::host::Host;

/// A millisecond's sleep between a served host's turns: packets wait at most that, and a tick runs within it of
/// when it is due.
const NAP: Duration = Duration::from_millis(1);
/// How long [`Serving::ask`] waits for the host's answer: a tick takes a few milliseconds, a turn one more.
const ANSWER_WITHIN: Duration = Duration::from_secs(2);
/// Why a host served ends when whoever held it let go without saying.
const DROPPED: &str = "the host ended";

/// What is asked of the host served on its thread: a change to make to it between ticks, or to end, saying why.
enum Asked {
    Change(Box<dyn FnOnce(&mut Host) + Send>),
    End(String),
}

/// A [`Host`] served on a thread of its own until it is ended or dropped. What its holder has to say to it goes as
/// a [`Serving::change`], made between ticks; what the host says of who came and went comes back as
/// [`Serving::said`].
pub struct Serving {
    thread: Option<JoinHandle<io::Result<()>>>,
    asked: Sender<Asked>,
    said: Receiver<String>,
    address: SocketAddr,
    players: Arc<AtomicUsize>,
}

impl Serving {
    /// Serves `host` from a thread of its own, from now until [`Serving::end`] or it is dropped.
    pub fn spawn(host: Host) -> io::Result<Serving> {
        let address = host.address()?;
        let (asked, asks) = mpsc::channel();
        let (says, said) = mpsc::channel();
        let players = Arc::new(AtomicUsize::new(host.players()));
        let counted = Arc::clone(&players);
        let thread =
            std::thread::Builder::new().name("quiet host".into()).spawn(move || serve(host, (asks, says), &counted))?;
        Ok(Serving { thread: Some(thread), asked, said, address, players })
    }

    /// The address it serves on.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// How many play, as of its last turn ([`Host::players`]).
    pub fn players(&self) -> usize {
        self.players.load(Ordering::Relaxed)
    }

    /// Has the host make `change` to itself between its ticks, in its turn; nothing once it has ended.
    pub fn change(&self, change: impl FnOnce(&mut Host) + Send + 'static) {
        let _ = self.asked.send(Asked::Change(Box::new(change)));
    }

    /// What `question` makes of the host between its ticks, waited for; an error if the host has ended or does not
    /// answer in [`ANSWER_WITHIN`].
    pub fn ask<T: Send + 'static>(&self, question: impl FnOnce(&mut Host) -> T + Send + 'static) -> io::Result<T> {
        let (answers, answer) = mpsc::channel();
        self.change(move |host| {
            let _ = answers.send(question(host));
        });
        answer.recv_timeout(ANSWER_WITHIN).map_err(|_| io::Error::other("the host did not answer"))
    }

    /// What the host said since: who came and went.
    pub fn said(&mut self) -> Vec<String> {
        self.said.try_iter().collect()
    }

    /// Ends serving, telling its clients `why`: what the thread's end came to. Done once; again, nothing.
    pub fn end(&mut self, why: &str) -> io::Result<()> {
        let Some(thread) = self.thread.take() else {
            return Ok(());
        };
        let _ = self.asked.send(Asked::End(why.to_owned()));
        thread.join().map_err(|_| io::Error::other("the host's thread panicked"))?
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        let _ = self.end(DROPPED);
    }
}

/// Serves `host` until asked to end: each turn takes what came, makes the changes asked, runs the ticks due and
/// naps [`NAP`]; what the host says goes up `says`, and how many play into `players`. Ended, it tells its clients
/// why.
fn serve(mut host: Host, (asks, says): (Receiver<Asked>, Sender<String>), players: &AtomicUsize) -> io::Result<()> {
    let mut last = Instant::now();
    loop {
        let now = Instant::now();
        for line in host.listen()? {
            let _ = says.send(line);
        }
        let why = loop {
            match asks.try_recv() {
                Ok(Asked::Change(change)) => change(&mut host),
                Ok(Asked::End(why)) => break Some(why),
                Err(TryRecvError::Empty) => break None,
                Err(TryRecvError::Disconnected) => break Some(DROPPED.to_owned()),
            }
        };
        if let Some(why) = why {
            return host.end(&why);
        }
        for line in host.advance(now - last)? {
            let _ = says.send(line);
        }
        last = now;
        players.store(host.players(), Ordering::Relaxed);
        std::thread::sleep(NAP);
    }
}
