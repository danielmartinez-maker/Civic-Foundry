//! A saved city, loaded ready to calculate with.

use std::collections::{HashMap, HashSet};

use prism_domain::cadastre::generation::generate_parcels;
use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::cadastre::resurvey::{SurveyRefusal, resurvey};
use prism_domain::compat::city_save::{SavedEarthworks, import_city_save_json};
use prism_domain::error::P2AError;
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

use crate::building_types::TYPOLOGIES;
use crate::buildings::{Buildings, InvalidBuilding};
use crate::lots::{Lot, lots};
use crate::massing::{Candidate, candidates};
use crate::network::{InvalidTurnBan, Network};
use crate::occupancy::{InvalidOccupancy, Occupancy};
use crate::roads::{MisplacedRoad, RoadKind, RoadRefusal, Roads};
use crate::treasury::Treasury;
use crate::zones::{MisplacedZone, ZoneKind, Zones};
use crate::zoning_rules::{District, Envelope};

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
    /// A saved zone is on a road or on ground where nothing can be built.
    Zones = 6,
    /// Something saved stands off the map or refers to a missing parcel.
    Occupancy = 7,
    /// A saved building is of an unknown kind, misplaced or misnamed.
    Buildings = 8,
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

impl From<MisplacedZone> for CityError {
    fn from(_: MisplacedZone) -> Self {
        Self::Zones
    }
}

impl From<InvalidBuilding> for CityError {
    fn from(_: InvalidBuilding) -> Self {
        Self::Buildings
    }
}

impl From<InvalidOccupancy> for CityError {
    fn from(_: InvalidOccupancy) -> Self {
        Self::Occupancy
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum BuildRoadRefusal {
    /// A building, facility, stop or depot is in the way.
    Occupied,
    Road(RoadRefusal),
    Survey(SurveyRefusal),
}

impl From<SurveyRefusal> for BuildRoadRefusal {
    fn from(refusal: SurveyRefusal) -> Self {
        Self::Survey(refusal)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cleared {
    Road(RoadKind),
    /// What it was used for.
    Building(ZoneKind),
    Zone(ZoneKind),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClearRefusal {
    Nothing,
    /// Something beside the road would have none left.
    RequiredFrontage,
    Survey(SurveyRefusal),
}

impl From<SurveyRefusal> for ClearRefusal {
    fn from(refusal: SurveyRefusal) -> Self {
        Self::Survey(refusal)
    }
}

#[derive(Debug)]
pub struct City {
    pub tick: u64,
    pub world: World,
    pub treasury: Treasury,
    parcels: CadastralGraph,
    roads: Roads,
    zones: Zones,
    buildings: Buildings,
    occupancy: Occupancy,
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
        let zones = Zones::load(&saved.zones, &world, &roads)?;
        let parcels = saved.land.mirror.cadastre;
        let grid = &world.terrain().grid;
        let buildings = Buildings::load(saved.lot_buildings, saved.buildings, grid, &parcels)?;
        let occupancy = Occupancy::load(saved.occupancy, grid, &parcels)?;
        Ok(Self {
            tick: saved.land.tick,
            roads,
            zones,
            buildings,
            occupancy,
            network,
            world,
            parcels,
            treasury: saved.treasury.into(),
        })
    }

    /// Builds a road along a path and returns its cost. Zones under it go, and
    /// the parcels are surveyed again.
    pub fn build_road(
        &mut self,
        path: &[(f64, f64)],
        kind: RoadKind,
    ) -> Result<f64, BuildRoadRefusal> {
        let grid = &self.world.terrain().grid;
        let cells: Vec<_> = path
            .iter()
            .filter_map(|&(x, y)| grid.cell_at(x, y))
            .collect();
        if cells.iter().any(|&cell| self.is_occupied(cell)) {
            return Err(BuildRoadRefusal::Occupied);
        }
        self.edit_land(|city| {
            let cost = city
                .roads
                .place(path, kind, &city.world, &mut city.treasury)
                .map_err(BuildRoadRefusal::Road)?;
            for cell in cells {
                city.zones.clear(cell);
            }
            Ok(cost)
        })
    }

    /// Zones the cells where that is possible, and returns how many, counting
    /// ones that already had this zone and cells listed twice.
    pub fn paint_zone(
        &mut self,
        cells: &[(f64, f64)],
        kind: ZoneKind,
    ) -> Result<usize, SurveyRefusal> {
        let cells: Vec<_> = cells
            .iter()
            .filter_map(|&(x, y)| self.world.buildable_cell(x, y))
            .filter(|&cell| self.roads.cells()[cell].is_none() && !self.is_occupied(cell))
            .collect();
        if cells.is_empty() {
            return Ok(0);
        }
        self.edit_land(|city| {
            for &cell in &cells {
                city.zones.paint(cell, kind);
            }
            Ok(cells.len())
        })
    }

    /// Bulldozes the road, building or zone at a cell of the map, whichever it
    /// has first.
    pub fn clear(&mut self, cell: usize) -> Result<Cleared, ClearRefusal> {
        if self.roads.cells()[cell].is_some() && self.is_required_frontage(cell) {
            return Err(ClearRefusal::RequiredFrontage);
        }
        if self.roads.cells()[cell].is_none() && self.buildings.on_lots().contains_key(&cell) {
            return self.clear_building(cell);
        }
        self.edit_land(|city| {
            if let Some(kind) = city.roads.remove(cell) {
                Ok(Cleared::Road(kind))
            } else if let Some(kind) = city.zones.clear(cell) {
                Ok(Cleared::Zone(kind))
            } else {
                Err(ClearRefusal::Nothing)
            }
        })
    }

    /// The parcels stay as they are.
    fn clear_building(&mut self, cell: usize) -> Result<Cleared, ClearRefusal> {
        let mut buildings = self.buildings.clone();
        let removed = buildings.remove(cell).ok_or(ClearRefusal::Nothing)?;
        let map_width = self.world.terrain().grid.width;
        buildings
            .settle(&self.parcels, &self.lots(), map_width)
            .map_err(SurveyRefusal::Invalid)?;
        self.buildings = buildings;
        self.occupancy.release_empty_holdings(&self.buildings);
        Ok(Cleared::Building(removed.definition.zone))
    }

    fn is_occupied(&self, cell: usize) -> bool {
        self.occupancy.facilities()[cell] || self.buildings.on_lots().contains_key(&cell)
    }

    /// Whether something next to a road has no other road beside it.
    fn is_required_frontage(&self, road: usize) -> bool {
        let grid = &self.world.terrain().grid;
        grid.sides(road)
            .filter(|&cell| self.is_occupied(cell))
            .any(|cell| {
                !grid
                    .sides(cell)
                    .any(|other| other != road && self.roads.cells()[other].is_some())
            })
    }

    /// Makes a change to roads or zones, then the parcels and streets that
    /// follow from it. If any of it is refused, nothing has changed.
    fn edit_land<T, E: From<SurveyRefusal>>(
        &mut self,
        edit: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<T, E> {
        let before = (
            self.roads.clone(),
            self.zones.clone(),
            self.treasury.clone(),
        );
        let result = edit(self).and_then(|done| {
            self.survey_parcels()?;
            Ok(done)
        });
        if result.is_err() {
            (self.roads, self.zones, self.treasury) = before;
        } else if self.roads.revision() != before.0.revision() {
            self.network.rebuild(&self.roads);
        }
        result
    }

    fn survey_parcels(&mut self) -> Result<(), SurveyRefusal> {
        let terrain = self.world.terrain();
        let width = terrain.grid.width;
        let roads: HashSet<_> = (0..terrain.grid.len())
            .filter(|&cell| self.roads.cells()[cell].is_some())
            .map(|cell| ((cell % width) as i32, (cell / width) as i32))
            .collect();
        // Reshaping the ground can leave a zone where nothing can be built.
        let made = generate_parcels(&self.zones.list(width), &roads, |(x, y)| {
            self.world
                .buildable_cell(f64::from(x), f64::from(y))
                .is_some()
        })?;
        let protected = self.occupancy.protected_parcels(&self.buildings);
        let changed = resurvey(&self.parcels, made, &protected, self.tick)?;
        let parcels = changed.as_ref().unwrap_or(&self.parcels);
        let lots = lots(parcels, &self.world.terrain().grid);
        self.buildings.settle(parcels, &lots, width)?;
        if let Some(parcels) = changed {
            self.parcels = parcels;
        }
        Ok(())
    }

    /// See `Network::set_ban`.
    pub fn set_turn_ban(&mut self, turn: usize, banned: bool) -> bool {
        self.network.set_ban(turn, banned)
    }

    pub fn roads(&self) -> &Roads {
        &self.roads
    }

    pub fn zones(&self) -> &Zones {
        &self.zones
    }

    /// Where the market can build, by map cell.
    pub fn lots(&self) -> Vec<Lot> {
        lots(&self.parcels, &self.world.terrain().grid)
    }

    pub fn buildings(&self) -> &Buildings {
        &self.buildings
    }

    pub fn parcels(&self) -> &CadastralGraph {
        &self.parcels
    }

    /// The largest building that a district would allow on a parcel, by position,
    /// and the buildings of all kinds that would fit. `None` without that parcel.
    pub fn building_options(
        &self,
        parcel: usize,
        district: &'static District,
    ) -> Option<Result<(Envelope, Vec<Candidate>), P2AError>> {
        let parcel = self.parcels.list_parcels().get(parcel)?;
        let kinds: Vec<_> = TYPOLOGIES.iter().collect();
        Some(
            Envelope::of(parcel, &self.parcels, district).and_then(|envelope| {
                let candidates = candidates(parcel, &envelope, &kinds)?;
                Ok((envelope, candidates))
            }),
        )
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
