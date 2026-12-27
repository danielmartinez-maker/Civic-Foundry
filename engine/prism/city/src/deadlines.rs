//! Deadlines for permits: the city decides about each project in half of the time.

use prism_domain::deadlines::SavedDeadlines;

/// What the extra staff for one project costs.
pub const PRICE: f64 = 250.0;

/// Saved deadlines that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidDeadlines;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Deadlines {
    are_set: bool,
    owed: f64,
}

impl Deadlines {
    pub(crate) fn load(saved: Option<SavedDeadlines>) -> Result<Self, InvalidDeadlines> {
        let Some(SavedDeadlines { are_set, owed }) = saved else {
            return Ok(Self::default());
        };
        let deadlines = Self { are_set, owed };
        let is_valid = owed.is_finite() && owed >= 0.0 && deadlines != Self::default();
        is_valid.then_some(deadlines).ok_or(InvalidDeadlines)
    }

    pub(crate) fn saved(&self) -> Option<SavedDeadlines> {
        let Self { are_set, owed } = *self;
        (*self != Self::default()).then_some(SavedDeadlines { are_set, owed })
    }

    pub fn are_set(&self) -> bool {
        self.are_set
    }

    pub(crate) fn set(&mut self, are_set: bool) {
        self.are_set = are_set;
    }

    /// What the treasury has not paid yet.
    pub fn owed(&self) -> f64 {
        self.owed
    }

    pub(crate) fn charge(&mut self) {
        self.owed += PRICE;
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.owed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_only_have_what_can_be() {
        let mut deadlines = Deadlines::default();
        assert_eq!(deadlines.saved(), None);
        assert_eq!(Deadlines::load(None), Ok(deadlines));
        deadlines.set(true);
        deadlines.charge();
        assert_eq!(Deadlines::load(deadlines.saved()), Ok(deadlines));
        assert_eq!(deadlines.settle(), PRICE);
        assert_eq!(Deadlines::load(deadlines.saved()), Ok(deadlines));
        for (are_set, owed) in [(false, 0.0), (true, -1.0), (true, f64::NAN)] {
            let saved = Some(SavedDeadlines { are_set, owed });
            assert_eq!(Deadlines::load(saved), Err(InvalidDeadlines));
        }
    }
}
