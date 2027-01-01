//! Ground and drainage held together, so calculations need no conversion.

use std::sync::Arc;

use prism_domain::world::raster::TerrainRaster;

use crate::climate::Climate;
use crate::drainage::DrainageError;
use crate::flood::{self, FloodError, FloodInput, FloodResult, Storm};
use crate::geography::{Geography, GeographyError};
use crate::hydrology::Hydrology;
use crate::terrain::{InvalidTerrain, SurfaceWater, Terrain, preparation_multiplier};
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
    // Copies share the ground, which hardly ever changes.
    terrain: Arc<Terrain>,
    hydrology: Arc<Hydrology>,
    /// Where building is allowed once the ground is dry and level enough.
    permissions: Arc<Vec<u8>>,
    /// Number of times the ground was reshaped.
    terrain_revision: u64,
    origin: Origin,
    /// Present only when this world was generated here.
    generated: Option<Arc<Generated>>,
}

#[derive(Clone, Debug)]
pub struct Generated {
    pub geography: Geography,
    pub streams: Streams,
}

/// How a map came to be, which some of its rules depend on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    pub climate: Climate,
    /// Maps from before generated ground cost the same to build on everywhere,
    /// and their water plants need no lake or river.
    pub is_generated: bool,
}

/// What reshaping the ground needs beyond the ground itself.
#[derive(Clone, Debug)]
pub struct GroundHistory {
    pub permissions: Vec<u8>,
    pub revision: u64,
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
        Self::settle(terrain, streams, Climate { seed, preset })
    }

    /// Makes a world from a player's own heights and water.
    pub fn import(raster: &TerrainRaster) -> Result<Self, WorldError> {
        let mut streams = Streams::new(raster.seed);
        let terrain = terrain_generator::import(&mut streams, raster)?;
        let climate = Climate {
            seed: raster.seed,
            preset: Preset::Plain,
        };
        Self::settle(terrain, streams, climate)
    }

    /// Adds drainage and districts to ground that was just made.
    fn settle(
        terrain: Terrain,
        mut streams: Streams,
        climate: Climate,
    ) -> Result<Self, WorldError> {
        let grid = terrain.grid;
        let world = Self::from_terrain(terrain)?;
        let geography = Geography::generate(grid.width, grid.height, &mut streams.boundaries)?;
        Ok(Self {
            origin: Origin {
                climate,
                is_generated: true,
            },
            generated: Some(Generated { geography, streams }.into()),
            ..world
        })
    }

    /// Takes existing ground and works out its drainage.
    pub fn from_terrain(terrain: Terrain) -> Result<Self, WorldError> {
        terrain.validate()?;
        let hydrology = Hydrology::build(&terrain)?;
        Self::from_parts(terrain, hydrology)
    }

    /// Takes existing ground with drainage already worked out for it. Cells it
    /// marks as buildable become the permitted ones. Use `with_origin` unless it
    /// is a plain old map with seed 0.
    pub fn from_parts(mut terrain: Terrain, hydrology: Hydrology) -> Result<Self, WorldError> {
        terrain.validate()?;
        if hydrology.receiver.len() != terrain.grid.len() {
            return Err(WorldError::Drainage);
        }
        let permissions = terrain.buildable.clone();
        terrain.apply_permissions(&permissions);
        Ok(Self {
            terrain: terrain.into(),
            hydrology: hydrology.into(),
            permissions: permissions.into(),
            terrain_revision: 0,
            origin: Origin {
                climate: Climate {
                    seed: 0,
                    preset: Preset::Plain,
                },
                is_generated: false,
            },
            generated: None,
        })
    }

    /// Continues from earlier edits. There must be one permission per cell.
    #[must_use]
    pub fn with_history(self, history: GroundHistory) -> Self {
        debug_assert_eq!(history.permissions.len(), self.terrain.grid.len());
        Self {
            permissions: history.permissions.into(),
            terrain_revision: history.revision,
            ..self
        }
    }

    #[must_use]
    pub fn with_origin(self, origin: Origin) -> Self {
        Self { origin, ..self }
    }

    pub fn is_generated(&self) -> bool {
        self.origin.is_generated
    }

    pub fn climate(&self) -> Climate {
        self.origin.climate
    }

    pub(crate) fn replace_ground(&mut self, terrain: Terrain, hydrology: Hydrology) {
        self.terrain = terrain.into();
        self.hydrology = hydrology.into();
        self.terrain_revision += 1;
    }

    pub fn permissions(&self) -> &[u8] {
        &self.permissions
    }

    pub fn terrain_revision(&self) -> u64 {
        self.terrain_revision
    }

    /// The cell at these coordinates, if it exists and can be built on.
    pub fn buildable_cell(&self, x: f64, y: f64) -> Option<usize> {
        self.terrain
            .grid
            .cell_at(x, y)
            .filter(|&cell| self.terrain.buildable[cell] != 0)
    }

    pub fn is_water(&self, cell: usize) -> bool {
        self.terrain.surface_water[cell] != SurfaceWater::None as u8
    }

    /// What building on a cell costs, relative to easy ground.
    pub fn preparation_multiplier_at(&self, cell: usize) -> f64 {
        if self.origin.is_generated {
            preparation_multiplier(&self.terrain, cell, self.hydrology.susceptibility[cell])
        } else {
            1.0
        }
    }

    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }

    pub fn hydrology(&self) -> &Hydrology {
        &self.hydrology
    }

    pub fn generated(&self) -> Option<&Generated> {
        self.generated.as_deref()
    }

    pub fn flood(
        &self,
        storm: Storm,
        impervious: Option<&[f64]>,
    ) -> Result<FloodResult, FloodError> {
        flood::run_in_order(storm, self.flood_input(impervious), &self.hydrology.order)
    }

    pub(crate) fn flood_input<'a>(&'a self, impervious: Option<&'a [f64]>) -> FloodInput<'a> {
        FloodInput {
            width: self.terrain.grid.width,
            height: self.terrain.grid.height,
            meters_per_cell: self.terrain.meters_per_cell,
            soil: &self.terrain.soil,
            water: &self.terrain.surface_water,
            receiver: &self.hydrology.receiver,
            channel_capacity: &self.hydrology.channel_capacity,
            impervious,
        }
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
