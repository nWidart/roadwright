//! Numbers that look random and are the same every run for the same start.

mod save;

/// A small generator of numbers that look random and are the same every run.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator for `seed`. Seeds that differ by one give numbers that
    /// have nothing to do with each other.
    pub fn new(seed: u64) -> Self {
        // splitmix64, so that no seed leaves xorshift stuck at 0.
        let mut bits = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        Self((bits ^ (bits >> 31)).max(1))
    }

    /// A generator that starts from exactly `state`, which must not be 0.
    pub fn from_state(state: u64) -> Self {
        Self(state)
    }

    pub fn bits(&mut self) -> u32 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) as u32
    }

    /// A whole number from 0 up to but not including `limit`.
    pub fn below(&mut self, limit: u32) -> u32 {
        ((self.bits() as u64 * limit as u64) >> 32) as u32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * (self.bits() as f32 / u32::MAX as f32)
    }

    /// A number from 0 up to 1.
    pub fn unit(&mut self) -> f32 {
        self.between(0.0, 1.0)
    }

    /// -1 or 1, each as likely.
    pub fn sign(&mut self) -> f32 {
        if self.chance(0.5) { 1.0 } else { -1.0 }
    }

    /// The index of one of `weights`, each as likely as its weight. There
    /// must be at least one.
    pub fn weighted(&mut self, weights: &[f32]) -> usize {
        let mut left = self.between(0.0, weights.iter().sum());
        let last = weights.len() - 1;
        weights
            .iter()
            .position(|&weight| {
                left -= weight;
                left < 0.0
            })
            .unwrap_or(last)
    }

    pub fn chance(&mut self, share: f32) -> bool {
        self.unit() < share
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_numbers_and_seed_0_is_not_stuck() {
        let draw = |seed| {
            let mut rng = Rng::new(seed);
            [rng.bits(), rng.bits(), rng.bits()]
        };
        assert_eq!(draw(7), draw(7));
        assert_ne!(draw(7), draw(8));
        assert_ne!(draw(0), [0, 0, 0]);
    }
}
