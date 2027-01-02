//! What power stations and water plants did when they were last looked at. Saves do not
//! have it.

use super::City;
use crate::power::{PowerLines, Station};
use crate::sewage::{PlantSewage, SewagePass};
use crate::utilities::{UtilityKind, WATER_CAPACITY};
use crate::water::{BuildingWater, PlantWater, SourceKind, WaterPass};

/// Changes with roads and utilities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Layout {
    road_revision: u64,
    utilities: usize,
}

/// Something that was true at a tick.
#[derive(Clone, Debug, PartialEq)]
struct Past<T> {
    tick: u64,
    layout: Layout,
    pass: T,
}

/// `None` until they run for the first time.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Passes {
    /// In order of their names.
    stations: Option<Past<Vec<Station>>>,
    lines: PowerLines,
    water: Option<Past<WaterPass>>,
    sewage: Option<SewagePass>,
}

/// What the waterworks did when water last flowed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Waterworks {
    pub production: u64,
    pub count: usize,
    /// Those that take water from the map, and those that need none.
    pub at_water: usize,
    pub as_rated: usize,
    /// Those without a road.
    pub offline: usize,
}

/// How a water plant did, and what it holds now.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantView<'a> {
    pub stored_water: u64,
    pub queued_sewage: u64,
    /// The tick when water last flowed, if the plant was there.
    pub water: Option<(u64, &'a PlantWater)>,
    pub sewage: Option<&'a PlantSewage>,
}

/// How plants at the same lake or river shared its water.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceShare {
    pub kind: SourceKind,
    pub yield_units: u64,
    /// Amount withheld from the source budget, in the recorded pass.
    pub reserved_units: u64,
    pub used_units: u64,
    /// Plants beside roads.
    pub pumps: usize,
    /// What was left when it was this plant's turn.
    pub available_units: u64,
    pub pump_limit_units: u64,
}

impl SourceShare {
    /// Whether the plant is too high above the water to pump as much as it could.
    pub fn is_high(&self) -> bool {
        self.pump_limit_units < WATER_CAPACITY
    }

    pub fn is_short(&self) -> bool {
        self.available_units < self.pump_limit_units
    }
}

impl City {
    fn layout(&self) -> Layout {
        Layout {
            road_revision: self.roads.revision(),
            utilities: self.utilities.list().len(),
        }
    }

    fn past<T>(&self, pass: T) -> Past<T> {
        Past {
            tick: self.tick,
            layout: self.layout(),
            pass,
        }
    }

    pub(super) fn remember_stations(&mut self, stations: Vec<Station>, lines: PowerLines) {
        self.passes.lines = lines;
        self.passes.stations = Some(self.past(stations));
    }

    /// What power lines carried in the last pass. Nothing after a load.
    pub fn power_lines(&self) -> &PowerLines {
        &self.passes.lines
    }

    /// Committed last-pass tick, treated effluent and units returned to tanks. Not saved.
    pub fn water_reuse_reading(&self) -> Option<(u64, u64, u64)> {
        let water = self.passes.water.as_ref()?;
        let sewage = self.passes.sewage.as_ref()?;
        let reclaimed = sewage
            .facilities
            .iter()
            .map(|plant| plant.reclaimed_units)
            .sum();
        Some((water.tick, sewage.treated_units, reclaimed))
    }

    /// In order of their names, whatever changed since.
    pub(super) fn last_stations(&self) -> &[Station] {
        self.passes.stations.as_ref().map_or(&[], |past| &past.pass)
    }

    /// As `last_stations`, for water plants.
    pub(super) fn last_plants(&self) -> &[PlantWater] {
        let past = self.passes.water.as_ref();
        past.map_or(&[], |past| &past.pass.facilities)
    }

    /// What water pipes did in the last pass. `None` until water flows after a load.
    pub fn last_water(&self) -> Option<&WaterPass> {
        self.passes.water.as_ref().map(|past| &past.pass)
    }

    /// Until power is shared out again, nobody knows how stations do.
    pub(super) fn forget_stations(&mut self) {
        self.passes.stations = None;
        self.passes.lines = PowerLines::default();
    }

    pub(super) fn remember_water(&mut self, water: WaterPass, sewage: SewagePass) {
        self.passes.water = Some(self.past(water));
        self.passes.sewage = Some(sewage);
    }

    /// `None` until water flows for the first time after a load.
    pub fn waterworks(&self) -> Option<Waterworks> {
        let water = &self.passes.water.as_ref()?.pass;
        let mut works = Waterworks {
            production: water.production_units,
            count: water.facilities.len(),
            ..Waterworks::default()
        };
        for plant in &water.facilities {
            *if !plant.connected {
                &mut works.offline
            } else if plant.intake.is_some() {
                &mut works.at_water
            } else {
                &mut works.as_rated
            } += 1;
        }
        Some(works)
    }

    /// How a power station did, and at which tick. `None` if that is not known for the
    /// roads and utilities that are there now.
    pub fn station(&self, name: &str) -> Option<(u64, &Station)> {
        let past = self.passes.stations.as_ref()?;
        let mut stations = past.pass.iter();
        let station = stations.find(|it| it.facility_id == name)?;
        (past.layout == self.layout()).then_some((past.tick, station))
    }

    /// `None` if there is no water plant with that name.
    pub fn plant(&self, name: &str) -> Option<PlantView<'_>> {
        let plants = self.utilities.of_kind(UtilityKind::Water);
        let plant = plants.into_iter().find(|it| it.id == name)?;
        let water = self.passes.water.as_ref().and_then(|past| {
            let mut plants = past.pass.facilities.iter();
            let water = plants.find(|it| it.facility_id == name)?;
            Some((past.tick, water))
        });
        let sewage = self.passes.sewage.as_ref();
        let sewage = sewage.and_then(|pass| {
            let mut plants = pass.facilities.iter();
            plants.find(|it| it.facility_id == name)
        });
        Some(PlantView {
            stored_water: plant.stored_water,
            queued_sewage: plant.queued_sewage,
            water,
            sewage,
        })
    }

    /// How a plant shared its lake or river. `None` if it does not use any.
    pub fn source_share(&self, name: &str) -> Option<SourceShare> {
        let plants = &self.passes.water.as_ref()?.pass.facilities;
        let at = plants.iter().position(|it| it.facility_id == name)?;
        let intake = plants[at].intake?;
        let peers = plants.iter().enumerate().filter(|(_, it)| {
            let source = it.intake.map(|it| it.cell);
            it.connected && source == Some(intake.cell)
        });
        let mut share = SourceShare {
            kind: intake.kind,
            yield_units: intake.source_yield_units,
            reserved_units: intake.reserved_units,
            used_units: 0,
            pumps: 0,
            available_units: intake.source_yield_units,
            pump_limit_units: intake.pump_limit_units,
        };
        for (peer, plant) in peers {
            share.used_units += plant.intake_units();
            share.pumps += 1;
            if peer < at {
                share.available_units -= plant.intake_units();
            }
        }
        Some(share)
    }

    /// The water that each building got when it last flowed.
    pub(super) fn water_readings(&self) -> &[BuildingWater] {
        let past = self.passes.water.as_ref();
        past.map_or(&[], |past| &past.pass.buildings)
    }

    /// The water that the building in a cell got, and when. `None` if that is not known
    /// for the roads and utilities that are there now.
    pub fn water_meter(&self, cell: usize) -> Option<(u64, BuildingWater)> {
        let past = self.passes.water.as_ref()?;
        let mut buildings = past.pass.buildings.iter();
        let water = buildings.find(|it| it.cell == cell)?;
        (past.layout == self.layout()).then_some((past.tick, *water))
    }

    /// The sewage that each building sent when it last flowed.
    pub(super) fn sewage_readings(&self) -> &[crate::sewage::BuildingSewage] {
        self.passes
            .sewage
            .as_ref()
            .map_or(&[], |pass| pass.buildings.as_slice())
    }

    /// The sewage that the building in a cell sent, and when. `None` if that is not known
    /// for the roads and utilities that are there now.
    pub fn sewage_meter(&self, cell: usize) -> Option<(u64, crate::sewage::BuildingSewage)> {
        let past = self.passes.water.as_ref()?;
        let sewage = self.passes.sewage.as_ref()?;
        let mut buildings = sewage.buildings.iter();
        let reading = buildings.find(|it| it.cell == cell)?;
        (past.layout == self.layout()).then_some((past.tick, *reading))
    }
}
