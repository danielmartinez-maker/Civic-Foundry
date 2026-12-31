//! On-demand collateral coverage of the city's existing residential loans.
use super::{Mortgage, Mortgages};
use crate::homes::{Address, Market};
use crate::property::{cents, is_safe};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceCase {
    Current,
    DownTen,
    DownTwenty,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
/// Counts of loans and exact amounts in cents; unpriced balances remain outstanding.
pub struct Exposure {
    pub loans: usize,
    pub owed: i128,
    pub unpriced_loans: usize,
    pub unpriced_balance: i128,
    pub underwater: usize,
    pub shortfall: i128,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Portfolio {
    pub total: Exposure,
    pub bands: [Exposure; 3],
}

impl PriceCase {
    fn kept_percent(self) -> i128 {
        match self {
            Self::Current => 100,
            Self::DownTen => 90,
            Self::DownTwenty => 80,
        }
    }

    fn collateral(self, quoted: f64) -> Option<i128> {
        let price = cents(quoted);
        (quoted.is_finite() && price > 0 && is_safe(price))
            .then(|| (i128::from(price) * self.kept_percent() + 50) / 100)
    }
}

impl Exposure {
    fn add(&mut self, balance: i128, worth: Option<i128>) {
        self.loans += 1;
        self.owed += balance;
        match worth {
            None => {
                self.unpriced_loans += 1;
                self.unpriced_balance += balance;
            }
            Some(worth) if balance > worth => {
                self.underwater += 1;
                self.shortfall += balance - worth;
            }
            Some(_) => (),
        }
    }
}

fn assess(
    loans: &[Mortgage],
    case: PriceCase,
    quote: impl Fn(Address) -> Option<f64>,
) -> Portfolio {
    let mut result = Portfolio::default();
    for loan in loans {
        let worth = quote(loan.address).and_then(|q| case.collateral(q));
        let balance = i128::from(loan.balance);
        result.total.add(balance, worth);
        result.bands[loan.band as usize].add(balance, worth);
    }
    result
}

impl Mortgages {
    /// Prices one home per loan using today's residential market; intentionally
    /// doesn't borrow equity from other borrowers or create a default event.
    pub fn collateral(&self, market: &Market, case: PriceCase) -> Portfolio {
        assess(&self.loans, case, |address| {
            market.prices_at(address).map(|(_, worth)| worth)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::homes::Band;
    fn loan(number: i64, cell: usize, band: Band, balance: i64) -> Mortgage {
        Mortgage {
            number,
            address: Address::new(cell, 10),
            band,
            principal: balance,
            balance,
            rate: 45000,
            payment: 100,
            originated_tick: 0,
            months_paid: 0,
        }
    }
    #[test]
    fn shortfalls_are_loan_specific_even_for_two_homes_in_one_building() {
        let book = [
            loan(1, 1, Band::Lower, 9500),
            loan(2, 1, Band::Middle, 6000),
            loan(3, 2, Band::Upper, 3000),
        ];
        let quote = |a: Address| (a.cell == 1).then_some(100.0);
        let now = assess(&book, PriceCase::Current, quote);
        assert_eq!(
            (
                now.total.loans,
                now.total.owed,
                now.total.underwater,
                now.total.shortfall
            ),
            (3, 18500, 0, 0)
        );
        let smaller = assess(&book, PriceCase::DownTen, quote);
        assert_eq!(smaller.total.shortfall, 500);
        let stress = assess(&book, PriceCase::DownTwenty, quote);
        assert_eq!((stress.total.underwater, stress.total.shortfall), (1, 1500));
        assert_eq!(
            (stress.total.unpriced_loans, stress.total.unpriced_balance),
            (1, 3000)
        );
        assert_eq!(stress.bands[0].shortfall, 1500);
        assert_eq!(stress.bands[1].shortfall, 0);
        assert_eq!(stress.bands[2].unpriced_balance, 3000);
    }
    #[test]
    fn equality_is_covered_and_invalid_quotes_are_unknown_not_losses() {
        let book = [loan(1, 0, Band::Lower, 8000), loan(2, 1, Band::Lower, 8001)];
        for invalid in [
            None,
            Some(0.0),
            Some(-1.0),
            Some(f64::NAN),
            Some(f64::INFINITY),
        ] {
            let report = assess(&book, PriceCase::DownTwenty, |a| {
                if a.cell == 0 { Some(100.0) } else { invalid }
            });
            assert_eq!(
                (report.total.unpriced_loans, report.total.unpriced_balance),
                (1, 8001)
            );
            assert_eq!((report.total.underwater, report.total.shortfall), (0, 0));
        }
        let report = assess(&book, PriceCase::DownTwenty, |_| Some(100.0));
        assert_eq!((report.total.underwater, report.total.shortfall), (1, 1));
    }
    #[test]
    fn empty_book_is_empty_and_sums_do_not_overflow_i64() {
        assert_eq!(
            assess(&[], PriceCase::Current, |_| panic!("no loans")),
            Portfolio::default()
        );
        let book: Vec<_> = (1..=2048)
            .map(|id| loan(id, 0, Band::Lower, 9_007_199_254_740_990))
            .collect();
        let report = assess(&book, PriceCase::Current, |_| None);
        assert_eq!(report.total.owed, 2048_i128 * 9_007_199_254_740_990);
        assert_eq!(report.total.owed, report.total.unpriced_balance);
    }
}
