//! A tax on the profits of firms.
//!
//! Firms pay when their books are settled, from their own accounts. Those that lost money
//! pay nothing, and new ones can be spared.

use prism_domain::economy::Statement;
use prism_domain::js_math::round;
use prism_domain::profit_tax::SavedProfitTax;

use crate::economy::accounts::profit;

pub const MOST_RATE: f64 = 0.3;
/// For so many settlements of their books, new firms can be spared.
pub const SPARED_SETTLEMENTS: u64 = 2;
/// How much of the tax still deters founders who are spared at first.
const DETERRENCE_IF_SPARED: f64 = 0.5;

/// Not a number, below zero or too high.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidProfitRate;

/// A saved tax that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidProfitTax;

/// One rate for all firms.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfitRate {
    share: f64,
    spares_new: bool,
}

impl ProfitRate {
    pub fn new(share: f64, spares_new: bool) -> Result<Self, InvalidProfitRate> {
        (0.0..=MOST_RATE)
            .contains(&share)
            .then_some(Self { share, spares_new })
            .ok_or(InvalidProfitRate)
    }

    pub fn share(&self) -> f64 {
        self.share
    }

    pub fn spares_new(&self) -> bool {
        self.spares_new
    }

    /// The share that a firm pays whose books were settled so many times before.
    pub fn share_after(&self, settlements: u64) -> f64 {
        if self.spares_new && settlements < SPARED_SETTLEMENTS {
            0.0
        } else {
            self.share
        }
    }

    /// What a firm pays for these books, in cents.
    pub(crate) fn due(&self, lines: &Statement, settlements: u64) -> i64 {
        let earned = i64::max(0, profit(lines)) as f64;
        round(earned * self.share_after(settlements)) as i64
    }

    /// How much this keeps founders away, from 0 to 1.
    pub fn deterrence(&self) -> f64 {
        let deterrence = self.share / MOST_RATE;
        if self.spares_new {
            deterrence * DETERRENCE_IF_SPARED
        } else {
            deterrence
        }
    }
}

/// The rate, and the money that the treasury has not got yet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProfitTax {
    rate: ProfitRate,
    collected: f64,
}

/// What firms would pay if their next books are like the last.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Forecast {
    /// Those whose books were settled before.
    pub firms: usize,
    pub payers: usize,
    pub amount: f64,
}

impl ProfitTax {
    pub(crate) fn load(saved: Option<SavedProfitTax>) -> Result<Self, InvalidProfitTax> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let rate = ProfitRate::new(saved.rate, saved.spares_new).map_err(|_| InvalidProfitTax)?;
        let collected = saved.collected;
        (collected.is_finite() && collected >= 0.0)
            .then_some(Self { rate, collected })
            .ok_or(InvalidProfitTax)
    }

    /// Nothing without a tax if all is handed over.
    pub(crate) fn saved(&self) -> Option<SavedProfitTax> {
        (*self != Self::default()).then_some(SavedProfitTax {
            rate: self.rate.share,
            spares_new: self.rate.spares_new,
            collected: self.collected,
        })
    }

    pub fn rate(&self) -> ProfitRate {
        self.rate
    }

    pub(crate) fn set_rate(&mut self, rate: ProfitRate) {
        self.rate = rate;
    }

    pub(crate) fn collect(&mut self, amount: f64) {
        self.collected += amount;
    }

    /// Hands over what was paid.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.collected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use crate::economy::Economy;

    fn rate(share: f64) -> ProfitRate {
        ProfitRate::new(share, false).unwrap()
    }

    /// The same city with and without the tax, at the end of the month of the first settlement
    /// in which a firm has a profit.
    fn both() -> [City; 2] {
        let mut free = City::living().ok().unwrap();
        loop {
            while !Economy::settles_books(free.tick + 1) {
                free.step().unwrap();
            }
            let mut taxed = again(&free);
            taxed.set_profit_tax(rate(0.2));
            free.step().unwrap();
            let books = free.economy().firms().filter_map(|firm| firm.account);
            if books.map(|account| profit(&account.last)).any(|it| it > 0) {
                taxed.step().unwrap();
                // The city gets the tax when the month ends.
                while !free.tick.is_multiple_of(50) {
                    free.step().unwrap();
                    taxed.step().unwrap();
                }
                return [taxed, free];
            }
            assert!(free.tick < 3_000, "no firm has a profit");
        }
    }

    fn again(city: &City) -> City {
        City::load(&serde_json::to_vec(&city.saved()).unwrap()).unwrap()
    }

    #[test]
    fn rates_have_limits() {
        for share in [-0.01, 0.31, f64::NAN, f64::INFINITY] {
            assert_eq!(ProfitRate::new(share, false), Err(InvalidProfitRate));
        }
        assert_eq!(rate(MOST_RATE).share(), MOST_RATE);
    }

    #[test]
    fn new_firms_can_be_spared() {
        let spares = ProfitRate::new(0.2, true).unwrap();
        let shares = [0, 1, 2, 3].map(|settlements| spares.share_after(settlements));
        assert_eq!(shares, [0.0, 0.0, 0.2, 0.2]);
        assert_eq!(rate(0.2).share_after(0), 0.2);
        assert!(rate(0.2).deterrence() > spares.deterrence());
        assert!(spares.deterrence() > 0.0);
        assert_eq!(rate(MOST_RATE).deterrence(), 1.0);
        assert_eq!(rate(0.0).deterrence(), 0.0);
    }

    #[test]
    fn what_firms_pay_reaches_the_treasury() {
        let [taxed, free] = both();
        let paid = taxed.economy().ledger().flows.profit_tax;
        assert!(paid > 0);
        assert_eq!(free.economy().ledger().flows.profit_tax, 0);
        let settlement = taxed.last_settlement();
        assert_eq!(settlement.profit_tax_revenue, paid as f64 / 100.0);
        let gain = taxed.treasury.balance() - free.treasury.balance();
        assert!((gain - paid as f64 / 100.0).abs() < 0.01, "{gain}");
        let net = [&taxed, &free].map(|it| it.last_settlement().net_recurring_balance);
        assert!((net[0] - net[1] - gain).abs() < 0.01);
        assert_ne!(
            crate::budget::operating_credit(settlement).grade,
            crate::budget::Grade::Invalid
        );
    }

    #[test]
    fn only_firms_with_a_profit_pay_and_are_weaker() {
        let [taxed, free] = both();
        let mut payers = 0;
        for firm in taxed.economy().firms().filter(|firm| firm.is_open()) {
            let twin = free.economy().firm_at(firm.cell).unwrap();
            let Some((account, before)) = firm.account.zip(twin.account) else {
                continue;
            };
            let earned = profit(&before.last);
            let due = (earned.max(0) as f64 * 0.2).round() as i64;
            assert!((account.last.profit_tax - due).abs() <= 1);
            assert_eq!(profit(&account.last), earned - account.last.profit_tax);
            assert!(firm.health <= twin.health);
            payers += usize::from(due > 0);
        }
        assert!(payers > 0);
    }

    #[test]
    fn the_forecast_is_what_firms_pay_if_nothing_changes() {
        let [taxed, free] = both();
        let paid = taxed.economy().ledger().flows.profit_tax as f64 / 100.0;
        let forecast = free.forecast_profit_tax(rate(0.2));
        assert!((forecast.amount - paid).abs() < 0.05, "{forecast:?} {paid}");
        assert!(forecast.payers > 0 && forecast.payers <= forecast.firms);
        let nothing = free.forecast_profit_tax(rate(0.0));
        assert_eq!((nothing.payers, nothing.amount), (0, 0.0));
        // Also right in a city that has the tax already.
        let again = taxed.forecast_profit_tax(rate(0.2));
        assert!((again.amount - paid).abs() < 0.05, "{again:?} {paid}");
    }

    #[test]
    fn saves_keep_the_tax() {
        assert!(
            City::living()
                .ok()
                .unwrap()
                .saved()
                .city
                .profit_tax
                .is_none()
        );
        for spares_new in [true, false] {
            let mut city = City::living().ok().unwrap();
            city.set_profit_tax(ProfitRate::new(0.1, spares_new).unwrap());
            for _ in 0..1_500 {
                city.step().unwrap();
            }
            let mut loaded = again(&city);
            assert_eq!(loaded.profit_tax(), city.profit_tax());
            for _ in 0..1_000 {
                city.step().unwrap();
                loaded.step().unwrap();
            }
            assert_eq!(
                serde_json::to_string(&loaded.saved()).unwrap(),
                serde_json::to_string(&city.saved()).unwrap()
            );
            // In a town this small, all firms that earn something can be new.
            if !spares_new {
                assert!(city.economy().ledger().flows.profit_tax > 0);
            }
        }
    }

    #[test]
    fn a_tax_that_cannot_be_is_refused() {
        let good = SavedProfitTax {
            rate: 0.1,
            spares_new: false,
            collected: 5.0,
        };
        assert!(ProfitTax::load(Some(good)).is_ok());
        for (rate, collected) in [(0.5, 0.0), (f64::NAN, 0.0), (0.1, -1.0), (0.1, f64::NAN)] {
            let saved = SavedProfitTax {
                rate,
                collected,
                ..good
            };
            assert_eq!(ProfitTax::load(Some(saved)), Err(InvalidProfitTax));
        }
    }
}
