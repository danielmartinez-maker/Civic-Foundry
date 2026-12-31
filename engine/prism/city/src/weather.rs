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
    /// How much warmer each year is than the one before, in degrees Celsius.
    pub warming: f64,
}

/// How much warmer the region gets each year, and at most.
pub const WARMING: f64 = 0.05;
const MOST_WARMING: f64 = 2.5;
/// How much more often extreme weather comes for each degree.
const MORE_OFTEN: f64 = 0.2;

impl From<u32> for Fate {
    /// As usual, in a climate that stays as it is.
    fn from(seed: u32) -> Self {
        Self {
            seed,
            trouble: 1.0,
            warming: 0.0,
        }
    }
}

impl Fate {
    /// Whether something comes that usually comes in this share of years. What comes to an
    /// easy city also comes to a harder one on the same map.
    pub(crate) fn brings(self, what: &str, year: u64, frequency: f64) -> bool {
        hash_unit(self.seed, year, what) < frequency * self.trouble
    }

    /// The same for weather, which gets more extreme in a warmer climate.
    pub(crate) fn brings_weather(self, what: &str, year: u64, frequency: f64) -> bool {
        self.brings(what, year, frequency * self.extremes(year))
    }

    /// How much warmer a year is than the first one, in degrees Celsius.
    pub fn warmer(self, year: u64) -> f64 {
        f64::min(MOST_WARMING, self.warming * year as f64)
    }

    /// How often extreme weather comes in a year, compared with the first one.
    pub fn extremes(self, year: u64) -> f64 {
        1.0 + MORE_OFTEN * self.warmer(year)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warmer_climate_brings_more_extreme_weather_and_nothing_else() {
        let stable = Fate::from(7);
        let warm = Fate {
            warming: WARMING,
            ..stable
        };
        assert_eq!((warm.warmer(0), warm.extremes(0)), (0.0, 1.0));
        assert_eq!(warm.warmer(10), 0.5);
        assert_eq!(warm.warmer(1000), MOST_WARMING);
        assert_eq!(stable.extremes(1000), 1.0);
        let count = |fate: Fate| {
            let years = 0..1000;
            years
                .filter(|&it| fate.brings_weather("storm", it, 0.5))
                .count()
        };
        assert!(count(stable) < count(warm));
        for year in 0..1000 {
            assert_eq!(
                stable.brings("flu", year, 0.5),
                warm.brings("flu", year, 0.5)
            );
            // What comes anyway also comes in a warmer climate.
            assert!(
                !stable.brings_weather("storm", year, 0.5)
                    || warm.brings_weather("storm", year, 0.5)
            );
        }
    }
}
