//! Physical ground, from `TerrainField.ts` and `TerrainTypes.ts`.

use prism_domain::math;
use prism_domain::world::types::SurfaceWaterClass;

use crate::drainage::Grid;
use crate::js_math::{max, min};
use crate::soil::SoilClass;

pub const MAX_BUILDABLE_SLOPE: f64 = 0.7;

/// Codes follow declaration order and are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Vegetation {
    None,
    Grass,
    Forest,
    Scrub,
    Wetland,
}

/// Codes follow declaration order and are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SurfaceWater {
    None,
    Lake,
    River,
    Coast,
}

impl From<SurfaceWaterClass> for SurfaceWater {
    fn from(class: SurfaceWaterClass) -> Self {
        match class {
            SurfaceWaterClass::None => Self::None,
            SurfaceWaterClass::Lake => Self::Lake,
            SurfaceWaterClass::River => Self::River,
            SurfaceWaterClass::Coast => Self::Coast,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidTerrain;

/// Row-major columns, one entry per cell.
#[derive(Clone, Debug, PartialEq)]
pub struct Terrain {
    pub grid: Grid,
    pub meters_per_cell: f64,
    pub elevation: Vec<f64>,
    pub slope: Vec<f64>,
    pub aspect: Vec<f64>,
    pub soil: Vec<u8>,
    pub soil_depth: Vec<f64>,
    pub bearing_capacity: Vec<f64>,
    pub bedrock_depth: Vec<f64>,
    pub groundwater_depth: Vec<f64>,
    pub vegetation: Vec<u8>,
    pub contamination: Vec<f64>,
    pub preparation: Vec<f64>,
    pub surface_water: Vec<u8>,
    pub buildable: Vec<u8>,
}

impl Terrain {
    /// Zeroed ground, for the caller to fill and then `validate`.
    pub fn blank(
        width: usize,
        height: usize,
        meters_per_cell: f64,
    ) -> Result<Self, InvalidTerrain> {
        let count = width
            .checked_mul(height)
            .filter(|count| *count > 0 && i32::try_from(*count).is_ok())
            .ok_or(InvalidTerrain)?;
        if !meters_per_cell.is_finite() || meters_per_cell <= 0.0 {
            return Err(InvalidTerrain);
        }
        let numbers = || vec![0.0; count];
        let codes = || vec![0; count];
        Ok(Self {
            grid: Grid { width, height },
            meters_per_cell,
            elevation: numbers(),
            slope: numbers(),
            aspect: numbers(),
            soil: codes(),
            soil_depth: numbers(),
            bearing_capacity: numbers(),
            bedrock_depth: numbers(),
            groundwater_depth: numbers(),
            vegetation: codes(),
            contamination: numbers(),
            preparation: numbers(),
            surface_water: codes(),
            buildable: codes(),
        })
    }

    /// Applies the same limits as `TerrainField.fromSamples`.
    pub fn validate(&self) -> Result<(), InvalidTerrain> {
        let all = |values: &[f64], accept: fn(f64) -> bool| {
            values
                .iter()
                .all(|value| value.is_finite() && accept(*value))
        };
        let valid = all(&self.elevation, |_| true)
            && all(&self.aspect, |_| true)
            && all(&self.slope, |value| value >= 0.0)
            && all(&self.soil_depth, |value| value >= 0.0)
            && all(&self.bedrock_depth, |value| value >= 0.0)
            && all(&self.groundwater_depth, |value| value >= 0.0)
            && all(&self.bearing_capacity, |value| value > 0.0)
            && all(&self.preparation, |value| value > 0.0)
            && all(&self.contamination, |value| (0.0..=1.0).contains(&value))
            && self
                .soil
                .iter()
                .all(|code| SoilClass::from_code(*code).is_some())
            && self
                .vegetation
                .iter()
                .all(|code| *code <= Vegetation::Wetland as u8)
            && self
                .surface_water
                .iter()
                .all(|code| *code <= SurfaceWater::Coast as u8)
            && self.buildable.iter().all(|flag| *flag <= 1);
        if valid { Ok(()) } else { Err(InvalidTerrain) }
    }

    /// Marks the cells to build on: permitted, dry and level enough.
    pub fn apply_permissions(&mut self, permissions: &[u8]) {
        for (cell, permitted) in permissions.iter().enumerate() {
            let suitable = self.surface_water[cell] == SurfaceWater::None as u8
                && self.slope[cell] <= MAX_BUILDABLE_SLOPE;
            self.buildable[cell] = u8::from(*permitted == 1 && suitable);
        }
    }

    /// Slope and downhill direction in radians at a cell.
    pub fn slope_and_aspect(&self, x: usize, y: usize) -> (f64, f64) {
        self.slope_and_aspect_with(x, y, |cell| self.elevation[cell])
    }

    /// As `slope_and_aspect`, for elevations that are not in place yet.
    pub fn slope_and_aspect_with(
        &self,
        x: usize,
        y: usize,
        elevation_at: impl Fn(usize) -> f64,
    ) -> (f64, f64) {
        let Grid { width, height } = self.grid;
        let at = |x: usize, y: usize| elevation_at(y * width + x);
        let rise = |low: f64, high: f64, at_edge: bool| {
            (high - low) / (if at_edge { 1.0 } else { 2.0 } * self.meters_per_cell)
        };
        let east = rise(
            at(x.saturating_sub(1), y),
            at((x + 1).min(width - 1), y),
            x == 0 || x == width - 1,
        );
        let south = rise(
            at(x, y.saturating_sub(1)),
            at(x, (y + 1).min(height - 1)),
            y == 0 || y == height - 1,
        );
        (math::hypot(east, south), math::atan2(south, east))
    }
}

/// Cost of preparing a cell for building, relative to easy ground. The cell must
/// be valid, and `flood_susceptibility` finite.
pub fn preparation_multiplier(terrain: &Terrain, cell: usize, flood_susceptibility: f64) -> f64 {
    let clamp = |value: f64, low: f64, high: f64| max(low, min(high, value));
    let dampness = (2.5 - terrain.groundwater_depth[cell]) / 2.5;
    let depth_to_rock = (terrain.bedrock_depth[cell] - 5.0) / 15.0;
    let slope_factor = 1.0 + clamp(terrain.slope[cell], 0.0, 1.5) * 0.85;
    let groundwater_factor = 1.0 + clamp(dampness, 0.0, 1.0) * 0.35;
    let contamination_factor = 1.0 + clamp(terrain.contamination[cell], 0.0, 1.0) * 0.6;
    let bedrock_factor = 1.0 + clamp(depth_to_rock, 0.0, 1.0) * 0.18;
    let flood_factor = 1.0 + clamp(flood_susceptibility, 0.0, 1.0) * 0.4;
    let soil =
        SoilClass::from_code(terrain.soil[cell]).map_or(f64::NAN, SoilClass::preparation_base);
    clamp(
        soil * slope_factor
            * groundwater_factor
            * contamination_factor
            * bedrock_factor
            * flood_factor,
        0.75,
        3.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_sizes_and_values_are_rejected() {
        assert!(Terrain::blank(0, 4, 30.0).is_err());
        assert!(Terrain::blank(4, 4, 0.0).is_err());
        assert!(Terrain::blank(usize::MAX, 2, 30.0).is_err());
        let mut terrain = Terrain::blank(2, 2, 30.0).unwrap();
        terrain.bearing_capacity.fill(100.0);
        terrain.preparation.fill(1.0);
        assert_eq!(terrain.validate(), Ok(()));
        terrain.elevation[3] = f64::NAN;
        assert_eq!(terrain.validate(), Err(InvalidTerrain));
    }

    #[test]
    fn only_permitted_dry_and_level_cells_are_buildable() {
        let mut terrain = Terrain::blank(4, 1, 30.0).unwrap();
        terrain.slope = vec![MAX_BUILDABLE_SLOPE, 0.71, 0.0, 0.0];
        terrain.surface_water[2] = SurfaceWater::Coast as u8;
        terrain.apply_permissions(&[1, 1, 1, 0]);
        assert_eq!(terrain.buildable, [1, 0, 0, 0]);
    }
}
