//! Money that the city sets aside for bad times.

use prism_domain::compat::city_save::Settlement;
use prism_domain::reserve_fund::SavedReserveFund;

/// How many months of costs a fund can be meant to hold. 0 is no fund.
pub const SIZES: [u32; 4] = [0, 1, 3, 6];
/// The reasons for payments.
pub const INTO_FUND: &str = "Payment into the reserve fund";
pub const FROM_FUND: &str = "Money from the reserve fund";
/// How much of what is left over in a month goes into it.
const SHARE: f64 = 0.5;
/// What it earns in a year. Always less than bonds cost, so that nobody borrows to save.
pub const INTEREST: f64 = 0.02;
/// What a fund that pays for `SAFE` months takes off the rate of a new bond.
const TRUSTED: f64 = 0.005;
const SAFE: f64 = 6.0;

/// A size that no fund has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidReserveFund;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReserveFund {
    months: u32,
    balance: f64,
}

/// Bills and debt service of a month.
pub(crate) fn costs(settlement: &Settlement) -> f64 {
    settlement.facility_operating_cost + settlement.debt_service_cost
}

fn cents(amount: f64) -> f64 {
    (amount * 100.0).floor() / 100.0
}

impl ReserveFund {
    pub(crate) fn load(saved: Option<SavedReserveFund>) -> Result<Self, InvalidReserveFund> {
        let Some(SavedReserveFund { months, balance }) = saved else {
            return Ok(Self::default());
        };
        let is_valid =
            months != 0 && SIZES.contains(&months) && balance >= 0.0 && balance.is_finite();
        let fund = Self { months, balance };
        is_valid.then_some(fund).ok_or(InvalidReserveFund)
    }

    pub(crate) fn saved(&self) -> Option<SavedReserveFund> {
        let Self { months, balance } = *self;
        (months > 0).then_some(SavedReserveFund { months, balance })
    }

    /// How many months of costs it is meant to hold.
    pub fn months(&self) -> u32 {
        self.months
    }

    pub fn balance(&self) -> f64 {
        self.balance
    }

    /// How much it is meant to hold if a month costs this much.
    pub fn target(&self, costs: f64) -> f64 {
        f64::from(self.months) * costs
    }

    /// How many such months it could pay for alone.
    pub fn covered(&self, costs: f64) -> f64 {
        if costs > 0.0 {
            self.balance / costs
        } else {
            0.0
        }
    }

    /// What lenders take off the rate of a new bond because of it.
    pub fn discount(&self, costs: f64) -> f64 {
        TRUSTED * f64::min(1.0, self.covered(costs) / SAFE)
    }

    /// Changes its size. Returns what it holds above that, which is the city's again.
    pub(crate) fn resize(&mut self, months: u32, costs: f64) -> Result<f64, InvalidReserveFund> {
        if !SIZES.contains(&months) {
            return Err(InvalidReserveFund);
        }
        self.months = months;
        let freed = if months == 0 {
            self.balance
        } else {
            cents(f64::max(0.0, self.balance - self.target(costs)))
        };
        self.balance -= freed;
        Ok(freed)
    }

    /// Gives what the city lacks for its bills, or all that there is.
    pub(crate) fn help(&mut self, missing: f64) -> f64 {
        if missing <= 0.0 {
            return 0.0;
        }
        // A little more, so that rounding leaves nothing unpaid.
        let given = f64::min(self.balance, (missing + 0.01).ceil());
        self.balance -= given;
        given
    }

    /// What it takes from the city after a month with these books and this much cash.
    pub fn wants(&self, settlement: &Settlement, cash: f64) -> f64 {
        let room = self.target(costs(settlement)) - self.balance;
        let left_over = f64::min(SHARE * settlement.net_recurring_balance, cash);
        cents(f64::max(0.0, f64::min(left_over, room)))
    }

    /// What it earns in a month.
    pub fn interest(&self) -> f64 {
        cents(self.balance * INTEREST / 12.0)
    }

    /// The end of a month, with what the city pays into it.
    pub(crate) fn pass_month(&mut self, paid_in: f64) {
        self.balance += self.interest() + paid_in;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bonds::Bonds;
    use crate::budget::{Bill, settle};
    use crate::treasury::Treasury;
    use prism_domain::compat::city_save::SavedTreasury;

    fn books(taxes: f64, services: f64) -> Settlement {
        let mut treasury = Treasury::from(SavedTreasury {
            balance: 1e6,
            transactions: Vec::new(),
            road_appropriation: None,
        });
        let bill = Bill {
            taxes,
            services,
            ..Bill::default()
        };
        settle(&mut treasury, &bill, &mut Bonds::default())
    }

    #[test]
    fn it_fills_from_what_is_left_over_and_no_further() {
        let mut fund = ReserveFund::default();
        let good = books(1_400.0, 1_000.0);
        assert_eq!(fund.wants(&good, 1e6), 0.0);
        assert_eq!(fund.resize(3, 1_000.0), Ok(0.0));
        assert_eq!(fund.wants(&good, 1e6), 200.0);
        // Never more than there is, and nothing in a bad month.
        assert_eq!(fund.wants(&good, 50.0), 50.0);
        assert_eq!(fund.wants(&books(900.0, 1_000.0), 1e6), 0.0);
        let mut months = 0;
        while fund.wants(&good, 1e6) > 0.0 {
            fund.pass_month(fund.wants(&good, 1e6));
            months += 1;
        }
        // The interest saves a payment or two.
        assert!((13..=15).contains(&months), "{months}");
        assert!(fund.balance() >= 3_000.0 && fund.balance() < 3_010.0);
        assert!((fund.covered(1_000.0) - 3.0).abs() < 0.01);
        assert!((fund.discount(1_000.0) - 0.0025).abs() < 1e-5);
    }

    #[test]
    fn it_gives_what_is_missing_and_returns_what_is_too_much() {
        let load = |balance| ReserveFund::load(Some(SavedReserveFund { months: 3, balance }));
        let mut fund = load(3_000.0).unwrap();
        assert_eq!(fund.help(0.0), 0.0);
        assert_eq!(fund.help(499.5), 500.0);
        assert_eq!(fund.resize(1, 1_000.0), Ok(1_500.0));
        assert_eq!(fund.help(5_000.0), 1_000.0);
        assert_eq!(fund.balance(), 0.0);
        assert_eq!(fund.resize(2, 1_000.0), Err(InvalidReserveFund));
        let mut fund = load(70.5).unwrap();
        assert_eq!(fund.resize(0, 1_000.0), Ok(70.5));
        assert_eq!(fund, ReserveFund::default());
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |months, balance| ReserveFund::load(Some(SavedReserveFund { months, balance }));
        for (months, balance) in [
            (0, 0.0),
            (2, 0.0),
            (3, -1.0),
            (3, f64::NAN),
            (3, f64::INFINITY),
        ] {
            assert_eq!(load(months, balance), Err(InvalidReserveFund));
        }
        let fund = load(6, 12.5).unwrap();
        assert_eq!(ReserveFund::load(fund.saved()), Ok(fund));
        assert_eq!(ReserveFund::default().saved(), None);
    }
}
