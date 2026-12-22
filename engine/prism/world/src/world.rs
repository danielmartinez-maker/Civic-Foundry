//! Ground and drainage held together, so calculations need no conversion.

use crate::drainage::DrainageError;
use crate::flood::{self, FloodError, FloodInput, FloodResult, Storm};
use crate::geography::{Geography, GeographyError};
use crate::hydrology::Hydrology;
use crate::terrain::{InvalidTerrain, Terrain};
use crate::terrain_generator::{self, Preset, Streams};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum WorldError {
    Terrain = 1,
    Preset = 2,
    Drainage = 3,
    Geography = 4,
}

impl From<InvalidTerrain> for WorldError {
    fn from(_: InvalidTerrain) -> Self {
        Self::Terrain
    }
}

impl From<DrainageError> for WorldError {
    fn from(_: DrainageError) -> Self {
        Self::Drainage
    }
}

impl From<GeographyError> for WorldError {
    fn from(_: GeographyError) -> Self {
        Self::Geography
    }
}

#[derive(Clone, Debug)]
pub struct World {
    terrain: Terrain,
    hydrology: Hydrology,
    /// Present only when this world was generated here.
    generated: Option<Generated>,
}

#[derive(Clone, Debug)]
pub struct Generated {
    pub geography: Geography,
    pub streams: Streams,
}

impl World {
    pub fn generate(
        seed: u32,
        width: usize,
        height: usize,
        meters_per_cell: f64,
        preset: Preset,
    ) -> Result<Self, WorldError> {
        let mut streams = Streams::new(seed);
        let terrain =
            terrain_generator::generate(&mut streams, width, height, meters_per_cell, preset)?;
        let world = Self::from_terrain(terrain)?;
        let geography = Geography::generate(width, height, &mut streams.boundaries)?;
        Ok(Self {
            generated: Some(Generated { geography, streams }),
            ..world
        })
    }

    /// Takes existing ground and works out its drainage.
    pub fn from_terrain(terrain: Terrain) -> Result<Self, WorldError> {
        terrain.validate()?;
        Ok(Self {
            hydrology: Hydrology::build(&terrain)?,
            terrain,
            generated: None,
        })
    }

    /// Takes existing ground with drainage already worked out for it.
    pub fn from_parts(terrain: Terrain, hydrology: Hydrology) -> Result<Self, WorldError> {
        terrain.validate()?;
        if hydrology.receiver.len() != terrain.grid.len() {
            return Err(WorldError::Drainage);
        }
        Ok(Self {
            terrain,
            hydrology,
            generated: None,
        })
    }

    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }

    pub fn hydrology(&self) -> &Hydrology {
        &self.hydrology
    }

    pub fn generated(&self) -> Option<&Generated> {
        self.generated.as_ref()
    }

    pub fn flood(
        &self,
        storm: Storm,
        impervious: Option<&[f64]>,
    ) -> Result<FloodResult, FloodError> {
        let input = FloodInput {
            width: self.terrain.grid.width,
            height: self.terrain.grid.height,
            meters_per_cell: self.terrain.meters_per_cell,
            soil: &self.terrain.soil,
            water: &self.terrain.surface_water,
            receiver: &self.hydrology.receiver,
            channel_capacity: &self.hydrology.channel_capacity,
            impervious,
        };
        flood::run_in_order(storm, input, &self.hydrology.order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_storm_on_a_generated_world_accounts_for_all_rain() {
        let world = World::generate(42, 40, 24, 30.0, Preset::RiverValley).unwrap();
        let storm = Storm {
            rainfall_mm: 120.0,
            duration_hours: 1.0,
            saturation_factor: 1.0,
        };
        let totals = world.flood(storm, None).unwrap().totals;
        assert!(totals.overbank > 0.0);
        assert!(totals.balance_error.abs() < 1e-6 * totals.rainfall);
    }
}
