//! Physical ground, from `TerrainField.ts` and `TerrainTypes.ts`.

use crate::drainage::Grid;
use crate::host;
use crate::js_math::{max, min};
use crate::soil::SoilClass;

const MAX_BUILDABLE_SLOPE: f64 = 0.7;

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

    /// Slope and downhill direction in radians at a cell.
    pub fn slope_and_aspect(&self, x: usize, y: usize) -> (f64, f64) {
        let Grid { width, height } = self.grid;
        let at = |x: usize, y: usize| self.elevation[y * width + x];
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
        (host::hypot(east, south), host::atan2(south, east))
    }
}

pub fn is_buildable(slope: f64, water: SurfaceWater) -> bool {
    water == SurfaceWater::None && slope <= MAX_BUILDABLE_SLOPE
}

/// Cost of preparing clean, unflooded ground, relative to easy ground. Inputs
/// must be finite and not negative.
pub fn preparation_multiplier(
    soil: SoilClass,
    slope: f64,
    bedrock_depth: f64,
    groundwater_depth: f64,
) -> f64 {
    let clamp = |value: f64, low: f64, high: f64| max(low, min(high, value));
    let slope_factor = 1.0 + clamp(slope, 0.0, 1.5) * 0.85;
    let groundwater_factor = 1.0 + clamp((2.5 - groundwater_depth) / 2.5, 0.0, 1.0) * 0.35;
    let bedrock_factor = 1.0 + clamp((bedrock_depth - 5.0) / 15.0, 0.0, 1.0) * 0.18;
    clamp(
        soil.preparation_base() * slope_factor * groundwater_factor * bedrock_factor,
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
    fn steep_or_wet_ground_is_not_buildable() {
        assert!(is_buildable(0.7, SurfaceWater::None));
        assert!(!is_buildable(0.71, SurfaceWater::None));
        assert!(!is_buildable(0.0, SurfaceWater::Coast));
    }
}
