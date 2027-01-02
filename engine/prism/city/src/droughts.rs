//! Months in which it hardly rains. Whether and when they come follows from the seed of
//! the map and the year, so that nothing has to be saved and forecasts are always right.

use prism_world::js_math::round;

use crate::water::SourceKind;
use crate::weather::{Fate, hash_unit};

const TICKS_PER_YEAR: u64 = 600;
/// When one starts, in ticks of the year: from spring to the middle of summer.
const STARTS: std::ops::Range<u64> = 150..375;
/// The share of years with a drought.
const FREQUENCY: f64 = 0.3;
const SHORTEST: u64 = 100;
const LONGEST: u64 = 200;
const MILDEST: f64 = 0.5;
/// How long before it starts people know. A new water plant is of use at once.
pub const NOTICE: u64 = 100;

/// How much less a source yields in the worst drought.
const LAKE_LOSS: f64 = 0.2;
const WELL_LOSS: f64 = 0.35;
const RIVER_LOSS: f64 = 0.45;
const CHANNEL_LOSS: f64 = 0.6;

/// People save one part in so many when they have to.
const SAVED_PART: u64 = 5;
/// How good the supply seems to those who have to save water, from 1.
const SAVING_COMFORT: f64 = 0.92;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drought {
    pub start: u64,
    /// The first tick after it.
    pub end: u64,
    /// From 0 for a usual year to 1 for the worst.
    pub dryness: f64,
}

impl Drought {
    /// The drought of a year, if there is one. A new city has a year to get ready.
    pub(crate) fn of_year(fate: impl Into<Fate>, year: u64) -> Option<Self> {
        let fate = fate.into();
        let roll = |what| hash_unit(fate.seed, year, what);
        if year == 0 || !fate.brings_weather("drought", year, FREQUENCY) {
            return None;
        }
        let pick = |what, range: u64| (roll(what) * (range + 1) as f64) as u64;
        let length = SHORTEST + pick("drought-length", LONGEST - SHORTEST);
        let start = STARTS.start + pick("drought-start", STARTS.end - STARTS.start - 1);
        let start = year * TICKS_PER_YEAR + start;
        let dryness = MILDEST + roll("drought-dryness") * (1.0 - MILDEST);
        Some(Self {
            start,
            end: start + length,
            dryness: round(dryness * 100.0) / 100.0,
        })
    }

    /// The one that lasts now.
    pub fn at(fate: impl Into<Fate>, tick: u64) -> Option<Self> {
        let drought = Self::of_year(fate, tick / TICKS_PER_YEAR)?;
        (drought.start..drought.end)
            .contains(&tick)
            .then_some(drought)
    }

    /// The one that people know will come.
    pub fn coming(fate: impl Into<Fate>, tick: u64) -> Option<Self> {
        let drought = Self::of_year(fate, tick / TICKS_PER_YEAR)?;
        let known = drought.start.saturating_sub(NOTICE)..drought.start;
        known.contains(&tick).then_some(drought)
    }
}

/// The share of its usual water that a source still yields. Without a source, plants take
/// water from a well.
pub fn yield_left(source: Option<SourceKind>, dryness: f64) -> f64 {
    let loss = match source {
        Some(SourceKind::Lake) => LAKE_LOSS,
        None => WELL_LOSS,
        Some(SourceKind::River) => RIVER_LOSS,
        Some(SourceKind::Channel) => CHANNEL_LOSS,
    };
    1.0 - loss * dryness
}

/// What people use of what they need.
pub(crate) fn thrifty(units: u64) -> u64 {
    units - units / SAVED_PART
}

/// How good the supply seems to people, by whether they have to save water.
pub(crate) fn comfort(is_saving: bool) -> f64 {
    if is_saving { SAVING_COMFORT } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use crate::opinion::Concern;

    /// A town at the start of a drought. Only its clock moved.
    fn dry_town() -> City {
        let mut city = City::living().ok().unwrap();
        let seed = city.world.climate().seed;
        let drought = (0..100).find_map(|year| Drought::of_year(seed, year));
        city.tick = drought.unwrap().start;
        city
    }

    #[test]
    fn droughts_come_in_some_years_and_with_notice() {
        let all: Vec<_> = (0..300)
            .filter_map(|year| Drought::of_year(7, year))
            .collect();
        assert!((60..120).contains(&all.len()), "{}", all.len());
        for drought in &all {
            let year = drought.start / TICKS_PER_YEAR;
            assert_eq!(year, (drought.end - 1) / TICKS_PER_YEAR);
            assert!(STARTS.contains(&(drought.start % TICKS_PER_YEAR)));
            assert!((SHORTEST..=LONGEST).contains(&(drought.end - drought.start)));
            assert!((MILDEST..=1.0).contains(&drought.dryness));
            assert_eq!(Drought::at(7, drought.start), Some(*drought));
            assert_eq!(Drought::at(7, drought.start - 1), None);
            assert_eq!(Drought::at(7, drought.end), None);
            assert_eq!(Drought::coming(7, drought.start - NOTICE), Some(*drought));
            assert_eq!(Drought::coming(7, drought.start), None);
        }
        for seed in 0..200 {
            assert_eq!(Drought::of_year(seed, 0), None);
        }
    }

    #[test]
    fn small_streams_dry_up_first_and_lakes_last() {
        let left = |source| yield_left(source, 1.0);
        assert!(left(Some(SourceKind::Channel)) < left(Some(SourceKind::River)));
        assert!(left(Some(SourceKind::River)) < left(None));
        assert!(left(None) < left(Some(SourceKind::Lake)));
        assert!(left(Some(SourceKind::Lake)) < 1.0);
        assert!(left(Some(SourceKind::Channel)) > 0.0);
        assert!(yield_left(None, 0.5) > left(None));
        assert_eq!(yield_left(Some(SourceKind::Channel), 0.0), 1.0);
    }

    #[test]
    fn plants_make_less_in_a_drought() {
        let mut city = dry_town();
        let dry = city.water_outlook(None);
        city.tick -= 1;
        let usual = city.water_outlook(None);
        assert!(dry.makes < usual.makes, "{dry:?} {usual:?}");
        assert_eq!(dry.needs, usual.needs);
        // What would come is known before.
        let dryness = city.coming_drought().unwrap().dryness;
        assert_eq!(city.water_outlook(Some(dryness)), dry);
    }

    #[test]
    fn people_who_save_water_need_less_but_do_not_like_it() {
        let supply = |city: &City| {
            city.public_opinion()
                .city
                .unwrap()
                .of(Concern::Supply)
                .satisfaction
        };
        let mut city = City::living().ok().unwrap();
        let (needs, opinion) = (city.water_outlook(None).needs, supply(&city));
        city.save_water(true);
        let saving = city.water_outlook(None).needs;
        assert!(
            saving < needs && saving * 5 >= needs * 4,
            "{saving} {needs}"
        );
        assert!(supply(&city) < opinion);
    }

    #[test]
    fn saves_keep_the_rule_to_save_water() {
        let mut city = City::living().ok().unwrap();
        let save = |city: &City| serde_json::to_value(city.saved()).unwrap();
        assert!(save(&city).get("waterSaving").is_none());
        city.save_water(true);
        assert_eq!(save(&city)["waterSaving"], true);
        let mut loaded = City::load(&city.save_file().unwrap()).unwrap();
        assert!(loaded.is_saving_water());
        for _ in 0..60 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(save(&loaded), save(&city));

        let mut wrong = save(&city);
        wrong["waterSaving"] = 1.into();
        assert!(City::load(wrong.to_string().as_bytes()).is_err());
    }
    #[test]
    fn drought_source_reserve_round_trip_and_reduces_live_surface_forecast() {
        // Use a valid live save, not dry_town's artificial clock jump with old
        // in-flight travel crossings. Forecasts take explicit drought conditions.
        let mut city = City::living().ok().unwrap();
        let save = |city: &City| serde_json::to_value(city.saved()).unwrap();
        assert!(save(&city).get("droughtSourceReserve").is_none());
        let worst = city.water_outlook(Some(1.0));
        let usual = city.water_outlook(Some(0.0));
        city.reserve_drought_sources(true);
        assert!(city.is_reserving_drought_sources());
        assert_eq!(save(&city)["droughtSourceReserve"], true);
        assert_eq!(city.water_outlook(Some(0.0)), usual);
        // The living coastal city actually uses mapped surface intakes.
        let restricted = city.water_outlook(Some(1.0));
        assert_eq!(restricted.makes, 144);
        assert_eq!(worst.makes, 180);
        assert_eq!(restricted.needs, worst.needs);
        let mut loaded = City::load(&city.save_file().unwrap()).unwrap();
        assert!(loaded.is_reserving_drought_sources());
        assert_eq!(save(&loaded), save(&city));
        for _ in 0..60 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(save(&loaded), save(&city));
        let mut wrong = save(&city);
        wrong["droughtSourceReserve"] = 1.into();
        assert!(City::load(wrong.to_string().as_bytes()).is_err());
        city.reserve_drought_sources(false);
        assert!(save(&city).get("droughtSourceReserve").is_none());
    }
}
