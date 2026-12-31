//! Renters who fall behind with their rent, and what happens to them.

use std::collections::BTreeMap;

use super::City;
use crate::evictions::{DECIDED, Evictions, FAR_BEHIND, Rule, leaving, months};
use crate::homes::{BANDS, Home, Tenure};

/// Renters of private owners, in households.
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
        let homes: Box<dyn Iterator<Item = _>> = match cell {
            Some(cell) => Box::new(self.households.living_at(cell)),
            None => Box::new(self.households.at_home()),
        };
        for (home, household) in homes {
            let Some(rent) = self.private_rent(home) else {
                continue;
            };
            let debt = household.debt as f64 / 100.0;
            all.renters += 1.0;
            all.owed += debt;
            if debt > 0.0 {
                all.behind += 1.0;
            }
            if debt >= rent * months(rule) {
                all.cases += 1.0;
            }
        }
        all
    }

    /// How many people in each building are far behind with the rent.
    pub(super) fn far_behind(&self) -> BTreeMap<usize, f64> {
        let mut people = BTreeMap::new();
        for (home, household) in self.households.at_home() {
            if household.debt == 0 {
                continue;
            }
            let rent = self.private_rent(home);
            if rent.is_some_and(|rent| household.debt as f64 / 100.0 >= rent * FAR_BEHIND) {
                *people.entry(home.address.cell).or_default() += household.size();
            }
        }
        people
    }

    /// Some of those who were evicted and found neither a home nor a bed in a shelter leave
    /// the city.
    fn leave_without_bed(&mut self) {
        let evicted = BANDS.iter();
        let evicted = evicted.fold(0.0, |sum, &band| sum + self.households.evicted(band));
        if evicted == 0.0 {
            return;
        }
        let without_bed = self.households.homeless() - self.sheltered();
        let people = leaving(f64::min(evicted, without_bed));
        let evicted: Vec<_> = (self.households.all().iter())
            .filter(|it| it.is_evicted())
            .map(|it| it.number)
            .collect();
        self.households.send_away(people, evicted.into_iter());
    }

    /// Lets courts decide the cases of a month. Those who lose their home look for another
    /// from the next month on. Returns whether someone did, and residents are to be counted.
    #[must_use]
    pub(super) fn hold_court(&mut self) -> bool {
        self.leave_without_bed();
        let Some(limit) = self.evictions.limit(self.tick) else {
            self.evictions.note(0.0);
            return false;
        };
        let rents: BTreeMap<_, _> = self
            .households
            .housed()
            .keys()
            .filter_map(|&home| Some((home, self.private_rent(home)?)))
            .collect();
        let is_case = |home: Home, debt: f64| rents.get(&home).is_some_and(|it| debt >= it * limit);
        let lost = self.households.evict(self.tick, is_case, DECIDED);
        self.evictions
            .note(lost.values().fold(0.0, |sum, people| sum + people));
        if !lost.is_empty() {
            self.residents.note_evicted(&lost);
        }
        !lost.is_empty()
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

    /// Goes on until so many people lost their home and look for another.
    fn evict(city: &mut City, people: f64) {
        city.rule_evictions(Some(Rule::ThreeMonths));
        let start = city.tick;
        while city.households().evicted(Band::Lower) < people {
            pass(city, 1);
            assert!(city.tick < start + 3_000, "all keep their homes");
        }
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
        assert!((city.households().homeless() - evicted).abs() < 1e-6);
        assert_eq!(calm.households().homeless(), 0.0);
        // They stay in the city, and someone new can get an empty home.
        assert!(city.population() >= calm.population());

        let (mut cases, mut evicted) = (before.cases, evicted);
        for _ in 0..12 {
            cases += city.arrears(None, Rule::ThreeMonths).cases;
            pass(&mut city, 1);
            evicted += city.evictions().evicted();
        }
        // Most households have more than one person.
        let people = evicted / (cases * DECIDED);
        assert!((0.5..5.0).contains(&people), "{evicted} of {cases}");
    }

    #[test]
    fn those_who_lost_their_home_find_none_that_they_cannot_pay() {
        /// Whether a rental home that they can or cannot pay has room for the smallest
        /// household that looks for one.
        fn is_free(city: &City, affordable: bool) -> bool {
            let all = city.households.all().iter().filter(|it| it.is_evicted());
            let least = all.map(|it| it.size()).fold(f64::INFINITY, f64::min);
            let offers = city.market().offers().iter();
            let mut offers = offers.filter(|it| {
                let is_affordable = it.affordability(Band::Lower) > 0.0;
                it.tenure == Tenure::Renter && is_affordable == affordable
            });
            offers.any(|it| {
                it.capacity - city.households().residents_of(it.address, it.tenure) >= least
            })
        }
        let mut city = town();
        // Until there is room for some of them, but only where they cannot pay the rent.
        let end = city.tick + 3_000;
        loop {
            evict(&mut city, 4.0);
            city.rehome(city.person_accessibility());
            assert!(!is_free(&city, true), "one that they can pay is left");
            if is_free(&city, false) {
                break;
            }
            pass(&mut city, 1);
            assert!(city.tick < end, "all homes are full");
        }
        let evicted = city.households().evicted(Band::Lower);
        assert!(evicted > 1.0, "{evicted}");
        // With help they can pay other homes.
        let mut aided = again(&city);
        aided.assist_renters(Help::Full);
        aided.rule_evictions(None);
        pass(&mut aided, 2);
        let left = aided.households().evicted(Band::Lower);
        assert!(left < evicted / 2.0, "{left} of {evicted}");
    }

    #[test]
    fn those_without_a_bed_leave_the_city() {
        let mut city = town();
        evict(&mut city, 3.0);
        city.rule_evictions(None);
        let mut housed = again(&city);
        let width = housed.world.terrain().grid.width;
        let site = (0..housed.world.terrain().buildable.len())
            .map(|cell| ((cell % width) as f64, (cell / width) as f64))
            .find(|&(x, y)| housed.place_shelter(x, y).is_ok());
        assert!(site.is_some());
        let evicted = city.households().evicted(Band::Lower);
        assert!(
            evicted > 2.0 && housed.open_beds() > evicted,
            "{evicted} {}",
            housed.open_beds()
        );
        let before = city.population();
        let _ = city.hold_court();
        let _ = housed.hold_court();
        // Households leave as a whole.
        let gone = before - city.population();
        assert!(
            (leaving(evicted)..leaving(evicted) + 6.0).contains(&gone),
            "{gone}"
        );
        assert_eq!(housed.population(), before);
        let left = city.households().evicted(Band::Lower);
        assert_eq!(evicted - left, gone);
        assert!(City::load(&save(&city)).is_ok());
    }

    #[test]
    fn debts_move_with_those_who_lost_their_home() {
        let mut city = town();
        evict(&mut city, 4.0);
        let owed = |city: &City| {
            let debts = |of_evicted| {
                let all = city.households.all().iter();
                let these = all.filter(|it| it.is_evicted() == of_evicted);
                these.map(|it| it.debt).sum::<i64>() as f64
            };
            (debts(false), debts(true))
        };
        let (_, others) = owed(&city);
        assert!(others > 100_000.0, "{others} cents");
        let before = owed(&city);
        let mut aided = again(&city);
        assert_eq!(owed(&aided), before);
        aided.rule_evictions(None);
        aided.assist_renters(Help::Full);
        aided.rehome(aided.person_accessibility());
        let after = owed(&aided);
        // As many as there are homes for find one, and take what they owe with them.
        let evicted = |city: &City| city.households().evicted(Band::Lower);
        assert!(evicted(&aided) < evicted(&city));
        let (gone, come) = (before.1 - after.1, after.0 - before.0);
        assert!(gone > 100_000.0, "{before:?} {after:?}");
        assert!((come / gone - 1.0).abs() < 0.01, "{before:?} {after:?}");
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
        pass(&mut city, 12);
        // Others may be without a home for a while, if they found none.
        assert!(!city.households.all().iter().any(|it| it.is_evicted()));
        let home = |city: &City| {
            let mut homes = city.households.at_home();
            let home = homes.find(|(home, it)| home.tenure == Tenure::Renter && it.debt > 100_000);
            home.map(|it| it.0)
        };
        let home = home(&city).expect("someone owes a lot");
        let cell = home.address.cell;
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
        let mut evicted = 0.0;
        for _ in 0..12 {
            city.tick += 50;
            let _ = city.hold_court();
            evicted += city.evictions().evicted();
        }
        assert!(evicted > 0.0);
        assert_eq!(city.households.people_at(cell), before);
    }

    #[test]
    fn a_loaded_city_goes_on_with_its_evictions() {
        let mut city = town();
        city.rule_evictions(Some(Rule::SixMonths));
        pass(&mut city, 14);
        while city.households().evicted(Band::Lower) == 0.0 {
            pass(&mut city, 1);
            assert!(city.tick < 6_000, "all keep their homes");
        }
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
        evict(&mut city, 1.0);
        let save = serde_json::to_value(city.saved()).unwrap();
        let opens = |save: &serde_json::Value| City::load(save.to_string().as_bytes()).is_ok();
        assert!(opens(&save));
        let evicted = city.households.all().iter();
        let evicted = evicted.clone().position(|it| it.is_evicted()).unwrap();
        let evicted = format!("/residents/households/{evicted}");
        for (field, value) in [
            ("debt", serde_json::json!(-1)),
            ("savings", serde_json::json!(0.5)),
            ("buildingId", serde_json::json!("building:1,1")),
            ("lost", serde_json::json!({ "buildingId": "nowhere" })),
            ("people", serde_json::json!([])),
        ] {
            let mut save = save.clone();
            save.pointer_mut(&evicted).unwrap()[field] = value.clone();
            assert!(!opens(&save), "{field} {value}");
        }
    }
}
