//! A small soak, run with the tests: four bots and twenty dummies for six seconds over UDP on this machine, each
//! bot through a link with a 50 ms round trip, up to 10 ms more each way and 2% lost. It asserts what the real one
//! is judged by (`docs/specs/server.md#the-soak`): nobody dropped, no client sent over 36,000 B/s, the server's
//! tick within 10 ms 99 times in 100; and a second, shorter, with one bot more than the server seats, fails for it.
//! The real one is `quiet-soak`, sixteen bots and 250 dummies for ten minutes.

use quiet_engine::TICK_RATE;
use quiet_net::Link;
use quiet_server::MOST_PLAYERS;
use quiet_server::soak::{self, DOWN_MOST, Soak, TICK_P99_MOST};

#[test]
fn a_small_soak_drops_nobody_and_keeps_within_the_budget_and_the_tick() {
    let link = "25/10/20/0".parse().expect("a link");
    let soak = Soak { bots: 4, dummies: 20, still: 5, seconds: 6, link, seed: 1 };
    let measured = soak::run(&soak).expect("the soak runs");
    eprintln!("{measured}");
    assert_eq!(measured.connected, 4, "a bot was dropped");
    assert!(measured.down_most <= DOWN_MOST, "{} B/s down", measured.down_most);
    assert!(measured.tick_p99 <= TICK_P99_MOST.as_secs_f64() * 1000.0, "the tick's p99 was {} ms", measured.tick_p99);
    assert_eq!(measured.failures(), Vec::<String>::new());
    // And it was a soak: the server ran its ticks, every bot held the whole world and was sent it tick by tick,
    // sent its commands, and showed the others no older than the valley over the loopback did.
    let due = soak.seconds * u64::from(TICK_RATE);
    assert!((due - 10..=due + 30).contains(&measured.ticks), "{} ticks in {} s", measured.ticks, soak.seconds);
    assert_eq!((measured.entities, measured.held_fewest), (24, 24));
    assert!(measured.down_mean > 1000.0 && measured.up_mean > 500.0, "{measured:?}");
    assert!(measured.stalest <= 43, "others shown {} ticks old", measured.stalest);
}

/// A bot the server has no seat for is turned away, and the soak says so: the one failure a soak that passes never
/// shows.
#[test]
fn a_soak_with_a_bot_too_many_fails_for_the_one_turned_away() {
    let bots = MOST_PLAYERS + 1;
    let soak = Soak { bots, dummies: 0, still: 0, seconds: 3, link: Link::steady(5), seed: 2 };
    let measured = soak::run(&soak).expect("the soak runs");
    assert_eq!((measured.connected, measured.entities), (MOST_PLAYERS, MOST_PLAYERS));
    assert_eq!(measured.failures(), ["1 of 17 bots were dropped"]);
}
