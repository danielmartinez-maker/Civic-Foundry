//! What banks ask of firms. They look at how much of what a sector owed was never repaid
//! between the last two settlements, and ask more of all firms in it if it was much. What they
//! lost in all sectors together makes loans dearer for everyone.

use prism_domain::economy::Sector;
use prism_domain::sectors::SectorBook;
use prism_world::js_math::clamp01;

use super::Economy;
use super::accounts::most_debt;
use super::sector_books::Books;

/// What a firm pays at each settlement for a loan without any risk, as a share of it.
pub const INTEREST: f64 = 0.02;
/// How much more they ask of a sector that repaid nothing, in times of `INTEREST`.
const MOST_MORE: f64 = 2.0;
/// The same for all sectors, if nobody anywhere repaid anything.
const MOST_MORE_EVERYWHERE: f64 = 1.0;
/// Firms that owe more than this share of what banks let them owe are at risk.
const AT_RISK: f64 = 0.8;

/// The share of all that a sector owed in the time of a book that nobody repaid, from 0 to 1.
pub fn loss(book: &SectorBook) -> f64 {
    share(
        book.flows.written_off,
        book.before.debt + book.flows.borrowed,
    )
}

/// The same for all sectors together.
pub fn loss_everywhere(books: &Books) -> f64 {
    let (mut before, mut borrowed, mut written_off) = (0, 0, 0);
    for book in books.values() {
        before += book.before.debt;
        borrowed += book.flows.borrowed;
        written_off += book.flows.written_off;
    }
    share(written_off, before + borrowed)
}

fn share(lost: i64, owed: i64) -> f64 {
    if owed <= 0 {
        return 0.0;
    }
    clamp01(lost as f64 / owed as f64)
}

/// What they ask for loans, given these shares for a sector and for all.
fn interest(loss: f64, everywhere: f64) -> f64 {
    INTEREST * (1.0 + MOST_MORE * loss + MOST_MORE_EVERYWHERE * everywhere)
}

/// What savings earn in a year if everybody repays their loans, as a share of them.
pub const SAVINGS_INTEREST: f64 = 0.01;
/// They earn nothing once banks lost this share of all loans.
const NOTHING_LEFT: f64 = 0.2;

/// What savings earn in a year, given the share of all loans that banks lost.
pub fn savings_interest(lost: f64) -> f64 {
    SAVINGS_INTEREST * clamp01(1.0 - lost / NOTHING_LEFT)
}

/// What banks could lose at once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Exposure {
    /// Firms with debts.
    pub debtors: usize,
    /// Those that are close to what banks let them owe.
    pub at_risk: usize,
    /// What these owe, in cents.
    pub owed: i64,
    /// What they could not repay from their cash, in cents.
    pub uncovered: i64,
    /// What every firm would pay for loans if they all closed, as a share of its debt.
    pub interest_then: f64,
}

/// What firms in a sector pay at the next settlement, as a share of what they owe. `last` are
/// the books from before the last one.
pub(super) fn interest_in(last: &Books, sector: Sector) -> f64 {
    interest(last.get(&sector).map_or(0.0, loss), loss_everywhere(last))
}

impl Economy {
    pub fn interest_in(&self, sector: Sector) -> f64 {
        interest_in(self.sectors(), sector)
    }

    /// What would happen if all firms that are at risk now closed.
    pub fn exposure(&self) -> Exposure {
        let mut exposure = Exposure::default();
        let mut owed_by_all = 0;
        for firm in self.firms() {
            let Some(account) = firm.account.filter(|it| it.debt > 0) else {
                continue;
            };
            exposure.debtors += 1;
            owed_by_all += account.debt;
            let most = most_debt(firm, account.sector) as f64;
            if account.debt as f64 > most * AT_RISK {
                exposure.at_risk += 1;
                exposure.owed += account.debt;
                exposure.uncovered += i64::max(0, account.debt - account.cash);
            }
        }
        exposure.interest_then = interest(0.0, share(exposure.uncovered, owed_by_all));
        exposure
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(debt: i64, borrowed: i64, written_off: i64) -> SectorBook {
        let mut book = SectorBook::default();
        book.before.debt = debt;
        book.flows.borrowed = borrowed;
        book.flows.written_off = written_off;
        book
    }

    #[test]
    fn banks_ask_more_of_sectors_that_did_not_repay() {
        let asked = |book| interest(loss(&book), 0.0);
        assert_eq!(asked(book(0, 0, 0)), INTEREST);
        assert_eq!(asked(book(1_000, 500, 0)), INTEREST);
        assert_eq!(asked(book(600, 400, 250)), INTEREST * 1.5);
        assert_eq!(asked(book(600, 400, 1_000)), INTEREST * 3.0);
    }

    #[test]
    fn losses_in_one_sector_make_loans_dearer_for_all() {
        let sectors = [Sector::Retail, Sector::Machinery];
        let books = Books::from([
            (sectors[0], book(600, 400, 500)),
            (sectors[1], book(1_000, 0, 0)),
        ]);
        assert_eq!(loss_everywhere(&books), 0.25);
        assert_eq!(interest_in(&books, sectors[0]), INTEREST * 2.25);
        assert_eq!(interest_in(&books, sectors[1]), INTEREST * 1.25);
        // Also for those who had no books yet.
        assert_eq!(interest_in(&books, Sector::Wholesale), INTEREST * 1.25);
        assert_eq!(loss_everywhere(&Books::default()), 0.0);
    }
}
