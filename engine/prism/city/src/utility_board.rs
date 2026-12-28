//! A board of experts that sets the prices of water and sewage instead of the mayor, so
//! that they cover what water plants cost and no more.

/// Those who found a board cannot take the prices back before a year has passed.
pub const LEAST_STAY: u64 = 600;
/// What a board can ask for a unit. The mayor can also ask for more.
pub const PRICES: [f64; 5] = [0.0, 0.05, 0.1, 0.25, 0.5];
/// How much of the usual complaints about high prices are left, as people know that nobody
/// earns from them.
pub const COMPLAINTS_LEFT: f64 = 0.5;

/// A board that was founded after now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidUtilityBoard;

/// Why a price stays as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceRefusal {
    /// Not a number, below zero or too high.
    Price,
    /// The board sets it.
    Board,
}

/// The mayor cannot take the prices back for this many ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooEarly(pub u64);

/// When the board was founded, if there is one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UtilityBoard(Option<u64>);

impl UtilityBoard {
    pub(crate) fn load(saved: Option<u64>, tick: u64) -> Result<Self, InvalidUtilityBoard> {
        if saved.is_some_and(|founded| founded > tick) {
            return Err(InvalidUtilityBoard);
        }
        Ok(Self(saved))
    }

    pub(crate) fn saved(self) -> Option<u64> {
        self.0
    }

    pub fn is_there(self) -> bool {
        self.0.is_some()
    }

    /// For how many ticks the mayor cannot take the prices back.
    pub fn stays_for(self, tick: u64) -> u64 {
        self.0
            .map_or(0, |founded| (founded + LEAST_STAY).saturating_sub(tick))
    }

    /// Founds a board if there is none.
    pub(crate) fn found(&mut self, tick: u64) {
        self.0.get_or_insert(tick);
    }

    /// Ends it if there is one.
    pub(crate) fn dissolve(&mut self, tick: u64) -> Result<(), TooEarly> {
        match self.stays_for(tick) {
            0 => {
                self.0 = None;
                Ok(())
            }
            left => Err(TooEarly(left)),
        }
    }

    /// What is left of how people see the prices, from 1.
    pub(crate) fn appeal(self, usual: f64) -> f64 {
        if self.is_there() {
            1.0 - (1.0 - usual) * COMPLAINTS_LEFT
        } else {
            usual
        }
    }
}

/// The price that a board sets after a month in which `price` brought in `revenue` and
/// plants cost `cost`. It changes by one step at most, so that nobody is surprised.
pub(crate) fn next_price(price: f64, revenue: f64, cost: f64) -> f64 {
    let now = PRICES.iter().rposition(|it| *it <= price).unwrap_or(0);
    let last = PRICES.len() - 1;
    let wanted = if cost <= 0.0 {
        0
    } else if price <= 0.0 {
        1
    } else if revenue <= 0.0 {
        // Nobody pays, whatever the price is.
        now
    } else {
        let needed = price * cost / revenue;
        let enough = PRICES.iter().position(|it| *it >= needed - 1e-9);
        enough.unwrap_or(last)
    };
    PRICES[wanted.clamp(now.saturating_sub(1), usize::min(now + 1, last))]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_finds_the_lowest_price_that_covers_the_costs() {
        // Each unit sold brings the price: 1000 units, and plants cost 170.
        let mut price = 0.0;
        for _ in 0..10 {
            price = next_price(price, price * 1000.0, 170.0);
        }
        assert_eq!(price, 0.25);
        // It stays there, although it earns a little more than plants cost.
        assert_eq!(next_price(price, 250.0, 170.0), 0.25);
        // Costs that nobody can cover.
        assert_eq!(next_price(0.5, 1.0, 1000.0), 0.5);
        // One step after another, also from a price that only mayors choose.
        assert_eq!(next_price(1.0, 1000.0, 10.0), 0.25);
        assert_eq!(next_price(0.25, 250.0, 0.0), 0.1);
        assert_eq!(next_price(0.1, 0.0, 170.0), 0.1);
    }

    #[test]
    fn a_board_stays_for_a_year() {
        let mut board = UtilityBoard::default();
        assert_eq!(board.appeal(0.9), 0.9);
        assert_eq!(board.dissolve(5), Ok(()));
        board.found(10);
        board.found(20);
        assert_eq!(board.saved(), Some(10));
        assert_eq!(board.appeal(0.9), 0.95);
        assert_eq!(board.dissolve(600), Err(TooEarly(10)));
        assert!(board.is_there());
        assert_eq!(board.dissolve(610), Ok(()));
        assert!(!board.is_there());
        assert_eq!(UtilityBoard::load(Some(11), 10), Err(InvalidUtilityBoard));
    }
}
