//! Who leaves a city because of stress.

use std::collections::BTreeMap;

use super::City;
use crate::homes::Home;
use crate::leaving::{LEAVE, Leaving, Left, MANY};
use crate::people::{Event, luck};
use crate::residents::StressRelocation;
use crate::stress::Stress;

impl City {
    pub fn departures(&self) -> &Leaving {
        &self.leaving
    }

    pub(super) fn do_choose_stress_relocation(&mut self, enabled: bool) {
        self.leaving.choose_stress_relocation(enabled);
    }

    /// Use a single current observation, and only when the policy and long-stress
    /// history make a voluntary round possible. No vacant-building stress is invented.
    pub(super) fn stress_move_snapshot(&self) -> Option<StressRelocation> {
        if !self.leaving.stress_relocation() || self.leaving.buildings() == 0 {
            return None;
        }
        let (_, buildings) = self.stress();
        let shares: BTreeMap<_, _> = buildings
            .into_iter()
            .filter(|(_, stress)| stress.households > 0.0)
            .map(|(cell, stress)| (cell, stress.share()))
            .collect();
        let eligible: std::collections::BTreeSet<_> = shares
            .iter()
            .filter(|&(&cell, &share)| share > MANY && self.leaving.is_leaving(cell))
            .map(|(&cell, _)| cell)
            .collect();
        (!eligible.is_empty()).then_some(StressRelocation { eligible, shares })
    }

    /// At the end of a month, lets some of those leave who live where most have been under
    /// stress for long.
    pub(super) fn leave_because_of_stress(&mut self, tick: u64) {
        let homes = self.stress_at_home();
        let mut buildings: BTreeMap<usize, Stress> = BTreeMap::new();
        for (home, stress) in &homes {
            let here = buildings.entry(home.address.cell).or_default();
            here.include(stress);
        }
        let strained = buildings.iter().filter(|(_, it)| it.share() > MANY);
        self.leaving.follow(strained.map(|(&cell, _)| cell));
        let mut all = Stress::default();
        let mut going: BTreeMap<Home, f64> = BTreeMap::new();
        for (home, stress) in &homes {
            if self.leaving.is_leaving(home.address.cell) {
                all.include(stress);
                going.insert(*home, stress.share());
            }
        }
        let people = self.leaving.take(all.stressed_people * LEAVE);
        let cause = all.causes().first().map(|it| it.0);
        let Some(cause) = cause.filter(|_| people > 0) else {
            return;
        };
        // Households leave as a whole, those first who have it hardest, or bad luck.
        let seed = self.households.seed;
        let mut order: Vec<_> = (self.households.at_home())
            .filter_map(|(home, it)| {
                let share = going.get(&home).filter(|&&share| share > 0.0)?;
                Some((
                    luck(seed, it.number, tick, Event::Stress) / share,
                    it.number,
                ))
            })
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        // A household that has more people than should leave often stays, so that not more
        // leave over time.
        let mut left = f64::from(people);
        let going = order
            .into_iter()
            .map(|(_, number)| number)
            .take_while(|&number| {
                let size = self.households.find(number).map_or(0.0, |it| it.size());
                let chance = left / size;
                left -= size;
                chance >= 1.0 || luck(seed, number, tick, Event::Arrival) < chance
            });
        let going: Vec<_> = going.collect();
        let people = self
            .households
            .send_away(f64::from(people), going.into_iter()) as u32;
        if people == 0 {
            return;
        }
        self.leaving.note(Left {
            tick,
            people,
            cause,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::leaving::LONG;
    use crate::utilities::Utilities;
    use crate::zones::ZoneKind;
    use std::collections::BTreeSet;

    const MONTH: u64 = 50;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    /// A town without power, water and work.
    fn hard() -> City {
        let mut city = City::living().ok().unwrap();
        // Owners get what their buildings are worth.
        city.treasury.credit(100_000_000.0, "Test".into());
        let standing = city.buildings().on_lots().iter();
        let firms = standing.filter(|(_, it)| it.definition.zone != ZoneKind::Residential);
        for cell in firms.map(|(&cell, _)| cell).collect::<BTreeSet<_>>() {
            city.tear_down(cell).unwrap();
        }
        let grid = &city.world.terrain().grid;
        let mut empty = city.utilities().saved(grid);
        empty.facilities.clear();
        empty.isolated_plants.clear();
        empty.condition.clear();
        (empty.stored_water, empty.queued_sewage) = (None, None);
        city.utilities = Utilities::load(empty, grid, city.tick).unwrap().into();
        city
    }

    fn left(city: &City) -> u32 {
        city.departures()
            .last_year(city.tick)
            .map(|it| it.people)
            .sum()
    }

    #[test]
    fn soc04_stress_relocation_choice_survives_existing_loading() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 100);
        let mut saved = serde_json::to_value(city.saved()).unwrap();
        // A legacy valid Leaving state: half of an eventual departure is still due.
        saved["leaving"] = serde_json::json!({"due": 0.5, "stressRelocation": true});
        let loaded = City::load(saved.to_string().as_bytes()).unwrap();
        let roundtrip = serde_json::to_value(loaded.saved()).unwrap();
        assert_eq!(roundtrip["leaving"]["due"], 0.5);
        assert_eq!(roundtrip["leaving"]["stressRelocation"], true);
    }

    #[test]
    fn soc04_stress_relocation_is_optional_and_continues_exactly() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 100);
        let before = serde_json::to_value(city.saved()).unwrap();
        assert!(before["leaving"].get("stressRelocation").is_none());
        city.choose_stress_relocation(true);
        assert!(city.departures().stress_relocation());
        let saved = serde_json::to_value(city.saved()).unwrap();
        assert_eq!(saved["leaving"]["stressRelocation"], true);
        let mut bad = saved.clone();
        bad["leaving"]["stressRelocation"] = serde_json::json!("yes");
        assert!(City::load(bad.to_string().as_bytes()).is_err());
        let mut loaded = City::load(saved.to_string().as_bytes()).unwrap();
        assert!(loaded.departures().stress_relocation());
        pass(&mut city, 50);
        pass(&mut loaded, 50);
        assert_eq!(
            serde_json::to_value(city.saved()).unwrap(),
            serde_json::to_value(loaded.saved()).unwrap()
        );
        city.choose_stress_relocation(false);
        assert!(
            serde_json::to_value(city.saved()).unwrap()["leaving"]
                .get("stressRelocation")
                .is_none()
        );
    }

    #[test]
    fn soc04_snapshot_requires_real_current_stress_and_six_months() {
        let mut city = hard();
        city.choose_stress_relocation(true);
        assert!(city.stress_move_snapshot().is_none());
        let start = city.tick;
        let snapshot = loop {
            if let Some(snapshot) = city.stress_move_snapshot() {
                break snapshot;
            }
            assert!(
                city.tick < start + 60 * MONTH,
                "no qualifying stressed homes"
            );
            pass(&mut city, 1);
        };
        assert!(city.tick >= u64::from(LONG) * MONTH);
        assert!(!snapshot.eligible.is_empty());
        let (_, measured) = city.stress();
        for cell in snapshot.eligible {
            assert!(city.departures().is_leaving(cell));
            assert!(measured[&cell].share() > MANY);
            assert_eq!(snapshot.shares[&cell], measured[&cell].share());
        }
        city.choose_stress_relocation(false);
        assert!(city.stress_move_snapshot().is_none());
    }

    #[test]
    fn people_leave_only_after_long_stress() {
        let mut city = hard();
        let start = city.tick;
        while city.departures().buildings() == 0 {
            assert_eq!(left(&city), 0);
            assert!(city.tick < start + 60 * MONTH, "nobody is under stress");
            pass(&mut city, 1);
        }
        // Some were under stress before.
        assert!(city.tick >= u64::from(LONG) * MONTH);
        while left(&city) == 0 {
            assert!(city.tick < start + 100 * MONTH, "nobody leaves");
            pass(&mut city, 1);
        }
        // Shortly after a month has ended, and it counts for that month.
        assert_eq!(city.tick % MONTH, 2);
        let last = city.departures().last_year(city.tick).last();
        assert_eq!(last.map(|it| it.tick), Some(city.tick - 2));
    }

    #[test]
    fn those_who_leave_are_gone_and_nobody_else() {
        let mut city = hard();
        while city.departures().buildings() == 0 || !(city.tick + 1).is_multiple_of(MONTH) {
            pass(&mut city, 1);
        }
        let before = (city.population(), left(&city));
        let mut month = city.tick / MONTH * MONTH;
        while left(&city) == before.1 {
            let population = city.population();
            // Luck is the same for the same month.
            month += MONTH;
            city.leave_because_of_stress(month);
            let gone = city.leaving.last_year(month).map(|it| it.people);
            let gone = f64::from(gone.sum::<u32>() - before.1);
            assert_eq!(city.population(), population - gone);
        }
        let housed: f64 = city.households().housed().values().sum();
        let all = housed + city.households().homeless();
        assert!((all - city.population()).abs() < 1e-6);
    }

    #[test]
    fn a_loaded_city_loses_the_same_people() {
        let mut city = hard();
        while left(&city) == 0 {
            pass(&mut city, 1);
        }
        pass(&mut city, 20);
        let saved = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&saved).unwrap();
        assert_eq!(loaded.departures(), city.departures());
        pass(&mut city, 300);
        pass(&mut loaded, 300);
        assert_eq!(
            serde_json::to_string(&loaded.saved()).unwrap(),
            serde_json::to_string(&city.saved()).unwrap()
        );
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["leaving"]["due"] = serde_json::json!(2);
        let refused = City::load(save.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("leaving")));
    }
}
