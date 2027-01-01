//! How power stations and water plants wear down, break down and are put right.

use prism_domain::utility_condition::SavedUtilityCondition;
use prism_world::random::SeededRandom;

use crate::storms;
use crate::upkeep::round3;
use crate::utilities::UtilityKind;

/// Everything here happens once in so many ticks.
pub const TICKS_PER_CHECK: u64 = 10;
/// What age takes from the condition in each check, and what full use takes on top.
const AGE_WEAR: f64 = 0.03;
const USE_WEAR: f64 = 0.07;
/// Nothing breaks down in a better condition than this.
pub const SAFE_CONDITION: f64 = 80.0;
/// The chance of a breakdown in each check for something that is worn out.
const MOST_CHANCE: f64 = 0.05;
/// How long the city's own crew needs, which costs nothing extra.
pub const REPAIR_TICKS: u64 = 120;
/// The same for what stood in a flood, once the water is gone.
const DRYING_TICKS: u64 = 60;
/// How long a hired crew needs.
pub const RUSH_TICKS: u64 = 20;
/// What a hired crew costs, as a share of a new facility.
const RUSH_SHARE: f64 = 0.125;
/// A repair only patches things up.
pub const REPAIR_GAIN: f64 = 10.0;
/// An overhaul costs this share of a new facility, and more for all that is worn.
const OVERHAUL_SHARE: f64 = 0.1;
const OVERHAUL_WEAR_SHARE: f64 = 0.5;
/// Overhauls are only offered from here down.
pub const OVERHAUL_CONDITION: f64 = 90.0;

/// The condition of a power station or water plant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Health {
    /// In percent.
    pub condition: f64,
    /// When the crew is done, if it is broken down.
    pub repaired_tick: Option<u64>,
}

impl Default for Health {
    fn default() -> Self {
        Self {
            condition: 100.0,
            repaired_tick: None,
        }
    }
}

/// What makes breakdowns likely now, and how long repairs take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perils {
    /// How often things break down by themselves, as a multiple of the usual.
    pub trouble: f64,
    /// From 0 for calm weather to 1 for the worst storm.
    pub storm: f64,
    pub repair_ticks: u64,
}

impl Perils {
    pub const USUAL: Self = Self {
        trouble: 1.0,
        storm: 0.0,
        repair_ticks: REPAIR_TICKS,
    };
}

/// A saved condition that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidHealth;

impl Health {
    /// `tick` is when the city was saved.
    pub fn load(saved: &SavedUtilityCondition, tick: u64) -> Result<Self, InvalidHealth> {
        let is_possible = |ready: u64| {
            ready > tick && ready - tick <= REPAIR_TICKS && ready.is_multiple_of(TICKS_PER_CHECK)
        };
        if !(0.0..=100.0).contains(&saved.condition) || !saved.repaired_tick.is_none_or(is_possible)
        {
            return Err(InvalidHealth);
        }
        Ok(Self {
            condition: saved.condition,
            repaired_tick: saved.repaired_tick,
        })
    }

    /// `None` if it is as good as new.
    pub fn saved(&self, facility_id: &str) -> Option<SavedUtilityCondition> {
        (*self != Self::default()).then(|| SavedUtilityCondition {
            facility_id: facility_id.to_owned(),
            condition: self.condition,
            repaired_tick: self.repaired_tick,
        })
    }

    pub fn is_broken(&self) -> bool {
        self.repaired_tick.is_some()
    }

    /// Lets time pass until the check at `tick`. `load` is how much it is used and `unpaid`
    /// the share of its bills that the city could not pay, both from 0 to 1. `luck` is a
    /// random number from 0 to 1.
    pub fn check(&mut self, tick: u64, load: f64, unpaid: f64, luck: f64, perils: Perils) {
        if let Some(ready) = self.repaired_tick {
            if tick >= ready {
                self.repaired_tick = None;
                self.condition = f64::min(100.0, round3(self.condition + REPAIR_GAIN));
            }
            return;
        }
        let wear = (AGE_WEAR + USE_WEAR * load) * (1.0 + unpaid);
        self.condition = f64::max(0.0, round3(self.condition - wear));
        if luck
            < perils.trouble * chance(self.condition) + storms::chance(self.condition, perils.storm)
        {
            self.repaired_tick = Some(tick + perils.repair_ticks);
        }
    }

    /// Stops it because it is under water at a check. Crews begin when that is gone.
    pub(crate) fn drown(&mut self, tick: u64) {
        let ready = tick + DRYING_TICKS;
        self.repaired_tick = Some(self.repaired_tick.map_or(ready, |it| it.max(ready)));
    }

    /// Stops it because an earthquake broke it at a check.
    pub(crate) fn shatter(&mut self, tick: u64) {
        let ready = tick + REPAIR_TICKS;
        self.repaired_tick = Some(self.repaired_tick.map_or(ready, |it| it.max(ready)));
    }

    /// When a hired crew would be done, if that is any sooner.
    pub fn rushed(&self, tick: u64) -> Option<u64> {
        let ready = (tick + RUSH_TICKS).next_multiple_of(TICKS_PER_CHECK);
        self.repaired_tick
            .is_some_and(|usual| ready < usual)
            .then_some(ready)
    }

    /// What an overhaul costs. The price goes up in steps, so that it holds while players
    /// think about it. `None` if there is nothing to do, or a crew is at work.
    pub fn overhaul_price(&self, kind: UtilityKind) -> Option<f64> {
        if self.is_broken() || self.condition > OVERHAUL_CONDITION {
            return None;
        }
        let worn = ((100.0 - self.condition) / 10.0).ceil() / 10.0;
        Some((kind.construction_cost() * (OVERHAUL_SHARE + OVERHAUL_WEAR_SHARE * worn)).round())
    }
}

/// How a facility is, and what players could pay for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UtilityCare {
    pub health: Health,
    /// What a hired crew costs and when it would be done.
    pub rush: Option<(f64, u64)>,
    pub overhaul: Option<f64>,
}

/// Why nothing was done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CareRefusal {
    /// There is no power station or water plant.
    Unavailable,
    Unneeded,
    PriceChanged,
    InsufficientFunds,
}

pub fn rush_price(kind: UtilityKind) -> f64 {
    kind.construction_cost() * RUSH_SHARE
}

/// The chance of a breakdown in one check.
pub fn chance(condition: f64) -> f64 {
    let worn = f64::max(0.0, SAFE_CONDITION - condition) / SAFE_CONDITION;
    MOST_CHANCE * worn * worn
}

/// The luck of a facility at a tick. It needs no state, so nothing else in the city can
/// change it.
pub fn luck(seed: u32, facility_id: &str, tick: u64) -> f64 {
    let name = facility_id.escape_default();
    SeededRandom::stream(seed, &format!("breakdown:{name}:{tick}")).next_f64()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harder_cities_have_more_breakdowns() {
        let breaks = |trouble, luck| {
            let mut health = Health {
                condition: 40.0,
                repaired_tick: None,
            };
            let perils = Perils {
                trouble,
                ..Perils::USUAL
            };
            health.check(10, 0.0, 0.0, luck, perils);
            health.is_broken()
        };
        let usual = chance(40.0);
        assert!(breaks(1.0, usual * 0.9) && !breaks(1.0, usual * 1.2));
        assert!(breaks(1.4, usual * 1.2));
        assert!(!breaks(0.5, usual * 0.9) && breaks(0.5, usual * 0.4));
    }
    use crate::city::{City, CityError};
    use crate::power::StationStatus;
    use crate::utilities::Utility;

    fn living() -> City {
        let Ok(city) = City::living() else {
            panic!("no city");
        };
        city
    }

    /// The same city, with this condition for everything of a kind.
    fn with(city: &City, kind: UtilityKind, condition: f64, ready: Option<u64>) -> City {
        let mut save = city.saved();
        let all = city.utilities().of_kind(kind).into_iter();
        let all = all.map(|it| SavedUtilityCondition {
            facility_id: it.id.clone(),
            condition,
            repaired_tick: ready,
        });
        save.city.utility_condition = Some(all.collect());
        load(&serde_json::to_string(&save).unwrap()).unwrap()
    }

    fn text(city: &City) -> String {
        serde_json::to_string(&city.saved()).unwrap()
    }

    fn load(save: &str) -> Result<City, CityError> {
        City::load(save.as_bytes())
    }

    fn of(city: &City, kind: UtilityKind) -> &Utility {
        city.utilities().of_kind(kind)[0]
    }

    fn run(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn worn(condition: f64) -> Health {
        Health {
            condition,
            repaired_tick: None,
        }
    }

    #[test]
    fn use_and_unpaid_bills_wear_things_down_faster() {
        let after = |load, unpaid| {
            let mut health = worn(100.0);
            for check in 1..=100 {
                health.check(check * TICKS_PER_CHECK, load, unpaid, 1.0, Perils::USUAL);
            }
            health.condition
        };
        assert_eq!((after(0.0, 0.0), after(1.0, 0.0)), (97.0, 90.0));
        assert_eq!(after(1.0, 1.0), 80.0);
        let mut old = worn(0.05);
        old.check(10, 1.0, 1.0, 1.0, Perils::USUAL);
        assert_eq!(old, worn(0.0));
    }

    #[test]
    fn only_worn_things_break_down() {
        assert_eq!((chance(100.0), chance(SAFE_CONDITION)), (0.0, 0.0));
        assert!(chance(60.0) > 0.0 && chance(20.0) > chance(60.0));
        assert_eq!(chance(0.0), MOST_CHANCE);
        let mut good = worn(90.0);
        good.check(10, 1.0, 0.0, 0.0, Perils::USUAL);
        assert!(!good.is_broken());
        let mut bad = worn(40.0);
        bad.check(10, 1.0, 0.0, 0.0, Perils::USUAL);
        assert_eq!(bad.repaired_tick, Some(10 + REPAIR_TICKS));
    }

    #[test]
    fn a_crew_patches_things_up() {
        let mut health = Health {
            condition: 40.0,
            repaired_tick: Some(130),
        };
        health.check(120, 1.0, 1.0, 0.0, Perils::USUAL);
        assert_eq!((health.condition, health.repaired_tick), (40.0, Some(130)));
        health.check(130, 1.0, 1.0, 0.0, Perils::USUAL);
        assert_eq!(health, worn(40.0 + REPAIR_GAIN));
    }

    #[test]
    fn hired_crews_only_come_if_they_are_sooner() {
        let broken = |ready| Health {
            condition: 40.0,
            repaired_tick: Some(ready),
        };
        assert_eq!(broken(200).rushed(103), Some(130));
        assert_eq!(broken(130).rushed(103), None);
        assert_eq!(worn(10.0).rushed(103), None);
    }

    #[test]
    fn overhauls_cost_more_the_more_is_worn() {
        let price = |condition| worn(condition).overhaul_price(UtilityKind::Power);
        assert_eq!(price(90.1), None);
        assert_eq!(price(90.0), Some(2_700.0));
        assert_eq!((price(55.0), price(50.0)), (Some(6_300.0), Some(6_300.0)));
        assert_eq!(price(0.0), Some(10_800.0));
        let broken = Health {
            condition: 0.0,
            repaired_tick: Some(10),
        };
        assert_eq!(broken.overhaul_price(UtilityKind::Power), None);
    }

    #[test]
    fn stations_and_plants_of_a_city_wear_down() {
        let mut city = living();
        let before = city.utilities().list().to_vec();
        run(&mut city, 100);
        for (before, after) in before.iter().zip(city.utilities().list()) {
            let lost = before.health.condition - after.health.condition;
            // At least from age, and at most from full use and no money.
            let is_right = (0.299..=2.001).contains(&lost);
            assert_eq!(is_right, before.kind.can_break(), "{lost}");
        }
    }

    #[test]
    fn a_broken_station_gives_no_power_until_it_is_repaired() {
        let city = living();
        let ready = city.tick.next_multiple_of(TICKS_PER_CHECK) + 40;
        let mut city = with(&city, UtilityKind::Power, 90.0, Some(ready));
        run(&mut city, 20);
        assert_eq!(city.supply().power.production, 0.0);
        let id = of(&city, UtilityKind::Power).id.clone();
        let (_, station) = city.station(&id).unwrap();
        assert_eq!(
            (station.status, station.capacity, station.backup),
            (StationStatus::Broken, 0.0, 0.0)
        );
        run(&mut city, 40);
        assert!(!of(&city, UtilityKind::Power).health.is_broken());
        assert!(city.supply().power.production > 0.0);
    }

    /// What is in the tanks still flows.
    #[test]
    fn broken_plants_neither_pump_nor_treat() {
        let city = living();
        let ready = city.tick.next_multiple_of(TICKS_PER_CHECK) + 40;
        let mut city = with(&city, UtilityKind::Water, 90.0, Some(ready));
        let held = |city: &City| {
            let plants = city.utilities().of_kind(UtilityKind::Water).into_iter();
            plants.map(|it| it.stored_water).sum::<u64>()
        };
        let stored = held(&city);
        run(&mut city, 10);
        let ids = city.utilities().of_kind(UtilityKind::Water).into_iter();
        let ids: Vec<_> = ids.map(|it| it.id.clone()).collect();
        let mut delivered = 0;
        for id in ids {
            let plant = city.plant(&id).unwrap();
            let (water, sewage) = (plant.water.unwrap().1, plant.sewage.unwrap());
            assert_eq!((water.production_units, sewage.treated_units), (0, 0));
            delivered += water.delivered_units;
        }
        assert!(delivered > 0);
        assert_eq!(delivered + held(&city), stored);
    }

    #[test]
    fn a_worn_out_city_breaks_down_the_same_way_after_a_save() {
        let mut city = with(&living(), UtilityKind::Power, 5.0, None);
        let mut breakdowns = 0;
        let mut other = load(&text(&city)).unwrap();
        for tick in 0..1_000 {
            let was_broken = of(&city, UtilityKind::Power).health.is_broken();
            city.step().unwrap();
            other.step().unwrap();
            let is_broken = of(&city, UtilityKind::Power).health.is_broken();
            breakdowns += usize::from(is_broken && !was_broken);
            if tick % 97 == 0 {
                other = load(&text(&other)).unwrap();
            }
            assert_eq!(city.utilities(), other.utilities());
        }
        assert!(breakdowns > 0);
    }

    #[test]
    fn players_can_hire_a_crew_and_overhaul() {
        let city = living();
        let ready = city.tick.next_multiple_of(TICKS_PER_CHECK) + 100;
        let mut city = with(&city, UtilityKind::Power, 50.0, Some(ready));
        let cell = of(&city, UtilityKind::Power).cell;
        let before = text(&city);
        assert_eq!(
            city.overhaul_utility(cell, 6_300.0),
            Err(CareRefusal::Unneeded)
        );
        assert_eq!(text(&city), before);

        let cash = city.treasury.balance();
        assert_eq!(city.rush_repair(cell), Ok(2_250.0));
        assert_eq!(city.treasury.balance(), cash - 2_250.0);
        assert_eq!(city.rush_repair(cell), Err(CareRefusal::Unneeded));
        run(&mut city, RUSH_TICKS + TICKS_PER_CHECK);
        let health = of(&city, UtilityKind::Power).health;
        assert!(!health.is_broken() && health.condition > 59.0);

        let price = city.utility_care(cell).unwrap().overhaul.unwrap();
        assert_eq!(
            city.overhaul_utility(cell, price - 1.0),
            Err(CareRefusal::PriceChanged)
        );
        assert_eq!(city.overhaul_utility(cell, price), Ok(price));
        assert_eq!(of(&city, UtilityKind::Power).health, Health::default());
        assert_eq!(
            city.overhaul_utility(cell, price),
            Err(CareRefusal::Unneeded)
        );
    }

    #[test]
    fn nothing_is_done_without_money_or_a_facility() {
        let city = living();
        let ready = city.tick.next_multiple_of(TICKS_PER_CHECK) + 100;
        let mut city = with(&city, UtilityKind::Water, 50.0, Some(ready));
        let cell = of(&city, UtilityKind::Water).cell;
        let all = city.treasury.balance();
        city.treasury.try_debit(all, "Test".to_owned()).unwrap();
        let before = text(&city);
        assert_eq!(city.rush_repair(cell), Err(CareRefusal::InsufficientFunds));
        let road = city.roads().cells().iter().position(Option::is_some);
        let road = road.unwrap();
        assert_eq!(city.rush_repair(road), Err(CareRefusal::Unavailable));
        assert_eq!(city.utility_care(road), None);
        assert_eq!(text(&city), before);
    }

    #[test]
    fn saves_only_name_what_is_worn_and_refuse_nonsense() {
        let city = living();
        let mut save = city.saved();
        save.city.utility_condition = None;
        let new = load(&serde_json::to_string(&save).unwrap()).unwrap();
        assert_eq!(of(&new, UtilityKind::Power).health, Health::default());
        let text = serde_json::to_string(&new.saved()).unwrap();
        assert!(!text.contains("utilityCondition"));

        let id = of(&city, UtilityKind::Power).id.clone();
        let next = city.tick.next_multiple_of(TICKS_PER_CHECK) + TICKS_PER_CHECK;
        let entry = |id: &str, condition, repaired_tick| SavedUtilityCondition {
            facility_id: id.to_owned(),
            condition,
            repaired_tick,
        };
        let is_fine = |entries: Vec<_>| {
            let mut save = city.saved();
            save.city.utility_condition = Some(entries);
            match load(&serde_json::to_string(&save).unwrap()) {
                Ok(_) => true,
                Err(CityError::Damaged("utilities")) => false,
                Err(other) => panic!("{other:?}"),
            }
        };
        assert!(is_fine(vec![entry(&id, 40.5, Some(next))]));
        let wrong = [
            vec![entry("utility:999", 50.0, None)],
            vec![entry(&id, 50.0, None), entry(&id, 50.0, None)],
            vec![entry(&id, -0.1, None)],
            vec![entry(&id, 100.1, None)],
            vec![entry(&id, 50.0, Some(next + 1))],
            vec![entry(&id, 50.0, Some(0))],
            vec![entry(&id, 50.0, Some(next + REPAIR_TICKS))],
        ];
        for entries in wrong {
            assert!(!is_fine(entries.clone()), "{entries:?}");
        }
    }
}
