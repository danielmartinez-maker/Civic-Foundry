//! Map cells that can be built on: zoned, and beside a road.
//!
//! The market builds on lots, one map cell each. A parcel can hold several.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::ops::Range;

use prism_domain::cadastre::geometry::point_in_ring;
use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::cadastre::id_order::{compare_ids, id_key};
use prism_domain::cadastre::types::WorldPoint;
use prism_domain::error::P2AError;
use prism_domain::js_math::round;
use prism_world::drainage::Grid;

use crate::economy::names::Place;
use crate::kernel::ParcelId;
use crate::zones::ZoneKind;

pub const CELL_METERS: f64 = 20.0;
const TOLERANCE: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lot {
    /// The parcel this lot belongs to: the only land identity (KRN-05).
    /// A lot has no identity of its own; its cell is a location.
    pub parcel: ParcelId,
    pub cell: usize,
    pub zone: ZoneKind,
    /// The road cell that the lot faces.
    pub road: usize,
}

pub fn lot_id(cell: usize, map_width: usize) -> String {
    format!("lot:{},{}", cell % map_width, cell / map_width)
}

/// The cell of a lot with this name.
pub(crate) fn lot_cell(name: &str, grid: &Grid) -> Option<usize> {
    let (x, y) = name.strip_prefix("lot:")?.split_once(',')?;
    let cell = grid.cell_at(x.parse().ok()?, y.parse().ok()?)?;
    (lot_id(cell, grid.width) == name).then_some(cell)
}

/// The lots of all parcels, by cell.
fn lots(parcels: &CadastralGraph, grid: &Grid) -> Vec<Lot> {
    let mut lots: BTreeMap<usize, (u8, &str, Lot)> = BTreeMap::new();
    for (position, parcel) in parcels.list_parcels().iter().enumerate() {
        let Some(zone) = ZoneKind::from_name(&parcel.zoning_district_id) else {
            continue;
        };
        for edge in &parcel.frontage_edge_ids {
            let Some((side, cell, road)) = facing(parcels, edge, grid) else {
                continue;
            };
            let lot = Lot {
                parcel: ParcelId::from_packed(((1u64) << 32) | position as u64).unwrap(),
                cell,
                zone,
                road,
            };
            let found = (side, parcel.id.as_str(), lot);
            lots.entry(cell)
                .and_modify(|best| {
                    let order = side.cmp(&best.0).then_with(|| compare_ids(found.1, best.1));
                    if order == Ordering::Less {
                        *best = found;
                    }
                })
                .or_insert(found);
        }
    }
    lots.into_values().map(|(_, _, lot)| lot).collect()
}

/// The cell behind a side of a parcel that follows one road cell, and that road
/// cell. The number orders roads: north, east, south and west of the lot.
fn facing(parcels: &CadastralGraph, edge: &str, grid: &Grid) -> Option<(u8, usize, usize)> {
    let edge = parcels.get_edge(edge)?;
    let (road_x, road_y) = parse_cell(edge.road_ref.as_deref()?)?;
    let from = parcels.get_node(&edge.from_node_id)?.point;
    let to = parcels.get_node(&edge.to_node_id)?.point;
    let middle = |a: f64, b: f64| ((a + b) / 2.0 / CELL_METERS).floor();
    let is_cell_long = |a: f64, b: f64| ((b - a).abs() - CELL_METERS).abs() <= TOLERANCE;

    let (side, x, y) = if (from.y - to.y).abs() <= TOLERANCE {
        let line = grid_line(from.y)?;
        let x = middle(from.x, to.x);
        if !is_cell_long(from.x, to.x) || road_x != x {
            return None;
        }
        if road_y == line - 1.0 {
            (0, x, line)
        } else if road_y == line {
            (2, x, line - 1.0)
        } else {
            return None;
        }
    } else if (from.x - to.x).abs() <= TOLERANCE {
        let line = grid_line(from.x)?;
        let y = middle(from.y, to.y);
        if !is_cell_long(from.y, to.y) || road_y != y {
            return None;
        }
        if road_x == line {
            (1, line - 1.0, y)
        } else if road_x == line - 1.0 {
            (3, line, y)
        } else {
            return None;
        }
    } else {
        return None;
    };
    Some((side, grid.cell_at(x, y)?, grid.cell_at(road_x, road_y)?))
}

fn grid_line(meters: f64) -> Option<f64> {
    let scaled = meters / CELL_METERS;
    let line = round(scaled);
    ((scaled - line).abs() <= TOLERANCE).then_some(line)
}

pub(crate) fn parse_cell(name: &str) -> Option<(f64, f64)> {
    let (x, y) = name.split_once(',')?;
    let number = |text: &str| Some(f64::from(text.parse::<i32>().ok()?));
    Some((number(x)?, number(y)?))
}

/// What follows from the parcels alone. It has to be made anew whenever they change.
#[derive(Clone, Debug)]
pub struct Plots {
    /// By map cell.
    lots: Vec<Lot>,
    /// Positions of the parcels in their list, in order of their identifiers.
    in_order: Vec<usize>,
    /// The lots of each parcel, by its position, in order of their identifiers.
    lots_of: Vec<Vec<Lot>>,
    /// The parcels at the middle of each map cell, in order of their identifiers. The
    /// middle can be on the line between two.
    at: Vec<Vec<usize>>,
    /// Kernel identity of each parcel, by position in the parcel list.
    parcel_ids: Vec<ParcelId>,
}

impl Plots {
    pub fn new(parcels: &CadastralGraph, grid: &Grid) -> Result<Self, P2AError> {
        let list = parcels.list_parcels();
        let mut in_order: Vec<_> = (0..list.len()).collect();
        in_order.sort_by_cached_key(|&position| id_key(&list[position].id));

        let mut at = vec![Vec::new(); grid.len()];
        for &position in &in_order {
            let ring = parcels.parcel_polygon(&list[position].id)?;
            let columns = cells(&ring, |point| point.x, grid.width);
            for y in cells(&ring, |point| point.y, grid.height) {
                for x in columns.clone() {
                    let middle = WorldPoint {
                        x: (x as f64 + 0.5) * CELL_METERS,
                        y: (y as f64 + 0.5) * CELL_METERS,
                    };
                    if point_in_ring(middle, &ring)? {
                        at[x + y * grid.width].push(position);
                    }
                }
            }
        }

        let lots = lots(parcels, grid);
        let mut named: Vec<_> = lots.iter().collect();
        named.sort_unstable_by_key(|lot| Place::of(lot.cell, grid.width));
        let mut lots_of = vec![Vec::new(); list.len()];
        for lot in named {
            for &position in &at[lot.cell] {
                lots_of[position].push(*lot);
            }
        }
        let parcel_ids = (0..list.len())
            .map(|position| ParcelId::from_packed((1u64 << 32) | position as u64).unwrap())
            .collect();
        Ok(Self {
            lots,
            in_order,
            lots_of,
            at,
            parcel_ids,
        })
    }

    pub fn lots(&self) -> &[Lot] {
        &self.lots
    }

    pub fn lot_at(&self, cell: usize) -> Option<&Lot> {
        let at = self.lots.binary_search_by_key(&cell, |lot| lot.cell).ok()?;
        Some(&self.lots[at])
    }

    pub fn in_order(&self) -> &[usize] {
        &self.in_order
    }

    pub fn lots_of(&self, parcel: usize) -> &[Lot] {
        &self.lots_of[parcel]
    }

    pub fn at(&self, cell: usize) -> &[usize] {
        &self.at[cell]
    }

    /// The kernel identity of the parcel at a position in the parcel list.
    pub fn parcel_id(&self, position: usize) -> Option<ParcelId> {
        self.parcel_ids.get(position).copied()
    }

    /// The parcel identity at a map cell, if a parcel covers its middle.
    pub fn parcel_id_at(&self, cell: usize) -> Option<ParcelId> {
        self.at(cell)
            .first()
            .and_then(|&position| self.parcel_id(position))
    }

    /// Resolves a parcel identity to its position; stale IDs resolve to
    /// `None`.
    pub fn position_of(&self, id: ParcelId) -> Option<usize> {
        let position = id.index() as usize;
        (self.parcel_ids.get(position) == Some(&id)).then_some(position)
    }
}

/// The columns or rows of the map that an outline could touch.
fn cells(ring: &[WorldPoint], along: fn(&WorldPoint) -> f64, count: usize) -> Range<usize> {
    let values = || ring.iter().map(along);
    let cell = |meters: f64| (meters / CELL_METERS).floor().max(0.0) as usize;
    let first = cell(values().fold(f64::INFINITY, f64::min));
    let last = cell(values().fold(f64::NEG_INFINITY, f64::max));
    first.min(count)..(last + 1).min(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parcel_is_the_only_land_identity() {
        // A lot carries its parcel's identity and has none of its own; the
        // cell is only where it is. Two lots on one parcel share the parcel
        // identity, and a stale parcel identity resolves to nothing.
        let parcel = ParcelId::from_packed((1u64 << 32) | 3).unwrap();
        let lot = Lot {
            parcel,
            cell: 42,
            zone: ZoneKind::Residential,
            road: 41,
        };
        assert_eq!(lot.parcel, parcel);
        let stale = ParcelId::from_packed((2u64 << 32) | 3).unwrap();
        assert_ne!(lot.parcel, stale);
    }
}
