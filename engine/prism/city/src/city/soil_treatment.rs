//! Municipal treatment of existing sewage dirt on empty public land.

use super::City;
use super::earthworks::overlaps_cell;

const COST: f64 = 100.0;
const MAX_REMOVAL: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quote {
    pub before: f64,
    pub after: f64,
    pub removed: f64,
    pub cost: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    OutsideMap,
    Clean,
    Wet,
    Occupied,
    SurveyedLand,
    Changed,
    InsufficientFunds,
}

impl City {
    /// A quote uses the real Soil stock; no cash is spent and no state is changed.
    pub fn quote_soil_treatment(&self, cell: usize) -> Result<Quote, Refusal> {
        let grid = self.world.terrain().grid;
        if cell >= grid.len() {
            return Err(Refusal::OutsideMap);
        }
        let before = self.soil.at(cell);
        if before == 0.0 {
            return Err(Refusal::Clean);
        }
        if self.world.is_water(cell) || self.flooded().contains_key(&cell) {
            return Err(Refusal::Wet);
        }
        if self.roads.cells()[cell].is_some()
            || self.zones.cells()[cell].is_some()
            || self.is_occupied(cell)
        {
            return Err(Refusal::Occupied);
        }
        // Exclude even partial overlap with surveyed parcels or standing buildings.
        // Treat only unclaimed open public land, without assuming municipal title
        // from absence of a title record on a surveyed parcel.
        if self
            .land_footprint_bounds()
            .any(|bounds| overlaps_cell(cell, grid.width, &bounds))
        {
            return Err(Refusal::SurveyedLand);
        }
        let removed = before.min(MAX_REMOVAL);
        Ok(Quote {
            before,
            after: before - removed,
            removed,
            cost: COST,
        })
    }

    pub(super) fn do_treat_soil(&mut self, cell: usize, expected: f64) -> Result<Quote, Refusal> {
        let quote = self.quote_soil_treatment(cell)?;
        if quote.before != expected {
            return Err(Refusal::Changed);
        }
        self.treasury
            .try_debit(quote.cost, "Municipal soil treatment".to_owned())
            .map_err(|_| Refusal::InsufficientFunds)?;
        self.soil.treat(cell, quote.removed);
        Ok(quote)
    }
}
