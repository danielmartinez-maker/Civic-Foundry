//! Raising, lowering and leveling the ground, from `quoteTerrainSculpt` and
//! `sculptTerrain` in `WorldFoundation.ts`.
//!
//! These are the rules of the ground alone. Whether a road or building is in the
//! way, and whether the city can pay, is for the caller to check.

use std::collections::BTreeMap;

use crate::host;
use crate::hydrology::Hydrology;
use crate::js_math::{MAX_SAFE_INTEGER, is_safe_integer, max, round};
use crate::terrain::{SurfaceWater, Terrain, preparation_multiplier};
use crate::world::{World, WorldError};

const MAX_RADIUS: f64 = 3.0;
const MIN_STEP_METERS: f64 = 0.001;
const MAX_STEP_METERS: f64 = 10.0;
const LOWEST_METERS: f64 = -1000.0;
const HIGHEST_METERS: f64 = 8000.0;
const MILLIMETERS: f64 = 1000.0;
const TOLERANCE: f64 = 1e-9;
const BASE_COST_CENTS: f64 = 10_000.0;
const FILL_CENTS_PER_M3: f64 = 400.0;
const CUT_CENTS_PER_M3: f64 = 200.0;

/// Most cells one job can change: a 7 by 7 square.
pub const MAX_EDITS: usize = 49;
/// Those cells and the four sides of the square.
pub const MAX_IMPACTS: usize = MAX_EDITS + 4 * 7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Operation {
    Raise(f64),
    Lower(f64),
    Level,
}

/// Coordinates come from outside, so they may not be on the map or even whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Earthworks {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub operation: Operation,
}

/// Codes are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Refusal {
    Request = 1,
    RevisionsUsedUp = 2,
    Step = 3,
    HeightLimits = 4,
    Water = 5,
    Excavation = 6,
    Volume = 7,
    Total = 8,
    NothingToDo = 9,
    /// The new ground has no valid drainage. Not known to be possible.
    Drainage = 10,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edit {
    pub cell: usize,
    pub elevation: f64,
}

/// A cell whose steepness changes, because it or a neighbor is edited.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    pub cell: usize,
    pub slope: f64,
    pub aspect: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Quote {
    pub revision: u64,
    pub cost: f64,
    pub cut_m3: f64,
    pub fill_m3: f64,
    pub edits: Vec<Edit>,
    pub impacts: Vec<Impact>,
}

/// Running totals, kept in whole liters and cents.
struct Totals {
    cut_liters: f64,
    fill_liters: f64,
    cost_cents: f64,
}

impl World {
    pub fn quote_earthworks(&self, work: Earthworks) -> Result<Quote, Refusal> {
        let terrain = self.terrain();
        let grid = terrain.grid;
        let on_map =
            |value: f64, size: usize| value.fract() == 0.0 && value >= 0.0 && value < size as f64;
        if !on_map(work.x, grid.width)
            || !on_map(work.y, grid.height)
            || work.radius.fract() != 0.0
            || !(0.0..=MAX_RADIUS).contains(&work.radius)
        {
            return Err(Refusal::Request);
        }
        if self.terrain_revision() as f64 >= MAX_SAFE_INTEGER {
            return Err(Refusal::RevisionsUsedUp);
        }
        if let Operation::Raise(step) | Operation::Lower(step) = work.operation {
            let millimeters = step * MILLIMETERS;
            if !(MIN_STEP_METERS..=MAX_STEP_METERS).contains(&step)
                || (millimeters - round(millimeters)).abs() > 1e-7
            {
                return Err(Refusal::Step);
            }
        }

        let (x, y, radius) = (work.x as usize, work.y as usize, work.radius as usize);
        let center = terrain.elevation[y * grid.width + x];
        let mut edits = Vec::new();
        let mut totals = Totals {
            cut_liters: 0.0,
            fill_liters: 0.0,
            cost_cents: BASE_COST_CENTS,
        };
        for row in y.saturating_sub(radius)..=(y + radius).min(grid.height - 1) {
            for column in x.saturating_sub(radius)..=(x + radius).min(grid.width - 1) {
                let cell = row * grid.width + column;
                let elevation = target_elevation(terrain.elevation[cell], center, work.operation);
                let change = elevation - terrain.elevation[cell];
                if change.abs() < TOLERANCE {
                    continue;
                }
                self.check_cell(cell, elevation, change)?;
                totals.add(self, cell, change)?;
                edits.push(Edit { cell, elevation });
            }
        }
        if edits.is_empty() {
            return Err(Refusal::NothingToDo);
        }
        Ok(Quote {
            revision: self.terrain_revision(),
            cost: totals.cost_cents / 100.0,
            cut_m3: totals.cut_liters / 1000.0,
            fill_m3: totals.fill_liters / 1000.0,
            impacts: impacts(terrain, &edits),
            edits,
        })
    }

    fn check_cell(&self, cell: usize, elevation: f64, change: f64) -> Result<(), Refusal> {
        let terrain = self.terrain();
        if !(LOWEST_METERS..=HIGHEST_METERS).contains(&elevation)
            || change.abs() > MAX_STEP_METERS + TOLERANCE
        {
            return Err(Refusal::HeightLimits);
        }
        if terrain.surface_water[cell] != SurfaceWater::None as u8 {
            return Err(Refusal::Water);
        }
        let depths = [
            terrain.soil_depth[cell],
            terrain.bedrock_depth[cell],
            terrain.groundwater_depth[cell],
        ];
        if depths.iter().any(|depth| depth + change < -TOLERANCE) {
            return Err(Refusal::Excavation);
        }
        Ok(())
    }

    /// Reshapes the ground and works its drainage out again. Changes nothing if
    /// refused.
    pub fn sculpt(&mut self, work: Earthworks) -> Result<Quote, Refusal> {
        let quote = self.quote_earthworks(work)?;
        let mut terrain = self.terrain().clone();
        for edit in &quote.edits {
            let cell = edit.cell;
            let change = edit.elevation - terrain.elevation[cell];
            terrain.elevation[cell] = edit.elevation;
            for depths in [
                &mut terrain.soil_depth,
                &mut terrain.bedrock_depth,
                &mut terrain.groundwater_depth,
            ] {
                depths[cell] = max(0.0, depths[cell] + change);
            }
        }
        for impact in &quote.impacts {
            let cell = impact.cell;
            terrain.slope[cell] = impact.slope;
            terrain.aspect[cell] = impact.aspect;
            terrain.preparation[cell] = preparation_multiplier(&terrain, cell, 0.0);
        }
        terrain.apply_permissions(self.permissions());
        let rebuilt = terrain
            .validate()
            .map_err(WorldError::from)
            .and_then(|()| Ok(Hydrology::build(&terrain)?));
        let hydrology = rebuilt.map_err(|_| Refusal::Drainage)?;
        self.replace_ground(terrain, hydrology);
        Ok(quote)
    }
}

impl Totals {
    fn add(&mut self, world: &World, cell: usize, change: f64) -> Result<(), Refusal> {
        let cell_area = host::pow(world.terrain().meters_per_cell, 2.0);
        let liters = round(change.abs() * cell_area * 1000.0);
        if !is_safe_integer(liters) {
            return Err(Refusal::Volume);
        }
        let cents_per_m3 = if change > 0.0 {
            self.fill_liters += liters;
            FILL_CENTS_PER_M3
        } else {
            self.cut_liters += liters;
            CUT_CENTS_PER_M3
        };
        self.cost_cents +=
            round(liters / 1000.0 * cents_per_m3 * world.preparation_multiplier_at(cell));
        let totals = [self.cut_liters, self.fill_liters, self.cost_cents];
        if totals.into_iter().all(is_safe_integer) {
            Ok(())
        } else {
            Err(Refusal::Total)
        }
    }
}

fn target_elevation(before: f64, center: f64, operation: Operation) -> f64 {
    let (change, inward) = match operation {
        Operation::Raise(step) => (step, -1.0),
        Operation::Lower(step) => (-step, 1.0),
        Operation::Level => return center,
    };
    let target = round((before + change) * MILLIMETERS) / MILLIMETERS;
    // Generated heights are finer than a millimeter, so rounding a full step
    // can pass the limit. Take one millimeter back.
    if (target - before).abs() > MAX_STEP_METERS + TOLERANCE {
        (round(target * MILLIMETERS) + inward) / MILLIMETERS
    } else {
        target
    }
}

fn impacts(terrain: &Terrain, edits: &[Edit]) -> Vec<Impact> {
    let grid = terrain.grid;
    let edited: BTreeMap<usize, f64> = edits
        .iter()
        .map(|edit| (edit.cell, edit.elevation))
        .collect();
    let elevation_at = |cell: usize| {
        edited
            .get(&cell)
            .copied()
            .unwrap_or(terrain.elevation[cell])
    };
    let mut cells: Vec<usize> = edited
        .keys()
        .flat_map(|&cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            [
                Some(cell),
                (y > 0).then(|| cell - grid.width),
                (x + 1 < grid.width).then(|| cell + 1),
                (y + 1 < grid.height).then(|| cell + grid.width),
                (x > 0).then(|| cell - 1),
            ]
        })
        .flatten()
        .collect();
    cells.sort_unstable();
    cells.dedup();
    cells
        .into_iter()
        .map(|cell| {
            let (slope, aspect) =
                terrain.slope_and_aspect_with(cell % grid.width, cell / grid.width, elevation_at);
            Impact {
                cell,
                slope,
                aspect,
            }
        })
        .collect()
}
