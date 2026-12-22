//! Makes blocks and parcels from zoned cells and roads, as
//! `ParcelGenerationSystem.ts` does.
//!
//! Zoned cells that touch form a block. Within it, cells of one zone that face
//! a road on the same side form a parcel. Neither may enclose a hole, so a
//! shape with one is cut in two until none is left.

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::Deserialize;

use crate::error::P2AError;

use super::geometry::{polygon_area, polygon_centroid, polygon_union};
use super::id_order::id_key;
use super::types::{
    CadastralSnapshot, Parcel, ParcelEdge, ParcelEdgeKind, ParcelNode, PolygonRing, UrbanBlock,
    WorldPoint,
};

const CELL_METERS: f64 = 20.0;
/// North, east, south and west.
const SIDES: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// A column and a row of the map.
pub type Coord = (i32, i32);

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ZonedCell {
    pub x: i32,
    pub y: i32,
    pub zone: String,
}

#[derive(Clone, Copy, Debug)]
struct Cell<'a> {
    at: Coord,
    zone: &'a str,
    /// One bit for each side with a road.
    frontage: u8,
}

/// Cells whose outline is one simple ring.
struct Region<'a> {
    cells: Vec<Cell<'a>>,
    ring: PolygonRing,
}

struct ParcelDraft<'a> {
    id: String,
    block_id: String,
    zone: &'a str,
    ring: PolygonRing,
}

struct BlockDraft {
    id: String,
    boundary: PolygonRing,
    parcel_ids: Vec<String>,
}

/// Zones on roads or on land that cannot be built on are ignored.
pub fn generate_parcels(
    zones: &[ZonedCell],
    roads: &HashSet<Coord>,
    is_buildable: impl Fn(Coord) -> bool,
) -> Result<CadastralSnapshot, P2AError> {
    let mut cells: Vec<Cell> = zones
        .iter()
        .map(|cell| Cell {
            at: (cell.x, cell.y),
            zone: &cell.zone,
            frontage: frontage((cell.x, cell.y), roads),
        })
        .filter(|cell| is_buildable(cell.at) && !roads.contains(&cell.at))
        .collect();
    cells.sort_by_key(reading_order);

    let mut parcels = Vec::new();
    let mut blocks = Vec::new();
    for block in simple_regions(connected(&cells, |_, _| true))? {
        let block_id = region_id("block", &block);
        let mut parcel_ids = Vec::new();
        for parcel in simple_regions(connected(&block.cells, share_parcel))? {
            let id = region_id("parcel", &parcel);
            parcel_ids.push(id.clone());
            parcels.push(ParcelDraft {
                id,
                block_id: block_id.clone(),
                zone: parcel.cells[0].zone,
                ring: split_at_cells(&parcel.ring),
            });
        }
        parcel_ids.sort_unstable();
        blocks.push(BlockDraft {
            id: block_id,
            boundary: block.ring,
            parcel_ids,
        });
    }
    // The first parcel to use an edge is on its left.
    parcels.sort_by_cached_key(|parcel| id_key(&parcel.id));
    build_snapshot(parcels, blocks, roads)
}

fn reading_order(cell: &Cell) -> (i32, i32) {
    (cell.at.1, cell.at.0)
}

fn beside((x, y): Coord) -> impl Iterator<Item = Coord> {
    SIDES.into_iter().map(move |(dx, dy)| (x + dx, y + dy))
}

fn frontage(at: Coord, roads: &HashSet<Coord>) -> u8 {
    beside(at)
        .enumerate()
        .filter(|(_, neighbor)| roads.contains(neighbor))
        .fold(0, |mask, (side, _)| mask | 1 << side)
}

fn share_parcel(left: Cell, right: Cell) -> bool {
    left.zone == right.zone
        && (left.frontage & right.frontage != 0 || (left.frontage == 0 && right.frontage == 0))
}

fn region_id(kind: &str, region: &Region) -> String {
    let (x, y) = region.cells[0].at;
    format!("{kind}:{x},{y}")
}

/// Groups of neighbors that `join`. Cells come in reading order, and so do the
/// groups and the cells in each.
fn connected<'a>(
    cells: &[Cell<'a>],
    join: impl Fn(Cell<'a>, Cell<'a>) -> bool,
) -> Vec<Vec<Cell<'a>>> {
    let mut unseen: HashMap<Coord, Cell> = cells.iter().map(|cell| (cell.at, *cell)).collect();
    let mut groups = Vec::new();
    for start in cells {
        if unseen.remove(&start.at).is_none() {
            continue;
        }
        let mut group = vec![*start];
        let mut next = 0;
        while let Some(&cell) = group.get(next) {
            next += 1;
            for at in beside(cell.at) {
                if unseen.get(&at).is_some_and(|&other| join(cell, other)) {
                    group.extend(unseen.remove(&at));
                }
            }
        }
        group.sort_by_key(reading_order);
        groups.push(group);
    }
    groups
}

fn simple_regions(groups: Vec<Vec<Cell>>) -> Result<Vec<Region>, P2AError> {
    let mut regions = Vec::new();
    for group in groups {
        let mut pieces = Vec::new();
        cut_into_simple_regions(group, &mut pieces)?;
        pieces.sort_by_key(|piece: &Region| reading_order(&piece.cells[0]));
        regions.append(&mut pieces);
    }
    Ok(regions)
}

/// Halves a group across its longer side until each piece has a simple outline.
fn cut_into_simple_regions<'a>(
    cells: Vec<Cell<'a>>,
    pieces: &mut Vec<Region<'a>>,
) -> Result<(), P2AError> {
    let squares: Vec<_> = cells.iter().map(|cell| cell_square(cell.at)).collect();
    let mut rings = polygon_union(&squares)?;
    if rings.len() == 1
        && let Some(ring) = rings.pop()
        && polygon_area(&ring)? == cells.len() as f64 * CELL_METERS * CELL_METERS
        && !repeats_a_corner(&ring)
    {
        pieces.push(Region { cells, ring });
        return Ok(());
    }
    if cells.len() < 2 {
        return Err(generation_error("cell-without-simple-ring", None));
    }

    let middle = |along: fn(&Cell) -> i32| {
        let low = cells.iter().map(along).min().unwrap_or(0);
        let high = cells.iter().map(along).max().unwrap_or(0);
        (high - low, (low + high).div_euclid(2))
    };
    let (width, middle_x) = middle(|cell| cell.at.0);
    let (height, middle_y) = middle(|cell| cell.at.1);
    let (before, after): (Vec<_>, Vec<_>) = cells.iter().partition(|cell| {
        if width >= height {
            cell.at.0 <= middle_x
        } else {
            cell.at.1 <= middle_y
        }
    });
    for half in [before, after] {
        for group in connected(&half, |_, _| true) {
            cut_into_simple_regions(group, pieces)?;
        }
    }
    Ok(())
}

fn repeats_a_corner(ring: &[WorldPoint]) -> bool {
    let mut seen = HashSet::new();
    !ring.iter().all(|&point| seen.insert(node_id(point)))
}

fn cell_square((x, y): Coord) -> PolygonRing {
    [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)]
        .map(|(x, y)| WorldPoint {
            x: f64::from(x) * CELL_METERS,
            y: f64::from(y) * CELL_METERS,
        })
        .to_vec()
}

/// Adds a corner wherever a side passes from one cell to the next.
fn split_at_cells(ring: &[WorldPoint]) -> PolygonRing {
    let mut result = PolygonRing::new();
    for (index, &start) in ring.iter().enumerate() {
        let end = ring[(index + 1) % ring.len()];
        let (dx, dy) = (end.x - start.x, end.y - start.y);
        let steps = ((dx.abs() + dy.abs()) / CELL_METERS) as i32;
        result.extend((0..steps).map(|step| WorldPoint {
            x: start.x + dx / f64::from(steps) * f64::from(step),
            y: start.y + dy / f64::from(steps) * f64::from(step),
        }));
    }
    result
}

fn node_id(point: WorldPoint) -> String {
    format!("node:{},{}", point.x * 100.0, point.y * 100.0)
}

/// The road along one side of a parcel cell. That cell is never a road itself,
/// so at most one side of the line has one.
fn road_beside(start: WorldPoint, end: WorldPoint, roads: &HashSet<Coord>) -> Option<String> {
    let cell = |meters: f64| (meters / CELL_METERS).floor() as i32;
    let x = cell((start.x + end.x) / 2.0);
    let y = cell((start.y + end.y) / 2.0);
    let other = if start.y == end.y {
        (x, y - 1)
    } else {
        (x - 1, y)
    };
    [other, (x, y)]
        .into_iter()
        .find(|at| roads.contains(at))
        .map(|(x, y)| format!("{x},{y}"))
}

fn build_snapshot(
    drafts: Vec<ParcelDraft>,
    block_drafts: Vec<BlockDraft>,
    roads: &HashSet<Coord>,
) -> Result<CadastralSnapshot, P2AError> {
    let mut nodes: HashMap<String, ParcelNode> = HashMap::new();
    let mut edges: HashMap<String, ParcelEdge> = HashMap::new();
    let mut parcels = Vec::with_capacity(drafts.len());
    for draft in drafts {
        let mut boundary_edge_ids = Vec::with_capacity(draft.ring.len());
        let mut frontage_edge_ids = Vec::new();
        for (index, &start) in draft.ring.iter().enumerate() {
            let end = draft.ring[(index + 1) % draft.ring.len()];
            let [from, to] = [start, end].map(|point| {
                let id = node_id(point);
                nodes.entry(id.clone()).or_insert_with(|| ParcelNode {
                    id: id.clone(),
                    point,
                });
                id
            });
            let id = if from < to {
                format!("edge:{from}|{to}")
            } else {
                format!("edge:{to}|{from}")
            };
            if let Some(edge) = edges.get_mut(&id) {
                if edge.right_parcel_id.is_some() || edge.left_parcel_id.as_ref() == Some(&draft.id)
                {
                    return Err(generation_error("edge-used-too-often", Some(id)));
                }
                edge.right_parcel_id = Some(draft.id.clone());
                edge.kind = ParcelEdgeKind::PropertyBoundary;
                edge.road_ref = None;
            } else {
                let road_ref = road_beside(start, end, roads);
                let kind = if road_ref.is_some() {
                    frontage_edge_ids.push(id.clone());
                    ParcelEdgeKind::StreetFrontage
                } else {
                    ParcelEdgeKind::PropertyBoundary
                };
                let edge = ParcelEdge {
                    id: id.clone(),
                    from_node_id: from,
                    to_node_id: to,
                    left_parcel_id: Some(draft.id.clone()),
                    right_parcel_id: None,
                    kind,
                    road_ref,
                };
                edges.insert(id.clone(), edge);
            }
            boundary_edge_ids.push(id);
        }
        parcels.push(Parcel {
            area_m2: polygon_area(&draft.ring)?,
            centroid: polygon_centroid(&draft.ring)?,
            id: draft.id,
            block_id: draft.block_id,
            boundary_edge_ids,
            access_edge_ids: frontage_edge_ids.clone(),
            frontage_edge_ids,
            zoning_district_id: draft.zone.to_owned(),
            owner_id: None,
            historical_parent_ids: Vec::new(),
        });
    }

    let mut frontages: HashMap<&str, BTreeSet<&String>> = HashMap::new();
    for parcel in &parcels {
        frontages
            .entry(&parcel.block_id)
            .or_default()
            .extend(&parcel.frontage_edge_ids);
    }
    let mut blocks: Vec<UrbanBlock> = block_drafts
        .into_iter()
        .map(|block| UrbanBlock {
            road_edge_ids: frontages
                .remove(block.id.as_str())
                .into_iter()
                .flatten()
                .cloned()
                .collect(),
            id: block.id,
            boundary: block.boundary,
            parcel_ids: block.parcel_ids,
        })
        .collect();
    blocks.sort_by_cached_key(|block| id_key(&block.id));
    let mut nodes: Vec<_> = nodes.into_values().collect();
    nodes.sort_by_cached_key(|node| id_key(&node.id));
    let mut edges: Vec<_> = edges.into_values().collect();
    edges.sort_by_cached_key(|edge| id_key(&edge.id));
    Ok(CadastralSnapshot {
        nodes,
        edges,
        blocks,
        parcels,
        easements: Vec::new(),
        lineage: Vec::new(),
    })
}

fn generation_error(code: &'static str, entity_id: Option<String>) -> P2AError {
    P2AError::Geometry { code, entity_id }
}
