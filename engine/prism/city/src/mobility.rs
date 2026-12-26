//! Who moves to another income group: what lets households rise, and what makes them fall.

use prism_domain::mobility::{SavedMobility, SavedMoves};
use prism_world::js_math::clamp01;

use crate::homes::Band;
use crate::wealth::WealthYears;

/// The share of the households with low incomes that rise in a year if nothing holds them
/// back. Of those with middle incomes, half as many do.
const RISING: f64 = 0.06;
/// The share that falls in a year if nobody has work and they have debts and no savings.
const FALLING: f64 = 0.08;
/// Parts of these shares. Those of each are 1 together.
const RISE_ANYWAY: f64 = 0.25;
const SCHOOLS_HELP: f64 = 0.35;
const COLLEGE_HELPS: f64 = 0.2;
const REACH_HELPS: f64 = 0.2;
const FALL_ANYWAY: f64 = 0.15;
const JOBLESS_FALL: f64 = 0.6;
const DEBTS_PULL: f64 = 0.25;
/// Savings for this many months of income catch half of those who would fall.
const MONTHS_SAVED: f64 = 3.0;
const SAVED_FROM_FALL: f64 = 0.5;
/// Debts of this many months of income keep most households from rising.
const MONTHS_OWED: f64 = 3.0;
const HELD_BY_DEBTS: f64 = 0.8;

/// More households cannot move in a year.
const MOST_MOVES: f64 = 1e9;

/// What a city offers those who want to rise, each from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chances {
    /// The share of the workforce with work.
    pub work: f64,
    /// How good schools are, and how many pupils have a seat.
    pub schools: f64,
    /// The share of the workers who learned at a college.
    pub college: f64,
    /// How well people reach jobs and other places.
    pub reach: f64,
}

impl Chances {
    /// The share of the households that rise in a year. They owe so many months of income.
    pub(crate) fn rising(&self, band: Band, owed: f64) -> f64 {
        let ladder = match band {
            Band::Lower => 1.0,
            Band::Middle => 0.5,
            Band::Upper => 0.0,
        };
        let help = RISE_ANYWAY
            + SCHOOLS_HELP * clamp01(self.schools)
            + COLLEGE_HELPS * clamp01(self.college)
            + REACH_HELPS * clamp01(self.reach);
        let free = 1.0 - HELD_BY_DEBTS * clamp01(owed / MONTHS_OWED);
        RISING * ladder * clamp01(self.work) * help * free
    }

    /// The share of the households that fall in a year. They owe and have saved so many
    /// months of income.
    pub(crate) fn falling(&self, band: Band, owed: f64, saved: f64) -> f64 {
        if band == Band::Lower {
            return 0.0;
        }
        let debts = DEBTS_PULL * clamp01(owed / MONTHS_OWED);
        let pull = FALL_ANYWAY + JOBLESS_FALL * (1.0 - clamp01(self.work)) + debts;
        let caught = SAVED_FROM_FALL * clamp01(saved / MONTHS_SAVED);
        FALLING * pull * (1.0 - caught)
    }
}

/// The next income group up.
pub(crate) const fn above(band: Band) -> Band {
    match band {
        Band::Lower => Band::Middle,
        Band::Middle | Band::Upper => Band::Upper,
    }
}

/// The next income group down.
pub(crate) const fn below(band: Band) -> Band {
    match band {
        Band::Lower | Band::Middle => Band::Lower,
        Band::Upper => Band::Middle,
    }
}

/// Saved numbers that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidMobility;

/// How many households moved to another income group.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mobility {
    pub this_year: SavedMoves,
    pub last_year: Option<SavedMoves>,
}

impl Mobility {
    pub(crate) fn load(saved: Option<SavedMobility>) -> Result<Self, InvalidMobility> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let is_count = |count: f64| (0.0..=MOST_MOVES).contains(&count);
        let is_valid = [Some(saved.this_year), saved.last_year]
            .iter()
            .flatten()
            .all(|it| is_count(it.risen) && is_count(it.fallen));
        is_valid
            .then_some(Self {
                this_year: saved.this_year,
                last_year: saved.last_year,
            })
            .ok_or(InvalidMobility)
    }

    pub(crate) fn saved(&self) -> Option<SavedMobility> {
        (*self != Self::default()).then_some(SavedMobility {
            this_year: self.this_year,
            last_year: self.last_year,
        })
    }

    /// Counts the moves of the month that ends now. The first month of a year starts anew.
    pub(crate) fn note(&mut self, tick: u64, month: u64, moves: SavedMoves) {
        if tick > month && WealthYears::ends_at(tick - month) {
            self.last_year = Some(self.this_year);
            self.this_year = SavedMoves::default();
        }
        self.this_year.risen = f64::min(self.this_year.risen + moves.risen, MOST_MOVES);
        self.this_year.fallen = f64::min(self.this_year.fallen + moves.fallen, MOST_MOVES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEST: Chances = Chances {
        work: 1.0,
        schools: 1.0,
        college: 1.0,
        reach: 1.0,
    };

    #[test]
    fn everything_a_city_offers_lets_more_rise() {
        let best = BEST.rising(Band::Lower, 0.0);
        assert!((best - RISING).abs() < 1e-12);
        assert!((BEST.rising(Band::Middle, 0.0) - RISING / 2.0).abs() < 1e-12);
        assert_eq!(BEST.rising(Band::Upper, 0.0), 0.0);
        let held = BEST.rising(Band::Lower, MONTHS_OWED);
        assert!(held > 0.0 && held < best / 2.0);
        assert!(BEST.rising(Band::Lower, 1.0) > held);
        let worse: [fn(&mut Chances) -> &mut f64; 4] = [
            |it| &mut it.work,
            |it| &mut it.schools,
            |it| &mut it.college,
            |it| &mut it.reach,
        ];
        for part in worse {
            let mut chances = BEST;
            *part(&mut chances) = 0.5;
            assert!(chances.rising(Band::Lower, 0.0) < best);
        }
    }

    #[test]
    fn missing_work_and_debts_pull_down_and_savings_catch() {
        let jobless = Chances { work: 0.0, ..BEST };
        assert!((jobless.falling(Band::Upper, MONTHS_OWED, 0.0) - FALLING).abs() < 1e-12);
        assert!(jobless.falling(Band::Middle, 0.0, 0.0) > BEST.falling(Band::Middle, 0.0, 0.0));
        assert!(
            BEST.falling(Band::Middle, MONTHS_OWED, 0.0) > BEST.falling(Band::Middle, 0.0, 0.0)
        );
        let caught = BEST.falling(Band::Middle, 0.0, MONTHS_SAVED);
        assert!((caught - BEST.falling(Band::Middle, 0.0, 0.0) / 2.0).abs() < 1e-12);
        assert_eq!(jobless.falling(Band::Lower, MONTHS_OWED, 0.0), 0.0);
    }

    #[test]
    fn a_new_year_starts_after_the_last_month_of_the_old_one() {
        let one = SavedMoves {
            risen: 1.0,
            fallen: 2.0,
        };
        let mut mobility = Mobility::default();
        for tick in (50..=600).step_by(50) {
            mobility.note(tick, 50, one);
        }
        assert_eq!((mobility.this_year.risen, mobility.last_year), (12.0, None));
        mobility.note(650, 50, one);
        assert_eq!(mobility.this_year, one);
        assert_eq!(mobility.last_year.unwrap().fallen, 24.0);
        assert_eq!(Mobility::load(mobility.saved()), Ok(mobility));
    }
}
