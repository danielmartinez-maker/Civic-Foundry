//! Who has how much, and who is poor, from the homes and the work that there are.

use std::collections::BTreeMap;

use prism_domain::wealth::SavedWealthYear;

use super::City;
use crate::homes::{Band, Home, Incomes, Tenure};
use crate::households::HouseholdKind;
use crate::rent_assistance::{Help, aid};
use crate::wealth::{WealthYears, gap, median, needs};

/// How many households there are, and how many of them are poor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Poverty {
    pub households: f64,
    pub poor: f64,
}

impl Poverty {
    /// From 0 to 1.
    pub fn share(&self) -> f64 {
        if self.households > 0.0 {
            self.poor / self.households
        } else {
            0.0
        }
    }

    fn add(&mut self, is_poor: bool) {
        self.households += 1.0;
        if is_poor {
            self.poor += 1.0;
        }
    }
}

/// Everyone who has a home.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wealth {
    pub all: Poverty,
    pub by_kind: BTreeMap<HouseholdKind, Poverty>,
    pub by_building: BTreeMap<usize, Poverty>,
    /// Dollars in a month.
    pub median_income: f64,
    pub median_savings: f64,
    /// From 0, if all have the same, to 1.
    pub income_gap: f64,
    pub savings_gap: f64,
}

impl City {
    pub fn wealth(&self) -> Wealth {
        self.wealth_if(false, self.rent_help(), self.incomes())
    }

    /// What it would be if everyone who wants to `has_work`, and renters with low
    /// incomes got this help and had these wages.
    pub fn wealth_if(&self, has_work: bool, help: Help, incomes: Incomes) -> Wealth {
        let cells = self.households.home_cells();
        let buildings = self.cores.each(&cells, |&cell| {
            let mut last: Option<(Home, f64)> = None;
            let means = self.households.means_at(cell, has_work, incomes);
            let means = means.map(|means| {
                let home = means.home;
                // Households in the same homes come one after another.
                let cost = match last {
                    Some((before, cost)) if before == home => cost,
                    _ => self.cost_at_home(home, help, incomes),
                };
                last = Some((home, cost));
                let is_poor = means.income - cost < needs(means.household.size());
                (means.household.kind, is_poor, means.income, means.savings)
            });
            means.collect::<Vec<_>>()
        });
        let mut wealth = Wealth::default();
        let [mut earned, mut savings] = [const { Vec::new() }; 2];
        for (cell, households) in cells.into_iter().zip(buildings) {
            let mut here = Poverty::default();
            for (kind, is_poor, income, saved) in households {
                wealth.all.add(is_poor);
                wealth.by_kind.entry(kind).or_default().add(is_poor);
                here.add(is_poor);
                earned.push((1.0, income));
                savings.push((1.0, saved));
            }
            wealth.by_building.insert(cell, here);
        }
        let both = [&earned, &savings];
        // Each sorts everyone once more.
        let found = self.cores.map(
            4,
            || (),
            |(), at| {
                let of = both[at % 2];
                if at < 2 { median(of) } else { gap(of) }
            },
        );
        if let [income, saved, income_gap, savings_gap] = found[..] {
            wealth.median_income = income;
            wealth.median_savings = saved;
            wealth.income_gap = income_gap;
            wealth.savings_gap = savings_gap;
        }
        wealth
    }

    /// What a household in this home pays for it in a month, with this help.
    pub(super) fn cost_at_home(&self, home: Home, help: Help, incomes: Incomes) -> f64 {
        let offer = self.market.offer(home.address, home.tenure);
        let cost = offer.map_or(0.0, |it| it.monthly_cost);
        if home.band == Band::Lower && home.tenure == Tenure::Renter {
            cost - aid(help, cost, incomes)
        } else {
            cost
        }
    }

    pub fn wealth_years(&self) -> &WealthYears {
        &self.wealth_years
    }

    /// Keeps the numbers of a year that ends now.
    pub(super) fn note_wealth(&mut self) {
        let wealth = self.wealth();
        if wealth.all.households > 0.0 {
            self.wealth_years.note(SavedWealthYear {
                tick: self.tick,
                households: wealth.all.households,
                poor: wealth.all.poor,
                income_gap: wealth.income_gap,
                savings_gap: wealth.savings_gap,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town() -> City {
        City::living().ok().unwrap()
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    #[test]
    fn all_households_are_counted_once() {
        let mut city = town();
        pass(&mut city, 600);
        let wealth = city.wealth();
        let count = city.households().summary().households;
        assert!(count > 10.0);
        let is_all = |it: &Poverty| {
            (it.households - count).abs() < 1e-6 && (it.poor - wealth.all.poor).abs() < 1e-6
        };
        let sum = |parts: Vec<&Poverty>| {
            parts.iter().fold(Poverty::default(), |sum, it| Poverty {
                households: sum.households + it.households,
                poor: sum.poor + it.poor,
            })
        };
        assert!(is_all(&wealth.all));
        assert!(is_all(&sum(wealth.by_kind.values().collect())));
        assert!(is_all(&sum(wealth.by_building.values().collect())));
        for gap in [wealth.income_gap, wealth.savings_gap] {
            assert!(gap > 0.05 && gap < 1.0, "{gap}");
        }
        assert!(wealth.median_income > 500.0 && wealth.median_income < 4_500.0);
    }

    #[test]
    fn work_and_help_with_the_rent_lift_people_out_of_poverty() {
        let mut city = town();
        pass(&mut city, 1_200);
        let poor = |has_work, help| city.wealth_if(has_work, help, city.incomes()).all.poor;
        let jobless = poor(false, Help::None);
        let working = poor(true, Help::None);
        let helped = poor(true, Help::Full);
        assert!(
            jobless > working && working > helped,
            "{jobless} {working} {helped}"
        );
        assert!(poor(true, Help::Half) >= helped);
    }

    #[test]
    fn help_counts_as_it_does_for_what_homes_cost() {
        let mut city = town();
        pass(&mut city, 1_200);
        // Homes get the prices of now, as they do when help starts.
        city.assist_renters(Help::None);
        let expected = city.wealth_if(false, Help::Full, city.incomes());
        assert_ne!(expected, city.wealth());
        city.assist_renters(Help::Full);
        assert_eq!(city.wealth(), expected);
    }

    #[test]
    fn a_city_remembers_its_years() {
        let mut city = town();
        let start = city.tick;
        while city.wealth_years().all().len() < 2 {
            pass(&mut city, 1);
            assert!(city.tick < start + 1_300, "no year was kept");
        }
        let last = *city.wealth_years().all().last().unwrap();
        assert!(last.households > 0.0 && last.tick <= city.tick);
        let save = serde_json::to_vec(&city.saved()).unwrap();
        let mut again = City::load(&save).ok().unwrap();
        assert_eq!(again.wealth_years(), city.wealth_years());
        pass(&mut again, 650);
        pass(&mut city, 650);
        assert_eq!(again.wealth_years(), city.wealth_years());
        let mut save: serde_json::Value = serde_json::from_slice(&save).unwrap();
        save["wealth"][0]["poor"] = (-1.0).into();
        assert!(City::load(save.to_string().as_bytes()).is_err());
    }

    #[test]
    fn an_empty_city_has_no_poor() {
        let city = City::starter().ok().unwrap();
        let wealth = city.wealth();
        assert_eq!(wealth.all, Poverty::default());
        assert_eq!(wealth.all.share(), 0.0);
        assert_eq!((wealth.income_gap, wealth.median_savings), (0.0, 0.0));
    }
}
