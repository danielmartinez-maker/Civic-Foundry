//! Calls that service vehicles answer. `dispatch` decides who goes.

use crate::Invalid;
use std::collections::HashSet;

use prism_domain::compat::city_save::{SavedCall, SavedCallKind, SavedCallStatus, SavedCrashSite};
use prism_domain::js_math::is_safe_integer;

use crate::field_services::Places;
use crate::records::{Name, Record, Records};
use crate::responders::{Event, Progress};
use crate::services::{Department, moved_up};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallKind {
    Fire,
    Police,
    Medical,
    Garbage,
}

impl CallKind {
    pub fn department(self) -> Department {
        match self {
            Self::Fire => Department::Fire,
            Self::Police => Department::Police,
            Self::Medical => Department::Healthcare,
            Self::Garbage => Department::Garbage,
        }
    }
}

impl From<SavedCallKind> for CallKind {
    fn from(saved: SavedCallKind) -> Self {
        match saved {
            SavedCallKind::FireResponse => Self::Fire,
            SavedCallKind::PoliceResponse => Self::Police,
            SavedCallKind::MedicalResponse => Self::Medical,
            SavedCallKind::GarbageCollection => Self::Garbage,
        }
    }
}

impl From<CallKind> for SavedCallKind {
    fn from(kind: CallKind) -> Self {
        match kind {
            CallKind::Fire => Self::FireResponse,
            CallKind::Police => Self::PoliceResponse,
            CallKind::Medical => Self::MedicalResponse,
            CallKind::Garbage => Self::GarbageCollection,
        }
    }
}

/// Where a crash is, for calls that go there and not to their building.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashSite {
    pub crash: String,
    pub segment: String,
    /// The cell to drive to.
    pub anchor: usize,
    pub lanes: Vec<String>,
}

impl CrashSite {
    pub(crate) fn load(saved: SavedCrashSite, places: &Places) -> Result<Self, Invalid> {
        let anchor = places.node(&saved.anchor_node_id);
        let site = Self {
            anchor: anchor.ok_or(Invalid("field services"))?,
            crash: saved.crash_id,
            segment: saved.segment_id,
            lanes: saved.lane_ids,
        };
        let anchor = saved.anchor_node_id.strip_prefix("n:");
        let ends = site.segment.strip_prefix("s:legacy:");
        let mut ends = ends.into_iter().flat_map(|ends| ends.split('>'));
        let lanes: HashSet<_> = site.lanes.iter().collect();
        let is_sound = site.tick().is_some()
            && ends.any(|end| Some(end) == anchor)
            && lanes.len() == site.lanes.len()
            && !lanes.contains(&String::new());
        if is_sound {
            Ok(site)
        } else {
            Err(Invalid("field services"))
        }
    }

    /// When the crash happened. `None` if its name does not say so.
    pub(crate) fn tick(&self) -> Option<u64> {
        let (tick, place) = self.crash.strip_prefix("crash:")?.split_once(':')?;
        let (segment, severity) = place.rsplit_once(':')?;
        let is_known = matches!(severity, "minor" | "major" | "severe");
        let is_number = !tick.is_empty() && tick.bytes().all(|byte| byte.is_ascii_digit());
        let tick = tick.parse().ok()?;
        let is_named_well = segment == self.segment && is_known && is_number;
        (is_named_well && is_safe_integer(tick as f64)).then_some(tick)
    }

    pub(crate) fn saved(&self, places: &Places) -> SavedCrashSite {
        SavedCrashSite {
            crash_id: self.crash.clone(),
            segment_id: self.segment.clone(),
            anchor_node_id: places.network.node_name(self.anchor),
            lane_ids: self.lanes.clone(),
        }
    }
}

/// The vehicle that answers a call, and since when.
#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    /// Position in `Services::list`.
    pub facility: Option<usize>,
    /// The name of the vehicle.
    pub vehicle: Option<String>,
    pub started: Option<u64>,
    pub arrived: Option<u64>,
}

impl Response {
    const NONE: Self = Self {
        facility: None,
        vehicle: None,
        started: None,
        arrived: None,
    };
}

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub name: String,
    pub kind: CallKind,
    /// The cell of the building.
    pub building: usize,
    pub created: u64,
    /// From 0 to 1.
    pub severity: f64,
    pub status: SavedCallStatus,
    pub response: Response,
    pub completed: Option<u64>,
    pub delay: u64,
    pub crash: Option<CrashSite>,
}

impl Record for Call {
    const PREFIX: &'static str = "service-job:";

    fn name(&self) -> &str {
        &self.name
    }

    fn is_open(&self) -> bool {
        !matches!(
            self.status,
            SavedCallStatus::Completed | SavedCallStatus::Failed
        )
    }
}

impl Call {
    pub fn waited(&self, tick: u64) -> u64 {
        tick.saturating_sub(self.created)
    }

    fn end(&mut self, status: SavedCallStatus, tick: u64) {
        self.status = status;
        self.completed = Some(tick);
        self.delay = self.delay.max(self.waited(tick));
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Calls(Records<Call>);

impl Calls {
    pub(crate) fn load(
        saved: Vec<SavedCall>,
        next_number: u64,
        places: &Places,
    ) -> Result<Self, Invalid> {
        let calls = saved
            .into_iter()
            .map(|call| load_call(call, places))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self(Records::load(calls, next_number)?))
    }

    pub(crate) fn saved(&self, places: &Places) -> (Vec<SavedCall>, u64) {
        let calls = self.0.all_by_name().into_iter();
        let calls = calls.map(|call| save_call(call, places)).collect();
        (calls, self.0.next_number())
    }

    /// Returns the name of the new call.
    pub(crate) fn add(
        &mut self,
        kind: CallKind,
        building: usize,
        tick: u64,
        severity: f64,
        crash: Option<CrashSite>,
    ) -> Name<Call> {
        self.0.add(|name| Call {
            name,
            kind,
            building,
            created: tick,
            severity: severity.clamp(0.0, 1.0),
            status: SavedCallStatus::Waiting,
            response: Response::NONE,
            completed: None,
            delay: 0,
            crash,
        })
    }

    pub fn get(&self, name: &str) -> Option<&Call> {
        self.0.get(name)
    }

    pub(crate) fn named(&self, name: &Name<Call>) -> Option<&Call> {
        self.0.named(name)
    }

    /// Those that are not over, in the order of their names.
    pub fn open(&self) -> Vec<&Call> {
        self.0.open_by_name()
    }

    /// Those that are not over and for which this holds, in the order of their names.
    pub(crate) fn open_if(&self, holds: impl FnMut(&Call) -> bool) -> Vec<&Call> {
        self.0.open_if(holds)
    }

    /// Those that nobody answers yet, in the order of their names.
    pub(crate) fn waiting(&self) -> Vec<&Call> {
        let open = self.0.open();
        open.filter(|call| call.status == SavedCallStatus::Waiting)
            .collect()
    }

    /// The next patient to get an ambulance.
    pub fn next_patient(&self, tick: u64) -> Option<&Call> {
        let waiting = self.waiting().into_iter();
        let patients = waiting.filter(|call| call.kind == CallKind::Medical);
        patients.min_by(|a, b| a.order(b, tick))
    }

    /// In no order that means anything.
    pub(crate) fn unordered(&self) -> impl Iterator<Item = &Call> {
        self.0.all()
    }

    pub(crate) fn all(&self) -> Vec<&Call> {
        self.0.all_by_name()
    }

    pub(crate) fn is_open(&self, name: &str) -> bool {
        self.get(name).is_some_and(Record::is_open)
    }

    /// Whether this holds for any call, also for those that are over.
    pub(crate) fn any(&self, holds: impl FnMut(&Call) -> bool) -> bool {
        self.0.all().any(holds)
    }

    /// Forgets a facility that no call names.
    pub(crate) fn forget_facility(&mut self, gone: usize) {
        self.0.change_all(|call| {
            let facility = &mut call.response.facility;
            *facility = facility.map(|at| moved_up(at, gone));
        });
    }

    /// Lets finished calls forget vehicles that were given away.
    pub(crate) fn forget_vehicles(&mut self, is_gone: impl Fn(&str) -> bool) {
        self.0.change_all(|call| {
            let vehicle = &mut call.response.vehicle;
            if call.completed.is_some() && vehicle.as_ref().is_some_and(|name| is_gone(name)) {
                *vehicle = None;
            }
        });
    }

    /// How many open calls each facility answers.
    pub(crate) fn busy(&self, facilities: usize) -> Vec<f64> {
        let mut busy = vec![0.0; facilities];
        for facility in self.0.open().filter_map(|call| call.response.facility) {
            busy[facility] += 1.0;
        }
        busy
    }

    /// Ends a call without success. A vehicle on its way must be called back first.
    pub(crate) fn cancel(&mut self, name: &str, tick: u64) {
        if self.is_open(name) {
            self.0.change(name, |call| {
                call.end(SavedCallStatus::Failed, tick);
                call.response = Response::NONE;
            });
        }
    }

    /// Ends a call for a fire that others put out. A vehicle on its way must be called
    /// back first.
    pub(crate) fn finish(&mut self, name: &str, tick: u64) {
        if self.is_open(name) {
            self.0.change(name, |call| {
                call.end(SavedCallStatus::Completed, tick);
                call.response = Response::NONE;
            });
        }
    }

    /// Ends a call whose building is not in use any more.
    pub(crate) fn give_up(&mut self, name: &str, tick: u64) {
        self.0
            .change(name, |call| call.end(SavedCallStatus::Failed, tick));
    }

    /// Notes which vehicle is on its way.
    pub(crate) fn answer(&mut self, name: &str, facility: usize, vehicle: String, tick: u64) {
        self.0.change(name, |call| {
            call.status = SavedCallStatus::Responding;
            call.response.facility = Some(facility);
            call.response.vehicle = Some(vehicle);
            call.response.started = Some(tick);
        });
    }

    /// Keeps up with what vehicles do. Nothing brings back a call that is over.
    pub(crate) fn apply(&mut self, event: &Event, tick: u64) {
        if !self.is_open(&event.call) {
            return;
        }
        self.0.change(&event.call, |call| match event.progress {
            Progress::Arrived => {
                call.delay = call.delay.max(call.waited(tick));
                call.status = SavedCallStatus::Servicing;
                call.response.arrived = Some(tick);
            }
            Progress::Returning => {
                call.delay = call.delay.max(call.waited(tick));
                call.status = SavedCallStatus::Returning;
            }
            Progress::Completed => call.end(SavedCallStatus::Completed, tick),
            Progress::Failed => call.wait_again(tick),
        });
    }

    /// Lets a call wait for another vehicle.
    pub(crate) fn reopen(&mut self, name: &str, tick: u64) {
        self.0.change(name, |call| call.wait_again(tick));
    }

    /// Forgets all calls for a building and returns their names, in their order.
    pub(crate) fn forget_building(&mut self, building: usize) -> Vec<String> {
        self.0.remove_if(|call| call.building == building)
    }
}

impl Call {
    fn wait_again(&mut self, tick: u64) {
        self.delay = self.delay.max(self.waited(tick));
        self.status = SavedCallStatus::Waiting;
        self.response = Response::NONE;
    }
}

fn load_call(saved: SavedCall, places: &Places) -> Result<Call, Invalid> {
    let kind = CallKind::from(saved.kind);
    if kind.department() != saved.department.into() {
        return Err(Invalid("field services"));
    }
    let facility = |name: String| places.facility(&name).ok_or(Invalid("field services"));
    Ok(Call {
        name: saved.id,
        kind,
        building: places
            .building(&saved.target_building_id)
            .ok_or(Invalid("field services"))?,
        created: saved.created_tick,
        severity: saved.severity,
        status: saved.status,
        response: Response {
            facility: saved.assigned_facility_id.map(facility).transpose()?,
            vehicle: saved.assigned_vehicle_id,
            started: saved.response_start_tick,
            arrived: saved.arrival_tick,
        },
        completed: saved.completion_tick,
        delay: saved.accumulated_delay_ticks,
        crash: saved
            .roadway_target
            .map(|site| CrashSite::load(site, places))
            .transpose()?,
    })
}

fn save_call(call: &Call, places: &Places) -> SavedCall {
    let Response {
        facility,
        ref vehicle,
        started,
        arrived,
    } = call.response;
    SavedCall {
        id: call.name.clone(),
        kind: call.kind.into(),
        department: call.kind.department().into(),
        target_building_id: places.building_name(call.building),
        created_tick: call.created,
        severity: call.severity,
        status: call.status,
        assigned_facility_id: facility.map(|at| places.facility_name(at)),
        assigned_vehicle_id: vehicle.clone(),
        response_start_tick: started,
        arrival_tick: arrived,
        completion_tick: call.completed,
        accumulated_delay_ticks: call.delay,
        roadway_target: call.crash.as_ref().map(|site| site.saved(places)),
    }
}
