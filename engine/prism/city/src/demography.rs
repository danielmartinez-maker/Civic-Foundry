//! How many people of each age would live in a city in later years if nobody moved.
//!
//! People grow older, die and have children as in `life`, but by the averages: nothing is
//! drawn, and nothing of this is saved.

use crate::households::{Households, MONTH};
use crate::life::{OLDEST, birth_chance, yearly_risk};
use crate::people::{Age, Household};

/// Those who can become parents, in years.
const PARENTS: std::ops::RangeInclusive<usize> = 18..=45;
const AGES: usize = OLDEST as usize + 1;
const AGE_GROUPS: [Age; 4] = [Age::Child, Age::Youth, Age::Adult, Age::Senior];

/// The people of a city in a year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct People {
    /// Up to 17 years old.
    pub children: f64,
    /// From 18 to 64 years old.
    pub of_working_age: f64,
    pub seniors: f64,
}

impl People {
    fn of(ages: &[f64; AGES]) -> Self {
        let mut people = Self::default();
        for (years, count) in ages.iter().enumerate() {
            *match Age::of(years as i64) {
                Age::Child => &mut people.children,
                Age::Youth | Age::Adult => &mut people.of_working_age,
                Age::Senior => &mut people.seniors,
            } += count;
        }
        people
    }

    pub fn all(&self) -> f64 {
        self.children + self.of_working_age + self.seniors
    }

    /// How many children and seniors there are for each 100 people of working age.
    pub fn dependents(&self) -> Option<f64> {
        (self.of_working_age > 0.0)
            .then(|| 100.0 * (self.children + self.seniors) / self.of_working_age)
    }
}

/// What the years ahead start from.
#[derive(Clone, Debug, PartialEq)]
pub struct Demography {
    /// By full years.
    ages: [f64; AGES],
    /// The chance to die in the next year at each age, with the health that people have now.
    risks: [f64; AGES],
    /// For each person of the age of parents, in a year.
    births: f64,
}

impl Demography {
    /// `births` tells how many of the usual births a household has.
    pub(crate) fn of(households: &Households, births: impl Fn(&Household) -> f64) -> Self {
        let today = households.today();
        let mut ages = [0.0; AGES];
        // How many people of an age group there are, and how much more they die than usual.
        let mut groups = [(0.0, 0.0); AGE_GROUPS.len()];
        let mut expected = 0.0;
        for household in households.all() {
            for person in household.members.iter() {
                let years = person.years(today).clamp(0, OLDEST);
                ages[years as usize] += 1.0;
                let group = &mut groups[group(years)];
                group.0 += 1.0;
                group.1 += yearly_risk(years, f64::from(person.health)) / usual_risk(years);
            }
            if household.home().is_some() {
                expected += birth_chance(household, today) * births(household);
            }
        }
        let risks = std::array::from_fn(|years| {
            let years = years as i64;
            let (count, sum) = groups[group(years)];
            let more = if count > 0.0 { sum / count } else { 1.0 };
            f64::min(1.0, usual_risk(years) * more)
        });
        let parents: f64 = ages[PARENTS].iter().sum();
        Self {
            ages,
            risks,
            births: if parents > 0.0 {
                expected / parents
            } else {
                0.0
            },
        }
    }

    /// Who would live here in so many years. Homes have room for all.
    pub fn after(&self, years: u32) -> People {
        let mut ages = self.ages;
        for _ in 0..years {
            let born = self.births * ages[PARENTS].iter().sum::<f64>();
            let mut next = [0.0; AGES];
            for (at, count) in ages.iter().enumerate().take(AGES - 1) {
                next[at + 1] = count * self.survive(at);
            }
            next[0] = born;
            ages = next;
        }
        People::of(&ages)
    }

    fn survive(&self, years: usize) -> f64 {
        let month = 1.0 - self.risks[years] * MONTH;
        (0..12).fold(1.0, |left, _| left * month)
    }
}

fn group(years: i64) -> usize {
    let age = Age::of(years);
    AGE_GROUPS.iter().position(|&it| it == age).unwrap_or(0)
}

/// In usual health.
fn usual_risk(years: i64) -> f64 {
    yearly_risk(years, crate::life::usual_health(years))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::homes::{Address, Home};
    use crate::life::Surroundings;
    use crate::people::Place;

    fn town(people: u32) -> Households {
        let mut households = Households::new(7);
        households.arrive(people, 0);
        households
    }

    #[test]
    fn nobody_is_forgotten() {
        let households = town(3_000);
        let demography = Demography::of(&households, |_| 1.0);
        let now = demography.after(0);
        let ages = |age| {
            let all = households.all().flat_map(|it| it.members.iter());
            all.filter(|it| it.age(households.today()) == age).count() as f64
        };
        assert_eq!(now.children, ages(Age::Child));
        assert_eq!(now.of_working_age, ages(Age::Youth) + ages(Age::Adult));
        assert_eq!(now.seniors, ages(Age::Senior));
        assert_eq!(now.all(), households.people());
    }

    #[test]
    fn without_births_only_the_old_are_left_and_then_nobody() {
        let households = town(1_000);
        // Nobody has a home yet, so nobody has children.
        let demography = Demography::of(&households, |_| 1.0);
        let later = [10, 20, 60, 110].map(|years| demography.after(years));
        assert!(later.is_sorted_by(|a, b| a.all() > b.all()), "{later:?}");
        assert_eq!(later[1].children, 0.0);
        // Those who were born last are over 60 now.
        assert!(later[2].seniors > later[2].of_working_age);
        assert_eq!(later[3].all(), 0.0);
        let empty = Demography::of(&Households::new(7), |_| 1.0);
        assert_eq!(empty.after(5), People::default());
        assert_eq!(empty.after(5).dependents(), None);
    }

    /// The same rules, once with averages and once with what really happens.
    #[test]
    fn a_town_where_nobody_moves_is_close_to_what_was_expected() {
        let mut households = town(8_000);
        for household in households.change_all() {
            household.place = Place::Home(Address::new(household.number as usize % 50, 10));
        }
        let good = |_: Home| Surroundings {
            births: 1.0,
            care: 1.0,
            bad_air: 0.0,
            unburied: 0.0,
        };
        let demography = Demography::of(&households, |_| 1.0);
        for month in 1..=60 {
            households.live_month(month * 50, |_, _| f64::INFINITY, |_| 0.5, good);
        }
        let real = Demography::of(&households, |_| 1.0).after(0);
        let expected = demography.after(5);
        for (real, expected, what) in [
            (real.children, expected.children, "children"),
            (real.of_working_age, expected.of_working_age, "workers"),
            (real.seniors, expected.seniors, "seniors"),
            (real.all(), expected.all(), "all"),
        ] {
            let off = (real - expected).abs() / expected;
            assert!(off < 0.08, "{what}: {real}, expected {expected}");
        }
    }
}
