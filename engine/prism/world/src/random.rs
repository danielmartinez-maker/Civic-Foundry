//! Seeded random streams, from `SeededRandom.ts` and `RandomStreamRegistry.ts`.

const ZERO_STATE_REPLACEMENT: u32 = 0x6d2b_79f5;

fn nonzero(state: u32) -> u32 {
    if state == 0 {
        ZERO_STATE_REPLACEMENT
    } else {
        state
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeededRandom(u32);

impl SeededRandom {
    pub fn new(seed: u32) -> Self {
        Self(nonzero(seed))
    }

    /// The stream that `RandomStreamRegistry` gives this ASCII name.
    pub fn stream(root_seed: u32, name: &str) -> Self {
        debug_assert!(name.is_ascii());
        let hash = name.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        });
        Self::new(mix(root_seed ^ hash))
    }

    /// A number in `0.0..1.0`.
    pub fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) / 4_294_967_296.0
    }

    /// A whole number in `0..limit`.
    pub fn next_below(&mut self, limit: u32) -> usize {
        (self.next_f64() * f64::from(limit)).floor() as usize
    }

    pub fn state(&self) -> u32 {
        self.0
    }
}

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    nonzero(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_seed_still_produces_numbers() {
        assert!(SeededRandom::new(0).next_f64() > 0.0);
    }

    #[test]
    fn names_give_independent_streams() {
        assert_ne!(
            SeededRandom::stream(42, "world.soils"),
            SeededRandom::stream(42, "world.topography")
        );
    }
}
