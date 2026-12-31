//! Chance with a seed: the same seed gives the same surprises.

/// A small generator (`SplitMix64`): fast, and good enough for a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetRng(u64);

impl DetRng {
    /// A generator that starts from a seed.
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 (included) to 1 (excluded).
    pub fn unit(&mut self) -> f32 {
        // 24 bits: every value is exact in an f32.
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A number between `low` and `high`.
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// One of `count` choices, or `None` when there is none.
    pub fn below(&mut self, count: usize) -> Option<usize> {
        (count > 0).then(|| (self.next_u64() % count as u64) as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_numbers_within_range() {
        let (mut a, mut b) = (DetRng::new(7), DetRng::new(7));
        for _ in 0..1000 {
            let value = a.unit();
            assert_eq!(value, b.unit());
            assert!((0.0..1.0).contains(&value));
        }
        assert_ne!(DetRng::new(1).next_u64(), DetRng::new(2).next_u64());
        assert_eq!(a.below(0), None);
        assert!((0..100).all(|_| a.below(3).is_some_and(|pick| pick < 3)));
    }
}
