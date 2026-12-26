//! What the city pays when it tears down a building that is not its own.

/// Why the money left the treasury.
pub const COMPENSATION: &str = "Compensation for a building";
/// For each resident and each worker who has to move.
pub const MOVING: f64 = 250.0;

/// What one building costs, in dollars.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Compensation {
    /// For the owner.
    pub worth: f64,
    /// For those who live or work there.
    pub moving: f64,
}

impl Compensation {
    /// In whole dollars.
    pub(crate) fn of(worth: f64, people: f64) -> Self {
        Self {
            worth: f64::max(0.0, worth).round(),
            moving: (f64::max(0.0, people) * MOVING).round(),
        }
    }

    pub fn total(&self) -> f64 {
        self.worth + self.moving
    }
}
