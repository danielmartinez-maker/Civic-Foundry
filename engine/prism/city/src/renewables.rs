//! What power stations run on. Wind and sun give more or less with the weather and the
//! season, and emit nothing.

use prism_domain::compat::city_save::SavedSource;
use prism_world::climate::warmth;

use crate::utilities::{POWER_CAPACITY, UtilityKind};
use crate::weather::{hash_unit, wetness};

/// The wind stays the same for this long.
const WIND_TICKS: u64 = 120;
/// How much wind differs from one time to another, as a share of the most.
const GUSTS: f64 = 0.7;
/// How much more wind there is in the middle of winter than usual, as a share of the most.
const WINTER_WIND: f64 = 0.15;
/// How much more sun there is in the middle of summer than usual.
const SUMMER_SUN: f64 = 0.35;
const USUAL_SUN: f64 = 0.55;
/// What clouds take away in the worst weather.
const CLOUDS: f64 = 0.6;
/// The mean of `wetness` over time.
const USUAL_WETNESS: f64 = 0.2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    #[default]
    Gas,
    Wind,
    Sun,
}

pub const SOURCES: [Source; 3] = [Source::Gas, Source::Wind, Source::Sun];

/// Why a station cannot run on something else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRefusal {
    NoStation,
    /// It does that already.
    Same,
    /// It has to be repaired first.
    Broken,
    InsufficientFunds,
}

impl Source {
    pub fn is_clean(self) -> bool {
        self != Self::Gas
    }

    /// The most that a station gives, in units of power.
    pub fn rating(self) -> f64 {
        match self {
            Self::Gas => POWER_CAPACITY,
            Self::Wind | Self::Sun => 240.0,
        }
    }

    /// What it costs to rebuild a station for this.
    pub fn price(self) -> f64 {
        match self {
            Self::Gas => 8_000.0,
            Self::Wind => 14_000.0,
            Self::Sun => 16_000.0,
        }
    }

    /// What a station costs each month.
    pub fn operating_cost(self) -> f64 {
        match self {
            Self::Gas => UtilityKind::Power.operating_cost(),
            Self::Wind => 110.0,
            Self::Sun => 70.0,
        }
    }

    /// What a station gives in usual weather. `warmth` is from -1, the middle of winter, to 1.
    pub fn usual_output(self, warmth: f64) -> f64 {
        self.output(warmth, 0.5, USUAL_WETNESS)
    }

    /// In whole units, as those can be added up in any order.
    fn output(self, warmth: f64, wind: f64, wetness: f64) -> f64 {
        let share = match self {
            Self::Gas => 1.0,
            Self::Wind => 0.5 + GUSTS * (wind - 0.5) - WINTER_WIND * warmth,
            Self::Sun => (USUAL_SUN + SUMMER_SUN * warmth) * (1.0 - CLOUDS * wetness),
        };
        (self.rating() * share.clamp(0.0, 1.0)).round()
    }
}

/// The weather that wind parks and solar parks have at some time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skies {
    warmth: f64,
    /// From 0 to 1.
    wind: f64,
    wetness: f64,
}

impl Skies {
    pub fn at(seed: u32, tick: u64) -> Self {
        Self {
            warmth: warmth(tick as f64),
            wind: hash_unit(seed, tick / WIND_TICKS, "wind"),
            wetness: wetness(seed, tick),
        }
    }

    /// How strong the wind is, from 0 to 1.
    pub(crate) fn wind(self) -> f64 {
        self.wind
    }

    /// How wet it is, from 0, dry, to 1, a storm.
    pub(crate) fn wetness(self) -> f64 {
        self.wetness
    }

    /// What a station gives now, in units of power.
    pub fn output(self, source: Source) -> f64 {
        source.output(self.warmth, self.wind, self.wetness)
    }
}

impl From<SavedSource> for Source {
    fn from(saved: SavedSource) -> Self {
        match saved {
            SavedSource::Gas => Self::Gas,
            SavedSource::Wind => Self::Wind,
            SavedSource::Sun => Self::Sun,
        }
    }
}

impl From<Source> for SavedSource {
    fn from(source: Source) -> Self {
        match source {
            Source::Gas => Self::Gas,
            Source::Wind => Self::Wind,
            Source::Sun => Self::Sun,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const YEAR: u64 = 600;

    /// The mean over many years of what a station gives in the season that starts then.
    fn mean(source: Source, from: u64) -> f64 {
        let years = 0..400;
        let sum = years.fold(0.0, |sum, year| {
            let ticks = (0..150).step_by(10);
            ticks.fold(sum, |sum, tick| {
                sum + Skies::at(7, year * YEAR + from + tick).output(source)
            })
        });
        sum / (400.0 * 15.0)
    }

    #[test]
    fn gas_always_gives_the_same() {
        for tick in (0..5_000).step_by(10) {
            assert_eq!(Skies::at(7, tick).output(Source::Gas), POWER_CAPACITY);
        }
    }

    #[test]
    fn wind_is_strong_in_winter_and_sun_in_summer() {
        let [winter, summer] = [0, 300];
        assert!(mean(Source::Wind, winter) > mean(Source::Wind, summer) + 40.0);
        assert!(mean(Source::Sun, summer) > mean(Source::Sun, winter) + 100.0);
        // Together they are steadier than each alone.
        let both = |from| mean(Source::Wind, from) + mean(Source::Sun, from);
        assert!((both(winter) - both(summer)).abs() < 100.0);
    }

    #[test]
    fn output_stays_between_nothing_and_the_rating() {
        for source in SOURCES {
            for tick in (0..60_000).step_by(10) {
                let output = Skies::at(3, tick).output(source);
                assert!((0.0..=source.rating()).contains(&output));
                assert_eq!(output.fract(), 0.0);
            }
        }
    }

    #[test]
    fn what_players_expect_is_what_they_get_in_the_long_run() {
        for source in SOURCES {
            for (from, warmth) in [(0, -0.9), (300, 0.9)] {
                let gap = (source.usual_output(warmth) - mean(source, from)).abs();
                assert!(gap < 8.0, "{source:?} {gap}");
            }
        }
    }
}
