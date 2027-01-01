//! Everything that service vehicles do outside: calls, the emergencies behind them, and
//! waste.

use crate::Invalid;
use std::collections::{HashMap, HashSet};

use prism_domain::cadastre::id_order::id_key;
use prism_domain::cadastre::types::WorldPoint;
use prism_domain::compat::city_save::{SavedCallStatus, SavedDuty, SavedFieldServices};
use prism_domain::world::import::WorldMirror;
use prism_domain::world::types::GeographyKind;
use prism_world::drainage::Grid;

use crate::buildings::Buildings;
use crate::calls::{Call, CallKind, Calls, CrashSite};
use crate::collection::Collection;
use crate::coverage::Streets;
use crate::ecs::{Shared, Workers};
use crate::emergencies::{Course, Emergencies, EmergencyKind};
use crate::junctions::Junctions;
use crate::lots::{lot_cell, lot_id};
use crate::network::Network;
use crate::obstructions::{Crash, Obstructions};
use crate::responders::{Event, Progress, Responders, scene_ticks, vehicle_name};
use crate::service_demand::Site;
use crate::services::Services;

/// What names in a save refer to.
pub(crate) struct Places<'a> {
    pub grid: &'a Grid,
    pub network: &'a Network,
    pub services: &'a Services,
}

impl Places<'_> {
    /// The cell of a road, which may be gone.
    pub fn node(&self, name: &str) -> Option<usize> {
        self.network.node_cell(name)
    }

    pub fn building(&self, name: &str) -> Option<usize> {
        lot_cell(name.strip_prefix("building:")?, self.grid)
    }

    pub fn building_name(&self, cell: usize) -> String {
        format!("building:{}", lot_id(cell, self.grid.width))
    }

    pub fn facility(&self, name: &str) -> Option<usize> {
        self.services.find(name)
    }

    pub fn facility_name(&self, at: usize) -> String {
        self.services.list()[at].id.clone()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldServices {
    pub(crate) calls: Calls,
    pub(crate) responders: Responders,
    pub(crate) emergencies: Emergencies,
    pub(crate) collection: Collection,
    pub(crate) districts: Shared<Districts>,
    /// Calls for fires in old saves that had nothing left to save. They end with
    /// the first step.
    lost_calls: Vec<String>,
}

impl FieldServices {
    /// The name of the district that a cell is in.
    pub fn district_at(&self, cell: usize) -> Option<&str> {
        let district = self.districts.by_cell[cell]?;
        Some(&self.districts.names[district])
    }

    /// The district players see, from 1, and the name the map uses.
    pub fn district_named(&self, cell: usize) -> Option<(usize, &str)> {
        let district = self.districts.by_cell[cell]?;
        Some((district + 1, &self.districts.names[district]))
    }

    pub(crate) fn load(
        saved: SavedFieldServices,
        places: &Places,
        buildings: &Buildings,
        mirror: &WorldMirror,
    ) -> Result<Self, Invalid> {
        let calls = Calls::load(saved.jobs, saved.next_job_id, places)?;
        let emergencies = Emergencies::load(
            saved.incidents,
            saved.next_incident_id,
            saved.incident_outcomes,
            saved.incident_rng_state,
            places,
        )?;
        let mut field_services = Self {
            responders: Responders::load(saved.vehicles, places)?,
            collection: Collection::load(saved.waste, places)?,
            lost_calls: emergencies.lost_calls(),
            districts: Districts::of(places.grid, mirror).into(),
            calls,
            emergencies,
        };
        // Older versions kept the names of vehicles that were sold.
        field_services.forget_vehicles(places.services);
        if field_services.is_consistent(buildings) {
            Ok(field_services)
        } else {
            Err(Invalid("field services"))
        }
    }

    /// Lets calls forget the vehicles that facilities could have and do not.
    fn forget_vehicles(&mut self, services: &Services) {
        self.calls.forget_vehicles(|name| {
            let mut facilities = services.list().iter();
            facilities.any(|it| {
                (it.vehicles + 1..=*it.fleet_sizes().end())
                    .any(|number| name == vehicle_name(&it.id, number))
            })
        });
    }

    /// Gives a facility the vehicles that it has now. Those that go must be at home.
    pub(crate) fn follow_fleet(&mut self, services: &Services, facility: usize) {
        self.responders.sync_facility(services, facility);
        self.forget_vehicles(services);
    }

    fn is_consistent(&self, buildings: &Buildings) -> bool {
        let calls = self.calls.all();
        let responders = self.responders.list();
        let vehicles: HashSet<_> = responders.iter().map(|vehicle| &vehicle.name).collect();
        let is_built = |cell| buildings.on_lots().contains_key(&cell);
        let is_held_well = responders.iter().all(|vehicle| {
            let Some(name) = &vehicle.call else {
                return true;
            };
            let call = self.calls.get(name);
            call.is_some_and(|call| call.status != SavedCallStatus::Completed)
        });
        let mut on_calls = calls.iter();
        is_held_well
            && on_calls.all(|call| {
                let vehicle = call.response.vehicle.as_ref();
                is_built(call.building) && vehicle.is_none_or(|name| vehicles.contains(name))
            })
            && self.emergencies.fit(&calls)
            && self.emergencies.buildings().all(is_built)
            && self.collection.buildings().all(is_built)
            && self
                .collection
                .known_calls()
                .all(|name| self.calls.named(name).is_some())
    }

    pub(crate) fn saved(&self, places: &Places) -> SavedFieldServices {
        let (jobs, next_job_id) = self.calls.saved(places);
        let (incidents, next_incident_id) = self.emergencies.saved(places);
        SavedFieldServices {
            jobs,
            next_job_id,
            vehicles: self.responders.saved(places),
            incidents,
            incident_outcomes: self.emergencies.endings(),
            incident_rng_state: self.emergencies.random_state(),
            next_incident_id,
            waste: self.collection.saved(places),
        }
    }

    pub fn calls(&self) -> &Calls {
        &self.calls
    }

    pub fn responders(&self) -> &Responders {
        &self.responders
    }

    pub fn emergencies(&self) -> &Emergencies {
        &self.emergencies
    }

    pub fn collection(&self) -> &Collection {
        &self.collection
    }

    /// Moves vehicles on by a tick, with everything that follows.
    pub(crate) fn step(
        &mut self,
        (cores, streets): (&Workers, Streets),
        junctions: &mut Junctions,
        services: &mut Services,
        course: Course<impl Fn(usize) -> bool>,
        obstructions: &mut Obstructions,
        tick: u64,
    ) {
        self.responders.sync(services);
        for call in std::mem::take(&mut self.lost_calls) {
            self.call_off(&call, streets, junctions, tick);
        }
        let effects = obstructions.effects(streets.network, tick);
        let calls = &self.calls;
        let events =
            self.responders
                .step((cores, streets), junctions, services, calls, &effects, tick);
        for event in &events {
            self.calls.apply(event, tick);
        }
        for event in &events {
            self.follow_up(event, services, obstructions, tick);
        }
        self.collection.advance(&self.calls, services, tick);
        let calls = &mut self.calls;
        let grid = &streets.grid;
        let ended = self.emergencies.advance(course, calls, grid, tick);
        for call in ended.lost {
            self.call_off(&call, streets, junctions, tick);
        }
        for call in ended.put_out {
            self.recall(&call, streets, junctions);
            self.calls.finish(&call, tick);
        }
    }

    /// Takes patients in, and clears the street of a crash sooner with help there.
    fn follow_up(
        &self,
        event: &Event,
        services: &mut Services,
        obstructions: &mut Obstructions,
        tick: u64,
    ) {
        let Some(call) = self.calls.get(&event.call) else {
            return;
        };
        match (event.progress, call.status, &call.crash) {
            (Progress::Arrived, SavedCallStatus::Servicing, Some(site)) => {
                let ticks = scene_ticks(services, event.facility, call).unsigned_abs();
                obstructions.end_by(&site.crash, tick + ticks);
            }
            (Progress::Completed, SavedCallStatus::Completed, _)
                if call.kind == CallKind::Medical =>
            {
                services.admit_from_ambulance(event.facility, tick, call.severity);
            }
            _ => {}
        }
    }

    /// Sends help to a crash, in the name of the nearest building in use. Without any,
    /// nobody comes.
    pub(crate) fn report_crash(&mut self, crash: Crash, sites: &[Site], grid: &Grid, tick: u64) {
        let Crash { severity, site } = crash;
        let kind = match severity.call() {
            CallKind::Police => EmergencyKind::Police,
            CallKind::Fire | CallKind::Medical | CallKind::Garbage => EmergencyKind::Medical,
        };
        let [x, y] = position(grid, site.anchor);
        let distance = |cell: usize| {
            let [to_x, to_y] = position(grid, cell);
            to_x.abs_diff(x) + to_y.abs_diff(y)
        };
        let cells = sites.iter().map(|site| site.cell);
        let nearest = cells.min_by_key(|&cell| (distance(cell), lot_id(cell, grid.width)));
        match nearest {
            Some(building) => {
                let (emergencies, calls) = (&mut self.emergencies, &mut self.calls);
                emergencies.start(kind, building, severity.share(), Some(site), calls, tick);
            }
            None => self.emergencies.miss(kind),
        }
    }

    /// Calls for help at a building and returns the name of the emergency, unless one of
    /// this kind is open there.
    pub(crate) fn report(
        &mut self,
        kind: EmergencyKind,
        building: usize,
        severity: f64,
        tick: u64,
    ) -> Option<String> {
        let (emergencies, calls) = (&mut self.emergencies, &mut self.calls);
        let is_new = !emergencies.is_at(kind, building);
        is_new.then(|| emergencies.start(kind, building, severity, None, calls, tick))
    }

    /// Whether the crashes that calls are for are known, and each has one open call.
    /// The street of one can be gone once helpers are on their way home.
    pub(crate) fn fits(&self, obstructions: &Obstructions, network: &Network) -> bool {
        let is_driving_there = |call: &Call| {
            let responders = self.responders.list().iter();
            responders
                .filter(|vehicle| vehicle.call.as_ref() == Some(&call.name))
                .any(|vehicle| matches!(vehicle.duty, SavedDuty::Outbound | SavedDuty::Servicing))
        };
        let mut open = HashSet::new();
        self.emergencies.all().into_iter().all(|emergency| {
            let call = self.calls.get(&emergency.call);
            let Some((site, call)) = emergency.crash.as_ref().zip(call) else {
                return true;
            };
            let is_known = obstructions.has_crash(site, call.kind);
            let is_open = self.calls.is_open(&call.name);
            let is_served = is_driving_there(call);
            if is_open && !open.insert(&site.crash) || !is_open && is_served {
                return false;
            }
            if call.status == SavedCallStatus::Returning && !is_served {
                return is_known || obstructions.get(&site.crash).is_none();
            }
            let has_road = network.junction_at(site.anchor).is_some();
            let is_over = emergency.is_over && !is_open;
            is_over || is_known && has_road
        })
    }

    /// Calls off help for crashes that are forgotten, or whose street is gone. Returns
    /// the calls.
    pub(crate) fn forget_crashes(
        &mut self,
        obstructions: &Obstructions,
        streets: Streets,
        junctions: &mut Junctions,
        tick: u64,
    ) -> Vec<String> {
        let is_there = |site: &CrashSite| {
            let crash = obstructions.get(&site.crash);
            crash.is_some_and(|crash| crash.segment_id == site.segment)
                && streets.network.segment_way(&site.segment).is_some()
        };
        let cut_off = self.calls.open_if(|call| {
            let site = call.crash.as_ref();
            call.status != SavedCallStatus::Returning && site.is_some_and(|site| !is_there(site))
        });
        let cut_off: Vec<_> = cut_off.iter().map(|call| call.name.clone()).collect();
        for call in &cut_off {
            self.call_off(call, streets, junctions, tick);
        }
        cut_off
    }

    /// Ends a call without success and calls its vehicle back.
    fn call_off(&mut self, name: &str, streets: Streets, junctions: &mut Junctions, tick: u64) {
        if self.calls.is_open(name) {
            self.recall(name, streets, junctions);
            self.calls.cancel(name, tick);
        }
    }

    /// Whether a call is for a fire that is not over.
    pub(crate) fn is_burning(&self, call: &str) -> bool {
        self.emergencies.is_burning(call)
    }

    /// Sends the vehicle that answers a call back, if there is one.
    fn recall(&mut self, name: &str, streets: Streets, junctions: &mut Junctions) {
        let vehicle = self.calls.get(name).and_then(|call| {
            let vehicle = &call.response.vehicle;
            vehicle.clone()
        });
        if let Some(vehicle) = vehicle {
            self.responders.recall(&vehicle, streets, junctions);
        }
    }

    /// Settles what a change of the roads does to calls and vehicles.
    pub(crate) fn follow_roads(
        &mut self,
        obstructions: &Obstructions,
        streets: Streets,
        junctions: &mut Junctions,
        tick: u64,
    ) {
        for call in &self.forget_crashes(obstructions, streets, junctions, tick) {
            self.emergencies.fail_call(call, tick);
        }

        let mut unreachable = self.responders.repair(streets, junctions);
        unreachable.sort_by_cached_key(|call| id_key(call));
        for name in unreachable {
            if !self.calls.is_open(&name) {
                continue;
            }
            let call = self.calls.get(&name);
            if call.is_some_and(|call| call.crash.is_some()) {
                self.calls.cancel(&name, tick);
                self.emergencies.fail_call(&name, tick);
            } else {
                self.calls.reopen(&name, tick);
            }
        }
    }

    /// Forgets a facility that no call names, with its vehicles, which are at home.
    pub(crate) fn forget_facility(&mut self, gone: usize) {
        self.responders.forget_facility(gone);
        self.calls.forget_facility(gone);
    }

    /// Forgets everything about a building that is gone.
    pub(crate) fn forget_building(&mut self, building: usize, junctions: &mut Junctions) {
        let calls = self.calls.forget_building(building);
        self.responders.drop_calls(&calls, junctions);
        self.emergencies.forget_building(building, &calls);
        self.collection.forget_building(building, &calls);
    }
}

/// Column and row.
fn position(grid: &Grid, cell: usize) -> [usize; 2] {
    [cell % grid.width, cell / grid.width]
}

/// Which district each cell belongs to.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Districts {
    /// In their order.
    pub names: Vec<String>,
    /// Positions in `names`, by cell.
    pub by_cell: Vec<Option<usize>>,
}

impl Districts {
    /// Goes by the middle of a cell. At a border, it is in the district whose name
    /// comes first.
    fn of(grid: &Grid, mirror: &WorldMirror) -> Self {
        let places = mirror.snapshot().geography.entities.iter();
        let districts = places.filter(|place| place.kind == GeographyKind::District);
        let names: Vec<_> = districts.map(|place| place.id.clone()).collect();
        let numbers = names.iter().enumerate();
        let numbers: HashMap<_, _> = numbers.map(|(at, name)| (name, at)).collect();
        let district = |cell: usize| {
            let middle = WorldPoint {
                x: (cell % grid.width) as f64 + 0.5,
                y: (cell / grid.width) as f64 + 0.5,
            };
            let place = mirror.geography_at(middle, Some(GeographyKind::District))?;
            numbers.get(&place.id).copied()
        };
        let by_cell = (0..grid.len()).map(district).collect();
        Self { names, by_cell }
    }
}
