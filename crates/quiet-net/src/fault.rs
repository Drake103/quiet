//! Network faults, made on purpose: a [`Link`] delays, jitters, loses and duplicates packets, each drawn from a
//! seeded generator so that a run repeats; a [`Line`] carries packets through one. A client can put its real socket
//! through two ([`Connection`](crate::Connection)), to play over a bad network on one machine.
//!
//! From berlin, `crates/net/src/fault.rs`, commit 9cf07c3, as it is: its `Random` is this crate's copy
//! (`random.rs`), and these words no longer speak of berlin's lockstep tests and programs.

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;
use std::str::FromStr;
use std::time::Duration;

use crate::random::Random;

/// One direction of a connection, as faulty as asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub latency: Duration,
    /// Each packet waits a further random time up to this: packets overtake one another.
    pub jitter: Duration,
    /// Packets lost, per thousand.
    pub loss: u64,
    /// Packets delivered twice, per thousand.
    pub duplicate: u64,
}

impl Link {
    /// A link that only delays, by `millis`.
    pub const fn steady(millis: u64) -> Link {
        Link { latency: Duration::from_millis(millis), jitter: Duration::ZERO, loss: 0, duplicate: 0 }
    }

    /// What becomes of one packet sent: after how long each copy of it arrives. None if it is lost, two
    /// if it is duplicated.
    pub fn delays(&self, random: &mut Random) -> Vec<Duration> {
        if random.below(1000) < self.loss {
            return Vec::new();
        }
        let copies = if random.below(1000) < self.duplicate { 2 } else { 1 };
        let jitter = u64::try_from(self.jitter.as_micros()).expect("a jitter under 500,000 years");
        (0..copies).map(|_| self.latency + Duration::from_micros(random.below(jitter + 1))).collect()
    }
}

/// `latency/jitter/loss/duplicate`: milliseconds, milliseconds, per thousand, per thousand. `30/10/50/5`
/// is 30 ms plus up to 10 ms, 5% lost, 0.5% twice; the trailing parts may be left out.
impl FromStr for Link {
    type Err = String;

    fn from_str(text: &str) -> Result<Link, String> {
        let parts: Vec<&str> = text.split('/').collect();
        if parts.len() > 4 {
            return Err(format!("{text:?}: at most latency/jitter/loss/duplicate"));
        }
        let mut numbers = [0u64; 4];
        for (number, part) in numbers.iter_mut().zip(&parts) {
            *number = part.parse().map_err(|error| format!("{text:?}: {part:?} {error}"))?;
        }
        let [latency, jitter, loss, duplicate] = numbers;
        if loss > 1000 || duplicate > 1000 {
            return Err(format!("{text:?}: loss and duplication are per thousand"));
        }
        Ok(Link { latency: Duration::from_millis(latency), jitter: Duration::from_millis(jitter), loss, duplicate })
    }
}

/// What a line has carried.
#[derive(Clone, Copy, Default, Debug)]
pub struct Stats {
    pub sent: u64,
    pub lost: u64,
    pub duplicated: u64,
    /// Packets delivered after one sent later.
    pub reordered: u64,
}

/// Packets through a [`Link`]: each sent at a time, each arriving when the link says.
pub struct Line<T> {
    link: Link,
    random: Random,
    in_flight: BinaryHeap<Reverse<InFlight<T>>>,
    sequence: u64,
    delivered: u64,
    pub stats: Stats,
}

struct InFlight<T> {
    at: Duration,
    sequence: u64,
    packet: T,
}

impl<T: Clone> Line<T> {
    pub fn new(link: Link, seed: u64) -> Line<T> {
        Line {
            link,
            random: Random::new(seed),
            in_flight: BinaryHeap::new(),
            sequence: 0,
            delivered: 0,
            stats: Stats::default(),
        }
    }

    pub fn send(&mut self, now: Duration, packet: T) {
        self.stats.sent += 1;
        let delays = self.link.delays(&mut self.random);
        match delays.len() {
            0 => self.stats.lost += 1,
            2 => self.stats.duplicated += 1,
            _ => {}
        }
        for delay in delays {
            self.in_flight.push(Reverse(InFlight { at: now + delay, sequence: self.sequence, packet: packet.clone() }));
        }
        self.sequence += 1;
    }

    /// The packets arrived by `now`, in the order they arrive.
    pub fn arrived(&mut self, now: Duration) -> Vec<T> {
        let mut arrived = Vec::new();
        while self.in_flight.peek().is_some_and(|Reverse(next)| next.at <= now) {
            let Some(Reverse(next)) = self.in_flight.pop() else {
                break;
            };
            if next.sequence < self.delivered {
                self.stats.reordered += 1;
            }
            self.delivered = self.delivered.max(next.sequence);
            arrived.push(next.packet);
        }
        arrived
    }
}

/// In flight, packets are ordered by when they arrive, then by when they were sent.
impl<T> Ord for InFlight<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.at, self.sequence).cmp(&(other.at, other.sequence))
    }
}

impl<T> PartialOrd for InFlight<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> PartialEq for InFlight<T> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<T> Eq for InFlight<T> {}

#[cfg(test)]
mod tests {
    use super::*;

    fn millis(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_link_reads_from_text() {
        assert_eq!("30".parse(), Ok(Link::steady(30)));
        assert_eq!("30/10/50/5".parse(), Ok(Link { latency: millis(30), jitter: millis(10), loss: 50, duplicate: 5 }));
        for bad in ["", "x", "1/2/3/4/5", "1/2/1001", "-1"] {
            assert!(bad.parse::<Link>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_steady_line_delays_every_packet_in_order() {
        let mut line = Line::new(Link::steady(20), 1);
        line.send(millis(0), 'a');
        line.send(millis(5), 'b');
        assert!(line.arrived(millis(19)).is_empty());
        assert_eq!(line.arrived(millis(25)), ['a', 'b']);
        assert!(line.arrived(millis(100)).is_empty());
    }

    /// Over many packets, a faulty line loses and duplicates about as often as asked, delays each
    /// within its latency and jitter, and lets some overtake others; the same seed repeats it all.
    #[test]
    fn a_faulty_line_does_what_it_is_asked() {
        let link = Link { latency: millis(10), jitter: millis(20), loss: 100, duplicate: 50 };
        let run = |seed| {
            let mut line = Line::new(link, seed);
            let mut arrivals = Vec::new();
            for sent in 0..10_000u64 {
                line.send(millis(sent), sent);
                for packet in line.arrived(millis(sent)) {
                    arrivals.push((sent, packet));
                }
            }
            arrivals.extend(line.arrived(millis(20_000)).into_iter().map(|p| (20_000, p)));
            (line.stats, arrivals)
        };
        let (stats, arrivals) = run(7);
        assert!((900..1_100).contains(&stats.lost), "{stats:?}");
        assert!((380..520).contains(&stats.duplicated), "{stats:?}");
        assert!(stats.reordered > 1_000, "{stats:?}");
        assert_eq!(arrivals.len(), usize::try_from(stats.sent - stats.lost + stats.duplicated).unwrap());
        for &(at, sent) in &arrivals[..arrivals.len() - 100] {
            assert!((sent + 10..=sent + 30).contains(&at), "sent {sent}, arrived {at}");
        }
        assert_eq!(run(7).1, arrivals);
        assert_ne!(run(8).1, arrivals);
    }
}
