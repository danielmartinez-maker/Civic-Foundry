//! Storms, which break what is worn and throw trees onto streets, and crews that stand by.
//! Whether and when storms come follows from the seed of the map and the year, so that
//! nothing about them has to be saved and forecasts are always right.

use prism_domain::storm_crews::SavedStormCrews;
use prism_world::js_math::round;

use crate::breakdowns::{REPAIR_TICKS, TICKS_PER_CHECK};
use crate::weather::{Fate, hash_unit};

const TICKS_PER_YEAR: u64 = 600;
/// When one starts, in ticks since the start of the year before winter: from the middle of
/// autumn on, so that all are over by the end of winter.
const STARTS: std::ops::Range<u64> = 500..720;
/// The share of years with a storm.
const FREQUENCY: f64 = 0.5;
const SHORTEST: u64 = 20;
const LONGEST: u64 = 30;
const MILDEST: f64 = 0.5;
/// How long before it starts people know.
pub const NOTICE: u64 = 50;

/// The chance in each check that the worst storm breaks something that is worn out.
const MOST_CHANCE: f64 = 0.25;
/// The chance in each round of the worst storm that a tree falls onto a street.
const TREE_CHANCE: f64 = 0.03;

/// How long a repair takes with crews that stand by, and without them.
const READY_REPAIR_TICKS: u64 = 40;
/// The same for clearing a street.
const READY_CLEARING_TICKS: u64 = 10;
const CLEARING_TICKS: u64 = 40;
/// What crews cost in each round of a storm, and on top for each street.
const COST: f64 = 200.0;
const COST_PER_STREET: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Storm {
    pub start: u64,
    /// The first tick after it.
    pub end: u64,
    /// From 0 for calm weather to 1 for the worst.
    pub strength: f64,
}

impl Storm {
    /// The storm of the autumn of a year and the winter after it, if there is one. A new
    /// city has a year to get ready.
    fn of_season(fate: impl Into<Fate>, year: u64) -> Option<Self> {
        let fate = fate.into();
        let roll = |what| hash_unit(fate.seed, year, what);
        if year == 0 || !fate.brings_weather("storm", year, FREQUENCY) {
            return None;
        }
        let pick = |what, range: u64| (roll(what) * (range + 1) as f64) as u64;
        let start = STARTS.start + pick("storm-start", STARTS.end - STARTS.start - 1);
        let start = year * TICKS_PER_YEAR + start;
        let strength = MILDEST + roll("storm-strength") * (1.0 - MILDEST);
        Some(Self {
            start,
            end: start + SHORTEST + pick("storm-length", LONGEST - SHORTEST),
            strength: round(strength * 100.0) / 100.0,
        })
    }

    /// The storm of the autumn and winter that a tick is in or before. Those that people
    /// know of also start in the same season, as this begins with the first notice.
    fn near(fate: impl Into<Fate>, tick: u64) -> Option<Self> {
        let season = tick.checked_sub(STARTS.start - NOTICE)? / TICKS_PER_YEAR;
        Self::of_season(fate, season)
    }

    /// The one that rages now.
    pub fn at(fate: impl Into<Fate>, tick: u64) -> Option<Self> {
        let storm = Self::near(fate, tick)?;
        (storm.start..storm.end).contains(&tick).then_some(storm)
    }

    /// The one that people know will come.
    pub fn coming(fate: impl Into<Fate>, tick: u64) -> Option<Self> {
        let storm = Self::near(fate, tick)?;
        let known = storm.start - NOTICE..storm.start;
        known.contains(&tick).then_some(storm)
    }
}

/// The chance in one check that a storm breaks a power station or water plant.
pub fn chance(condition: f64, strength: f64) -> f64 {
    MOST_CHANCE * strength * (100.0 - condition) / 100.0
}

/// The chance that the worst storm breaks something before it is over.
pub fn risk(condition: f64) -> f64 {
    let safe = 1.0 - chance(condition, 1.0);
    let checks = LONGEST / TICKS_PER_CHECK;
    1.0 - (0..checks).fold(1.0, |left, _| left * safe)
}

/// Whether a tree falls onto a street in a round.
pub(crate) fn fells(seed: u32, tick: u64, street: &str, strength: f64) -> bool {
    hash_unit(seed, tick, &format!("tree|{street}")) < TREE_CHANCE * strength
}

/// Saved crews that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidStormCrews;

/// Whether crews stand by in storms, and what the city owes for that.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StormCrews {
    on_call: bool,
    owed: f64,
}

impl StormCrews {
    pub(crate) fn load(saved: Option<SavedStormCrews>) -> Result<Self, InvalidStormCrews> {
        let Some(SavedStormCrews { on_call, owed }) = saved else {
            return Ok(Self::default());
        };
        if !owed.is_finite() || owed < 0.0 {
            return Err(InvalidStormCrews);
        }
        Ok(Self { on_call, owed })
    }

    /// Nothing if there are none and all is paid.
    pub(crate) fn saved(&self) -> Option<SavedStormCrews> {
        let Self { on_call, owed } = *self;
        (*self != Self::default()).then_some(SavedStormCrews { on_call, owed })
    }

    pub fn is_on_call(&self) -> bool {
        self.on_call
    }

    /// What the treasury has not paid yet.
    pub fn owed(&self) -> f64 {
        self.owed
    }

    pub(crate) fn set_on_call(&mut self, on_call: bool) {
        self.on_call = on_call;
    }

    pub(crate) fn work(&mut self, cost: f64) {
        self.owed += cost;
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.owed)
    }

    /// How long it takes to repair what breaks in a storm.
    pub fn repair_ticks(&self) -> u64 {
        if self.on_call {
            READY_REPAIR_TICKS
        } else {
            REPAIR_TICKS
        }
    }

    /// How long a fallen tree lies on a street.
    pub fn clearing_ticks(&self) -> u64 {
        if self.on_call {
            READY_CLEARING_TICKS
        } else {
            CLEARING_TICKS
        }
    }
}

/// What crews cost in each round of a storm.
pub fn crew_cost(streets: usize) -> f64 {
    COST + COST_PER_STREET * streets as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;

    const SEASON: u64 = 750;

    /// A town just before a storm, with everything in this condition. Only its clock moved.
    fn before_storm(condition: f64) -> City {
        let city = City::living().ok().unwrap();
        let seed = city.world.climate().seed;
        let storms = (0..100).filter_map(|year| Storm::of_season(seed, year));
        let worst = storms.max_by(|a, b| a.strength.total_cmp(&b.strength));
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["utilityCondition"] = city
            .utilities()
            .list()
            .iter()
            .filter(|it| it.kind.can_break())
            .map(|it| serde_json::json!({ "facilityId": it.id, "condition": condition }))
            .collect();
        let mut city = City::load(save.to_string().as_bytes()).unwrap();
        city.tick = worst.expect("a storm").start - 1;
        city
    }

    fn broken(city: &City) -> usize {
        let all = city.utilities().list().iter();
        all.filter(|it| it.health.is_broken()).count()
    }

    #[test]
    fn storms_come_in_some_autumns_and_winters_and_with_notice() {
        let all: Vec<_> = (0..300)
            .filter_map(|year| Some((year, Storm::of_season(7, year)?)))
            .collect();
        assert!((110..190).contains(&all.len()), "{}", all.len());
        for (year, storm) in &all {
            let start = storm.start - year * TICKS_PER_YEAR;
            assert!(STARTS.contains(&start));
            assert!(storm.end - year * TICKS_PER_YEAR <= SEASON);
            assert!((SHORTEST..=LONGEST).contains(&(storm.end - storm.start)));
            assert!((MILDEST..=1.0).contains(&storm.strength));
            assert_eq!(Storm::at(7, storm.start), Some(*storm));
            assert_eq!(Storm::at(7, storm.end - 1), Some(*storm));
            assert_eq!(Storm::at(7, storm.start - 1), None);
            assert_eq!(Storm::at(7, storm.end), None);
            assert_eq!(Storm::coming(7, storm.start - NOTICE), Some(*storm));
            assert_eq!(Storm::coming(7, storm.start - NOTICE - 1), None);
            assert_eq!(Storm::coming(7, storm.start), None);
        }
        for seed in 0..200 {
            for tick in 0..TICKS_PER_YEAR {
                assert_eq!(Storm::at(seed, tick), None);
            }
        }
    }

    #[test]
    fn storms_break_what_is_worn() {
        assert_eq!(chance(100.0, 1.0), 0.0);
        assert_eq!(chance(50.0, 0.0), 0.0);
        assert!(chance(50.0, 1.0) > chance(90.0, 1.0));
        assert!(chance(50.0, 1.0) > chance(50.0, 0.5));
        assert!(chance(50.0, 1.0) > 10.0 * crate::breakdowns::chance(50.0));
        assert!(chance(90.0, 1.0) > 0.0);

        // The same luck breaks something only in the storm.
        let count = |condition: f64| {
            let mut city = before_storm(condition);
            let seed = city.world.climate().seed;
            let tick = city.tick + 1;
            let storm = Storm::at(seed, tick).unwrap();
            let mut hits = 0;
            for tick in (storm.start..storm.end).filter(|it| it.is_multiple_of(10)) {
                city.tick = tick;
                city.check_utilities(tick);
                hits = hits.max(broken(&city));
            }
            hits
        };
        assert_eq!(count(100.0), 0);
        assert!(count(0.0) > 0);
    }

    #[test]
    fn trees_block_streets_until_they_are_cleared() {
        let blocked = |on_call: bool| {
            let mut city = before_storm(100.0);
            city.put_crews_on_call(on_call);
            let mut trees = Vec::new();
            while trees.is_empty() {
                city.prepare_streets(city.tick + 1);
                let storm = Storm::at(city.world.climate().seed, city.tick);
                assert!(storm.is_some(), "no tree fell in the whole storm");
                trees = city.fallen_trees();
            }
            let tree = trees[0];
            assert!(city.roads().cells()[tree.cell].is_some());
            let effects = city.obstructions().effects(city.network(), city.tick);
            assert!(effects.iter().any(|it| it.is_closed()));
            let taken = tree.end_tick - city.tick;
            while city.tick < tree.end_tick {
                assert!(city.fallen_trees().contains(&tree));
                city.prepare_streets(city.tick + 1);
            }
            assert!(!city.fallen_trees().contains(&tree));
            // They are not remembered for ever.
            for _ in 0..400 {
                city.prepare_streets(city.tick + 1);
            }
            let kept = city.obstructions().list().iter();
            assert_eq!(kept.filter(|it| it.id.starts_with("tree:")).count(), 0);
            taken
        };
        assert!(blocked(true) < blocked(false));
    }

    #[test]
    fn crews_repair_faster_and_cost_money_only_in_storms() {
        let ready = |on_call: bool| {
            let mut city = before_storm(0.0);
            city.put_crews_on_call(on_call);
            let mut tick = city.tick;
            while broken(&city) == 0 {
                tick += 1;
                city.tick = tick;
                if tick.is_multiple_of(10) {
                    city.check_utilities(tick);
                }
            }
            let mut all = city.utilities().list().iter();
            all.find_map(|it| it.health.repaired_tick).unwrap() - tick
        };
        assert!(ready(true) < ready(false));

        let mut city = City::living().ok().unwrap();
        city.put_crews_on_call(true);
        city.pay_storm_crews();
        assert_eq!(city.storm_crews().owed(), 0.0);
        let mut city = before_storm(100.0);
        city.tick += 1;
        city.pay_storm_crews();
        assert_eq!(city.storm_crews().owed(), 0.0);
        city.put_crews_on_call(true);
        city.pay_storm_crews();
        assert_eq!(city.storm_crews().owed(), city.storm_crew_cost());
        assert!(city.storm_crew_cost() > COST);
    }

    #[test]
    fn saves_keep_storm_crews_and_what_the_storm_did() {
        let json = |city: &City| serde_json::to_value(city.saved()).unwrap();
        let mut city = City::living().ok().unwrap();
        assert!(json(&city).get("stormCrews").is_none());
        city.put_crews_on_call(true);
        assert_eq!(json(&city)["stormCrews"]["onCall"], true);
        let seed = city.world.climate().seed;
        // Into the middle of the first storm.
        while Storm::at(seed, city.tick).is_none() || city.storm_crews().owed() == 0.0 {
            assert!(city.tick < 6000, "no storm came");
            city.step().unwrap();
        }
        let mut loaded = City::load(&city.save_file().unwrap()).unwrap();
        assert_eq!(json(&loaded), json(&city));
        for _ in 0..60 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(json(&loaded), json(&city));
        assert_eq!(city.storm_crews().owed(), 0.0);

        for owed in [serde_json::json!(-1.0), serde_json::json!("much")] {
            let mut wrong = json(&city);
            wrong["stormCrews"]["owed"] = owed;
            assert!(City::load(wrong.to_string().as_bytes()).is_err());
        }
    }
}
