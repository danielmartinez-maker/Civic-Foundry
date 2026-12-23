//! Read-only advice about a cell: what can be dug, where its rain goes, whether
//! it suits building, and what paving it does to a storm. From
//! `WorldFoundation.ts`, `SoilModel.ts` and `HydrologyModel.ts`.

use crate::drainage::NO_RECEIVER;
use crate::flood::{FloodError, FloodResult, Storm};
use crate::js_math::{is_safe_integer, min};
use crate::terrain::{MAX_BUILDABLE_SLOPE, SurfaceWater};
use crate::world::World;
use prism_domain::math;

/// Largest map on which a storm preview is quick enough.
const MAX_PREVIEW_CELLS: usize = 20_000;

/// Amounts that exist, not what may be extracted.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundSurvey {
    pub volume_m3: f64,
    pub dry_cut_depth: f64,
    pub dry_cut_volume_m3: f64,
    pub limits: Vec<DigLimit>,
}

/// Codes are shared with `scripts/prism/`, as are those of the other enums here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum DigLimit {
    Water,
    Groundwater,
    Bedrock,
    Contamination,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WatershedSurvey {
    pub watershed: usize,
    /// Where water goes next, or `None` at the outlet.
    pub next: Option<usize>,
    pub outlet: usize,
    pub outlet_kind: OutletKind,
    pub contributing_area_m2: f64,
    pub basin_area_m2: f64,
    pub downstream_meters: f64,
    pub channel_meters: f64,
    pub channels: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum OutletKind {
    MapEdge,
    Internal,
    Lake,
    River,
    Coast,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suitability {
    pub preparation_multiplier: f64,
    /// Any of these means that nothing can be built without changing the land.
    pub rejections: Vec<Rejection>,
    /// These only add cost.
    pub constraints: Vec<Constraint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Rejection {
    SurfaceWater,
    SteepSlope,
    Unbuildable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Constraint {
    SteepGrading,
    WeakBearing,
    ShallowGroundwater,
    Contamination,
    FloodExposure,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PavingPreview {
    pub rainfall_m3: f64,
    pub current: PavingReading,
    pub proposed: PavingReading,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PavingReading {
    pub impervious_percent: f64,
    pub depth_meters: f64,
    pub infiltration_m3: f64,
    pub runoff_m3: f64,
    pub overbank_m3: f64,
    pub retained_m3: f64,
    pub exported_m3: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum PreviewError {
    MapTooLarge = 1,
    OpenWater = 2,
    Input = 3,
    /// The land or its drainage cannot carry a storm.
    Flood = 4,
}

impl From<FloodError> for PreviewError {
    fn from(_: FloodError) -> Self {
        Self::Flood
    }
}

impl World {
    /// `None` when a volume is too large to be a number.
    pub fn ground_survey(&self, cell: usize) -> Option<GroundSurvey> {
        let terrain = self.terrain();
        let area = self.cell_area();
        let is_wet = terrain.surface_water[cell] != SurfaceWater::None as u8;
        let soil = terrain.soil_depth[cell];
        let bedrock = terrain.bedrock_depth[cell];
        let groundwater = terrain.groundwater_depth[cell];
        let depth = min(soil, bedrock);
        let dry_cut_depth = if is_wet { 0.0 } else { min(depth, groundwater) };
        let survey = GroundSurvey {
            volume_m3: depth * area,
            dry_cut_depth,
            dry_cut_volume_m3: dry_cut_depth * area,
            limits: when(&[
                (is_wet, DigLimit::Water),
                (groundwater < depth, DigLimit::Groundwater),
                (bedrock < soil, DigLimit::Bedrock),
                (terrain.contamination[cell] > 0.0, DigLimit::Contamination),
            ]),
        };
        (survey.volume_m3.is_finite() && survey.dry_cut_volume_m3.is_finite()).then_some(survey)
    }

    /// `None` when a save holds drainage that contradicts itself.
    pub fn watershed_survey(&self, cell: usize) -> Option<WatershedSurvey> {
        let hydrology = self.hydrology();
        let watershed = hydrology.watershed[cell];
        let basin = watershed as usize;
        let outlet = hydrology.watersheds.outlet[basin] as usize;
        let in_basin = |other: usize| hydrology.watershed[other] == watershed;
        let basin_cells = hydrology
            .watershed
            .iter()
            .filter(|&&other| other == watershed)
            .count() as f64;
        let contribution = hydrology.accumulation[cell];
        if f64::from(hydrology.watersheds.members[basin]) != basin_cells
            || !is_safe_integer(contribution)
            || !(1.0..=basin_cells).contains(&contribution)
            || hydrology.accumulation.get(outlet) != Some(&basin_cells)
        {
            return None;
        }

        let mut downstream_meters = 0.0;
        let mut current = cell;
        // Loading refuses drainage that runs in a circle, so this ends.
        while hydrology.receiver[current] != NO_RECEIVER {
            let next = hydrology.receiver[current] as usize;
            if !in_basin(current) {
                return None;
            }
            downstream_meters += self.step_meters(current, next)?;
            current = next;
        }
        if current != outlet {
            return None;
        }

        let (mut channels, mut channel_meters) = (0, 0.0);
        for (from, capacity) in hydrology.channel_capacity.iter().enumerate() {
            if capacity.is_nan() || !in_basin(from) {
                continue;
            }
            let to = usize::try_from(hydrology.receiver[from]).ok()?;
            if !in_basin(to) {
                return None;
            }
            channels += 1;
            channel_meters += self.step_meters(from, to)?;
        }

        let area = self.cell_area();
        let survey = WatershedSurvey {
            watershed: basin,
            next: usize::try_from(hydrology.receiver[cell]).ok(),
            outlet,
            outlet_kind: self.outlet_kind(outlet),
            contributing_area_m2: contribution * area,
            basin_area_m2: basin_cells * area,
            downstream_meters,
            channel_meters,
            channels,
        };
        [
            survey.contributing_area_m2,
            survey.basin_area_m2,
            downstream_meters,
            channel_meters,
        ]
        .into_iter()
        .all(f64::is_finite)
        .then_some(survey)
    }

    /// Distance between neighbors, or `None` if they are not.
    fn step_meters(&self, from: usize, to: usize) -> Option<f64> {
        let terrain = self.terrain();
        let width = terrain.grid.width;
        let across = (to % width) as f64 - (from % width) as f64;
        let down = (to / width) as f64 - (from / width) as f64;
        (from != to && across.abs() <= 1.0 && down.abs() <= 1.0)
            .then(|| math::hypot(across, down) * terrain.meters_per_cell)
    }

    fn outlet_kind(&self, outlet: usize) -> OutletKind {
        const LAKE: u8 = SurfaceWater::Lake as u8;
        const RIVER: u8 = SurfaceWater::River as u8;
        const COAST: u8 = SurfaceWater::Coast as u8;
        let terrain = self.terrain();
        match terrain.surface_water[outlet] {
            LAKE => OutletKind::Lake,
            RIVER => OutletKind::River,
            COAST => OutletKind::Coast,
            _ if terrain.grid.is_boundary(outlet) => OutletKind::MapEdge,
            _ => OutletKind::Internal,
        }
    }

    pub fn suitability(&self, cell: usize) -> Suitability {
        let terrain = self.terrain();
        let slope = terrain.slope[cell];
        let mut rejections = when(&[
            (
                terrain.surface_water[cell] != SurfaceWater::None as u8,
                Rejection::SurfaceWater,
            ),
            (slope > MAX_BUILDABLE_SLOPE, Rejection::SteepSlope),
        ]);
        if terrain.buildable[cell] == 0 && rejections.is_empty() {
            rejections.push(Rejection::Unbuildable);
        }
        Suitability {
            preparation_multiplier: self.preparation_multiplier_at(cell),
            rejections,
            constraints: when(&[
                (slope >= 0.3, Constraint::SteepGrading),
                (
                    terrain.bearing_capacity[cell] < 100.0,
                    Constraint::WeakBearing,
                ),
                (
                    terrain.groundwater_depth[cell] < 1.5,
                    Constraint::ShallowGroundwater,
                ),
                (
                    terrain.contamination[cell] >= 0.5,
                    Constraint::Contamination,
                ),
                (
                    self.hydrology().susceptibility[cell] >= 0.65,
                    Constraint::FloodExposure,
                ),
            ]),
        }
    }

    /// Runs a storm on the land as it is, then with one cell paved differently.
    /// `is_sealed` says which cells are paved now.
    pub fn preview_paving(
        &self,
        cell: usize,
        rainfall_mm: f64,
        duration_hours: f64,
        proposed_percent: f64,
        is_sealed: impl Fn(usize) -> bool,
    ) -> Result<PavingPreview, PreviewError> {
        let terrain = self.terrain();
        let whole =
            |value: f64, low: f64, high: f64| value.fract() == 0.0 && (low..=high).contains(&value);
        if terrain.grid.len() > MAX_PREVIEW_CELLS {
            return Err(PreviewError::MapTooLarge);
        }
        if terrain.surface_water[cell] != SurfaceWater::None as u8 {
            return Err(PreviewError::OpenWater);
        }
        if !whole(rainfall_mm, 0.0, 300.0)
            || !whole(duration_hours, 1.0, 24.0)
            || !whole(proposed_percent, 0.0, 100.0)
        {
            return Err(PreviewError::Input);
        }
        let storm = Storm {
            rainfall_mm,
            duration_hours,
            saturation_factor: 1.0,
        };
        let mut sealed: Vec<f64> = (0..terrain.grid.len())
            .map(|other| f64::from(u8::from(is_sealed(other))))
            .collect();
        let current_percent = sealed[cell] * 100.0;
        let before = self.flood(storm, Some(&sealed))?;
        let current = PavingReading::new(&before, cell, current_percent);
        let proposed = if current_percent == proposed_percent {
            current
        } else {
            sealed[cell] = proposed_percent / 100.0;
            PavingReading::new(&self.flood(storm, Some(&sealed))?, cell, proposed_percent)
        };
        Ok(PavingPreview {
            rainfall_m3: before.totals.rainfall,
            current,
            proposed,
        })
    }

    fn cell_area(&self) -> f64 {
        math::pow(self.terrain().meters_per_cell, 2.0)
    }
}

impl PavingReading {
    fn new(result: &FloodResult, cell: usize, impervious_percent: f64) -> Self {
        let totals = result.totals;
        Self {
            impervious_percent,
            depth_meters: result.depth_meters[cell],
            infiltration_m3: totals.infiltration,
            runoff_m3: totals.rainfall - totals.infiltration,
            overbank_m3: totals.overbank,
            retained_m3: totals.retained,
            exported_m3: totals.exported,
        }
    }
}

/// The items whose condition holds.
fn when<T: Copy>(items: &[(bool, T)]) -> Vec<T> {
    items
        .iter()
        .filter_map(|&(holds, item)| holds.then_some(item))
        .collect()
}
