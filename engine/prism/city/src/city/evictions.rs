//! Renters who fall behind with their rent, and what happens to them.

use std::collections::BTreeMap;

use super::City;
use crate::evictions::{DECIDED, Evictions, FAR_BEHIND, Rule, leaving, months};
use crate::homes::{BANDS, Home, Tenure};
use crate::households::size;

/// Renters of private owners, in households. They can be fractions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arrears {
    pub renters: f64,
    /// Those who owe any rent.
    pub behind: f64,
    /// Those who owe so much that owners could go to court under a rule.
    pub cases: f64,
    /// What all of them owe, in dollars.
    pub owed: f64,
}

impl City {
    pub fn evictions(&self) -> &Evictions {
        &self.evictions
    }

    /// Changes when owners can evict households, between two ticks.
    pub(super) fn do_rule_evictions(&mut self, rule: Option<Rule>) {
        self.evictions.choose(rule, self.tick);
    }

    /// The rent that a household pays each month to a private owner. The city never evicts
    /// anyone from its own homes, and does not count what they owe.
    fn private_rent(&self, home: Home) -> Option<f64> {
        let is_private =
            home.tenure == Tenure::Renter && !self.public_homes.is_at(home.address.cell);
        let offer = self.market.offer(home.address, home.tenure);
        let rent = offer.filter(|_| is_private)?.cost_for(home.band);
        (rent > 0.0).then_some(rent)
    }

    /// Who is behind with the rent in the whole city, or in the building in a cell. `rule`
    /// says who is a case.
    pub fn arrears(&self, cell: Option<usize>, rule: Rule) -> Arrears {
        let mut all = Arrears::default();
        for (home, _, households, debt) in self.households.debts() {
            if cell.is_some_and(|cell| cell != home.address.cell) {
                continue;
            }
            let Some(rent) = self.private_rent(home) else {
                continue;
            };
            let debt = debt / 100.0;
            all.renters += households;
            all.owed += households * debt;
            if debt > 0.0 {
                all.behind += households;
            }
            if debt >= rent * months(rule) {
                all.cases += households;
            }
        }
        all
    }

    /// How many people in each building are far behind with the rent.
    pub(super) fn far_behind(&self) -> BTreeMap<usize, f64> {
        let mut people = BTreeMap::new();
        for (home, kind, households, debt) in self.households.debts() {
            let rent = self.private_rent(home);
            if rent.is_some_and(|rent| debt / 100.0 >= rent * FAR_BEHIND) {
                *people.entry(home.address.cell).or_default() += households * size(kind);
            }
        }
        people
    }

    /// Some of those who were evicted and found neither a home nor a bed in a shelter leave
    /// the city.
    fn leave_without_bed(&mut self) {
        let evicted = BANDS.iter();
        let evicted = evicted.fold(0.0, |sum, &band| sum + self.residents.evicted(band));
        if evicted == 0.0 {
            return;
        }
        let without_bed = self.residents.homeless() - self.sheltered();
        let people = leaving(f64::min(evicted, without_bed));
        self.population = f64::max(0.0, self.population - self.residents.send_away(people));
        self.follow_residents();
    }

    /// Lets courts decide the cases of a month. Those who lose their home look for another
    /// from the next month on.
    pub(super) fn hold_court(&mut self) {
        self.leave_without_bed();
        let Some(limit) = self.evictions.limit(self.tick) else {
            self.evictions.note(0.0);
            return;
        };
        let rents: BTreeMap<_, _> = self
            .residents
            .housed()
            .keys()
            .filter_map(|&home| Some((home, self.private_rent(home)?)))
            .collect();
        let is_case = |home: Home, debt: f64| rents.get(&home).is_some_and(|it| debt >= it * limit);
        let lost = self.households.evict(is_case, DECIDED);
        self.evictions
            .note(lost.values().fold(0.0, |sum, people| sum + people));
        if !lost.is_empty() {
            self.residents.evict(&lost);
            self.residents.recount(self.population, &self.market);
            self.follow_residents();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::homes::Band;
    use crate::rent_assistance::Help;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn again(city: &City) -> City {
        City::load(&save(city)).ok().unwrap()
    }

    fn pass(city: &mut City, count: u64) {
        let end = city.tick + count * 50;
        while city.tick < end {
            city.step().unwrap();
        }
    }

    /// A town in which many renters owe more than three months of rent.
    fn town() -> City {
        let mut city = City::living().ok().unwrap();
        while city.arrears(None, Rule::ThreeMonths).cases < 10.0 || !city.tick.is_multiple_of(50) {
            city.step().unwrap();
            assert!(city.tick < 3_000, "all pay their rent");
        }
        city
    }

    #[test]
    fn renters_without_savings_fall_behind() {
        let city = City::living().ok().unwrap();
        let start = city.arrears(None, Rule::ThreeMonths);
        assert!(start.renters > 10.0);
        assert_eq!((start.behind, start.cases, start.owed), (0.0, 0.0, 0.0));
        let mut city = town();
        let three = city.arrears(None, Rule::ThreeMonths);
        let six = city.arrears(None, Rule::SixMonths);
        assert!(three.renters >= three.behind && three.behind >= three.cases);
        assert!(three.cases > six.cases);
        assert_eq!(three.owed, six.owed);
        assert!(three.owed > three.cases * 3.0 * 400.0, "{three:?}");
        let cells = city.units().into_iter().map(|it| it.address.cell);
        let sum = cells.fold(0.0, |sum, cell| {
            sum + city.arrears(Some(cell), Rule::ThreeMonths).owed
        });
        assert!((sum - three.owed).abs() < 0.01, "{sum}");
    }

    #[test]
    fn courts_decide_some_of_the_cases_each_month() {
        let mut city = town();
        let mut calm = again(&city);
        let before = city.arrears(None, Rule::ThreeMonths);
        city.rule_evictions(Some(Rule::ThreeMonths));
        assert_eq!(city.evictions().evicted(), 0.0);
        pass(&mut city, 1);
        pass(&mut calm, 1);
        let evicted = city.evictions().evicted();
        assert!(evicted > before.cases * DECIDED * 0.9, "{evicted}");
        let after = city.arrears(None, Rule::ThreeMonths).cases;
        let without = calm.arrears(None, Rule::ThreeMonths).cases;
        assert!(
            (after / without - (1.0 - DECIDED)).abs() < 0.03,
            "{after} {without}"
        );
        assert!((city.residents().homeless() - evicted).abs() < 1e-6);
        assert_eq!(calm.residents().homeless(), 0.0);
        assert_eq!(city.population(), calm.population());
    }

    #[test]
    fn those_who_lost_their_home_find_none_that_they_cannot_pay() {
        let mut city = town();
        city.rule_evictions(Some(Rule::ThreeMonths));
        pass(&mut city, 3);
        let evicted = city.residents().evicted(Band::Lower);
        assert!(evicted > 1.0, "{evicted}");
        // There is room, but only where they cannot pay the rent.
        let is_free = |affordable: bool| {
            let offers = city.market().offers().iter();
            let mut offers = offers.filter(|it| {
                let is_affordable = it.affordability(Band::Lower) > 0.0;
                it.tenure == Tenure::Renter && is_affordable == affordable
            });
            offers
                .any(|it| it.capacity - city.residents().residents_of(it.address, it.tenure) > 1.0)
        };
        assert!(is_free(false) && !is_free(true));
        // With help they can pay other homes.
        let mut aided = again(&city);
        aided.assist_renters(Help::Full);
        aided.rule_evictions(None);
        pass(&mut aided, 2);
        let left = aided.residents().evicted(Band::Lower);
        assert!(left < evicted / 2.0, "{left} of {evicted}");
    }

    #[test]
    fn those_without_a_bed_leave_the_city() {
        let mut city = town();
        city.rule_evictions(Some(Rule::ThreeMonths));
        pass(&mut city, 2);
        city.rule_evictions(None);
        let mut housed = again(&city);
        let width = housed.world.terrain().grid.width;
        let site = (0..housed.world.terrain().buildable.len())
            .map(|cell| ((cell % width) as f64, (cell / width) as f64))
            .find(|&(x, y)| housed.place_shelter(x, y).is_ok());
        assert!(site.is_some());
        let evicted = city.residents().evicted(Band::Lower);
        assert!(evicted > 2.0 && housed.open_beds() > evicted);
        let before = city.population();
        city.hold_court();
        housed.hold_court();
        assert_eq!(before - city.population(), leaving(evicted));
        assert_eq!(housed.population(), before);
        let left = city.residents().evicted(Band::Lower);
        assert!((evicted - left - leaving(evicted)).abs() < 1e-6);
        assert!(City::load(&save(&city)).is_ok());
    }

    #[test]
    fn debts_move_with_those_who_lost_their_home() {
        let mut city = town();
        city.rule_evictions(Some(Rule::ThreeMonths));
        pass(&mut city, 2);
        let owed = |city: &City| {
            let saved = city.households.saved();
            let housed = saved.cohorts.iter();
            let housed = housed.fold(0.0, |sum, it| sum + it.debt * it.households);
            let others = saved.evicted.values();
            (
                housed,
                others.fold(0.0, |sum, it| sum + it.debt * it.people),
            )
        };
        let (_, others) = owed(&city);
        assert!(others > 100_000.0, "{others} cents");
        let before = owed(&city);
        let mut aided = again(&city);
        assert_eq!(owed(&aided), before);
        aided.rule_evictions(None);
        aided.assist_renters(Help::Full);
        aided.rehome(aided.person_accessibility());
        aided.follow_residents();
        let after = owed(&aided);
        assert!(after.1 < before.1 / 2.0, "{before:?} {after:?}");
        let (before, after) = (before.0 + before.1, after.0 + after.1);
        assert!((after / before - 1.0).abs() < 0.01, "{before} {after}");
    }

    #[test]
    fn owners_repair_less_if_renters_do_not_pay() {
        let mut city = town();
        let mut paid = again(&city);
        paid.households.forgive();
        assert_eq!(paid.arrears(None, Rule::ThreeMonths).owed, 0.0);
        let condition = |city: &City| {
            let standing = city.buildings().standing().iter();
            standing.fold(0.0, |sum, it| sum + it.lifecycle.condition)
        };
        assert_eq!(condition(&city), condition(&paid));
        pass(&mut city, 1);
        pass(&mut paid, 1);
        assert!(condition(&city) < condition(&paid));
    }

    #[test]
    fn nobody_is_evicted_without_a_rule_or_from_homes_of_the_city() {
        let mut city = town();
        pass(&mut city, 3);
        assert_eq!(city.residents().homeless(), 0.0);
        let home = |city: &City| {
            let mut saved = city.households.saved().cohorts.into_iter();
            saved.find(|it| it.tenure == Tenure::Renter && it.debt > 1e5)
        };
        let home = home(&city).expect("someone owes a lot").building_id;
        let units = city.units().into_iter();
        let cell = units
            .map(|it| it.address)
            .find(|it| it.building_id() == home);
        let cell = cell.unwrap().cell;
        assert!(city.arrears(Some(cell), Rule::ThreeMonths).owed > 0.0);
        assert!(city.far_behind()[&cell] > 0.0);
        city.public_homes.add(cell);
        assert_eq!(
            city.arrears(Some(cell), Rule::ThreeMonths),
            Arrears::default()
        );
        assert!(!city.far_behind().contains_key(&cell));
        let before = city.households.people_at(cell);
        city.rule_evictions(Some(Rule::ThreeMonths));
        city.tick += 50;
        city.hold_court();
        assert!(city.evictions().evicted() > 0.0);
        assert_eq!(city.households.people_at(cell), before);
    }

    #[test]
    fn a_loaded_city_goes_on_with_its_evictions() {
        let mut city = town();
        city.rule_evictions(Some(Rule::SixMonths));
        pass(&mut city, 14);
        assert!(city.residents().evicted(Band::Lower) > 0.0);
        let mut loaded = again(&city);
        assert!(save(&city) == save(&loaded));
        for city in [&mut city, &mut loaded] {
            pass(city, 3);
        }
        assert!(save(&city) == save(&loaded));
    }

    #[test]
    fn saves_with_impossible_debts_are_refused() {
        let mut city = town();
        city.rule_evictions(Some(Rule::ThreeMonths));
        pass(&mut city, 2);
        let save = serde_json::to_value(city.saved()).unwrap();
        let opens = |save: &serde_json::Value| City::load(save.to_string().as_bytes()).is_ok();
        assert!(opens(&save));
        let evicted = "/households/evicted/lower";
        assert!(save.pointer(evicted).is_some());
        for (field, value) in [
            ("people", 1e6),
            ("debt", -1.0),
            ("savings", 0.5),
            ("people", -1.0),
        ] {
            let mut save = save.clone();
            save.pointer_mut(evicted).unwrap()[field] = value.into();
            assert!(!opens(&save), "{field} {value}");
        }
    }
}
