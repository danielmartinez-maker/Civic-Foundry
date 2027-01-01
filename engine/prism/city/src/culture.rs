//! Money for clubs, choirs and theater groups, and the traditions of districts that grow
//! from it.

use crate::Invalid;
use std::collections::{BTreeMap, BTreeSet};

pub use prism_domain::culture::{CultureMonth, Funding};
use prism_domain::culture::{SavedCulture, SavedTraditions};
use prism_world::js_math::clamp01;

pub const FUNDINGS: [Funding; 3] = [Funding::None, Funding::Some, Funding::Generous];
/// What the strongest traditions take away of all that weighs on a household.
pub const TRADITIONS_HELP: f64 = 0.1;
/// How many shops the strongest traditions in all of the city are worth to visitors.
const SIGHTS: f64 = 12.0;
/// How much closer traditions come in a month to what the money can bring.
const GROWTH: f64 = 0.04;
const TICKS_PER_MONTH: u64 = 50;
const TICKS_PER_YEAR: u64 = 600;
/// What a month of culture costs for each resident.
pub const MONTH_PRICE: f64 = 2.0;
/// How much stronger it makes the traditions of each district where people live.
pub const MONTH_GROWTH: f64 = 0.03;
/// How many shops it is worth to visitors without traditions, and how many more with the
/// strongest.
const MONTH_SIGHTS: [f64; 2] = [10.0, 15.0];
/// Weaker traditions than this are forgotten.
const LEAST: f64 = 0.001;

/// Traditions by district, from 0 to 1. Districts without any are not there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Culture {
    funding: Funding,
    traditions: BTreeMap<usize, f64>,
    month: Option<CultureMonth>,
}

/// The month of culture goes on, or this year's would begin with the choice. It cannot change
/// now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthHasBegun;

/// In which tick of the year a month of culture begins: a month after its season.
fn start(month: CultureMonth) -> u64 {
    let season = match month {
        CultureMonth::Spring => 1,
        CultureMonth::Summer => 2,
        CultureMonth::Autumn => 3,
    };
    season * TICKS_PER_YEAR / 4 + TICKS_PER_MONTH
}

/// Whether the month of culture is on.
fn is_on(month: Option<CultureMonth>, tick: u64) -> bool {
    let day = tick % TICKS_PER_YEAR;
    month.is_some_and(|it| (start(it)..start(it) + TICKS_PER_MONTH).contains(&day))
}

/// What it costs in a month for each resident.
pub fn price(funding: Funding) -> f64 {
    match funding {
        Funding::None => 0.0,
        Funding::Some => 0.5,
        Funding::Generous => 1.2,
    }
}

/// How strong traditions get after many years.
pub fn in_the_end(funding: Funding) -> f64 {
    match funding {
        Funding::None => 0.0,
        Funding::Some => 0.55,
        Funding::Generous => 1.0,
    }
}

/// The share of what weighs on people that traditions take away.
pub fn relief(strength: f64) -> f64 {
    TRADITIONS_HELP * clamp01(strength)
}

/// How many shops the traditions of a city are worth to visitors. `strength` is that of a
/// usual resident's district.
pub(crate) fn sights(strength: f64) -> f64 {
    SIGHTS * clamp01(strength)
}

impl Culture {
    pub(crate) fn load(saved: Option<SavedCulture>, districts: usize) -> Result<Self, Invalid> {
        let Some(SavedCulture {
            funding,
            traditions,
            month,
        }) = saved
        else {
            return Ok(Self::default());
        };
        let count = traditions.len();
        let traditions: Option<BTreeMap<usize, f64>> = traditions
            .into_iter()
            .map(|it| {
                let district = (it.district as usize).checked_sub(1)?;
                let is_valid = district < districts && (LEAST..=1.0).contains(&it.strength);
                is_valid.then_some((district, it.strength))
            })
            .collect();
        let culture = Self {
            funding,
            traditions: traditions.ok_or(Invalid("culture"))?,
            month,
        };
        let is_valid = culture.traditions.len() == count && culture != Self::default();
        is_valid.then_some(culture).ok_or(Invalid("culture"))
    }

    pub(crate) fn saved(&self) -> Option<SavedCulture> {
        let traditions = self.traditions.iter();
        let traditions = traditions.map(|(&district, &strength)| SavedTraditions {
            district: district as u32 + 1,
            strength,
        });
        (*self != Self::default()).then(|| SavedCulture {
            funding: self.funding,
            traditions: traditions.collect(),
            month: self.month,
        })
    }

    pub fn funding(&self) -> Funding {
        self.funding
    }

    pub(crate) fn fund(&mut self, funding: Funding) {
        self.funding = funding;
    }

    /// When the city holds its month of culture.
    pub fn month(&self) -> Option<CultureMonth> {
        self.month
    }

    pub(crate) fn plan_month(
        &mut self,
        month: Option<CultureMonth>,
        tick: u64,
    ) -> Result<(), MonthHasBegun> {
        if month == self.month {
            return Ok(());
        }
        if is_on(self.month, tick) || is_on(month, tick) {
            return Err(MonthHasBegun);
        }
        self.month = month;
        Ok(())
    }

    /// Whether the month of culture is on.
    pub fn is_month(&self, tick: u64) -> bool {
        is_on(self.month, tick)
    }

    /// Ticks until the next month of culture begins. 0 while it is on.
    pub fn until_month(&self, tick: u64) -> Option<u64> {
        let start = start(self.month?);
        Some(if self.is_month(tick) {
            0
        } else {
            (start + TICKS_PER_YEAR - tick % TICKS_PER_YEAR) % TICKS_PER_YEAR
        })
    }

    /// How many shops the month of culture is worth to visitors now, in a city with such
    /// traditions.
    pub(crate) fn month_sights(&self, tick: u64, strength: f64) -> f64 {
        if self.is_month(tick) {
            MONTH_SIGHTS[0] + MONTH_SIGHTS[1] * clamp01(strength)
        } else {
            0.0
        }
    }

    /// The end of a month of culture.
    pub(crate) fn celebrate(&mut self, lived_in: &BTreeSet<usize>) {
        for &district in lived_in {
            let strength = self.traditions.entry(district).or_insert(0.0);
            *strength = clamp01(*strength + MONTH_GROWTH);
        }
    }

    /// How strong the traditions of each district with some are, in the order of districts.
    pub fn districts(&self) -> impl Iterator<Item = (usize, f64)> {
        self.traditions
            .iter()
            .map(|(&at, &strength)| (at, strength))
    }

    /// How strong the traditions of a district are, from 0 to 1.
    pub fn in_district(&self, district: usize) -> f64 {
        self.traditions.get(&district).copied().unwrap_or(0.0)
    }

    /// The end of a month, with the districts where people live. Traditions of empty ones
    /// fade.
    pub(crate) fn pass_month(&mut self, lived_in: &BTreeSet<usize>) {
        let goal = in_the_end(self.funding);
        for &district in lived_in {
            self.traditions.entry(district).or_insert(0.0);
        }
        self.traditions.retain(|district, strength| {
            let goal = if lived_in.contains(district) {
                goal
            } else {
                0.0
            };
            *strength = clamp01(*strength + GROWTH * (goal - *strength));
            *strength >= LEAST
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(months: usize, mut culture: Culture, lived_in: &[usize]) -> Culture {
        let lived_in = lived_in.iter().copied().collect();
        for _ in 0..months {
            culture.pass_month(&lived_in);
        }
        culture
    }

    fn with(funding: Funding) -> Culture {
        Culture {
            funding,
            ..Culture::default()
        }
    }

    #[test]
    fn traditions_grow_where_people_live_and_fade_slowly() {
        let year = FUNDINGS.map(|it| after(12, with(it), &[1]).in_district(1));
        assert_eq!(year[0], 0.0);
        assert!(year.is_sorted_by(|a, b| a < b), "{year:?}");
        let mut culture = after(500, with(Funding::Some), &[0, 2]);
        assert!((culture.in_district(2) - in_the_end(Funding::Some)).abs() < 1e-6);
        assert_eq!(culture.in_district(1), 0.0);
        let left = after(12, culture.clone(), &[0]);
        assert!(left.in_district(2) < 0.7 * left.in_district(0));
        culture.fund(Funding::None);
        assert!(after(12, culture.clone(), &[0, 2]).in_district(0) > 0.3);
        assert_eq!(after(500, culture, &[0, 2]), Culture::default());
        assert!((relief(1.0) - 0.1).abs() < 1e-12 && sights(0.0) == 0.0);
    }

    #[test]
    fn a_month_of_culture_comes_once_a_year_and_cannot_be_called_off() {
        let mut culture = Culture::default();
        assert_eq!(culture.until_month(0), None);
        culture.plan_month(Some(CultureMonth::Summer), 0).unwrap();
        assert_eq!(culture.until_month(0), Some(350));
        let on: Vec<_> = (0..1_200).filter(|&it| culture.is_month(it)).collect();
        assert_eq!(on.len(), 100);
        assert_eq!((on[0], on[49], on[50]), (350, 399, 950));
        assert_eq!(culture.until_month(360), Some(0));
        assert_eq!(culture.until_month(400), Some(550));
        assert_eq!(culture.plan_month(None, 399), Err(MonthHasBegun));
        // Nor can one begin that is half over.
        let spring = Some(CultureMonth::Spring);
        assert_eq!(culture.plan_month(spring, 220), Err(MonthHasBegun));
        assert_eq!(culture.plan_month(spring, 400), Ok(()));
        assert_eq!(culture.month_sights(810, 0.0), 10.0);
        assert_eq!(culture.month_sights(810, 1.0), 25.0);
        assert_eq!(culture.month_sights(950, 1.0), 0.0);
        culture.celebrate(&[3].into());
        assert_eq!(culture.in_district(3), 0.03);
        assert_eq!(Culture::load(culture.saved(), 4), Ok(culture));
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let culture = after(3, with(Funding::Generous), &[0, 2]);
        assert_eq!(Culture::load(culture.saved(), 3), Ok(culture.clone()));
        assert_eq!(Culture::load(None, 0), Ok(Culture::default()));
        assert_eq!(Culture::default().saved(), None);
        assert_eq!(Culture::load(culture.saved(), 2), Err(Invalid("culture")));
        let good = culture.saved().unwrap();
        let changes: [&dyn Fn(&mut SavedCulture); 5] = [
            &|it| *it = SavedCulture::default(),
            &|it| it.traditions[0].district = 0,
            &|it| it.traditions[1].district = 1,
            &|it| it.traditions[0].strength = 1.1,
            &|it| it.traditions[0].strength = 0.0,
        ];
        for (index, change) in changes.into_iter().enumerate() {
            let mut bad = good.clone();
            change(&mut bad);
            assert_eq!(
                Culture::load(Some(bad), 3),
                Err(Invalid("culture")),
                "{index}"
            );
        }
    }
}
