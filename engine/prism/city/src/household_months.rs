//! How the households of a city were in earlier months. It only watches: nothing in the city
//! depends on it.

use crate::Invalid;
use crate::city::TICKS_PER_MONTH;
use crate::households::Households;
pub use prism_domain::people::SavedHouseholdMonth as Month;

/// The oldest months go if there are more than this. They are two years.
pub const MOST_MONTHS: usize = 24;
/// Far more than a city has, in cents.
const MOST_MONEY: i64 = 1 << 62;

/// The oldest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Months(Vec<Month>);

impl Months {
    pub(crate) fn load(saved: Vec<Month>, now: u64) -> Result<Self, Invalid> {
        let is_possible = |it: &Month| {
            let workers = u64::from(it.employed) + u64::from(it.unemployed);
            let money = [it.income, it.spending, it.savings, it.debt];
            it.tick > 0
                && it.tick <= now
                && it.tick.is_multiple_of(TICKS_PER_MONTH)
                && it.households <= it.people
                && workers <= u64::from(it.people)
                && money.iter().all(|it| (0..=MOST_MONEY).contains(it))
        };
        let is_valid = saved.len() <= MOST_MONTHS
            && saved.iter().all(is_possible)
            && saved.is_sorted_by(|a, b| a.tick < b.tick);
        is_valid
            .then_some(Self(saved))
            .ok_or(Invalid("months of households"))
    }

    pub(crate) fn saved(&self) -> Vec<Month> {
        self.0.clone()
    }

    pub fn all(&self) -> &[Month] {
        &self.0
    }

    fn note(&mut self, month: Month) {
        if self.0.len() == MOST_MONTHS {
            self.0.remove(0);
        }
        self.0.push(month);
    }
}

/// The number of the month that ends at a tick, from 1.
pub fn month_number(tick: u64) -> u64 {
    tick / TICKS_PER_MONTH
}

impl Households {
    /// The last months of everyone in the city.
    pub fn months(&self) -> &Months {
        &self.months
    }

    /// Writes down how everyone is, after all that happens at the end of a month.
    pub(crate) fn end_month(&mut self, tick: u64) {
        let today = self.today();
        let money = self.books.month;
        let mut month = Month {
            tick,
            income: money.wages + money.support + money.allowance,
            spending: money.living + money.rent + money.public_rent + money.homes,
            ..Month::default()
        };
        for (_, household) in self.enumerate() {
            month.households += 1;
            month.people += household.members.len() as u32;
            month.savings += household.savings;
            month.debt += household.debt;
            for person in household.members.iter().filter(|it| it.is_worker(today)) {
                *match person.job {
                    Some(_) => &mut month.employed,
                    None => &mut month.unemployed,
                } += 1;
            }
        }
        self.months.note(month);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;

    fn pass(city: &mut City, months: u64) {
        let last = (city.tick / TICKS_PER_MONTH + months) * TICKS_PER_MONTH;
        while city.tick < last {
            city.step().unwrap();
        }
    }

    #[test]
    fn each_month_says_how_everyone_was() {
        let mut city = City::living().ok().unwrap();
        let before = city.households().months().all().len();
        for _ in 0..8 {
            pass(&mut city, 1);
            let households = city.households();
            let month = *households.months().all().last().unwrap();
            assert_eq!(month.tick, city.tick);
            assert_eq!(month.savings - month.debt, households.wealth());
            let books = households.books().month;
            assert_eq!(month.income, books.wages + books.support + books.allowance);
            let people = households.enumerate().map(|(_, it)| it.members.len());
            assert_eq!(month.people as usize, people.sum::<usize>());
            assert_eq!(month.households as usize, households.enumerate().count());
            // Those without a home are not in the summary.
            let summary = households.summary().by_status;
            assert!(f64::from(month.employed) >= summary.employed);
            assert!(f64::from(month.unemployed) >= summary.unemployed);
            assert!(month.employed > 0 && month.spending > 0);
        }
        assert_eq!(city.households().months().all().len(), before + 8);
    }

    #[test]
    fn only_the_last_two_years_are_kept() {
        let mut months = Months::default();
        for number in 1..=30 {
            let tick = number * TICKS_PER_MONTH;
            months.note(Month {
                tick,
                ..Month::default()
            });
        }
        let numbers = months.all().iter().map(|it| month_number(it.tick));
        assert!(numbers.eq(7..=30));
    }

    #[test]
    fn a_loaded_city_goes_on_with_its_months() {
        let save = |city: &City| serde_json::to_string(&city.saved()).unwrap();
        assert!(!save(&City::starter().ok().unwrap()).contains("\"months\""));
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 3);
        let mut loaded = City::load(save(&city).as_bytes()).unwrap();
        assert!(loaded.households().months().all().len() >= 3);
        assert_eq!(loaded.households().months(), city.households().months());
        pass(&mut city, 2);
        pass(&mut loaded, 2);
        assert_eq!(save(&loaded), save(&city));
    }

    #[test]
    fn saves_only_have_months_that_can_be() {
        let month = Month {
            tick: 100,
            people: 5,
            households: 2,
            employed: 2,
            unemployed: 1,
            ..Month::default()
        };
        let load = |months: &[Month]| Months::load(months.to_vec(), 200);
        assert_eq!(load(&[month]).unwrap().all(), [month]);
        let next = Month { tick: 150, ..month };
        assert!(load(&[month, next]).is_ok());
        for wrong in [
            vec![next, month],
            vec![month, month],
            vec![Month { tick: 0, ..month }],
            vec![Month { tick: 120, ..month }],
            vec![Month { tick: 250, ..month }],
            vec![Month {
                households: 6,
                ..month
            }],
            vec![Month {
                unemployed: 4,
                ..month
            }],
            vec![Month { debt: -1, ..month }],
        ] {
            assert!(load(&wrong).is_err(), "{wrong:?}");
        }
        let many = (1..=25).map(|it| Month {
            tick: it * 50,
            ..month
        });
        assert!(Months::load(many.collect(), 5_000).is_err());
    }
}
