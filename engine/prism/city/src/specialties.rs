//! What a city is known for. The trades that many people work in become better there over
//! the years, and what a city has learned stays for a long time after firms have closed.

use crate::Invalid;
use std::collections::BTreeMap;

use prism_domain::economy::Sector;
use prism_domain::specialties::SavedSpecialties;

use crate::economy::clusters::can_cluster;

/// The trades that a city can be known for.
pub const TRADES: [Sector; 7] = [
    Sector::FoodProcessing,
    Sector::ConstructionMaterials,
    Sector::SteelMetals,
    Sector::Machinery,
    Sector::Automotive,
    Sector::LogisticsWarehousing,
    Sector::Wholesale,
];
/// So many people have to work in a trade for a city to learn all of it.
const ENOUGH_JOBS: f64 = 60.0;
/// It also takes this share of all jobs in these trades.
const ENOUGH_SHARE: f64 = 0.4;
/// How much of the way to that a city goes each month.
const LEARNED: f64 = 0.02;
/// Promotion makes that so many times as fast.
const PROMOTED: f64 = 2.0;
/// What was learned is lost much more slowly.
const FORGOTTEN: f64 = 0.005;
/// Nobody knows of less than this.
const SMALLEST: f64 = 0.001;
/// How much more firms make of what their city is best at.
pub const GAIN: f64 = 0.1;
/// What it costs to promote a trade each month: fairs, courses and advice.
pub const PROMOTION_PRICE: f64 = 300.0;
/// From here on, people elsewhere know a city for a trade: its name goes around, and buyers
/// come to see its goods.
const WELL_KNOWN: f64 = 0.25;
/// How many shops the buyers of the trade that a city knows perfectly are worth.
const MOST_SIGHTS: f64 = 15.0;
/// Fairs bring so many times as many.
const FAIRS: f64 = 1.5;

/// One college working with an actual cluster, not another source of know-how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CollegeLearning {
    pub firms: usize,
    pub local_jobs: u64,
    pub trade_jobs: u64,
    pub knowledge: f64,
}

impl CollegeLearning {
    /// In addition to the normal multiplier for trade promotion, up to 1x.
    pub fn extra_pace(self) -> f64 {
        self.knowledge * (self.local_jobs as f64 / self.trade_jobs as f64)
    }

    /// Learning compared to the same trade without either promotion or the college.
    pub fn pace(self) -> f64 {
        PROMOTED + self.extra_pace()
    }
}

/// What the player needs before the college can help the promoted trade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CollegePartnership {
    ResearchStarting,
    NoStaffedCluster,
    Active(CollegeLearning),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Specialties(SavedSpecialties);

/// How well a city would know a trade in the long run, if `jobs` of the `all` jobs in such
/// trades are in it.
fn goal(jobs: f64, all: f64) -> f64 {
    if all <= 0.0 {
        return 0.0;
    }
    f64::min(1.0, jobs / ENOUGH_JOBS) * f64::min(1.0, jobs / all / ENOUGH_SHARE)
}

impl Specialties {
    pub(crate) fn load(saved: Option<SavedSpecialties>) -> Result<Self, Invalid> {
        let saved = saved.unwrap_or_default();
        let is_known =
            |(&sector, &it): (&Sector, &f64)| can_cluster(sector) && it > 0.0 && it <= 1.0;
        let is_valid = saved.known.iter().all(is_known) && saved.promoted.is_none_or(can_cluster);
        is_valid
            .then_some(Self(saved))
            .ok_or(Invalid("specialties"))
    }

    pub(crate) fn saved(&self) -> Option<SavedSpecialties> {
        (*self != Self::default()).then(|| self.0.clone())
    }

    /// How well the city knows a trade, from 0 to 1.
    pub fn of(&self, sector: Sector) -> f64 {
        self.0.known.get(&sector).copied().unwrap_or(0.0)
    }

    /// How much more a firm of this trade makes, from 1.
    pub fn boost(&self, sector: Sector) -> f64 {
        1.0 + GAIN * self.of(sector)
    }

    /// All trades that the city knows something of, the best first.
    pub fn known(&self) -> Vec<(Sector, f64)> {
        let mut known: Vec<_> = self
            .0
            .known
            .iter()
            .map(|(&it, &value)| (it, value))
            .collect();
        known.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        known
    }

    /// The trade that people elsewhere know the city for.
    pub fn famous_for(&self) -> Option<Sector> {
        let (sector, value) = *self.known().first()?;
        (value >= WELL_KNOWN).then_some(sector)
    }

    /// How many shops the trades that the city is known for are worth to visitors.
    pub fn sights(&self) -> f64 {
        let known = self.0.known.iter().filter(|it| *it.1 >= WELL_KNOWN);
        known.fold(0.0, |sum, (&sector, &value)| {
            let fairs = if self.0.promoted == Some(sector) {
                FAIRS
            } else {
                1.0
            };
            sum + MOST_SIGHTS * value * fairs
        })
    }

    pub fn promoted(&self) -> Option<Sector> {
        self.0.promoted
    }

    /// Shops and hotels cannot be promoted.
    pub(crate) fn promote(&mut self, sector: Option<Sector>) {
        self.0.promoted = sector.filter(|&it| can_cluster(it));
    }

    pub fn price(&self) -> f64 {
        if self.0.promoted.is_some() {
            PROMOTION_PRICE
        } else {
            0.0
        }
    }

    /// The end of a month in which so many people worked in each trade.
    pub(crate) fn pass_month(
        &mut self,
        jobs: &BTreeMap<Sector, u64>,
        college: Option<CollegeLearning>,
    ) {
        let count = |it: Sector| jobs.get(&it).copied().unwrap_or(0) as f64;
        let all = TRADES
            .iter()
            .map(|&it| count(it))
            .fold(0.0, |sum, it| sum + it);
        for sector in TRADES {
            let (now, goal) = (self.of(sector), goal(count(sector), all));
            let pace = if goal < now {
                FORGOTTEN
            } else if self.0.promoted == Some(sector) {
                LEARNED * college.map_or(PROMOTED, CollegeLearning::pace)
            } else {
                LEARNED
            };
            let next = f64::min(1.0, now + (goal - now) * pace);
            if next >= SMALLEST {
                self.0.known.insert(sector, next);
            } else {
                self.0.known.remove(&sector);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEEL: Sector = Sector::SteelMetals;

    fn after(mut specialties: Specialties, jobs: &[(Sector, u64)], months: u64) -> Specialties {
        let jobs = jobs.iter().copied().collect();
        for _ in 0..months {
            specialties.pass_month(&jobs, None);
        }
        specialties
    }

    #[test]
    fn a_city_learns_fast_and_forgets_slowly() {
        let learned = after(Specialties::default(), &[(STEEL, 60)], 24);
        assert!((learned.of(STEEL) - (1.0 - f64::powi(0.98, 24))).abs() < 1e-12);
        let later = after(learned.clone(), &[], 24);
        assert!(later.of(STEEL) > 0.85 * learned.of(STEEL));
        assert!(later.of(STEEL) < learned.of(STEEL));
        // In the end, nothing is left.
        assert_eq!(after(later, &[], 2000), Specialties::default());
    }

    #[test]
    fn it_takes_many_jobs_and_a_large_share_of_them() {
        assert_eq!(goal(0.0, 0.0), 0.0);
        assert_eq!(goal(60.0, 150.0), 1.0);
        assert_eq!(goal(30.0, 30.0), 0.5);
        assert_eq!(goal(60.0, 300.0), 0.5);
    }

    #[test]
    fn a_trade_has_to_be_well_known_before_buyers_come() {
        let steel = |value| {
            let known = [(STEEL, value), (Sector::Machinery, 0.1)].into();
            let promoted = None;
            Specialties(SavedSpecialties { known, promoted })
        };
        let early = steel(0.24);
        assert_eq!((early.famous_for(), early.sights()), (None, 0.0));
        let mut famous = steel(0.5);
        assert_eq!((famous.famous_for(), famous.sights()), (Some(STEEL), 7.5));
        // Fairs for a trade that nobody knows bring nobody.
        famous.promote(Some(Sector::Machinery));
        assert_eq!(famous.sights(), 7.5);
        famous.promote(Some(STEEL));
        assert_eq!(famous.sights(), 11.25);
    }

    #[test]
    fn promotion_helps_a_trade_that_is_there() {
        let mut promoting = Specialties::default();
        promoting.promote(Some(STEEL));
        assert_eq!(promoting.price(), PROMOTION_PRICE);
        let jobs = [(STEEL, 30), (Sector::Machinery, 30)];
        let promoted = after(promoting.clone(), &jobs, 12);
        assert!(promoted.of(STEEL) > 1.7 * promoted.of(Sector::Machinery));
        assert_eq!(promoted.known()[0].0, STEEL);
        assert_eq!(after(promoting.clone(), &[], 12), promoting);
        promoting.promote(Some(Sector::Retail));
        assert_eq!(promoting, Specialties::default());
    }

    #[test]
    fn only_possible_specialties_load() {
        let load = |sector, value| {
            let known = [(sector, value)].into();
            let promoted = None;
            Specialties::load(Some(SavedSpecialties { known, promoted })).is_ok()
        };
        assert!(load(STEEL, 1.0));
        for value in [0.0, -0.1, 1.1, f64::NAN] {
            assert!(!load(STEEL, value), "{value}");
        }
        assert!(!load(Sector::Retail, 0.5));
        let shops = SavedSpecialties {
            promoted: Some(Sector::Hospitality),
            ..SavedSpecialties::default()
        };
        assert!(Specialties::load(Some(shops)).is_err());
    }
}
