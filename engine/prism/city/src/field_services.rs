//! Everything that service vehicles do outside: calls, the emergencies behind them,
//! and waste. From `runLegacyV7Tick` in `LegacySimulationCoreBase.ts` and the crash
//! responses in `SimulationCoreBase.ts`.

use std::collections::{HashMap, HashSet};

use prism_domain::cadastre::id_order::id_key;
use prism_domain::cadastre::types::WorldPoint;
use prism_domain::compat::city_save::{SavedCallStatus, SavedFieldServices};
use prism_domain::world::import::WorldMirror;
use prism_domain::world::types::GeographyKind;
use prism_world::drainage::Grid;
use serde::Serialize;

use crate::buildings::Buildings;
use crate::calls::{CallKind, Calls};
use crate::collection::Collection;
use crate::coverage::Streets;
use crate::emergencies::Emergencies;
use crate::junctions::Junctions;
use crate::lots::{lot_cell, lot_id};
use crate::network::Network;
use crate::records::InvalidRecords;
use crate::responders::{Event, Progress, Responders, scene_ticks};
use crate::services::Services;

/// Something refers to a call, vehicle, building or street that is not there, or two
/// things share a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidFieldServices;

impl From<InvalidRecords> for InvalidFieldServices {
    fn from(_: InvalidRecords) -> Self {
        Self
    }
}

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

/// A crash whose first helpers have arrived.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttendedCrash {
    pub crash: String,
    /// The street is clear again at this tick, or sooner.
    pub cleared_at: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldServices {
    pub(crate) calls: Calls,
    pub(crate) responders: Responders,
    pub(crate) emergencies: Emergencies,
    pub(crate) collection: Collection,
    pub(crate) districts: Districts,
    /// Calls for fires in old saves that had nothing left to save. They end with
    /// the first step.
    lost_calls: Vec<String>,
}

impl FieldServices {
    pub(crate) fn load(
        saved: SavedFieldServices,
        places: &Places,
        buildings: &Buildings,
        mirror: &WorldMirror,
    ) -> Result<Self, InvalidFieldServices> {
        let calls = Calls::load(saved.jobs, saved.next_job_id, places)?;
        let emergencies = Emergencies::load(
            saved.incidents,
            saved.next_incident_id,
            saved.incident_outcomes,
            saved.incident_rng_state,
            places,
        )?;
        let field_services = Self {
            responders: Responders::load(saved.vehicles, places)?,
            collection: Collection::load(saved.waste, places)?,
            lost_calls: emergencies.lost_calls(),
            districts: Districts::of(places.grid, mirror),
            calls,
            emergencies,
        };
        if field_services.is_consistent(buildings) {
            Ok(field_services)
        } else {
            Err(InvalidFieldServices)
        }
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
                .all(|name| self.calls.get(name).is_some())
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

    /// Moves vehicles on by a tick, with everything that follows. `used` has the
    /// buildings in use, and `open_shares` is as in `Surroundings`.
    pub(crate) fn step(
        &mut self,
        streets: Streets,
        junctions: &mut Junctions,
        services: &mut Services,
        used: &HashSet<usize>,
        open_shares: &[f64],
        tick: u64,
    ) -> Vec<AttendedCrash> {
        self.responders.sync(services);
        for call in std::mem::take(&mut self.lost_calls) {
            self.call_off(&call, streets, junctions, tick);
        }
        let calls = &self.calls;
        let events = self
            .responders
            .step(streets, junctions, services, calls, open_shares, tick);
        for event in &events {
            self.calls.apply(event, tick);
        }
        let attended = events
            .iter()
            .filter_map(|event| self.follow_up(event, services, tick))
            .collect();
        self.collection.advance(&self.calls, services, tick);
        let calls = &mut self.calls;
        let lost = self.emergencies.advance(used, calls, &streets.grid, tick);
        for call in lost {
            self.call_off(&call, streets, junctions, tick);
        }
        attended
    }

    /// Takes patients in, and tells when a crash will be cleared.
    fn follow_up(
        &self,
        event: &Event,
        services: &mut Services,
        tick: u64,
    ) -> Option<AttendedCrash> {
        let call = self.calls.get(&event.call)?;
        match (event.progress, call.status) {
            (Progress::Arrived, SavedCallStatus::Servicing) => Some(AttendedCrash {
                crash: call.crash.as_ref()?.crash.clone(),
                cleared_at: tick + scene_ticks(services, event.facility, call).unsigned_abs(),
            }),
            (Progress::Completed, SavedCallStatus::Completed) if call.kind == CallKind::Medical => {
                services.admit_from_ambulance(event.facility, tick, call.severity);
                None
            }
            _ => None,
        }
    }

    /// Ends a call without success and calls its vehicle back.
    fn call_off(&mut self, name: &str, streets: Streets, junctions: &mut Junctions, tick: u64) {
        if !self.calls.is_open(name) {
            return;
        }
        let vehicle = self.calls.get(name).and_then(|call| {
            let vehicle = &call.response.vehicle;
            vehicle.clone()
        });
        if let Some(vehicle) = vehicle {
            self.responders.recall(&vehicle, streets, junctions);
        }
        self.calls.cancel(name, tick);
    }

    /// Settles what a change of the roads does to calls and vehicles.
    pub(crate) fn follow_roads(&mut self, streets: Streets, junctions: &mut Junctions, tick: u64) {
        let open = self.calls.open().into_iter();
        let is_cut_off = open.filter(|call| {
            let site = call.crash.as_ref();
            call.status != SavedCallStatus::Returning
                && site.is_some_and(|site| !streets.network.has_segment(&site.segment))
        });
        let cut_off: Vec<_> = is_cut_off.map(|call| call.name.clone()).collect();
        for call in &cut_off {
            self.call_off(call, streets, junctions, tick);
        }
        for call in &cut_off {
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
