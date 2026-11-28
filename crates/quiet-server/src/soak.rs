//! The soak (`docs/plans/roadmap.md`, Phase 1's done test): a [`Serving`] on this machine with its dummies, and
//! bots joined to it over real UDP, each through a faulty link, for as long as asked; then what it cost
//! ([`Measured`]), and whether that is within what Quiet allows ([`Measured::failures`]): nobody dropped, no client
//! sent more than a datagram a tick, the server's tick within [`TICK_P99_MOST`] 99 times in 100.
//!
//! After `crates/quiet-net/tests/capacity.rs` (k23's capacity test), whose staleness measure this keeps. Changed:
//! the server is on its own thread behind a socket and the clock is the machine's, where that test stepped both
//! ends over a simulated network; the world is the valley; and the clients are bots that walk routes.

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::time::{Duration, Instant};

use bevy_ecs::prelude::Entity;
use quiet_engine::{Position, TICK_RATE};
use quiet_net::{Client, Link, MAX_PACKET_BYTES};

use crate::bot::Bot;
use crate::dummies;
use crate::host::{Host, Places};
use crate::serving::Serving;

/// The most a client may be sent, bytes a second: a datagram a tick (ADR 0003 §7).
pub const DOWN_MOST: f64 = (MAX_PACKET_BYTES * TICK_RATE as usize) as f64;
/// The longest 99 ticks in 100 may take: under a third of a tick's 33.3 ms, so a host has room for its game.
pub const TICK_P99_MOST: Duration = Duration::from_millis(10);
/// How long the bots' worlds fill before how old they show others is first sampled, and how far apart the samples
/// are. One more is always taken at the end.
const SETTLING: Duration = Duration::from_secs(10);
const SAMPLE_EVERY: Duration = Duration::from_secs(5);
/// How many ticks back the host keeps where everything was, for the samples: ten seconds. The oldest a bot showed
/// anything in the ten-minute soaks was 9.7 s; what is older is counted apart.
const PLACES_KEPT: usize = 10 * TICK_RATE as usize;
/// The sleep between the bots' turns: as a window's frame, but shorter.
const NAP: Duration = Duration::from_millis(1);

/// What to run.
#[derive(Clone, Copy, Debug)]
pub struct Soak {
    /// How many bots join, at most `MOST_PLAYERS`.
    pub bots: usize,
    /// How many dummies the server moves, and how many of them stand for good.
    pub dummies: usize,
    pub still: usize,
    /// How long it runs.
    pub seconds: u64,
    /// The faults between each bot and the server, each way.
    pub link: Link,
    /// What the dummies' choices, the bots' routes and the links' faults are drawn from.
    pub seed: u64,
}

/// What a soak cost.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    /// How many bots were asked for, and how many were still in at the end, by them and by the server.
    pub bots: usize,
    pub connected: usize,
    /// How long the server ran, seconds (the time asked, and the bots' making their worlds before it), and the
    /// ticks it ran in it.
    pub seconds: f64,
    pub ticks: u64,
    /// A server tick with its snapshots, milliseconds: the mean, how much of it was the tick and how much the
    /// snapshots, what 99 in 100 were within, and the worst.
    pub tick_mean: f64,
    pub ticking: f64,
    pub snapshots: f64,
    pub tick_p99: f64,
    pub tick_worst: f64,
    /// Bytes a second the server sent a client, the mean and the most, and took from one, the mean.
    pub down_mean: f64,
    pub down_most: f64,
    pub up_mean: f64,
    /// The share of snapshots that left something for the next for want of room.
    pub cut_short: f64,
    /// Entities the server sends, and the fewest any bot held at the end.
    pub entities: usize,
    pub held_fewest: usize,
    /// How many ticks before its view tick a bot showed another entity's place as of, over every sample, bot and
    /// entity: the mean and the oldest; and the share of them it showed where the server never had them in the
    /// ticks kept: between two ticks, a snapshot having been lost, or older than all of them.
    pub stale_mean: f64,
    pub stalest: u64,
    pub unplaced: f64,
    /// Times a bot's own walker was put back elsewhere than it predicted: the mean a bot and the most; and the
    /// furthest any was put back, metres.
    pub corrections_mean: f64,
    pub corrections_most: u64,
    pub corrected: f32,
}

impl Measured {
    /// What of it is past what Quiet allows, a line each; nothing when the soak passed.
    pub fn failures(&self) -> Vec<String> {
        let mut failures = Vec::new();
        if self.connected < self.bots {
            failures.push(format!("{} of {} bots were dropped", self.bots - self.connected, self.bots));
        }
        if self.down_most > DOWN_MOST {
            failures.push(format!("a client was sent {:.0} B/s, over {DOWN_MOST:.0}", self.down_most));
        }
        let most = TICK_P99_MOST.as_secs_f64() * 1000.0;
        if self.tick_p99 > most {
            failures.push(format!("the tick's p99 was {:.2} ms, over {most:.0}", self.tick_p99));
        }
        failures
    }
}

/// A line a measure.
impl fmt::Display for Measured {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(f, "bots still connected: {} of {}", self.connected, self.bots)?;
        writeln!(
            f,
            "server tick, ms: mean {:.2} ({:.2} ticking, {:.2} snapshots), p99 {:.2}, worst {:.2} ({} ticks in {:.0} s)",
            self.tick_mean, self.ticking, self.snapshots, self.tick_p99, self.tick_worst, self.ticks, self.seconds
        )?;
        writeln!(f, "down per client, B/s: mean {:.0}, most {:.0}", self.down_mean, self.down_most)?;
        writeln!(f, "up per client, B/s: mean {:.0}", self.up_mean)?;
        writeln!(f, "snapshots cut short: {:.1}%", self.cut_short * 100.0)?;
        writeln!(f, "entities: {} sent, the fewest a bot held {}", self.entities, self.held_fewest)?;
        writeln!(
            f,
            "others shown, ticks old: mean {:.1}, oldest {} ({:.1}% between ticks or older than {} s)",
            self.stale_mean,
            self.stalest,
            self.unplaced * 100.0,
            PLACES_KEPT / TICK_RATE as usize
        )?;
        write!(
            f,
            "prediction corrections per bot: mean {:.1}, most {}, largest {:.2} m",
            self.corrections_mean, self.corrections_most, self.corrected
        )
    }
}

/// How old the bots show others, summed over the samples.
#[derive(Default)]
struct Behind {
    ticks: u64,
    shown: u64,
    oldest: u64,
    /// Entities shown where the host had them in none of the ticks kept.
    unplaced: u64,
}

/// What the host says of itself at the end.
struct Report {
    times: crate::TickTimes,
    ticking: Duration,
    snapshotting: Duration,
    traffic: Vec<crate::Traffic>,
    tick: u64,
    truncated: u64,
    entities: usize,
}

/// Runs `soak` on this machine, in real time: a host served on a port of its own choosing, its bots on this
/// thread. An error is a socket's or a thread's; a soak that ran and failed is in what it measured.
pub fn run(soak: &Soak) -> io::Result<Measured> {
    let mut host = Host::new("127.0.0.1:0")?;
    dummies::spawn(&mut host.server.engine, soak.dummies, soak.still, soak.seed);
    host.keep_places(PLACES_KEPT);
    let served = Instant::now();
    let mut serving = Serving::spawn(host)?;
    let mut bots = Vec::with_capacity(soak.bots);
    for seed in (soak.seed + 1..).take(soak.bots) {
        bots.push(Bot::join(serving.address(), soak.link, seed)?);
    }
    let (begun, length) = (Instant::now(), Duration::from_secs(soak.seconds));
    let (mut behind, mut sample_at) = (Behind::default(), SETTLING);
    while begun.elapsed() < length {
        for bot in &mut bots {
            bot.advance()?;
        }
        if begun.elapsed() >= sample_at {
            sample_at += SAMPLE_EVERY;
            sample(&serving, &bots, &mut behind)?;
        }
        std::thread::sleep(NAP);
    }
    sample(&serving, &bots, &mut behind)?;
    let seconds = served.elapsed().as_secs_f64();
    let report = serving.ask(|host| Report {
        times: host.ticks.clone(),
        ticking: host.server.ticking,
        snapshotting: host.server.snapshotting,
        traffic: host.traffic().map(|(_, traffic)| traffic).collect(),
        tick: host.server.engine.tick(),
        truncated: host.server.truncated,
        entities: host.server.engine.replicas(false).len(),
    })?;
    serving.end("the soak is over")?;
    Ok(measured(soak, &bots, (&report, &behind), seconds))
}

/// Adds to `behind` how old each bot shows each other entity now, by where the host had them.
fn sample(serving: &Serving, bots: &[Bot], behind: &mut Behind) -> io::Result<()> {
    let had: BTreeMap<u64, Places> =
        serving.ask(|host| host.places().map(|(tick, at)| (tick, at.clone())).collect())?;
    for ticks in bots.iter().flat_map(|bot| staleness(&bot.client, &had)) {
        let Some(ticks) = ticks else {
            behind.unplaced += 1;
            continue;
        };
        behind.ticks += ticks;
        behind.shown += 1;
        behind.oldest = behind.oldest.max(ticks);
    }
    Ok(())
}

/// How many ticks before `client`'s view tick each entity it shows, its own aside, was where it shows it, by what
/// the server `had` each tick; `None` for one shown between two ticks, a snapshot having been lost, or as of a tick
/// before those kept.
fn staleness(client: &Client, had: &BTreeMap<u64, Places>) -> Vec<Option<u64>> {
    let (Some(view), Some(own)) = (client.view(), client.own()) else {
        return Vec::new();
    };
    let behind = |(id, entity): (u64, Entity)| {
        let shown = client.engine.world.get::<Position>(entity)?.0;
        let as_of = had.range(..=view).rev().find(|(_, places)| places.get(&id) == Some(&shown));
        Some(as_of.map(|(tick, _)| view - tick))
    };
    client.entities().filter(|&(_, entity)| entity != own).filter_map(behind).collect()
}

/// What `soak` cost, from its bots, what the host reported and how old the samples found others shown.
fn measured(soak: &Soak, bots: &[Bot], (report, behind): (&Report, &Behind), seconds: f64) -> Measured {
    let ms = |time: Duration| time.as_secs_f64() * 1000.0;
    // A client's bytes a second, over the ticks since it joined.
    let rate = |bytes: u64, joined: u64| {
        bytes as f64 * f64::from(TICK_RATE) / report.tick.saturating_sub(joined).max(1) as f64
    };
    let clients = report.traffic.len().max(1) as f64;
    let down: Vec<f64> = report.traffic.iter().map(|t| rate(t.down, t.joined)).collect();
    let up: f64 = report.traffic.iter().map(|t| rate(t.up, t.joined)).sum();
    let snapshots: u64 = report.traffic.iter().map(|t| t.snapshots).sum();
    let corrections: Vec<u64> = bots.iter().map(|bot| bot.client.corrections).collect();
    Measured {
        bots: soak.bots,
        connected: bots.iter().filter(|bot| bot.playing()).count().min(report.traffic.len()),
        seconds,
        ticks: report.times.count(),
        tick_mean: ms(report.times.mean()),
        ticking: ms(report.ticking) / report.times.count().max(1) as f64,
        snapshots: ms(report.snapshotting) / report.times.count().max(1) as f64,
        tick_p99: ms(report.times.within(0.99)),
        tick_worst: ms(report.times.worst()),
        down_mean: down.iter().sum::<f64>() / clients,
        down_most: down.iter().copied().fold(0.0, f64::max),
        up_mean: up / clients,
        cut_short: report.truncated as f64 / snapshots.max(1) as f64,
        entities: report.entities,
        held_fewest: bots.iter().map(|bot| bot.client.entities().count()).min().unwrap_or(0),
        stale_mean: behind.ticks as f64 / behind.shown.max(1) as f64,
        stalest: behind.oldest,
        unplaced: behind.unplaced as f64 / (behind.shown + behind.unplaced).max(1) as f64,
        corrections_mean: corrections.iter().sum::<u64>() as f64 / corrections.len().max(1) as f64,
        corrections_most: corrections.iter().copied().max().unwrap_or(0),
        corrected: bots.iter().map(|bot| bot.client.furthest).fold(0.0, f32::max),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a soak that passed measured.
    fn passed() -> Measured {
        Measured {
            bots: 16,
            connected: 16,
            seconds: 600.0,
            ticks: 18_000,
            tick_mean: 4.0,
            ticking: 3.0,
            snapshots: 1.0,
            tick_p99: 9.9,
            tick_worst: 31.0,
            down_mean: 35_000.0,
            down_most: 36_000.0,
            up_mean: 1500.0,
            cut_short: 1.0,
            entities: 266,
            held_fewest: 266,
            stale_mean: 12.0,
            stalest: 43,
            unplaced: 0.02,
            corrections_mean: 2.0,
            corrections_most: 5,
            corrected: 0.3,
        }
    }

    #[test]
    fn a_soak_fails_for_a_bot_dropped_a_client_sent_too_much_or_a_slow_tick_and_for_nothing_else() {
        assert_eq!(passed().failures(), Vec::<String>::new());
        let dropped = Measured { connected: 15, ..passed() };
        assert_eq!(dropped.failures(), ["1 of 16 bots were dropped"]);
        let flooded = Measured { down_most: 36_001.0, ..passed() };
        assert_eq!(flooded.failures(), ["a client was sent 36001 B/s, over 36000"]);
        let slow = Measured { tick_p99: 10.1, ..passed() };
        assert_eq!(slow.failures(), ["the tick's p99 was 10.10 ms, over 10"]);
        assert_eq!(Measured { connected: 0, down_most: 1e6, tick_p99: 50.0, ..passed() }.failures().len(), 3);
    }

    #[test]
    fn what_was_measured_prints_a_line_a_measure() {
        let lines: Vec<String> = passed().to_string().lines().map(str::to_owned).collect();
        assert_eq!(lines.len(), 8);
        assert_eq!(lines[0], "bots still connected: 16 of 16");
        assert_eq!(
            lines[1],
            "server tick, ms: mean 4.00 (3.00 ticking, 1.00 snapshots), p99 9.90, worst 31.00 (18000 ticks in 600 s)"
        );
        assert_eq!(lines[7], "prediction corrections per bot: mean 2.0, most 5, largest 0.30 m");
    }
}
