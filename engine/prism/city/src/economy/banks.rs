//! What banks ask of firms. They look at how much of what a sector owed was never repaid
//! between the last two settlements, and ask more of all firms in it if it was much.

use prism_domain::economy::Sector;
use prism_domain::sectors::SectorBook;
use prism_world::js_math::clamp01;

use super::Economy;
use super::sector_books::Books;

/// What a firm pays at each settlement for a loan without any risk, as a share of it.
pub const INTEREST: f64 = 0.02;
/// How much more they ask of a sector that repaid nothing, in times of `INTEREST`.
const MOST_MORE: f64 = 2.0;

/// The share of all that a sector owed in the time of a book that nobody repaid, from 0 to 1.
pub fn loss(book: &SectorBook) -> f64 {
    let owed = book.before.debt + book.flows.borrowed;
    if owed <= 0 {
        return 0.0;
    }
    clamp01(book.flows.written_off as f64 / owed as f64)
}

/// What they ask for loans, given that share.
fn interest(loss: f64) -> f64 {
    INTEREST * (1.0 + MOST_MORE * loss)
}

/// What firms in a sector pay at the next settlement, as a share of what they owe. `last` are
/// the books from before the last one.
pub(super) fn interest_in(last: &Books, sector: Sector) -> f64 {
    interest(last.get(&sector).map_or(0.0, loss))
}

impl Economy {
    pub fn interest_in(&self, sector: Sector) -> f64 {
        interest_in(self.sectors(), sector)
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
        let asked = |book| interest(loss(&book));
        assert_eq!(asked(book(0, 0, 0)), INTEREST);
        assert_eq!(asked(book(1_000, 500, 0)), INTEREST);
        assert_eq!(asked(book(600, 400, 250)), INTEREST * 1.5);
        assert_eq!(asked(book(600, 400, 1_000)), INTEREST * 3.0);
    }
}
