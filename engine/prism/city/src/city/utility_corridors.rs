//! Whole-parcel municipal utility rights. The survey is the sole persisted authority.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use prism_domain::cadastre::geometry::point_in_ring;
use prism_domain::cadastre::types::{
    Easement, EasementKind, MUNICIPAL_CORRIDOR_PREFIX, PolygonRing, WorldPoint,
};
use prism_world::drainage::Grid;

use super::City;
use crate::lots::{CELL_METERS, Plots};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NoParcel,
    Changed,
    Owned,
    Occupied,
    ExistingRights,
    NotZoned,
    Geometry,
    NoCorridor,
    SameParcel,
}

/// A player-visible, currently eligible alternative. The edit checks it again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelocationCandidate {
    pub cell: usize,
    pub parcel: String,
}

pub const CORRIDOR_RELOCATION_RADIUS: usize = 6;
const MOST_RELOCATION_CANDIDATES: usize = 8;

fn corridor_geometry(grid: Grid, cell: usize) -> [WorldPoint; 2] {
    let x = (cell % grid.width) as f64 * CELL_METERS;
    let y = ((cell / grid.width) as f64 + 0.5) * CELL_METERS;
    [0.25, 0.75].map(|offset| WorldPoint {
        x: x + offset * CELL_METERS,
        y,
    })
}

fn corridor_id(parcel: &str) -> String {
    format!("{MUNICIPAL_CORRIDOR_PREFIX}{parcel}")
}

impl City {
    /// The city's right at the cell, never an old third-party utility easement.
    pub fn utility_corridor_at(&self, cell: usize) -> Option<&Easement> {
        if !self.plots.utility_corridor(cell) {
            return None;
        }
        self.plots.at(cell).iter().find_map(|&position| {
            let parcel = &self.parcels.list_parcels()[position];
            self.parcels.get_easement(&corridor_id(&parcel.id))
        })
    }

    pub fn can_reserve_utility_corridor(&self, cell: usize, expected: &str) -> Result<(), Refusal> {
        let (position, ring) = self.corridor_site(cell, expected)?;
        if self
            .parcels
            .list_easements()
            .iter()
            .any(|it| it.parcel_ids.iter().any(|id| id == expected))
        {
            return Err(Refusal::ExistingRights);
        }
        let grid = self.world.terrain().grid;
        // Inspect only the parcel's local footprint, not the whole map every time the Inspector
        // refreshes. The survey can touch a partial neighboring cell; use its authoritative center.
        let span = |along: fn(&WorldPoint) -> f64, count: usize| {
            let minimum = ring.iter().map(along).fold(f64::INFINITY, f64::min);
            let maximum = ring.iter().map(along).fold(f64::NEG_INFINITY, f64::max);
            let limit = |meters: f64| ((meters / CELL_METERS).floor() as usize).min(count);
            limit(minimum)..limit(maximum + CELL_METERS)
        };
        let xs = span(|point| point.x, grid.width);
        let ys = span(|point| point.y, grid.height);
        if ys.into_iter().any(|y| {
            xs.clone().any(|x| {
                let other = y * grid.width + x;
                self.plots.at(other).contains(&position)
                    && (self.is_occupied(other)
                        || self.roads.cells()[other].is_some()
                        || self.zones.cells()[other].is_none())
            })
        }) {
            return Err(Refusal::Occupied);
        }
        Ok(())
    }

    fn corridor_site(&self, cell: usize, expected: &str) -> Result<(usize, PolygonRing), Refusal> {
        let grid = self.world.terrain().grid;
        if cell >= grid.len() {
            return Err(Refusal::NoParcel);
        }
        let position = *self.plots.at(cell).first().ok_or(Refusal::NoParcel)?;
        let parcel = &self.parcels.list_parcels()[position];
        if parcel.id != expected {
            return Err(Refusal::Changed);
        }
        if parcel.owner_id.is_some() || self.land().owner_of(expected).is_some() {
            return Err(Refusal::Owned);
        }
        if self.zones.cells()[cell].is_none() || self.district_of(parcel).is_none() {
            return Err(Refusal::NotZoned);
        }
        if !self.standing_on(expected).is_empty() || self.is_occupied(cell) {
            return Err(Refusal::Occupied);
        }
        if self.parcel_rules.contains_key(expected) {
            return Err(Refusal::ExistingRights);
        }
        let ring = self
            .parcels
            .parcel_polygon(expected)
            .map_err(|_| Refusal::Geometry)?;
        if ring.iter().any(|p| {
            p.x < 0.0
                || p.y < 0.0
                || p.x > grid.width as f64 * CELL_METERS
                || p.y > grid.height as f64 * CELL_METERS
        }) {
            return Err(Refusal::Geometry);
        }
        let [a, b] = corridor_geometry(grid, cell);
        // Use the same bounded line sampling as cadastral easement creation.
        if (0..=8).any(|step| {
            let x = a.x + (b.x - a.x) * (f64::from(step) / 8.0);
            !point_in_ring(WorldPoint { x, y: a.y }, &ring).unwrap_or(false)
        }) {
            return Err(Refusal::Geometry);
        }
        Ok((position, ring))
    }

    pub(super) fn do_reserve_utility_corridor(
        &mut self,
        cell: usize,
        parcel: &str,
    ) -> Result<(), Refusal> {
        self.can_reserve_utility_corridor(cell, parcel)?;
        let grid = self.world.terrain().grid;
        let mut next = (*self.parcels).clone();
        if !next
            .create_municipal_utility_corridor(parcel, &corridor_geometry(grid, cell))
            .committed
        {
            return Err(Refusal::Geometry);
        }
        let plots = Plots::new(&next, &grid).map_err(|_| Refusal::Geometry)?;
        (self.parcels, self.plots) = (Arc::new(next), Arc::new(plots));
        Ok(())
    }

    fn corridor_to_release(&self, cell: usize, expected: &str) -> Result<&Easement, Refusal> {
        let right = self.utility_corridor_at(cell).ok_or(Refusal::NoCorridor)?;
        if right.parcel_ids.as_slice() != [expected] {
            return Err(Refusal::Changed);
        }
        // Validate current title and vacancy again: only the city's exclusive right may be released.
        let grid = self.world.terrain().grid;
        let anchor = right.geometry.first().ok_or(Refusal::Geometry)?;
        let anchor_cell = grid
            .cell_at(
                (anchor.x / CELL_METERS).floor(),
                (anchor.y / CELL_METERS).floor(),
            )
            .ok_or(Refusal::Geometry)?;
        self.corridor_site(anchor_cell, expected)?;
        Ok(right)
    }

    pub(super) fn do_release_utility_corridor(
        &mut self,
        cell: usize,
        expected: &str,
    ) -> Result<(), Refusal> {
        let id = self.corridor_to_release(cell, expected)?.id.clone();
        let grid = self.world.terrain().grid;
        let mut next = (*self.parcels).clone();
        if !next.remove_easement(&id).committed {
            return Err(Refusal::NoCorridor);
        }
        let plots = Plots::new(&next, &grid).map_err(|_| Refusal::Geometry)?;
        (self.parcels, self.plots) = (Arc::new(next), Arc::new(plots));
        Ok(())
    }

    /// Nearby alternatives only, in Manhattan-distance and stable cell order. Do
    /// not search the whole city or keep a second list of possible rights.
    pub fn corridor_relocation_candidates(
        &self,
        source_cell: usize,
        source_parcel: &str,
    ) -> Vec<RelocationCandidate> {
        if self
            .corridor_to_release(source_cell, source_parcel)
            .is_err()
        {
            return Vec::new();
        }
        let grid = self.world.terrain().grid;
        let (sx, sy) = (source_cell % grid.width, source_cell / grid.width);
        let radius = CORRIDOR_RELOCATION_RADIUS;
        let mut places = Vec::new();
        for y in sy.saturating_sub(radius)..=(sy + radius).min(grid.height - 1) {
            for x in sx.saturating_sub(radius)..=(sx + radius).min(grid.width - 1) {
                let distance = sx.abs_diff(x) + sy.abs_diff(y);
                if distance != 0 && distance <= radius {
                    places.push((distance, y * grid.width + x));
                }
            }
        }
        places.sort_unstable();
        let mut shown = BTreeSet::new();
        let mut candidates = Vec::new();
        for (_, cell) in places {
            let Some(&position) = self.plots.at(cell).first() else {
                continue;
            };
            let parcel = &self.parcels.list_parcels()[position].id;
            if parcel == source_parcel || shown.contains(parcel) {
                continue;
            }
            if self.can_reserve_utility_corridor(cell, parcel).is_ok() {
                shown.insert(parcel.clone());
                candidates.push(RelocationCandidate {
                    cell,
                    parcel: parcel.clone(),
                });
                if candidates.len() == MOST_RELOCATION_CANDIDATES {
                    break;
                }
            }
        }
        candidates
    }

    /// Reserve the replacement first on an isolated graph, then remove the old
    /// right on that same candidate. No live graph or plot cache is changed until
    /// both rights and the final geometry have been validated.
    pub(super) fn do_relocate_utility_corridor(
        &mut self,
        source_cell: usize,
        source_parcel: &str,
        target_cell: usize,
        target_parcel: &str,
    ) -> Result<(), Refusal> {
        let id = self
            .corridor_to_release(source_cell, source_parcel)?
            .id
            .clone();
        if source_parcel == target_parcel {
            return Err(Refusal::SameParcel);
        }
        self.can_reserve_utility_corridor(target_cell, target_parcel)?;
        let grid = self.world.terrain().grid;
        let mut next = (*self.parcels).clone();
        if !next
            .create_municipal_utility_corridor(target_parcel, &corridor_geometry(grid, target_cell))
            .committed
        {
            return Err(Refusal::Geometry);
        }
        if !next.remove_easement(&id).committed {
            return Err(Refusal::NoCorridor);
        }
        let plots = Plots::new(&next, &grid).map_err(|_| Refusal::Geometry)?;
        (self.parcels, self.plots) = (Arc::new(next), Arc::new(plots));
        Ok(())
    }

    /// Old utility easements retain their original rights. Only the explicitly named
    /// municipal corridor must be a vacant, exclusive, valid whole-parcel reserve.
    pub(super) fn valid_municipal_corridors(&self) -> bool {
        let rights = self.parcels.list_easements();
        let reserved: Vec<_> = rights
            .iter()
            .filter(|it| it.id.starts_with(MUNICIPAL_CORRIDOR_PREFIX))
            .collect();
        if reserved.is_empty() {
            return true;
        }
        let mut counts = BTreeMap::<&str, usize>::new();
        for id in rights.iter().flat_map(|it| &it.parcel_ids) {
            *counts.entry(id.as_str()).or_default() += 1;
        }
        let grid = self.world.terrain().grid;
        if reserved.iter().any(|right| {
            let ([parcel], [a, b]) = (right.parcel_ids.as_slice(), right.geometry.as_slice())
            else {
                return true;
            };
            let Some(cell) = grid.cell_at((a.x / CELL_METERS).floor(), (a.y / CELL_METERS).floor())
            else {
                return true;
            };
            right.kind != EasementKind::Utility
                || right.id != corridor_id(parcel)
                || counts.get(parcel.as_str()) != Some(&1)
                || corridor_geometry(grid, cell) != [*a, *b]
                || self.corridor_site(cell, parcel).is_err()
        }) {
            return false;
        }
        !(0..grid.len()).any(|cell| {
            self.plots.utility_corridor(cell)
                && (self.is_occupied(cell)
                    || self.roads.cells()[cell].is_some()
                    || self.zones.cells()[cell].is_none())
        })
    }
}
