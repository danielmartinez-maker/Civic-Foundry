//! Twelve-month contractual runoff of outstanding residential loans.
use super::{Mortgages, scheduled_payment};

pub const HORIZON: usize = 12;

/// Exact cents from existing contracts, with no predicted prepayments or defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunoffMonth {
    pub opening: i128,
    pub principal: i128,
    pub interest: i128,
    pub closing: i128,
    pub maturities: usize,
}

impl RunoffMonth {
    pub fn cash(self) -> i128 {
        self.principal + self.interest
    }

    fn add(&mut self, opening: i64, principal: i64, interest: i64, closing: i64) {
        self.opening += i128::from(opening);
        self.principal += i128::from(principal);
        self.interest += i128::from(interest);
        self.closing += i128::from(closing);
        self.maturities += usize::from(closing == 0);
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Runoff {
    pub total: [RunoffMonth; HORIZON],
    /// Borrowers' origination bands in domain order.
    pub bands: [[RunoffMonth; HORIZON]; 3],
}

impl Mortgages {
    /// Assumes all current loans follow unchanged terms and ownership for twelve months.
    /// One loan traversal, fixed-size aggregates and no cash posting or save mutation.
    pub fn contractual_runoff(&self) -> Runoff {
        let mut result = Runoff::default();
        for loan in &self.loans {
            let mut balance = loan.balance;
            for (at, total) in result.total.iter_mut().enumerate() {
                if balance == 0 {
                    break;
                }
                let (interest, payment) = scheduled_payment(
                    balance,
                    loan.rate,
                    loan.payment,
                    loan.months_paid + at as i64,
                );
                let principal = payment - interest;
                let closing = balance - principal;
                total.add(balance, principal, interest, closing);
                result.bands[loan.band as usize][at].add(balance, principal, interest, closing);
                balance = closing;
            }
        }
        result
    }
}
