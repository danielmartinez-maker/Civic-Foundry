//! Earthquakes. Whether, when and where they come follows from the seed of the map and the
//! year, so that nothing about them has to be saved. Nobody knows of them before.

use prism_world::js_math::{clamp01, round};
use prism_world::soil::SoilClass;

use crate::weather::{Fate, hash_unit};

const TICKS_PER_YEAR: u64 = 600;
/// They come at the ticks at which stations are checked and buildings wear.
const TICKS_PER_ROUND: u64 = 10;
/// The share of years with an earthquake.
const FREQUENCY: f64 = 0.12;
/// A new city has so many years without one.
const QUIET_YEARS: u64 = 2;
const MILDEST: f64 = 5.0;
pub const WORST: f64 = 7.0;
/// How much the mildest and the worst shake firm ground at the center, from 0 to 1.
const SHAKING: [f64; 2] = [0.3, 0.8];
/// At this many cells from the center, the ground shakes half as much.
const HALF_WAY: f64 = 40.0;
/// How long people talk about one.
const NEWS_TICKS: u64 = 60;

/// What the hardest shaking takes from the structure, the systems and the exterior of a
/// building, in points of their condition.
const LOSSES: [f64; 3] = [25.0, 20.0, 20.0];
/// How much more a building in the worst condition loses.
const FRAGILE: f64 = 1.0;
/// The chance that the hardest shaking breaks a station that is worn out.
const STATION_CHANCE: f64 = 0.9;
/// The part of this chance that is left for one in perfect condition.
const SOUND: f64 = 0.4;
/// The chance that the hardest shaking throws rubble onto a street.
const RUBBLE_CHANCE: f64 = 0.4;
/// How long rubble lies there.
pub(crate) const CLEARING_TICKS: u64 = 40;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Earthquake {
    pub tick: u64,
    /// Its magnitude, from 5.0 to 7.0.
    pub magnitude: f64,
    /// Where it is the worst, as shares of the width and the height of the map.
    center: (f64, f64),
}

impl Earthquake {
    pub(crate) fn of_year(fate: impl Into<Fate>, year: u64) -> Option<Self> {
        let fate = fate.into();
        if year < QUIET_YEARS || !fate.brings("earthquake", year, FREQUENCY) {
            return None;
        }
        let roll = |what| hash_unit(fate.seed, year, what);
        let rounds = (TICKS_PER_YEAR / TICKS_PER_ROUND) as f64;
        let start = (roll("earthquake-start") * rounds) as u64;
        // Strong ones are rare.
        let strength = roll("earthquake-strength");
        let magnitude = MILDEST + strength * strength * (WORST - MILDEST);
        Some(Self {
            tick: year * TICKS_PER_YEAR + start * TICKS_PER_ROUND,
            magnitude: round(magnitude * 10.0) / 10.0,
            center: (roll("earthquake-x"), roll("earthquake-y")),
        })
    }

    /// The one that shakes the ground at a tick.
    pub fn at(fate: impl Into<Fate>, tick: u64) -> Option<Self> {
        Self::of_year(fate, tick / TICKS_PER_YEAR).filter(|it| it.tick == tick)
    }

    /// The one that people still talk about.
    pub fn recent(fate: impl Into<Fate>, tick: u64) -> Option<Self> {
        let fate = fate.into();
        let year = tick / TICKS_PER_YEAR;
        let years = [Some(year), year.checked_sub(1)];
        let mut all = years
            .into_iter()
            .flatten()
            .filter_map(|it| Self::of_year(fate, it));
        all.find(|it| (it.tick..it.tick + NEWS_TICKS).contains(&tick))
    }

    /// How much ground shakes in a cell of a map with this width and height, from 0 to 1.
    pub fn shaking(&self, x: f64, y: f64, size: (f64, f64), softness: f64) -> f64 {
        let (east, south) = (self.center.0 * size.0 - x, self.center.1 * size.1 - y);
        let away = (east * east + south * south).sqrt();
        let strength = (self.magnitude - MILDEST) / (WORST - MILDEST);
        let most = SHAKING[0] + strength * (SHAKING[1] - SHAKING[0]);
        clamp01(most * softness / (1.0 + away / HALF_WAY))
    }
}

/// How much more or less than loam a kind of ground shakes.
pub fn softness(soil: Option<SoilClass>) -> f64 {
    match soil {
        Some(SoilClass::Rock) => 0.6,
        Some(SoilClass::Gravel) => 0.8,
        Some(SoilClass::Loam) | None => 1.0,
        Some(SoilClass::Sand | SoilClass::Clay) => 1.1,
        Some(SoilClass::Alluvium) => 1.25,
        Some(SoilClass::Peat | SoilClass::FillDisturbed) => 1.4,
    }
}

/// How much more a building in this condition loses, from 1.
pub fn fragility(condition: f64) -> f64 {
    1.0 + FRAGILE * clamp01((100.0 - condition) / 100.0)
}

/// What shaking takes from a building in this condition that is not stronger than usual.
/// Weak shaking does hardly any harm.
pub fn losses(shaking: f64, condition: f64) -> [f64; 3] {
    LOSSES.map(|most| most * shaking * shaking * fragility(condition))
}

/// The chance that shaking breaks a power station or water plant in this condition.
pub fn station_chance(shaking: f64, condition: f64) -> f64 {
    let worn = clamp01((100.0 - condition) / 100.0);
    STATION_CHANCE * shaking * (SOUND + (1.0 - SOUND) * worn)
}

/// Whether something with a name breaks, with this chance.
pub(crate) fn breaks(seed: u32, tick: u64, name: &str, chance: f64) -> bool {
    hash_unit(seed, tick, &format!("shaken|{name}")) < chance
}

/// The chance that rubble falls onto a street.
pub(crate) fn rubble_chance(shaking: f64) -> f64 {
    RUBBLE_CHANCE * shaking * shaking
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(seed: u32) -> Vec<Earthquake> {
        let years = 0..2_000;
        years
            .filter_map(|it| Earthquake::of_year(seed, it))
            .collect()
    }

    #[test]
    fn they_come_now_and_then_after_two_quiet_years() {
        for seed in 0..50 {
            let all = all(seed);
            assert!((160..320).contains(&all.len()), "{}", all.len());
            assert!(all.iter().all(|it| it.tick >= 1_200 && it.tick % 10 == 0));
            assert!(
                all.iter()
                    .all(|it| (MILDEST..=WORST).contains(&it.magnitude))
            );
            let strong = all.iter().filter(|it| it.magnitude > 6.0).count();
            assert!(strong > 0 && strong * 2 < all.len());
        }
        let none = Fate {
            seed: 1,
            trouble: 0.0,
            warming: 0.0,
        };
        assert!((0..500).all(|it| Earthquake::of_year(none, it).is_none()));
    }

    #[test]
    fn people_hear_of_one_only_when_it_is_there() {
        let quake = all(7)[0];
        assert_eq!(Earthquake::at(7, quake.tick), Some(quake));
        assert_eq!(Earthquake::at(7, quake.tick + 1), None);
        assert_eq!(Earthquake::recent(7, quake.tick - 1), None);
        assert_eq!(Earthquake::recent(7, quake.tick + 59), Some(quake));
        assert_eq!(Earthquake::recent(7, quake.tick + 60), None);
    }

    #[test]
    fn soft_ground_near_the_center_shakes_the_most() {
        let quake = Earthquake {
            tick: 0,
            magnitude: WORST,
            center: (0.5, 0.5),
        };
        let at = |x: f64, soil| quake.shaking(x, 50.0, (100.0, 100.0), softness(Some(soil)));
        assert!((at(50.0, SoilClass::Loam) - 0.8).abs() < 1e-12);
        assert!((at(90.0, SoilClass::Loam) - 0.4).abs() < 1e-12);
        assert!(at(50.0, SoilClass::Peat) > at(50.0, SoilClass::Loam));
        assert!(at(50.0, SoilClass::Rock) < at(50.0, SoilClass::Loam));
        assert!(at(50.0, SoilClass::Peat) <= 1.0);
    }

    #[test]
    fn worn_things_take_more_harm() {
        assert_eq!(losses(1.0, 100.0), LOSSES);
        assert!(losses(0.5, 40.0)[0] > losses(0.5, 90.0)[0]);
        assert_eq!(losses(0.0, 10.0), [0.0; 3]);
        assert!(station_chance(0.5, 20.0) > station_chance(0.5, 100.0));
        assert!(station_chance(1.0, 0.0) <= 1.0);
    }
}
