//! The stadium of a city, and those who go there.

use super::{City, PlaceRefusal};
use crate::stadium::{
    CONSTRUCTION_COST, LABEL, Match, NoSuchPrice, OPERATING_COST, PLACES, Stadium, TICKETS,
    TICKS_PER_MATCH,
};

impl City {
    pub fn stadium(&self) -> Option<&Stadium> {
        self.stadium.as_ref()
    }

    /// Whether it is in this cell.
    pub(super) fn has_stadium_at(&self, cell: usize) -> bool {
        self.stadium.as_ref().is_some_and(|it| it.cell() == cell)
    }

    /// Builds it at these coordinates and pays for it.
    pub(super) fn do_place_stadium(&mut self, x: f64, y: f64) -> Result<(), PlaceRefusal> {
        if self.stadium.is_some() {
            return Err(PlaceRefusal::OnlyOne);
        }
        let cell = self.free_cell(x, y)?;
        self.treasury
            .try_debit(CONSTRUCTION_COST, format!("Build {LABEL}"))
            .map_err(|_| PlaceRefusal::InsufficientFunds)?;
        self.stadium = Some(Stadium::new(cell));
        Ok(())
    }

    /// What the city pays for it each month.
    pub(super) fn stadium_upkeep(&self) -> f64 {
        self.stadium.as_ref().map_or(0.0, |_| OPERATING_COST)
    }

    /// Changes what a ticket costs.
    pub(super) fn do_set_match_price(&mut self, price: u32) -> Result<(), NoSuchPrice> {
        self.stadium.as_mut().ok_or(NoSuchPrice)?.set_price(price)
    }

    /// Who would come to a match, by where they set off.
    pub(super) fn match_goers(&self, price: u32) -> Vec<(usize, f64)> {
        let Some(stadium) = &self.stadium else {
            return Vec::new();
        };
        self.event_goers(stadium.cell(), stadium.fans(price), PLACES)
    }

    /// How many people would come today, if all of them find a way. `None` without a
    /// stadium.
    pub fn match_forecast(&self, price: u32) -> Option<f64> {
        self.stadium.as_ref()?;
        Some(self.match_goers(price).iter().map(|it| it.1).sum())
    }

    /// The stadium, if there is a match in a tick.
    pub(super) fn match_at(&self, tick: u64) -> Option<&Stadium> {
        self.stadium
            .as_ref()
            .filter(|_| tick.is_multiple_of(TICKS_PER_MATCH))
    }

    /// Those who came watch the match, and have paid for it.
    pub(super) fn hold_match(&mut self, people: f64) {
        let (seed, tick) = (self.fate().seed, self.tick);
        let Some(stadium) = &mut self.stadium else {
            return;
        };
        let price = stadium.price();
        let Match { people, .. } = stadium.hold(seed, tick, people);
        let income = f64::from(people) * f64::from(price);
        if income > 0.0 {
            self.treasury.credit(income, TICKETS.to_owned());
        }
    }
}
