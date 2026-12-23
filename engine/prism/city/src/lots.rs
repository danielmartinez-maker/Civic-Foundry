//! Map cells that can be built on: zoned, and beside a road. From
//! `LotSystem.ts`.
//!
//! The market builds on lots, one map cell each. A parcel can hold several.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use prism_domain::cadastre::geometry::point_in_ring;
use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::cadastre::id_order::compare_ids;
use prism_domain::cadastre::types::{Parcel, PolygonRing, WorldPoint};
use prism_domain::error::P2AError;
use prism_domain::js_math::round;
use prism_world::drainage::Grid;

use crate::zones::ZoneKind;

pub const CELL_METERS: f64 = 20.0;
const TOLERANCE: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lot {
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
pub fn lots(parcels: &CadastralGraph, grid: &Grid) -> Vec<Lot> {
    let mut lots: BTreeMap<usize, (u8, &str, Lot)> = BTreeMap::new();
    for parcel in parcels.list_parcels() {
        let Some(zone) = ZoneKind::from_name(&parcel.zoning_district_id) else {
            continue;
        };
        for edge in &parcel.frontage_edge_ids {
            let Some((side, cell, road)) = facing(parcels, edge, grid) else {
                continue;
            };
            let lot = Lot { cell, zone, road };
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

/// Finds the parcels at the middle of a map cell.
pub(crate) struct ParcelMap<'a> {
    /// In the order they were given.
    parcels: Vec<(&'a Parcel, PolygonRing)>,
    /// Parcels that might reach a cell.
    near: HashMap<(i64, i64), Vec<usize>>,
}

impl<'a> ParcelMap<'a> {
    pub fn new(parcels: Vec<&'a Parcel>, graph: &CadastralGraph) -> Result<Self, P2AError> {
        let mut near: HashMap<_, Vec<_>> = HashMap::new();
        let mut outlines = Vec::with_capacity(parcels.len());
        for (index, parcel) in parcels.into_iter().enumerate() {
            let ring = graph.parcel_polygon(&parcel.id)?;
            let (columns, rows) = (cells(&ring, |p| p.x), cells(&ring, |p| p.y));
            for y in rows {
                for x in columns.clone() {
                    near.entry((x, y)).or_default().push(index);
                }
            }
            outlines.push((parcel, ring));
        }
        Ok(Self {
            parcels: outlines,
            near,
        })
    }

    /// The parcels at the middle of a cell, in order. The middle can be on the
    /// line between two.
    pub fn at(&self, cell: usize, map_width: usize) -> Result<Vec<&'a Parcel>, P2AError> {
        let (x, y) = (cell % map_width, cell / map_width);
        let middle = WorldPoint {
            x: (x as f64 + 0.5) * CELL_METERS,
            y: (y as f64 + 0.5) * CELL_METERS,
        };
        let mut found = Vec::new();
        for &index in self.near.get(&(x as i64, y as i64)).into_iter().flatten() {
            let (parcel, ring) = &self.parcels[index];
            if point_in_ring(middle, ring)? {
                found.push(*parcel);
            }
        }
        Ok(found)
    }
}

fn cells(ring: &[WorldPoint], along: fn(&WorldPoint) -> f64) -> std::ops::RangeInclusive<i64> {
    let values = || ring.iter().map(along);
    let cell = |meters: f64| (meters / CELL_METERS).floor() as i64;
    let first = cell(values().fold(f64::INFINITY, f64::min));
    first..=cell(values().fold(f64::NEG_INFINITY, f64::max))
}
