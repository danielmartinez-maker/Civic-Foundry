//! How incomes and savings are spread over households, and who is poor.

use prism_domain::wealth::SavedWealthYear;

/// What one person needs in a month besides a home, in dollars.
pub const NEEDS_ALONE: f64 = 300.0;
/// What everyone else in the same household needs. They share much.
pub const NEEDS_TOGETHER: f64 = 150.0;
/// The numbers are kept at the end of each year of this many ticks.
const YEAR: u64 = 600;
/// For so many years.
const MOST_YEARS: usize = 10;

/// Saved years that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidWealth;

/// What a household of this many people needs in a month besides its home, in dollars.
pub fn needs(people: f64) -> f64 {
    NEEDS_ALONE + NEEDS_TOGETHER * (people - 1.0)
}

/// How unequal amounts are that so many households have each, from 0 if all have the same
/// to almost 1 if one has everything. This is the Gini coefficient. No amount may be below 0.
pub fn gap(households: &[(f64, f64)]) -> f64 {
    let (mut count, mut total, mut below) = (0.0, 0.0, 0.0);
    for (households, amount) in by_amount(households) {
        let before = total;
        count += households;
        total += households * amount;
        below += households * (before + total);
    }
    if total <= 0.0 {
        return 0.0;
    }
    f64::max(0.0, 1.0 - below / (count * total))
}

fn by_amount(households: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut sorted = households.to_vec();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    sorted
}

/// The amount that half of all households do not exceed.
pub fn median(households: &[(f64, f64)]) -> f64 {
    let half = households.iter().fold(0.0, |sum, it| sum + it.0) / 2.0;
    let mut count = 0.0;
    let mut sorted = by_amount(households).into_iter();
    let found = sorted.find(|it| {
        count += it.0;
        count >= half
    });
    found.map_or(0.0, |it| it.1)
}

/// Earlier years, the oldest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WealthYears(Vec<SavedWealthYear>);

impl WealthYears {
    pub(crate) fn load(saved: Vec<SavedWealthYear>, now: u64) -> Result<Self, InvalidWealth> {
        let is_share = |share: f64| (0.0..=1.0).contains(&share);
        let is_possible = |it: &SavedWealthYear| {
            Self::ends_at(it.tick)
                && it.tick <= now
                && it.households.is_finite()
                && it.households > 0.0
                && (0.0..=it.households).contains(&it.poor)
                && is_share(it.income_gap)
                && is_share(it.savings_gap)
        };
        let is_valid = saved.len() <= MOST_YEARS
            && saved.iter().all(is_possible)
            && saved.is_sorted_by(|a, b| a.tick < b.tick);
        is_valid.then_some(Self(saved)).ok_or(InvalidWealth)
    }

    pub(crate) fn saved(&self) -> Vec<SavedWealthYear> {
        self.0.clone()
    }

    pub fn all(&self) -> &[SavedWealthYear] {
        &self.0
    }

    /// Whether a year ends at a tick.
    pub(crate) fn ends_at(tick: u64) -> bool {
        tick > 0 && tick.is_multiple_of(YEAR)
    }

    pub(crate) fn note(&mut self, year: SavedWealthYear) {
        if self.0.len() == MOST_YEARS {
            self.0.remove(0);
        }
        self.0.push(year);
    }
}

/// The number of the year that ends at a tick, from 1.
pub fn year_number(tick: u64) -> u64 {
    tick / YEAR
}

#[cfg(test)]
mod tests {
    use super::*;

    fn year(number: u64) -> SavedWealthYear {
        SavedWealthYear {
            tick: number * YEAR,
            households: 10.0,
            poor: 2.5,
            income_gap: 0.3,
            savings_gap: 0.6,
        }
    }

    #[test]
    fn the_gap_goes_from_none_to_almost_one() {
        assert_eq!(gap(&[]), 0.0);
        assert_eq!(gap(&[(3.0, 0.0), (1.0, 0.0)]), 0.0);
        assert!(gap(&[(3.0, 500.0), (0.5, 500.0)]).abs() < 1e-12);
        // One of four has everything.
        assert!((gap(&[(1.0, 80.0), (3.0, 0.0)]) - 0.75).abs() < 1e-12);
        // Half has three times as much as the others, in any order and any groups.
        for them in [
            vec![(1.0, 1.0), (1.0, 3.0)],
            vec![(5.0, 3.0), (2.0, 1.0), (3.0, 1.0)],
        ] {
            assert!((gap(&them) - 0.25).abs() < 1e-12);
        }
    }

    #[test]
    fn half_of_all_have_no_more_than_the_median() {
        assert_eq!(median(&[]), 0.0);
        assert_eq!(median(&[(1.0, 9.0), (1.0, 1.0), (1.0, 5.0)]), 5.0);
        assert_eq!(median(&[(10.0, 7.0), (1.0, 1.0), (1.0, 100.0)]), 7.0);
    }

    #[test]
    fn larger_households_need_more_but_less_for_each() {
        assert_eq!(needs(1.0), 300.0);
        assert_eq!(needs(4.0), 750.0);
    }

    #[test]
    fn years_are_kept_for_a_while() {
        let mut years = WealthYears::default();
        assert!(years.saved().is_empty());
        for number in 1..=12 {
            years.note(year(number));
        }
        let ends: Vec<_> = years.all().iter().map(|it| year_number(it.tick)).collect();
        assert_eq!(ends, (3..=12).collect::<Vec<_>>());
        assert!(!WealthYears::ends_at(0) && !WealthYears::ends_at(650));
        assert!(WealthYears::ends_at(1_200));
    }

    #[test]
    fn impossible_years_are_refused() {
        let now = 20 * YEAR + 7;
        let valid = vec![year(18), year(20)];
        let loaded = WealthYears::load(valid.clone(), now).unwrap();
        assert_eq!(loaded.saved(), valid);
        let change = |change: fn(&mut Vec<SavedWealthYear>)| {
            let mut years = vec![year(18), year(20)];
            change(&mut years);
            WealthYears::load(years, now)
        };
        for years in [
            change(|it| it[1].tick = 21 * YEAR),
            change(|it| it[1].tick = 18 * YEAR),
            change(|it| it[0].tick = 0),
            change(|it| it[0].tick += 1),
            change(|it| it[0].households = 0.0),
            change(|it| it[0].poor = 10.5),
            change(|it| it[0].poor = -1.0),
            change(|it| it[0].income_gap = 1.5),
            change(|it| it[1].savings_gap = f64::NAN),
            change(|it| *it = (1..=11).map(year).collect()),
        ] {
            assert_eq!(years, Err(InvalidWealth));
        }
    }
}
