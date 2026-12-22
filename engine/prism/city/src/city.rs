//! A saved city, loaded ready to calculate with.

use std::collections::HashMap;

use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::compat::city_save::{SavedEarthworks, import_city_save_json};
use prism_domain::world::types::{
    HydrologySnapshot, TerrainFieldSnapshot, WorldFormPreset, WorldFoundationMode,
    WorldFoundationSnapshot,
};
use prism_world::climate::Climate;
use prism_world::drainage::{NO_RECEIVER, downstream_order};
use prism_world::hydrology::{Hydrology, NO_CHANNEL, Watersheds};
use prism_world::terrain::{SurfaceWater, Terrain};
use prism_world::terrain_generator::Preset;
use prism_world::world::{GroundHistory, Origin, World, WorldError};

use crate::network::{InvalidTurnBan, Network};
use crate::roads::{MisplacedRoad, RoadKind, RoadRefusal, Roads};
use crate::treasury::Treasury;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum CityError {
    /// Not a save this version reads, or its land or parcels are invalid.
    Save = 1,
    Terrain = 2,
    /// The saved drainage loops or does not fit the map.
    Drainage = 3,
    /// A saved road is off the map or on ground where nothing can be built.
    Roads = 4,
    /// A turn that is saved as banned is not a left turn, or is there twice.
    TurnBans = 5,
}

impl From<WorldError> for CityError {
    fn from(error: WorldError) -> Self {
        match error {
            WorldError::Drainage => Self::Drainage,
            WorldError::Terrain | WorldError::Preset | WorldError::Geography => Self::Terrain,
        }
    }
}

impl From<MisplacedRoad> for CityError {
    fn from(_: MisplacedRoad) -> Self {
        Self::Roads
    }
}

impl From<InvalidTurnBan> for CityError {
    fn from(_: InvalidTurnBan) -> Self {
        Self::TurnBans
    }
}

#[derive(Debug)]
pub struct City {
    pub tick: u64,
    pub world: World,
    pub parcels: CadastralGraph,
    pub treasury: Treasury,
    roads: Roads,
    /// Always built from `roads`.
    network: Network,
}

impl City {
    /// Reads a save file. Its drainage is kept as saved, not worked out again,
    /// because that is what the game does.
    pub fn load(save: &[u8]) -> Result<Self, CityError> {
        let saved = import_city_save_json(save).map_err(|_| CityError::Save)?;
        let world = load_world(saved.land.mirror.world.snapshot(), saved.land.earthworks)?;
        let roads = Roads::load(&saved.roads, &world)?;
        let mut network = Network::build(&roads, world.terrain().grid.width);
        network.restore_bans(&saved.private_car_left_turn_bans)?;
        Ok(Self {
            tick: saved.land.tick,
            roads,
            network,
            world,
            parcels: saved.land.mirror.cadastre,
            treasury: saved.treasury.into(),
        })
    }

    /// See `Roads::place`.
    pub fn build_road(&mut self, path: &[(f64, f64)], kind: RoadKind) -> Result<f64, RoadRefusal> {
        let cost = self
            .roads
            .place(path, kind, &self.world, &mut self.treasury)?;
        self.network.rebuild(&self.roads);
        Ok(cost)
    }

    /// See `Roads::remove`.
    pub fn remove_road(&mut self, cell: usize) -> Option<RoadKind> {
        let removed = self.roads.remove(cell)?;
        self.network.rebuild(&self.roads);
        Some(removed)
    }

    /// See `Network::set_ban`.
    pub fn set_turn_ban(&mut self, turn: usize, banned: bool) -> bool {
        self.network.set_ban(turn, banned)
    }

    pub fn roads(&self) -> &Roads {
        &self.roads
    }

    pub fn network(&self) -> &Network {
        &self.network
    }
}

fn load_world(
    saved: &WorldFoundationSnapshot,
    earthworks: Option<SavedEarthworks>,
) -> Result<World, CityError> {
    let terrain = load_terrain(&saved.terrain)?;
    let hydrology = load_hydrology(&saved.hydrology)?;
    let world = World::from_parts(terrain, hydrology)?.with_origin(Origin {
        climate: Climate {
            // As JavaScript's `seed >>> 0`.
            seed: saved.seed as u32,
            preset: load_preset(saved.config.preset),
        },
        has_ground_costs: saved.mode == WorldFoundationMode::Generated1r,
    });
    Ok(match earthworks {
        None => world,
        Some(SavedEarthworks {
            revision,
            buildable_permissions,
        }) => world.with_history(GroundHistory {
            permissions: buildable_permissions.into_iter().map(u8::from).collect(),
            revision,
        }),
    })
}

fn load_preset(saved: WorldFormPreset) -> Preset {
    match saved {
        WorldFormPreset::Plain => Preset::Plain,
        WorldFormPreset::RiverValley => Preset::RiverValley,
        WorldFormPreset::Basin => Preset::Basin,
        WorldFormPreset::RollingUplands => Preset::RollingUplands,
        WorldFormPreset::RidgeEdge => Preset::RidgeEdge,
        WorldFormPreset::CoastalLowland => Preset::CoastalLowland,
    }
}

fn load_terrain(saved: &TerrainFieldSnapshot) -> Result<Terrain, CityError> {
    let (width, height) = (saved.width as usize, saved.height as usize);
    let mut terrain =
        Terrain::blank(width, height, saved.meters_per_cell).map_err(|_| CityError::Terrain)?;
    if saved.samples.len() != terrain.grid.len() {
        return Err(CityError::Terrain);
    }
    for (index, sample) in saved.samples.iter().enumerate() {
        terrain.elevation[index] = sample.elevation_meters;
        terrain.slope[index] = sample.slope;
        terrain.aspect[index] = sample.aspect_radians;
        // Both crates declare soils and plants in the same order.
        terrain.soil[index] = sample.soil_class as u8;
        terrain.soil_depth[index] = sample.soil_depth_meters;
        terrain.bearing_capacity[index] = sample.bearing_capacity_kpa;
        terrain.bedrock_depth[index] = sample.bedrock_depth_meters;
        terrain.groundwater_depth[index] = sample.groundwater_depth_meters;
        terrain.vegetation[index] = sample.vegetation_class as u8;
        terrain.contamination[index] = sample.contamination_index;
        terrain.preparation[index] = sample.land_preparation_multiplier;
        terrain.surface_water[index] = SurfaceWater::from(sample.surface_water) as u8;
        terrain.buildable[index] = u8::from(sample.buildable);
    }
    Ok(terrain)
}

fn load_hydrology(saved: &HydrologySnapshot) -> Result<Hydrology, CityError> {
    let receiver = saved
        .receiver
        .iter()
        .map(|target| target.map_or(Ok(NO_RECEIVER), i32::try_from))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| CityError::Drainage)?;
    let order = downstream_order(&receiver).map_err(|_| CityError::Drainage)?;

    let mut channel_capacity = vec![f64::NAN; receiver.len()];
    let mut channel_starts = HashMap::new();
    for channel in &saved.channels {
        *channel_capacity
            .get_mut(channel.from_index as usize)
            .ok_or(CityError::Drainage)? = channel.capacity_volume_m3;
        channel_starts.insert(channel.id.as_str(), channel.from_index as i32);
    }

    let positions: HashMap<_, _> = saved
        .watersheds
        .iter()
        .zip(0_u32..)
        .map(|(watershed, position)| (watershed.id.as_str(), position))
        .collect();
    let watershed = saved
        .watershed_ids
        .iter()
        .map(|id| positions.get(id.as_str()).copied())
        .collect::<Option<Vec<_>>>()
        .ok_or(CityError::Drainage)?;
    let primary_channel = saved
        .watersheds
        .iter()
        .map(|watershed| match &watershed.primary_channel_id {
            None => Some(NO_CHANNEL),
            Some(id) => channel_starts.get(id.as_str()).copied(),
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(CityError::Drainage)?;

    Ok(Hydrology {
        conditioned_elevation: saved.conditioned_elevation_meters.clone(),
        receiver,
        order,
        accumulation: saved.flow_accumulation.clone(),
        watershed,
        susceptibility: saved.flood_susceptibility.clone(),
        channel_capacity,
        watersheds: Watersheds {
            outlet: saved.watersheds.iter().map(|w| w.outlet_index).collect(),
            members: saved.watersheds.iter().map(|w| w.member_count).collect(),
            primary_channel,
        },
    })
}
