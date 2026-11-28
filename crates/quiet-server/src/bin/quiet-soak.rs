//! `quiet-soak`: Phase 1's done test, run (`docs/specs/server.md#the-soak`). It serves the valley on this machine
//! with its dummies, joins bots to it over UDP through a faulty link, and after the seconds asked prints what that
//! cost, a line a measure. It exits 0 when nobody was dropped, no client was sent over 36,000 B/s and the server's
//! tick was within 10 ms 99 times in 100; 1 when not; 2 when it could not run.
//!
//! `cargo run --release -p quiet-server --bin quiet-soak -- --bots 16 --dummies 250 --seconds 600 --link 25/10/20/0`

use std::process::ExitCode;

use clap::Parser;
use quiet_net::Link;
use quiet_server::soak::{self, Soak};

/// A server, its dummies and its bots on this machine over UDP, measured.
#[derive(Parser)]
struct Args {
    /// How many bots join (16 at most).
    #[arg(long, default_value_t = 16)]
    bots: usize,
    /// How many dummies the server moves.
    #[arg(long, default_value_t = 250)]
    dummies: usize,
    /// How many of the dummies stand for good, as most guards will.
    #[arg(long, default_value_t = 0)]
    still: usize,
    /// How long it runs.
    #[arg(long, default_value_t = 600)]
    seconds: u64,
    /// The faults each way between a bot and the server, `latency/jitter/loss/duplicate`: milliseconds,
    /// milliseconds, per thousand, per thousand. The default is a 50 ms round trip, up to 10 ms more each way, and
    /// 2% lost.
    #[arg(long, default_value = "25/10/20/0")]
    link: Link,
    /// What the dummies, the bots' routes and the faults are drawn from.
    #[arg(long, default_value_t = 1)]
    seed: u64,
}

fn main() -> ExitCode {
    let Args { bots, dummies, still, seconds, link, seed } = Args::parse();
    let measured = match soak::run(&Soak { bots, dummies, still, seconds, link, seed }) {
        Ok(measured) => measured,
        Err(error) => {
            eprintln!("the soak could not run: {error}");
            return ExitCode::from(2);
        }
    };
    println!("{measured}");
    let failures = measured.failures();
    for failure in &failures {
        eprintln!("failed: {failure}");
    }
    if failures.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
