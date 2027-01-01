//! What lenders remember of how the city paid its bills.

use crate::Invalid;
use prism_domain::compat::city_save::Settlement;
use prism_domain::credit_history::SavedCreditHistory;
use prism_world::js_math::clamp;

/// How much a month with all bills paid adds to the trust of lenders. After 5 years nobody
/// is trusted more.
const PAID: f64 = 1.0 / 60.0;
/// How much a month with an unpaid bill takes away.
const MISSED: f64 = 0.15;
/// What full trust takes off the rate of a new bond, and what no trust adds to it.
const TRUSTED: f64 = 0.012;
const FEARED: f64 = 0.04;
/// How much more or less a city can owe with full or no trust.
const LIMIT: f64 = 0.3;

/// Many small steps never add up exactly.
const CLOSE: f64 = 1e-6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CreditHistory {
    /// From -1 to 1.
    trust: f64,
    paid_months: u32,
}

/// What lenders ask of a city that they know.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Terms {
    /// What they add to the rate of a new bond.
    pub premium: f64,
    /// How much the city can owe compared with one that nobody knows.
    pub limit: f64,
    /// The part of that which the city lets itself owe.
    pub part: f64,
    /// What it owes besides bonds, as far as they count it, in dollars.
    pub claims: f64,
}

/// From the least trust that has a rating.
const RATINGS: [(f64, &str); 6] = [
    (0.85, "AAA"),
    (0.5, "AA"),
    (0.2, "A"),
    (-0.1, "BBB"),
    (-0.4, "BB"),
    (-0.75, "B"),
];

impl CreditHistory {
    pub(crate) fn load(saved: Option<SavedCreditHistory>) -> Result<Self, Invalid> {
        let Some(SavedCreditHistory { trust, paid_months }) = saved else {
            return Ok(Self::default());
        };
        let history = Self { trust, paid_months };
        let is_valid = (-1.0..=1.0).contains(&trust) && history != Self::default();
        is_valid.then_some(history).ok_or(Invalid("credit history"))
    }

    pub(crate) fn saved(&self) -> Option<SavedCreditHistory> {
        let Self { trust, paid_months } = *self;
        (*self != Self::default()).then_some(SavedCreditHistory { trust, paid_months })
    }

    pub fn paid_months(&self) -> u32 {
        self.paid_months
    }

    fn has(&self, trust: f64) -> bool {
        self.trust + CLOSE >= trust
    }

    pub fn rating(&self) -> &'static str {
        let rating = RATINGS.iter().find(|it| self.has(it.0));
        rating.map_or("C", |it| it.1)
    }

    /// The next better rating and how many months without an unpaid bill it takes.
    pub fn next_rating(&self) -> Option<(&'static str, u32)> {
        let next = RATINGS.iter().rev().find(|it| !self.has(it.0))?;
        let months = ((next.0 - self.trust - CLOSE) / PAID).ceil();
        Some((next.1, months as u32))
    }

    /// What lenders add to the rate of a new bond. Below 0 if they trust the city.
    pub fn premium(&self) -> f64 {
        if self.trust > 0.0 {
            -TRUSTED * self.trust
        } else {
            FEARED * -self.trust
        }
    }

    /// How much the city can owe compared with one that nobody knows.
    pub fn limit(&self) -> f64 {
        1.0 + LIMIT * self.trust
    }

    pub(crate) fn terms(&self) -> Terms {
        Terms {
            premium: self.premium(),
            limit: self.limit(),
            part: 1.0,
            claims: 0.0,
        }
    }

    /// The end of a month. A city without bills shows nothing.
    pub(crate) fn note(&mut self, settlement: &Settlement) {
        let due = settlement.facility_operating_cost + settlement.debt_service_cost;
        let unpaid = settlement.unpaid_operating_cost + settlement.unpaid_debt_service;
        if unpaid > 0.0 {
            self.trust = clamp(self.trust - MISSED, -1.0, 1.0);
            self.paid_months = 0;
        } else if due > 0.0 {
            self.trust = clamp(self.trust + PAID, -1.0, 1.0);
            self.paid_months = self.paid_months.saturating_add(1);
        }
    }

    /// The city did not pay its bonds back.
    pub(crate) fn ruin(&mut self) {
        *self = Self {
            trust: -1.0,
            paid_months: 0,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bonds::Bonds;
    use crate::budget::{Bill, settle};
    use crate::treasury::Treasury;
    use prism_domain::compat::city_save::SavedTreasury;

    /// The books of a month with this bill, of which so much is not paid.
    fn books(cost: f64, unpaid: f64) -> Settlement {
        let mut treasury = Treasury::from(SavedTreasury {
            balance: cost - unpaid,
            transactions: Vec::new(),
            road_appropriation: None,
        });
        let bill = Bill {
            services: cost,
            ..Bill::default()
        };
        settle(&mut treasury, &bill, &mut Bonds::default())
    }

    fn month(unpaid: f64) -> Settlement {
        books(100.0, unpaid)
    }

    fn after(good: usize, mut history: CreditHistory) -> CreditHistory {
        for _ in 0..good {
            history.note(&month(0.0));
        }
        history
    }

    #[test]
    fn trust_grows_slowly_and_is_lost_quickly() {
        let new = CreditHistory::default();
        assert_eq!(
            (new.rating(), new.premium(), new.limit()),
            ("BBB", 0.0, 1.0)
        );
        assert_eq!(new.next_rating(), Some(("A", 12)));
        assert_eq!(after(11, new).rating(), "BBB");
        assert_eq!(after(12, new).rating(), "A");
        let best = after(80, new);
        assert_eq!((best.rating(), best.next_rating()), ("AAA", None));
        assert!((best.premium() + 0.012).abs() < 1e-12 && best.paid_months() == 80);
        let mut missed = best;
        missed.note(&month(5.0));
        missed.note(&month(5.0));
        assert_eq!((missed.rating(), missed.paid_months()), ("AA", 0));
        let mut ruined = best;
        ruined.ruin();
        assert_eq!((ruined.rating(), ruined.premium()), ("C", 0.04));
        assert!((ruined.limit() - 0.7).abs() < 1e-12);
        let mut idle = new;
        idle.note(&books(0.0, 0.0));
        assert_eq!(idle, new);
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |trust, paid_months| {
            CreditHistory::load(Some(SavedCreditHistory { trust, paid_months }))
        };
        let history = after(3, CreditHistory::default());
        assert_eq!(CreditHistory::load(history.saved()), Ok(history));
        assert_eq!(CreditHistory::load(None), Ok(CreditHistory::default()));
        assert_eq!(CreditHistory::default().saved(), None);
        for (trust, months) in [(0.0, 0), (1.5, 3), (-1.5, 0), (f64::NAN, 1)] {
            assert_eq!(load(trust, months), Err(Invalid("credit history")));
        }
    }
}
