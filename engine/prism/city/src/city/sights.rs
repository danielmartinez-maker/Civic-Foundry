//! What players can find out about a place. Nothing here changes the city.

use prism_domain::buildings::LotBuildingStatus;
use prism_domain::parking::CurbRule;
use prism_domain::world::types::Biome;
use prism_world::climate::{LocalHeat, Weather};
use prism_world::detention::{DetentionPreview, DetentionRefusal, DetentionTest};
use prism_world::flood::{FloodTotals, Storm};
use prism_world::green::{Barrier, GreenCorridor};
use prism_world::soil::SoilClass;
use prism_world::terrain::{SurfaceWater, Vegetation};

use super::{City, cooling_demand};
use crate::congestion::Congestion;
use crate::heat_waves::HeatWave;
use crate::signals::Control;
use crate::travel::journeys::is_gentle;
use crate::weather::wetness;
use crate::zones::ZoneKind;
use prism_world::js_math::round;

/// How warm it is in a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heat {
    pub weather: Weather,
    /// From 0, dry, to 1, a storm.
    pub wetness: f64,
    pub local: LocalHeat,
}

/// The average of the carriageways that leave a cell. All 0 if there are none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flow {
    pub weighted_vehicles: f64,
    pub congestion: f64,
    pub cells_per_second: f64,
}

/// How a junction works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JunctionView {
    pub control: Control,
    /// Whether cars have to wait for people who cross now.
    pub is_crossed: bool,
}

/// How many streets lead to a stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Approaches {
    /// Those that everyone can use.
    pub gentle: usize,
    pub all: usize,
}

impl City {
    pub(super) fn is_built_on(&self, cell: usize) -> bool {
        let building = self.buildings.on_lots().get(&cell);
        building.is_some_and(|it| it.status == LotBuildingStatus::Occupied)
    }

    /// The weather at sea level, and how wet it is, from 0, dry, to 1, a storm.
    pub fn weather(&self) -> (Weather, f64) {
        self.weather_at(self.tick)
    }

    fn weather_at(&self, tick: u64) -> (Weather, f64) {
        let climate = self.world.climate();
        let wetness = wetness(climate.seed, tick);
        let mut weather = climate
            .weather(tick as f64, wetness)
            .expect("ticks are whole and wetness is a share");
        if let Some(wave) = HeatWave::at(self.fate(), tick) {
            let warmed = weather.reference_temperature + wave.degrees;
            weather.reference_temperature = round(warmed * 10.0) / 10.0;
        }
        (weather, wetness)
    }

    pub fn heat(&self, cell: usize) -> Heat {
        self.heat_at(cell, self.tick)
    }

    /// How warm it would be at some tick if nothing was built until then.
    pub fn heat_at(&self, cell: usize, tick: u64) -> Heat {
        let (weather, wetness) = self.weather_at(tick);
        Heat {
            weather,
            wetness,
            local: self.local_heat(cell, weather.reference_temperature),
        }
    }

    pub(super) fn local_heat(&self, cell: usize, reference_temperature: f64) -> LocalHeat {
        let is_developed = |near| self.is_built_on(near) || self.roads.cells()[near].is_some();
        let mut heat = self
            .world
            .heat_at(cell, reference_temperature, is_developed);
        let shade = self.shade_of_now(cell);
        heat.cover_offset -= shade;
        heat.air_temperature -= shade;
        heat
    }

    pub fn green_corridor(&self, cell: usize) -> GreenCorridor {
        self.world.green_corridor_at(cell, |near| {
            if self.roads.cells()[near].is_some() {
                Some(Barrier::Road)
            } else {
                self.is_built_on(near).then_some(Barrier::Building)
            }
        })
    }

    /// What covers the ground, as in the first saves.
    pub fn biome(&self, cell: usize) -> Biome {
        if let Some(biome) = self.papers.map.old_biome(cell) {
            return biome;
        }
        let terrain = self.world.terrain();
        if terrain.surface_water[cell] != SurfaceWater::None as u8 {
            Biome::Water
        } else if terrain.buildable[cell] == 0 && terrain.soil[cell] == SoilClass::Rock as u8 {
            Biome::Rock
        } else if terrain.vegetation[cell] == Vegetation::Forest as u8 {
            Biome::Forest
        } else {
            Biome::Grass
        }
    }

    /// The traffic that leaves a road cell.
    pub fn flow(&self, cell: usize) -> Flow {
        let junction = self.network.junction_at(cell);
        let ways = junction.map_or(&[][..], |at| self.network.leaving(at));
        if ways.is_empty() {
            return Flow::default();
        }
        let streets = self.traffic.streets();
        let average = |of: fn(&Congestion) -> f64| {
            let sum = ways.iter().fold(0.0, |sum, &way| sum + of(&streets[way]));
            sum / ways.len() as f64
        };
        Flow {
            weighted_vehicles: average(|it| it.weighted_vehicles),
            congestion: average(|it| it.congestion),
            cells_per_second: average(|it| it.cells_per_second),
        }
    }

    /// `None` where fewer than three streets meet.
    pub fn junction(&self, cell: usize) -> Option<JunctionView> {
        let at = self.network.junction_at(cell)?;
        (self.network.leaving(at).len() >= 3).then(|| JunctionView {
            control: self.junctions.control(&self.network, at),
            is_crossed: self.travel.crossings(self.tick).any(|it| it == cell),
        })
    }

    /// What the player chose for the kerb of a road cell.
    pub fn curb_rule(&self, cell: usize) -> Option<CurbRule> {
        self.parking
            .chosen_rule(cell, self.world.terrain().grid.width)
    }

    /// The road cells beside a stop, in order of their names.
    pub fn stop_roads(&self, stop: usize) -> Vec<usize> {
        let sides = self.world.terrain().grid.sides(stop);
        let roads = sides.filter(|&side| self.network.junction_at(side).is_some());
        let mut roads: Vec<_> = roads.collect();
        roads.sort_by_cached_key(|&road| self.network.node_name(road));
        roads
    }

    pub fn stop_approaches(&self, stop: usize) -> Approaches {
        let terrain = self.world.terrain();
        let roads = self.stop_roads(stop);
        let gentle = roads.iter().filter(|&&road| is_gentle(terrain, stop, road));
        Approaches {
            gentle: gentle.count(),
            all: roads.len(),
        }
    }
}

/// The largest map on which storms are compared.
const LARGEST_STORM_MAP: usize = 20_000;

/// Heavy rain in whole millimeters and hours, and how much of a cell would be sealed, in
/// percent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StormTest {
    pub rainfall_mm: f64,
    pub hours: f64,
    pub sealed_percent: f64,
}

/// What a storm does with some of a cell sealed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StormReading {
    pub sealed_percent: f64,
    /// In the cell.
    pub depth_meters: f64,
    /// On the whole map.
    pub totals: FloodTotals,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StormRefusal {
    OutsideMap,
    MapTooLarge,
    OpenWater,
    Input,
}

impl City {
    /// How much power the building in use in a cell needs for cooling at some temperature.
    /// `None` if there is none that cools.
    pub fn cooling_for(&self, cell: usize, celsius: f64) -> Option<f64> {
        let building = self.buildings.on_lots().get(&cell);
        let building = building.filter(|it| it.status == LotBuildingStatus::Occupied)?;
        let definition = building.definition;
        (definition.zone != ZoneKind::Industrial).then(|| cooling_demand(definition, celsius))
    }

    /// Preview the same storm with current sealing, with and without one dry basin.
    pub fn compare_detention(
        &self,
        x: f64,
        y: f64,
        test: DetentionTest,
    ) -> Result<DetentionPreview, DetentionRefusal> {
        self.world.preview_detention(x, y, test, |cell| {
            self.roads.cells()[cell].is_some() || self.is_built_on(cell)
        })
    }

    /// The same storm on the city as it is, and with a cell sealed as proposed.
    pub fn compare_storms(
        &self,
        x: f64,
        y: f64,
        test: StormTest,
    ) -> Result<[StormReading; 2], StormRefusal> {
        let terrain = self.world.terrain();
        let cell = terrain.grid.cell_at(x, y);
        let cell = cell.ok_or(StormRefusal::OutsideMap)?;
        if terrain.grid.len() > LARGEST_STORM_MAP {
            return Err(StormRefusal::MapTooLarge);
        }
        if terrain.surface_water[cell] != SurfaceWater::None as u8 {
            return Err(StormRefusal::OpenWater);
        }
        let is_whole = |value: f64, least: f64, most: f64| {
            value.fract() == 0.0 && (least..=most).contains(&value)
        };
        if !is_whole(test.rainfall_mm, 0.0, 300.0)
            || !is_whole(test.hours, 1.0, 24.0)
            || !is_whole(test.sealed_percent, 0.0, 100.0)
        {
            return Err(StormRefusal::Input);
        }
        let storm = Storm {
            rainfall_mm: test.rainfall_mm,
            duration_hours: test.hours,
            saturation_factor: 1.0,
        };
        let is_sealed = |cell: usize| self.roads.cells()[cell].is_some() || self.is_built_on(cell);
        let mut sealed: Vec<_> = (0..terrain.grid.len())
            .map(|cell| f64::from(u8::from(is_sealed(cell))))
            .collect();
        let mut run = |percent: f64| {
            sealed[cell] = percent / 100.0;
            let flood = self.world.flood(storm, Some(&sealed));
            let flood = flood.expect("the storm and the map are valid");
            StormReading {
                sealed_percent: percent,
                depth_meters: flood.depth_meters[cell],
                totals: flood.totals,
            }
        };
        let now = if is_sealed(cell) { 100.0 } else { 0.0 };
        Ok([run(now), run(test.sealed_percent)])
    }
}
