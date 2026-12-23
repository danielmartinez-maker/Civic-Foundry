//! Numbers that look random but are the same each time for the same name.

use std::f64::consts::TAU;

use prism_game::scene::art::stable_hash;

pub struct Chance(u64);

impl Chance {
    pub fn of(name: &str, style: usize) -> Self {
        let seed = stable_hash(&format!("{name}|{style}"));
        Self(u64::from(seed) << 20 | style as u64)
    }

    /// SplitMix64.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        let share = (self.next() >> 11) as f64 / (1u64 << 53) as f64;
        low + (high - low) * share
    }

    /// Less than `count`.
    pub fn below(&mut self, count: usize) -> usize {
        (self.next() % count as u64) as usize
    }

    pub fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }

    /// From the normal distribution around 0.
    pub fn normal(&mut self) -> f64 {
        let distance = (-2.0 * self.between(f64::MIN_POSITIVE, 1.0).ln()).sqrt();
        distance * self.between(0.0, TAU).cos()
    }
}
