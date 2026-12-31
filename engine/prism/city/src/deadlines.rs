//! Deadlines for permits: the city decides about each project in half of the time.

use prism_domain::deadlines::SavedDeadlines;

use crate::features::{Feature, is_money};

/// What the extra staff for one project costs.
pub const PRICE: f64 = 250.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Deadlines {
    are_set: bool,
    owed: f64,
}

impl Feature for Deadlines {
    type Saved = SavedDeadlines;
    type Reads = ();

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedDeadlines { are_set, owed } = saved;
        Self { are_set, owed }
    }

    fn to_saved(&self) -> Self::Saved {
        let Self { are_set, owed } = *self;
        SavedDeadlines { are_set, owed }
    }

    fn can_be(&self, _: u64) -> bool {
        is_money(self.owed)
    }

    /// Hands over the bill.
    fn pass_month(&mut self, (): ()) -> f64 {
        std::mem::take(&mut self.owed)
    }
}

impl Deadlines {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::Refused;

    #[test]
    fn saves_only_have_what_can_be() {
        let mut deadlines = Deadlines::default();
        assert_eq!(deadlines.saved(), None);
        assert_eq!(Deadlines::load(None, 0), Ok(deadlines));
        deadlines.set(true);
        deadlines.charge();
        assert_eq!(Deadlines::load(deadlines.saved(), 0), Ok(deadlines));
        assert_eq!(deadlines.pass_month(()), PRICE);
        assert_eq!(Deadlines::load(deadlines.saved(), 0), Ok(deadlines));
        for (are_set, owed) in [(false, 0.0), (true, -1.0), (true, f64::NAN)] {
            let saved = Some(SavedDeadlines { are_set, owed });
            assert_eq!(Deadlines::load(saved, 0), Err(Refused));
        }
    }
}
