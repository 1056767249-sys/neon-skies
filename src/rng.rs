//! A small deterministic generator, so a stage can be replayed from its seed
//! and the tests can check generation across many seeds.

/// SplitMix64: tiny, fast and good enough for stage layouts and loot rolls.
#[derive(Clone, Copy, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        // Mix the seed once so nearby seeds do not start with similar streams.
        Rng { state: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03 }
    }

    /// A generator for a stage: the same run seed and stage always give the
    /// same layout.
    pub fn for_stage(seed: u64, stage: u32) -> Rng {
        Rng::new(seed ^ (stage as u64).wrapping_mul(0xA24B_AED4_963E_E407))
    }

    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A value in `0..n`, or 0 when `n` is 0.
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        // Rejection sampling keeps the distribution even for any n.
        let bound = (u64::MAX / n as u64) * n as u64;
        loop {
            let x = self.next();
            if x < bound {
                return (x % n as u64) as u32;
            }
        }
    }

    /// A value in `lo..=hi`.
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        lo + self.below((hi - lo + 1) as u32) as i32
    }

    /// A value in `0.0..1.0`.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u32 << 24) as f32
    }

    /// A value in `lo..hi`.
    pub fn span(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            None
        } else {
            items.get(self.below(items.len() as u32) as usize)
        }
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i as u32 + 1) as usize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_stream() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..64 {
            assert_eq!(a.next(), b.next());
        }
    }

    #[test]
    fn different_seeds_differ() {
        let mut a = Rng::new(1);
        let mut b = Rng::new(2);
        let same = (0..16).filter(|_| a.next() == b.next()).count();
        assert_eq!(same, 0, "two seeds should not produce the same stream");
    }

    #[test]
    fn below_stays_in_range_and_covers_it() {
        let mut rng = Rng::new(7);
        let mut seen = [false; 6];
        for _ in 0..600 {
            let n = rng.below(6);
            assert!(n < 6);
            seen[n as usize] = true;
        }
        assert!(seen.iter().all(|s| *s), "every value should appear");
        assert_eq!(rng.below(0), 0, "below(0) is defined as 0");
    }

    #[test]
    fn range_and_span_stay_inside_their_bounds() {
        let mut rng = Rng::new(9);
        for _ in 0..500 {
            let r = rng.range(-3, 5);
            assert!((-3..=5).contains(&r), "range gave {r}");
            let s = rng.span(-1.0, 2.0);
            assert!((-1.0..2.0).contains(&s), "span gave {s}");
            assert!((0.0..1.0).contains(&rng.unit()));
        }
        assert_eq!(rng.range(4, 4), 4);
        assert_eq!(rng.range(5, 1), 5, "an empty range gives its low end");
    }

    #[test]
    fn shuffle_keeps_every_item() {
        let mut rng = Rng::new(11);
        let mut items: Vec<u32> = (0..20).collect();
        rng.shuffle(&mut items);
        let mut sorted = items.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn stage_generators_are_distinct_per_stage() {
        let a = Rng::for_stage(100, 1).next();
        let b = Rng::for_stage(100, 2).next();
        let c = Rng::for_stage(100, 1).next();
        assert_ne!(a, b);
        assert_eq!(a, c, "the same stage and seed repeat");
    }

    #[test]
    fn pick_handles_an_empty_list() {
        let mut rng = Rng::new(3);
        let empty: [u32; 0] = [];
        assert!(rng.pick(&empty).is_none());
        assert_eq!(rng.pick(&[9]), Some(&9));
    }
}
