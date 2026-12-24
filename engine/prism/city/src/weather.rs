//! How wet the roads are.

/// The weather stays the same for this long.
const WINDOW_TICKS: u64 = 240;
const DRY_SHARE: f64 = 0.6;

/// From 0, dry, to 1, a storm.
pub fn wetness(seed: u32, tick: u64) -> f64 {
    let roll = hash_unit(seed, tick / WINDOW_TICKS, "weather");
    if roll < DRY_SHARE {
        0.0
    } else {
        (roll - DRY_SHARE) / 0.4
    }
}

/// What decides whether something bad comes in a year.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fate {
    pub seed: u32,
    /// How often, as a multiple of the usual.
    pub trouble: f64,
}

impl From<u32> for Fate {
    /// As usual.
    fn from(seed: u32) -> Self {
        Self { seed, trouble: 1.0 }
    }
}

impl Fate {
    /// Whether something comes that usually comes in this share of years. What comes to an
    /// easy city also comes to a harder one on the same map.
    pub(crate) fn brings(self, what: &str, year: u64, frequency: f64) -> bool {
        hash_unit(self.seed, year, what) < frequency * self.trouble
    }
}

/// A number in `0.0..1.0` that is always the same for a seed, tick and ASCII key.
pub(crate) fn hash_unit(seed: u32, tick: u64, key: &str) -> f64 {
    let text = format!("{tick}|{key}");
    let mut hash = text.bytes().fold(0x811c_9dc5 ^ seed, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x85eb_ca6b);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(0xc2b2_ae35);
    hash ^= hash >> 16;
    f64::from(hash) / 4_294_967_296.0
}
