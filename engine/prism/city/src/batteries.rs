//! Batteries of wind parks and solar parks. They store power that nobody needs for times
//! with little wind and sun.

/// The most that a battery stores, in units of power for a round of ten ticks.
pub const SIZE: f64 = 1_500.0;
/// The most that it gives or takes in a round.
pub const FLOW: f64 = 120.0;
/// The share of what it takes in that comes out again.
pub const KEPT: f64 = 0.85;
pub const PRICE: f64 = 9_000.0;
/// What it costs each month.
pub const OPERATING_COST: f64 = 40.0;

/// Why a station gets no battery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatteryRefusal {
    /// Only wind parks and solar parks can have one.
    NoPark,
    /// It has one.
    Same,
    /// It has to be repaired first.
    Broken,
    InsufficientFunds,
}

pub(crate) fn is_possible(stored: f64) -> bool {
    (0.0..=SIZE).contains(&stored)
}

/// What a battery with this much in it can give in a round.
pub(crate) fn output(stored: f64) -> f64 {
    f64::min(stored, FLOW)
}

/// How much of the power that nobody needs it can take in.
pub(crate) fn input(stored: f64) -> f64 {
    f64::min((SIZE - stored) / KEPT, FLOW)
}

/// What is in it after it gave and took in that much.
pub(crate) fn after(stored: f64, drawn: f64, charged: f64) -> f64 {
    (stored - drawn + charged * KEPT).clamp(0.0, SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_battery_fills_and_empties_within_its_limits() {
        assert_eq!((output(0.0), input(0.0)), (0.0, FLOW));
        assert_eq!((output(1_000.0), input(1_000.0)), (FLOW, FLOW));
        assert_eq!(input(SIZE), 0.0);
        let mut stored = 0.0;
        let mut rounds = 0;
        while input(stored) > 0.0 {
            stored = after(stored, 0.0, input(stored));
            rounds += 1;
            assert!(is_possible(stored));
        }
        assert_eq!((stored, rounds), (SIZE, 15));
        while output(stored) > 0.0 {
            stored = after(stored, output(stored), 0.0);
        }
        assert_eq!(stored, 0.0);
    }
}
