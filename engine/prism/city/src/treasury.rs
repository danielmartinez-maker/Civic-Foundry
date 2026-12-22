//! The city's money, from `TreasurySystem.ts`.

use prism_domain::compat::city_save::{SavedPosting, SavedTreasury};

/// One payment in or out. Money out is negative.
#[derive(Clone, Debug, PartialEq)]
pub struct Posting {
    pub amount: f64,
    pub reason: String,
    pub balance_after: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InsufficientFunds;

/// The balance only changes together with a posting.
#[derive(Clone, Debug, PartialEq)]
pub struct Treasury {
    balance: f64,
    postings: Vec<Posting>,
}

impl Treasury {
    /// Pays an amount that is zero or more, or changes nothing.
    pub fn try_debit(&mut self, amount: f64, reason: String) -> Result<(), InsufficientFunds> {
        debug_assert!(is_payable(amount), "{amount}");
        if amount > self.balance {
            return Err(InsufficientFunds);
        }
        self.balance -= amount;
        self.post(-amount, reason);
        Ok(())
    }

    /// Takes in an amount that is zero or more.
    pub fn credit(&mut self, amount: f64, reason: String) {
        debug_assert!(is_payable(amount), "{amount}");
        self.balance += amount;
        self.post(amount, reason);
    }

    pub fn balance(&self) -> f64 {
        self.balance
    }

    /// Every payment so far, oldest first.
    pub fn postings(&self) -> &[Posting] {
        &self.postings
    }

    fn post(&mut self, amount: f64, reason: String) {
        self.postings.push(Posting {
            amount,
            reason,
            balance_after: self.balance,
        });
    }
}

/// The save must have been checked by `import_city_save_json`.
impl From<SavedTreasury> for Treasury {
    fn from(saved: SavedTreasury) -> Self {
        let postings = saved.transactions.into_iter().map(
            |SavedPosting {
                 amount,
                 reason,
                 balance_after,
             }| Posting {
                amount,
                reason,
                balance_after,
            },
        );
        Self {
            balance: saved.balance,
            postings: postings.collect(),
        }
    }
}

fn is_payable(amount: f64) -> bool {
    amount.is_finite() && amount >= 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_city_can_spend_its_last_cent_but_no_more() {
        let mut treasury = Treasury::from(SavedTreasury {
            balance: 100.0,
            transactions: Vec::new(),
        });
        assert_eq!(
            treasury.try_debit(100.01, "Too much".into()),
            Err(InsufficientFunds)
        );
        assert_eq!(treasury.postings(), []);

        treasury.try_debit(100.0, "All of it".into()).unwrap();
        treasury.credit(5.5, "Taxes".into());
        assert_eq!(treasury.balance(), 5.5);
        let ledger: Vec<_> = treasury
            .postings()
            .iter()
            .map(|posting| (posting.amount, posting.balance_after))
            .collect();
        assert_eq!(ledger, [(-100.0, 0.0), (5.5, 5.5)]);
    }
}
