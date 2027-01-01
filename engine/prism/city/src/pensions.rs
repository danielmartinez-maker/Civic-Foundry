//! Pensions of those who work for the city. A promise makes them work for less now, and the
//! city pays for it over many years.

use crate::Invalid;
use prism_domain::pensions::SavedPensions;
pub use prism_domain::pensions::SetAside;

/// How much less staff ask for, as a share of what it costs to run the city with them.
pub const SAVED: f64 = 0.05;
/// What they earn for later, as a share of the same.
pub const EARNED: f64 = 0.08;
/// The share of all claims that the city has to pay each month.
pub const DUE: f64 = 1.0 / 120.0;
/// What the fund earns each month.
pub const INTEREST: f64 = 0.003;
/// The share of the claims without money that lenders count as debt. They are due over years.
pub const AS_DEBT: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pensions(SavedPensions);

/// What pensions mean for the budget of a month.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Month {
    /// Wages that the city does not pay.
    pub saved: f64,
    /// What staff earn for later.
    pub earned: f64,
    /// What those who retired get from the fund, and from the budget.
    pub from_fund: f64,
    pub from_budget: f64,
    /// What goes into the fund.
    pub set_aside: f64,
}

impl Month {
    /// What the budget has to pay.
    pub fn cost(&self) -> f64 {
        self.from_budget + self.set_aside
    }
}

impl Pensions {
    pub(crate) fn load(saved: Option<SavedPensions>) -> Result<Self, Invalid> {
        let saved = saved.unwrap_or_default();
        let is_money = |it: f64| it.is_finite() && it >= 0.0;
        (is_money(saved.owed) && is_money(saved.fund))
            .then_some(Self(saved))
            .ok_or(Invalid("pensions"))
    }

    pub(crate) fn saved(&self) -> Option<SavedPensions> {
        (*self != Self::default()).then_some(self.0)
    }

    pub fn is_promised(&self) -> bool {
        self.0.promised
    }

    pub fn set_aside(&self) -> SetAside {
        self.0.set_aside
    }

    /// What staff have earned and not got yet.
    pub fn owed(&self) -> f64 {
        self.0.owed
    }

    pub fn fund(&self) -> f64 {
        self.0.fund
    }

    /// Claims that no money is there for.
    pub fn missing(&self) -> f64 {
        f64::max(0.0, self.0.owed - self.0.fund)
    }

    /// What lenders count as debt of the city.
    pub fn as_debt(&self) -> f64 {
        AS_DEBT * self.missing()
    }

    pub(crate) fn promise(&mut self, is_promised: bool) {
        self.0.promised = is_promised;
    }

    pub(crate) fn save_up(&mut self, set_aside: SetAside) {
        self.0.set_aside = set_aside;
    }

    /// The next month, if staff cost this much without a promise. The fund never gets more
    /// than what is missing in it.
    pub fn month(&self, staff: f64) -> Month {
        let (saved, earned) = if self.0.promised {
            (staff * SAVED, staff * EARNED)
        } else {
            (0.0, 0.0)
        };
        let due = self.0.owed * DUE;
        let from_fund = f64::min(due, self.0.fund);
        let share = match self.0.set_aside {
            SetAside::Nothing => 0.0,
            SetAside::Half => 0.5,
            SetAside::All => 1.0,
        };
        let missing = self.0.owed - due + earned - (self.0.fund - from_fund);
        Month {
            saved,
            earned,
            from_fund,
            from_budget: due - from_fund,
            set_aside: f64::min(earned * share, f64::max(0.0, missing)),
        }
    }

    /// The month is over, and the city paid this share of its bills. Nobody loses what the
    /// city could not pay.
    pub(crate) fn pass(&mut self, month: &Month, paid_share: f64) {
        let paid = month.from_fund + month.from_budget * paid_share;
        self.0.owed = f64::max(0.0, self.0.owed + month.earned - paid);
        let fund = f64::max(0.0, self.0.fund - month.from_fund);
        self.0.fund = fund * (1.0 + INTEREST) + month.set_aside * paid_share;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After so many months in which staff cost 1,000 each.
    fn after(months: usize, set_aside: SetAside) -> Pensions {
        let mut pensions = Pensions::default();
        pensions.promise(true);
        pensions.save_up(set_aside);
        for _ in 0..months {
            let month = pensions.month(1_000.0);
            pensions.pass(&month, 1.0);
        }
        pensions
    }

    fn net(pensions: &Pensions) -> f64 {
        let month = pensions.month(1_000.0);
        month.cost() - month.saved
    }

    #[test]
    fn a_promise_is_cheap_at_first_and_dear_later() {
        assert_eq!(net(&after(0, SetAside::Nothing)), -50.0);
        assert!(net(&after(600, SetAside::Nothing)) > 25.0);
        // Who saves up pays more at first, and hardly anything later.
        assert_eq!(net(&after(0, SetAside::All)), 30.0);
        assert!(net(&after(600, SetAside::All)) < 5.0);
    }

    #[test]
    fn a_fund_covers_what_it_should() {
        let [nothing, half, all] =
            [SetAside::Nothing, SetAside::Half, SetAside::All].map(|it| after(60, it));
        assert_eq!(nothing.fund(), 0.0);
        assert_eq!(nothing.missing(), nothing.owed());
        assert!(all.missing() < 1e-6 && all.owed() == nothing.owed());
        assert!((0.3..0.7).contains(&(half.missing() / half.owed())));
    }

    #[test]
    fn claims_stay_when_the_promise_ends() {
        let mut pensions = after(60, SetAside::Nothing);
        pensions.promise(false);
        let owed = pensions.owed();
        let month = pensions.month(1_000.0);
        assert_eq!((month.saved, month.earned), (0.0, 0.0));
        assert!((month.cost() - owed * DUE).abs() < 1e-9);
        // What the city cannot pay, it still owes.
        pensions.pass(&month, 0.0);
        assert_eq!(pensions.owed(), owed);
        pensions.pass(&month, 1.0);
        assert!((pensions.owed() - owed * (1.0 - DUE)).abs() < 1e-9);
    }

    #[test]
    fn pensions_that_cannot_be_are_refused() {
        assert_eq!(Pensions::default().saved(), None);
        let good = after(5, SetAside::Half);
        assert_eq!(Pensions::load(good.saved()), Ok(good));
        for (owed, fund) in [(-1.0, 0.0), (0.0, -1.0), (f64::NAN, 0.0)] {
            let saved = SavedPensions {
                owed,
                fund,
                ..SavedPensions::default()
            };
            assert_eq!(Pensions::load(Some(saved)), Err(Invalid("pensions")));
        }
    }
}
