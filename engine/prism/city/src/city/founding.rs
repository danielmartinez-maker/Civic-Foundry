//! New cities, from the constructor of `SimulationCore` and the scenarios there.
//!
//! A new city is an empty save on new ground, so that it is checked like all others.

use prism_domain::buildings::{LotBuildingStatus, ProjectTerms};
use prism_domain::compat::city_save::{GAME_VERSION, SAVE_FORMAT};
use prism_domain::transit::{StopKind, TransitMode};
use prism_domain::world::raster::TerrainRaster;
use prism_domain::world::types::{
    GeographyEntity, GeographyKind, GeographySnapshot, Polygon2, Vec2, WorldFormPreset,
    WorldFoundationMode, WorldGenerationConfig,
};
use prism_world::geography::{Geography, Kind};
use prism_world::random::SeededRandom;
use prism_world::terrain_generator::Preset;
use prism_world::world::World;
use serde_json::{Value, json};

use super::City;
use super::saving::{MapOrigin, saved_world};
use crate::buildings::LotBuilding;
use crate::city::CityError;
use crate::maps;
use crate::roads::RoadKind;
use crate::services::ServiceKind;
use crate::utilities::UtilityKind;
use crate::zones::ZoneKind;

/// Of a city without anything on a map. What depends on the map and the seed is missing.
const EMPTY_CITY: &str = include_str!("empty_city.json");

const TRIPS_SEED: u32 = 0x5f37_59df;
const INCIDENTS_SEED: u32 = 0x4f2a_9c17;

const SCENARIO_SEED: u32 = 42;
const STARTER_FUNDS: f64 = 250_000.0;
const LIVING_CITY_FUNDS: f64 = 500_000.0;
const LIVING_CITY_POPULATION: f64 = 160.0;
/// Until the first commuters are on their way.
const LIVING_CITY_TICKS: usize = 110;

/// Why a scenario cannot start. Only a mistake in the scenario leads to this. It has no
/// `Debug`, so that it can be made from everything that does.
pub struct BrokenScenario(pub String);

impl<T: std::fmt::Debug> From<T> for BrokenScenario {
    fn from(reason: T) -> Self {
        Self(format!("{reason:?}"))
    }
}

impl City {
    /// An empty city on ground that was just made.
    pub fn found(world: &World, funds: f64) -> Result<Self, CityError> {
        Self::found_on(world, funds, None)
    }

    /// An empty city on the ground of a player's own map.
    pub fn found_on_import(raster: &TerrainRaster) -> Result<Self, CityError> {
        let world = World::import(raster)?;
        let mut city = Self::found_on(&world, STARTER_FUNDS, Some("local-terrain-raster"))?;
        city.papers.speed = 0.0;
        Ok(city)
    }

    /// An empty city in the valley of [`maps::mountain_valley`], where one road leads in.
    pub fn mountain_valley() -> Result<Self, BrokenScenario> {
        let world = World::import(&maps::mountain_valley())?;
        let mut city = Self::found_on(&world, STARTER_FUNDS, Some("mountain-valley"))?;
        city.papers.speed = 0.0;
        let rows = maps::VALLEY_ROAD_END as u32..world.terrain().grid.height as u32;
        let path: Vec<_> = rows
            .map(|y| (maps::VALLEY_ROAD as f64, f64::from(y)))
            .collect();
        city.do_build_road(&path, RoadKind::Arterial)?;
        city.grant_roads(STARTER_FUNDS);
        Ok(city)
    }

    /// Pays back what the first roads cost.
    fn grant_roads(&mut self, funds: f64) {
        let paid = funds - self.treasury.balance();
        self.treasury
            .credit(paid, "Regional starter roads grant".to_owned());
    }

    fn found_on(world: &World, funds: f64, scenario: Option<&str>) -> Result<Self, CityError> {
        let generated = world.generated().ok_or(CityError::Save)?;
        let climate = world.climate();
        let grid = &world.terrain().grid;
        let origin = MapOrigin {
            mode: WorldFoundationMode::Generated1r,
            seed: climate.seed.into(),
            config: WorldGenerationConfig {
                width: grid.width as u32,
                height: grid.height as u32,
                meters_per_cell: world.terrain().meters_per_cell,
                preset: saved_preset(climate.preset),
            },
            scenario_id: scenario.map(str::to_owned),
            geography: saved_geography(&generated.geography),
            legacy: None,
            last_flood: None,
        };
        let permissions: Vec<_> = world.permissions().iter().map(|&it| it != 0).collect();
        let random = |seed| json!(SeededRandom::new(seed).state());
        let mut save: Value = serde_json::from_str(EMPTY_CITY).map_err(|_| CityError::Save)?;
        save["saveFormat"] = json!(SAVE_FORMAT);
        save["savedWith"] = json!(GAME_VERSION);
        save["seed"] = json!(climate.seed);
        save["rngState"] = random(climate.seed);
        save["tripGeneration"]["rngState"] = random(climate.seed ^ TRIPS_SEED);
        save["services"]["incidentRngState"] = random(climate.seed ^ INCIDENTS_SEED);
        save["economyDomain"]["firms"]["seed"] = json!(climate.seed);
        save["cached"]["economy"]["cashBalance"] = json!(funds);
        save["treasury"] = json!({ "balance": funds, "transactions": [] });
        save["terrainSculpting"] = json!({ "revision": 0, "buildablePermissions": permissions });
        save["world"] = json!(saved_world(world, origin));
        Self::load(save.to_string().as_bytes())
    }

    /// A few streets on a coast, where players start.
    pub fn starter() -> Result<Self, BrokenScenario> {
        Self::with_streets(STARTER_FUNDS)
    }

    fn with_streets(funds: f64) -> Result<Self, BrokenScenario> {
        let preset = Preset::CoastalLowland;
        let world = World::generate(SCENARIO_SEED, 120, 72, 30.0, preset)?;
        let mut city = Self::found(&world, funds)?;
        let across = |x: u32, y: u32, length: u32| -> Vec<_> {
            (x..x + length).map(|x| (x.into(), y.into())).collect()
        };
        let down = |x: u32, y: u32, length: u32| -> Vec<_> {
            (y..y + length).map(|y| (x.into(), y.into())).collect()
        };
        let streets: [(RoadKind, Vec<(f64, f64)>); 6] = [
            (RoadKind::Arterial, down(56, 0, 72)),
            (RoadKind::Collector, across(44, 36, 26)),
            (RoadKind::Local, across(48, 31, 17)),
            (RoadKind::Local, across(48, 41, 17)),
            (RoadKind::Local, down(48, 31, 11)),
            (RoadKind::Local, down(64, 31, 11)),
        ];
        for (kind, path) in streets {
            city.do_build_road(&path, kind)?;
        }
        city.grant_roads(funds);
        Ok(city)
    }

    /// A small town with people, shops, industry and a bus line, in the morning.
    pub fn living() -> Result<Self, BrokenScenario> {
        Self::market_town(false)
    }

    /// Fictional 1954 service hearing. Four shift workers at the first stop still need a bus.
    pub fn market_street_1954() -> Result<Self, BrokenScenario> {
        Self::market_town(true)
    }

    fn market_town(charter: bool) -> Result<Self, BrokenScenario> {
        use UtilityKind::{Landfill, Power, Water};
        let mut city = Self::with_streets(LIVING_CITY_FUNDS)?;
        let utilities = [
            (Power, 49),
            (Water, 51),
            (Landfill, 53),
            (Power, 57),
            (Water, 59),
            (Landfill, 61),
            (Power, 63),
            (Water, 50),
        ];
        for (kind, x) in utilities {
            city.do_place_utility(kind, x.into(), 30.0)?;
        }
        // The gaps are for stops and services.
        for y in [32, 35, 37, 40, 42] {
            for x in (49..=63).step_by(2) {
                let zone = match (x % 4, y) {
                    (1, _) => ZoneKind::Residential,
                    (_, ..=35) => ZoneKind::Commercial,
                    _ => ZoneKind::Industrial,
                };
                if city.do_paint_zone(&[(x.into(), y.into())], zone.into())? == 0 {
                    return Err(("no zone at", x, y).into());
                }
            }
        }
        city.settle(LIVING_CITY_POPULATION)?;

        let services = [
            (ServiceKind::FireStation, 50),
            (ServiceKind::Clinic, 60),
            (ServiceKind::ElementarySchool, 54),
        ];
        for (kind, x) in services {
            city.do_place_service(kind, x.into(), 42.0)?;
        }
        for x in [50, 54, 58, 62] {
            city.do_place_stop(StopKind::SurfaceStop, x.into(), 35.0)?;
        }
        let stops: Vec<_> = city.transit.stops().keys().copied().collect();
        let line = city.transit.create_line(TransitMode::Bus, "Market Street");
        let line = line.ok_or("no name for a line")?;
        city.do_set_line_stops(line, &stops)?;
        if charter {
            use crate::transit::{Cohort, Leg};
            use prism_domain::transit::Direction;
            city.papers.map.scenario_id = Some(crate::goals::MARKET_STREET_ID.to_owned());
            city.papers.speed = 0.0;
            let &[first, second, ..] = stops.as_slice() else {
                return Err("the charter has no bus stops".into());
            };
            // This is opening demand, not a scripted arrival or a credit to the ledger.
            // Passengers can abandon the queue under the usual timetable rules.
            let destination = city
                .stop_roads(city.transit.stops()[&second].cell)
                .first()
                .copied()
                .ok_or("the shift workers' destination has no street")?;
            let queued = city.transit.queue(Cohort {
                name: "market-shift-workers".into(),
                trip: "market-shift-trip".into(),
                weight: 4.0,
                leg: Leg {
                    line,
                    direction: Direction::Forward,
                    boarding: first,
                    alighting: second,
                },
                transfers: Vec::new(),
                destination,
                waiting_since: 0,
                paid: None,
                transfer_since: None,
            });
            if !queued {
                return Err("the charter's shift workers could not queue".into());
            }
        } else {
            city.transit.set_enabled(line, true, city.tick);
            for _ in 0..LIVING_CITY_TICKS {
                city.step()?;
            }
        }
        Ok(city)
    }

    /// Fills all lots with buildings and lets people move in, as if they had always been
    /// there. For cities to begin or to measure with.
    pub fn settle(&mut self, population: f64) -> Result<(), BrokenScenario> {
        self.build_all_lots()?;
        self.households.arrive(population as u32, self.tick);
        self.look_around();
        Ok(())
    }

    /// Puts the smallest building on every lot, as if it had always been there.
    fn build_all_lots(&mut self) -> Result<(), BrokenScenario> {
        for lot in self.plots.lots() {
            let definition = self
                .definitions
                .buildings()
                .iter()
                .find(|it| it.zone == lot.zone);
            let building = LotBuilding {
                definition: definition.copied().ok_or("no building for a zone")?,
                status: LotBuildingStatus::Occupied,
                construction_started_tick: 0,
                completion_tick: 0,
                commissioning_required: false,
                terms: ProjectTerms::default(),
            };
            self.buildings.put(lot.cell, building);
        }
        Ok(self.survey_parcels()?)
    }
}

fn saved_preset(preset: Preset) -> WorldFormPreset {
    match preset {
        Preset::Plain => WorldFormPreset::Plain,
        Preset::RiverValley => WorldFormPreset::RiverValley,
        Preset::Basin => WorldFormPreset::Basin,
        Preset::RollingUplands => WorldFormPreset::RollingUplands,
        Preset::RidgeEdge => WorldFormPreset::RidgeEdge,
        Preset::CoastalLowland => WorldFormPreset::CoastalLowland,
    }
}

fn saved_geography(geography: &Geography) -> GeographySnapshot {
    let mut entities: Vec<GeographyEntity> = Vec::with_capacity(geography.kind.len());
    for (at, &kind) in geography.kind.iter().enumerate() {
        let ordinal = geography.ordinal[at];
        let parent = usize::try_from(geography.parent[at]).ok();
        let parent = parent.map(|parent| &entities[parent]);
        let (kind, name) = match kind {
            Kind::Region => (GeographyKind::Region, "region"),
            Kind::Municipality => (GeographyKind::Municipality, "municipality"),
            Kind::District => (GeographyKind::District, "district"),
            Kind::Neighborhood => (GeographyKind::Neighborhood, "neighborhood"),
            Kind::Block => (GeographyKind::Block, "block"),
        };
        let points = geography.point_starts[at] as usize..geography.point_starts[at + 1] as usize;
        let points = geography.points[points].iter();
        let entity = GeographyEntity {
            id: parent.map_or("region:0".to_owned(), |parent| {
                format!("{name}:{}:{ordinal:03}", parent.id)
            }),
            kind,
            parent_id: parent.map(|parent| parent.id.clone()),
            boundary: Polygon2 {
                points: points.map(|it| Vec2 { x: it.x, y: it.y }).collect(),
            },
            name: None,
            sort_key: parent.map_or(".000".to_owned(), |parent| {
                format!("{}.{ordinal:03}", parent.sort_key)
            }),
        };
        entities.push(entity);
    }
    GeographySnapshot { entities }
}
