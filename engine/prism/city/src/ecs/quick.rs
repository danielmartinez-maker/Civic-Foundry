//! Hashing names and cells quickly.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A map whose keys nobody can choose to make it slow: they come from the city itself. It goes
/// through its entries in no order that means anything, so rules must not depend on it.
pub type QuickMap<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;

/// Much quicker than the usual hasher for a few numbers or a short text, and the same on all
/// machines.
#[derive(Clone, Copy, Debug, Default)]
pub struct Quick(u64);

impl Quick {
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            self.add(
                chunk
                    .iter()
                    .rev()
                    .fold(0, |word, &byte| word << 8 | u64::from(byte)),
            );
        }
        let rest = chunks.remainder();
        if !rest.is_empty() {
            self.add(
                rest.iter()
                    .rev()
                    .fold(0, |word, &byte| word << 8 | u64::from(byte)),
            );
        }
    }

    fn write_u8(&mut self, number: u8) {
        self.add(u64::from(number));
    }

    fn write_u32(&mut self, number: u32) {
        self.add(u64::from(number));
    }

    fn write_u64(&mut self, number: u64) {
        self.add(number);
    }

    fn write_usize(&mut self, number: usize) {
        self.add(number as u64);
    }

    /// Maps take the lowest and the highest bits, so all of them must depend on everything.
    fn finish(&self) -> u64 {
        let mixed = (self.0 ^ self.0 >> 32).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        mixed ^ mixed >> 29
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::hash::{BuildHasher, Hash};

    use super::*;

    fn hash(value: impl Hash) -> u64 {
        BuildHasherDefault::<Quick>::default().hash_one(value)
    }

    /// Each of 1,024 places gets about as many as the others.
    fn is_even(hashes: impl Iterator<Item = u64>) -> bool {
        let (mut low, mut high, mut count) = (vec![0; 1024], vec![0; 1024], 0);
        let mut all = HashSet::new();
        for hash in hashes {
            low[hash as usize % 1024] += 1;
            high[(hash >> 54) as usize] += 1;
            all.insert(hash);
            count += 1;
        }
        let most = count / 1024 * 2;
        all.len() == count && low.iter().chain(&high).all(|&it| it < most)
    }

    #[test]
    fn names_and_cells_spread_evenly() {
        assert!(is_even(
            (0..100_000).map(|number| hash(format!("vehicle:{number}")))
        ));
        assert!(is_even((0..100_000_usize).map(hash)));
        // The turns of a map with 400 columns.
        let turns = (0..25_000_usize).flat_map(|at| {
            [
                [at, at + 1, at + 2],
                [at, at + 1, at + 401],
                [at, at + 400, at + 401],
                [at + 400, at, at + 1],
            ]
        });
        assert!(is_even(turns.map(hash)));
    }
}
