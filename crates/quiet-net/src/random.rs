//! [`Random`], what the simulated networks draw their faults from: a seed gives the same losses and delays every
//! run.
//!
//! From berlin, `crates/sim/src/random.rs`, commit 9cf07c3. Changed: it is no resource of a simulation and feeds no
//! frame hash here; [`Random::unit`] is added for the loopback, which k23's drew from its own SplitMix64
//! (`k23_cache::roll`).

/// SplitMix64 (Steele, Lea and Flood, 2014): its whole state is one `u64`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Random {
    state: u64,
}

impl Random {
    pub fn new(seed: u64) -> Random {
        Random { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 up to but not including `bound`, each equally likely: draws below 2⁶⁴ mod `bound` are thrown
    /// away, so that what is left divides evenly. A zero bound panics.
    pub fn below(&mut self, bound: u64) -> u64 {
        assert!(bound > 0, "a random number below 0");
        let uneven = bound.wrapping_neg() % bound;
        loop {
            let draw = self.next_u64();
            if draw >= uneven {
                return draw % bound;
            }
        }
    }

    /// A number from 0 up to but not including 1: the top 53 bits of a draw, which a `f64` holds exactly.
    pub fn unit(&mut self) -> f64 {
        const STEPS: f64 = (1_u64 << 53) as f64;
        (self.next_u64() >> 11) as f64 / STEPS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reference implementation's outputs (Vigna, `splitmix64.c`).
    #[test]
    fn splitmix64_matches_the_reference() {
        let mut random = Random::new(0);
        assert_eq!(random.next_u64(), 0xe220_a839_7b1d_cdaf);
        assert_eq!(random.next_u64(), 0x6e78_9e6a_a1b9_65f4);
        assert_eq!(random.next_u64(), 0x06c4_5d18_8009_454f);
        assert_eq!(Random::new(1_234_567).next_u64(), 6_457_827_717_110_365_317);
    }

    #[test]
    fn below_stays_below_and_reaches_every_value() {
        let mut random = Random::new(1);
        let mut seen = [false; 7];
        for _ in 0..1000 {
            let value = random.below(7);
            seen[usize::try_from(value).expect("below 7")] = true;
        }
        assert!(seen.iter().all(|&seen| seen));
        assert_eq!(random.below(1), 0);
        assert!((0..1000).all(|_| (0.0..1.0).contains(&random.unit())));
    }
}
