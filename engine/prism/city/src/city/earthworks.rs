//! Reshaping land that nobody uses.

use prism_domain::cadastre::types::WorldPoint;
use prism_world::earthworks::{Earthworks, Quote, Refusal};

use super::City;
use crate::lots::CELL_METERS;

/// Why the ground stays as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EarthworksRefusal {
    Ground(Refusal),
    /// Something stands there, or beside it.
    InTheWay,
    /// A parcel or a building reaches into the cells.
    PrivateLand,
    InsufficientFunds,
}

impl From<Refusal> for EarthworksRefusal {
    fn from(refusal: Refusal) -> Self {
        Self::Ground(refusal)
    }
}

/// The least and the most of x and y.
type Bounds = [f64; 4];

fn bounds(ring: &[WorldPoint]) -> Bounds {
    let nothing = [f64::INFINITY, f64::NEG_INFINITY];
    let [x, y] = ring.iter().fold([nothing; 2], |[x, y], point| {
        [
            [x[0].min(point.x), x[1].max(point.x)],
            [y[0].min(point.y), y[1].max(point.y)],
        ]
    });
    [x[0], x[1], y[0], y[1]]
}

/// Conservative footprint check shared by ground work requiring public open land.
pub(super) fn overlaps_cell(
    cell: usize,
    width: usize,
    &[min_x, max_x, min_y, max_y]: &Bounds,
) -> bool {
    let [left, top] = [cell % width, cell / width].map(|at| at as f64 * CELL_METERS);
    left < max_x && left + CELL_METERS > min_x && top < max_y && top + CELL_METERS > min_y
}

impl City {
    pub(super) fn land_footprint_bounds(&self) -> impl Iterator<Item = Bounds> + '_ {
        let parcels = self.parcels.list_parcels().iter();
        let rings = parcels.filter_map(|parcel| self.parcels.parcel_polygon(&parcel.id).ok());
        rings.map(|ring| bounds(&ring)).chain(
            self.buildings
                .standing()
                .iter()
                .map(|building| bounds(&building.footprint)),
        )
    }

    /// What a job would cost. The city may not have the money.
    pub fn quote_earthworks(&self, work: Earthworks) -> Result<Quote, EarthworksRefusal> {
        let quote = self.world.quote_earthworks(work)?;
        let taken: Vec<_> = self.land_footprint_bounds().collect();

        let width = self.world.terrain().grid.width;
        for impact in &quote.impacts {
            if self.roads.cells()[impact.cell].is_some() || self.is_occupied(impact.cell) {
                return Err(EarthworksRefusal::InTheWay);
            }
            if taken
                .iter()
                .any(|bounds| overlaps_cell(impact.cell, width, bounds))
            {
                return Err(EarthworksRefusal::PrivateLand);
            }
        }
        Ok(quote)
    }

    pub fn can_pay(&self, cost: f64) -> bool {
        cost <= self.treasury.balance()
    }

    /// Reshapes the ground and pays for it. Changes nothing if refused.
    pub(super) fn do_sculpt(&mut self, work: Earthworks) -> Result<Quote, EarthworksRefusal> {
        let quote = self.quote_earthworks(work)?;
        if !self.can_pay(quote.cost) {
            return Err(EarthworksRefusal::InsufficientFunds);
        }
        let quote = self.world.sculpt(work)?;
        self.treasury
            .try_debit(quote.cost, "Terrain earthworks".to_owned())
            .expect("the city can pay");
        Ok(quote)
    }
}
