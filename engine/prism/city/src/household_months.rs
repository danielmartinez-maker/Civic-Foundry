//! How the households of a city were in earlier months. It only watches: nothing in the city
//! depends on it.

use crate::Invalid;
use crate::city::TICKS_PER_MONTH;
use crate::households::{Households, KINDS};
use prism_domain::households::HouseholdKind;
pub use prism_domain::people::{
    SavedHouseholdKindMonth as KindMonth, SavedHouseholdMonth as Month,
};

/// The oldest months go if there are more than this. They are two years.
pub const MOST_MONTHS: usize = 24;
/// Far more than a city has, in cents.
const MOST_MONEY: i64 = 1 << 62;

/// The oldest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Months {
    history: Vec<Month>,
    record_kinds: bool,
}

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
                && kind_totals_match(it)
        };
        let is_valid = saved.len() <= MOST_MONTHS
            && saved.iter().all(is_possible)
            && saved.is_sorted_by(|a, b| a.tick < b.tick);
        is_valid
            .then_some(Self {
                history: saved,
                record_kinds: false,
            })
            .ok_or(Invalid("months of households"))
    }

    pub(crate) fn saved(&self) -> Vec<Month> {
        self.history.clone()
    }

    pub fn all(&self) -> &[Month] {
        &self.history
    }

    pub fn records_kinds(&self) -> bool {
        self.record_kinds
    }

    pub(crate) fn set_record_kinds(&mut self, enabled: bool) {
        self.record_kinds = enabled;
    }

    fn note(&mut self, month: Month) {
        if self.history.len() == MOST_MONTHS {
            self.history.remove(0);
        }
        self.history.push(month);
    }
}

fn kind_totals_match(month: &Month) -> bool {
    let Some(cohorts) = &month.by_kind else {
        return true;
    };
    let valid = cohorts.iter().zip(KINDS).all(|(part, kind)| {
        let workers = u64::from(part.employed) + u64::from(part.unemployed);
        part.kind == kind
            && part.households <= part.people
            && workers <= u64::from(part.people)
            && (0..=MOST_MONEY).contains(&part.savings)
            && (0..=MOST_MONEY).contains(&part.debt)
            && (part.households > 0 || (part.people == 0 && part.savings == 0 && part.debt == 0))
    });
    let count =
        |get: fn(&KindMonth) -> u32| cohorts.iter().map(|part| u64::from(get(part))).sum::<u64>();
    let stock = |get: fn(&KindMonth) -> i64| {
        cohorts
            .iter()
            .map(|part| i128::from(get(part)))
            .sum::<i128>()
    };
    valid
        && count(|p| p.people) == u64::from(month.people)
        && count(|p| p.households) == u64::from(month.households)
        && count(|p| p.employed) == u64::from(month.employed)
        && count(|p| p.unemployed) == u64::from(month.unemployed)
        && stock(|p| p.savings) == i128::from(month.savings)
        && stock(|p| p.debt) == i128::from(month.debt)
}

fn empty_kind(kind: HouseholdKind) -> KindMonth {
    KindMonth {
        kind,
        people: 0,
        households: 0,
        employed: 0,
        unemployed: 0,
        savings: 0,
        debt: 0,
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

    pub(crate) fn set_household_kind_history(&mut self, enabled: bool) {
        self.months.set_record_kinds(enabled);
    }

    /// Writes down how everyone is, after all that happens at the end of a month.
    pub(crate) fn end_month(&mut self, tick: u64) {
        let today = self.today();
        let money = self.books.month;
        let mut month = Month {
            tick,
            income: money.wages + money.support + money.allowance,
            spending: money.living + money.rent + money.public_rent + money.homes,
            by_kind: self
                .months
                .records_kinds()
                .then(|| Box::new(KINDS.map(empty_kind))),
            ..Month::default()
        };
        for (_, household) in self.enumerate() {
            month.households += 1;
            month.people += household.members.len() as u32;
            month.savings += household.savings;
            month.debt += household.debt;
            let mut employed = 0;
            let mut unemployed = 0;
            for person in household.members.iter().filter(|it| it.is_worker(today)) {
                *match person.job {
                    Some(_) => &mut employed,
                    None => &mut unemployed,
                } += 1;
            }
            month.employed += employed;
            month.unemployed += unemployed;
            if let Some(part) = month
                .by_kind
                .as_mut()
                .and_then(|parts| parts.iter_mut().find(|part| part.kind == household.kind))
            {
                part.households += 1;
                part.people += household.members.len() as u32;
                part.savings += household.savings;
                part.debt += household.debt;
                part.employed += employed;
                part.unemployed += unemployed;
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
            let month = households.months().all().last().unwrap();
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
    fn household_kind_history_actual_month_partition_and_replay() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 1);
        assert!(
            city.households()
                .months()
                .all()
                .iter()
                .all(|m| m.by_kind.is_none())
        );
        let baseline = city.save_file().unwrap();
        let mut replay = City::load(&baseline).unwrap();
        city.set_household_kind_history(true);
        assert!(replay.redo(&city.journal().entries().last().unwrap().edit));
        pass(&mut city, 1);
        pass(&mut replay, 1);
        assert_eq!(city.save_file(), replay.save_file());
        let observed = city.households();
        let month = observed.months().all().last().unwrap();
        let cohorts = month.by_kind.as_ref().unwrap();
        for cohort in cohorts.iter() {
            let homes = observed
                .enumerate()
                .map(|(_, household)| household)
                .filter(|household| household.kind == cohort.kind)
                .collect::<Vec<_>>();
            assert_eq!(cohort.households as usize, homes.len());
            assert_eq!(
                cohort.people as usize,
                homes.iter().map(|h| h.members.len()).sum::<usize>()
            );
            assert_eq!(cohort.savings, homes.iter().map(|h| h.savings).sum::<i64>());
            assert_eq!(cohort.debt, homes.iter().map(|h| h.debt).sum::<i64>());
            let mut worked = 0;
            let mut searching = 0;
            for h in homes {
                for person in h.members.iter().filter(|p| p.is_worker(observed.today())) {
                    if person.job.is_some() {
                        worked += 1;
                    } else {
                        searching += 1;
                    }
                }
            }
            assert_eq!((cohort.employed, cohort.unemployed), (worked, searching));
        }
        assert_eq!(cohorts.iter().map(|c| c.people).sum::<u32>(), month.people);
        assert!(
            observed
                .months()
                .all()
                .iter()
                .rev()
                .nth(1)
                .unwrap()
                .by_kind
                .is_none()
        );
        let saved = city.save_file().unwrap();
        let mut loaded = City::load(&saved).unwrap();
        assert_eq!(loaded.save_file(), Some(saved));
        loaded.set_household_kind_history(false);
        pass(&mut loaded, 1);
        let history = loaded.households().months().all();
        assert!(history.last().unwrap().by_kind.is_none());
        assert_eq!(history.iter().rev().nth(1).unwrap(), month);
    }

    #[test]
    fn household_kind_history_refuses_wrong_cohort_totals_and_duplicates() {
        let mut city = City::living().ok().unwrap();
        city.set_household_kind_history(true);
        pass(&mut city, 1);
        let month = city.households().months().all().last().unwrap().clone();
        let mut invalid = month.clone();
        invalid.by_kind.as_mut().unwrap()[0].people += 1;
        assert!(Months::load(vec![invalid], city.tick).is_err());
        let mut invalid = month.clone();
        invalid.by_kind.as_mut().unwrap()[0].kind = invalid.by_kind.as_ref().unwrap()[1].kind;
        assert!(Months::load(vec![invalid], city.tick).is_err());
        let mut invalid = month.clone();
        invalid.by_kind.as_mut().unwrap()[0].savings = i64::MAX;
        assert!(Months::load(vec![invalid], city.tick).is_err());
        assert!(Months::load(vec![month], city.tick).is_ok());
    }

    #[test]
    fn household_kind_history_retention_and_setting_validation() {
        let mut history = Months::default();
        for number in 1..=25 {
            history.note(Month {
                tick: number * TICKS_PER_MONTH,
                by_kind: (number == 1 || number == 2).then(|| Box::new(KINDS.map(empty_kind))),
                ..Month::default()
            });
        }
        assert_eq!(history.all().len(), 24);
        assert_eq!(month_number(history.all()[0].tick), 2);
        assert_eq!(
            history.all().iter().filter(|m| m.by_kind.is_some()).count(),
            1
        );
        assert!(Months::load(history.saved(), 25 * TICKS_PER_MONTH).is_ok());

        let mut city = City::living().ok().unwrap();
        let baseline = city.save_file().unwrap();
        assert!(!String::from_utf8_lossy(&baseline).contains("recordHouseholdKindHistory"));
        city.set_household_kind_history(true);
        let mut damaged: serde_json::Value =
            serde_json::from_slice(&city.save_file().unwrap()).unwrap();
        damaged["residents"]["recordHouseholdKindHistory"] = serde_json::json!("bad");
        assert!(City::load(&serde_json::to_vec(&damaged).unwrap()).is_err());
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
        assert_eq!(
            load(std::slice::from_ref(&month)).unwrap().all(),
            std::slice::from_ref(&month)
        );
        let next = Month {
            tick: 150,
            ..month.clone()
        };
        assert!(load(&[month.clone(), next.clone()]).is_ok());
        for wrong in [
            vec![next, month.clone()],
            vec![month.clone(), month.clone()],
            vec![Month {
                tick: 0,
                ..month.clone()
            }],
            vec![Month {
                tick: 120,
                ..month.clone()
            }],
            vec![Month {
                tick: 250,
                ..month.clone()
            }],
            vec![Month {
                households: 6,
                ..month.clone()
            }],
            vec![Month {
                unemployed: 4,
                ..month.clone()
            }],
            vec![Month {
                debt: -1,
                ..month.clone()
            }],
        ] {
            assert!(load(&wrong).is_err(), "{wrong:?}");
        }
        let many = (1..=25).map(|it| Month {
            tick: it * 50,
            ..month.clone()
        });
        assert!(Months::load(many.collect(), 5_000).is_err());
    }
}
