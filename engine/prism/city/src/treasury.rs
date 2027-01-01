//! The city's money.

use crate::ecs::Column;
use prism_domain::compat::city_save::{
    MAX_ROAD_APPROPRIATION_CENTS, MUNICIPAL_MONTH_TICKS, SavedPosting, SavedRoadAppropriation,
    SavedTreasury,
};

/// One payment in or out. Money out is negative.
#[derive(Clone, Debug, PartialEq)]
pub struct Posting {
    pub amount: f64,
    pub reason: String,
    pub balance_after: f64,
}

/// How many postings an audit looks at.
const AUDITED: usize = 128;

/// A posting whose balance was added up again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Audited<'a> {
    pub posting: &'a Posting,
    /// What the balance should be. `None` for the very first posting.
    pub expected: Option<f64>,
}

impl Audited<'_> {
    pub fn is_wrong(&self) -> bool {
        let actual = self.posting.balance_after;
        self.expected.is_some_and(|expected| expected != actual)
    }
}

/// The last postings, added up again.
#[derive(Clone, Debug, PartialEq)]
pub struct CashAudit<'a> {
    /// How many postings there are, also those before.
    pub total: usize,
    /// Oldest first.
    pub postings: Vec<Audited<'a>>,
    /// The balance before them.
    pub opening: f64,
    /// Whether that follows from the first posting, since there is none before.
    pub is_inferred: bool,
    pub credits: f64,
    /// Above zero.
    pub debits: f64,
    pub net: f64,
    pub balance: f64,
}

impl CashAudit<'_> {
    /// The balance after the last posting.
    pub fn closing(&self) -> Option<f64> {
        self.postings.last().map(|it| it.posting.balance_after)
    }

    /// Whether the last posting leads to what the city has now.
    pub fn is_current(&self) -> bool {
        self.closing() == Some(self.balance)
    }

    pub fn mistakes(&self) -> usize {
        self.postings.iter().filter(|it| it.is_wrong()).count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InsufficientFunds;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppropriationRefusal {
    InvalidLimit,
    CurrentMonthLocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RoadDebitRefusal {
    Cash,
    Appropriation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoadAppropriation {
    pub limit_cents: u64,
    pub spent_cents: u64,
    pub renews_at: u64,
}

impl RoadAppropriation {
    pub fn remaining_cents(self) -> u64 {
        self.limit_cents - self.spent_cents
    }
}

/// The balance only changes together with a posting.
#[derive(Clone, Debug, PartialEq)]
pub struct Treasury {
    balance: f64,
    postings: Column<Posting>,
    road_appropriation: Option<SavedRoadAppropriation>,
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

    /// Pays a new-road or bridge bill and charges its optional allowance.
    pub(crate) fn try_road_debit(
        &mut self,
        tick: u64,
        cost: f64,
        reason: String,
    ) -> Result<(), RoadDebitRefusal> {
        if !is_payable(cost) || cost > self.balance {
            return Err(RoadDebitRefusal::Cash);
        }
        let paid = if let Some(cap) = self.road_appropriation(tick) {
            // Roads have already rounded their bill to currency precision. Check against
            // the bounded allowance before converting the rounded total to integer cents.
            let cents = (cost * 100.0).round();
            if cents > cap.remaining_cents() as f64 {
                return Err(RoadDebitRefusal::Appropriation);
            }
            Some(SavedRoadAppropriation {
                limit_cents: cap.limit_cents,
                spent_cents: cap.spent_cents + cents as u64,
                period: tick / MUNICIPAL_MONTH_TICKS,
            })
        } else {
            None
        };
        self.try_debit(cost, reason)
            .map_err(|_| RoadDebitRefusal::Cash)?;
        self.road_appropriation = paid;
        Ok(())
    }

    pub(crate) fn set_road_appropriation(
        &mut self,
        tick: u64,
        limit_cents: Option<u64>,
    ) -> Result<(), AppropriationRefusal> {
        if limit_cents.is_some_and(|limit| limit > MAX_ROAD_APPROPRIATION_CENTS) {
            return Err(AppropriationRefusal::InvalidLimit);
        }
        if self.road_appropriation.map(|cap| cap.limit_cents) == limit_cents {
            return Ok(());
        }
        if self
            .road_appropriation(tick)
            .is_some_and(|cap| cap.spent_cents > 0)
        {
            return Err(AppropriationRefusal::CurrentMonthLocked);
        }
        self.road_appropriation = limit_cents.map(|limit_cents| SavedRoadAppropriation {
            limit_cents,
            spent_cents: 0,
            period: tick / MUNICIPAL_MONTH_TICKS,
        });
        Ok(())
    }

    pub(crate) fn road_appropriation(&self, tick: u64) -> Option<RoadAppropriation> {
        let cap = self.road_appropriation?;
        let period = tick / MUNICIPAL_MONTH_TICKS;
        Some(RoadAppropriation {
            limit_cents: cap.limit_cents,
            spent_cents: if cap.period == period {
                cap.spent_cents
            } else {
                0
            },
            renews_at: (tick - tick % MUNICIPAL_MONTH_TICKS).saturating_add(MUNICIPAL_MONTH_TICKS),
        })
    }

    pub(crate) fn saved_road_appropriation(&self) -> Option<SavedRoadAppropriation> {
        self.road_appropriation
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
    pub fn postings(&self) -> &Column<Posting> {
        &self.postings
    }

    pub fn audit(&self) -> CashAudit<'_> {
        let from = self.postings.len().saturating_sub(AUDITED);
        let recent: Vec<_> = self.postings.tail(AUDITED).collect();
        let before = from.checked_sub(1).map(|at| &self.postings[at]);
        let mut balance = before.map(|it| it.balance_after);
        let first = recent.first().map(|it| it.balance_after - it.amount);
        let mut audit = CashAudit {
            total: self.postings.len(),
            postings: Vec::with_capacity(recent.len()),
            opening: balance.or(first).unwrap_or(self.balance),
            is_inferred: balance.is_none(),
            credits: 0.0,
            debits: 0.0,
            net: 0.0,
            balance: self.balance,
        };
        for posting in recent {
            let expected = balance.map(|balance| balance + posting.amount);
            audit.postings.push(Audited { posting, expected });
            balance = Some(posting.balance_after);
            if posting.amount >= 0.0 {
                audit.credits += posting.amount;
            } else {
                audit.debits -= posting.amount;
            }
            audit.net += posting.amount;
        }
        audit
    }

    fn post(&mut self, amount: f64, reason: String) {
        let posting = Posting {
            amount,
            reason,
            balance_after: self.balance,
        };
        self.postings.push(posting);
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
            road_appropriation: saved.road_appropriation,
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
            road_appropriation: None,
        });
        assert_eq!(
            treasury.try_debit(100.01, "Too much".into()),
            Err(InsufficientFunds)
        );
        assert!(treasury.postings().is_empty());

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

    #[test]
    fn an_audit_adds_up_the_last_payments_again() {
        let mut treasury = Treasury::from(SavedTreasury {
            balance: 100.0,
            transactions: Vec::new(),
            road_appropriation: None,
        });
        let empty = treasury.audit();
        assert_eq!((empty.opening, empty.closing()), (100.0, None));

        treasury.credit(20.0, "Taxes".into());
        treasury.try_debit(50.0, "Road".into()).unwrap();
        let audit = treasury.audit();
        assert_eq!((audit.opening, audit.is_inferred), (100.0, true));
        assert_eq!(
            (audit.credits, audit.debits, audit.net),
            (20.0, 50.0, -30.0)
        );
        assert!(audit.is_current());
        assert_eq!(audit.mistakes(), 0);

        treasury.postings.edit(1).balance_after = 60.0;
        let audit = treasury.audit();
        assert!(!audit.is_current());
        assert_eq!(audit.mistakes(), 1);
        assert_eq!(audit.postings[1].expected, Some(70.0));
    }

    #[test]
    fn an_audit_starts_from_the_balance_before_it() {
        let mut treasury = Treasury::from(SavedTreasury {
            balance: 0.0,
            transactions: Vec::new(),
            road_appropriation: None,
        });
        for _ in 0..=AUDITED {
            treasury.credit(1.0, "Fare".into());
        }
        let audit = treasury.audit();
        assert_eq!((audit.total, audit.postings.len()), (AUDITED + 1, AUDITED));
        assert_eq!((audit.opening, audit.is_inferred), (1.0, false));
    }
}
