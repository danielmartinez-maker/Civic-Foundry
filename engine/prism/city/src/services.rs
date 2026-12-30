//! Fire and police stations, clinics, schools and waste sites. `upkeep`, `patients` and
//! `waste_sites` hold what goes on inside them.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use prism_domain::cadastre::id_order::id_key;
use prism_domain::compat::city_save::{
    ByDepartment, SavedDepartment, SavedResidentStaff, SavedService, SavedServiceKind,
    SavedServices, SavedStaffing, SavedUpkeep,
};
use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_world::drainage::Grid;

use crate::patients::Patients;
use crate::waste_sites::WasteSites;

const LEAST_FUNDING: f64 = 50.0;
const MOST_FUNDING: f64 = 150.0;
/// A facility has room for this many times the usual vehicles.
const MOST_FLEET: u32 = 3;

/// Codes are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum Department {
    Fire = 1,
    Police = 2,
    Healthcare = 3,
    Education = 4,
    Garbage = 5,
}

pub const DEPARTMENTS: [Department; 5] = [
    Department::Fire,
    Department::Police,
    Department::Healthcare,
    Department::Education,
    Department::Garbage,
];

impl Department {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fire => "fire",
            Self::Police => "police",
            Self::Healthcare => "healthcare",
            Self::Education => "education",
            Self::Garbage => "garbage",
        }
    }

    pub fn from_code(code: u32) -> Option<Self> {
        DEPARTMENTS
            .into_iter()
            .find(|&department| department as u32 == code)
    }
}

impl From<SavedDepartment> for Department {
    fn from(saved: SavedDepartment) -> Self {
        match saved {
            SavedDepartment::Fire => Self::Fire,
            SavedDepartment::Police => Self::Police,
            SavedDepartment::Healthcare => Self::Healthcare,
            SavedDepartment::Education => Self::Education,
            SavedDepartment::Garbage => Self::Garbage,
        }
    }
}

impl From<Department> for SavedDepartment {
    fn from(department: Department) -> Self {
        match department {
            Department::Fire => Self::Fire,
            Department::Police => Self::Police,
            Department::Healthcare => Self::Healthcare,
            Department::Education => Self::Education,
            Department::Garbage => Self::Garbage,
        }
    }
}

/// Vehicles that belong to a facility.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fleet {
    pub size: u32,
    pub cost_per_vehicle: f64,
    /// How long a crew needs to get going, and to be ready again after a call.
    pub turnaround_ticks: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ServiceType {
    pub kind: ServiceKind,
    pub label: &'static str,
    pub department: Department,
    pub fleet: Option<Fleet>,
    /// Beds, pupils or waste in a tick, at full staff.
    pub capacity: f64,
    pub is_school: bool,
    pub construction_cost: f64,
    pub operating_cost: f64,
    /// Never zero.
    pub required_staff: u32,
    pub processing_efficiency: f64,
    /// Units in each power pass.
    pub power_demand: f64,
}

/// Codes are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum ServiceKind {
    FireStation = 1,
    PoliceStation = 2,
    Clinic = 3,
    Hospital = 4,
    ElementarySchool = 5,
    Landfill = 6,
    RecyclingCenter = 7,
    HighSchool = 8,
}

const fn fleet(size: u32, cost_per_vehicle: f64, turnaround_ticks: f64) -> Option<Fleet> {
    Some(Fleet {
        size,
        cost_per_vehicle,
        turnaround_ticks,
    })
}

/// In the order of their codes.
static SERVICE_TYPES: [ServiceType; 8] = [
    ServiceType {
        kind: ServiceKind::FireStation,
        label: "Fire Station",
        department: Department::Fire,
        fleet: fleet(2, 5_000.0, 10.0),
        capacity: 2.0,
        is_school: false,
        construction_cost: 20_000.0,
        operating_cost: 300.0,
        required_staff: 12,
        processing_efficiency: 1.0,
        power_demand: 15.0,
    },
    ServiceType {
        kind: ServiceKind::PoliceStation,
        label: "Police Station",
        department: Department::Police,
        fleet: fleet(2, 3_000.0, 8.0),
        capacity: 3.0,
        is_school: false,
        construction_cost: 18_000.0,
        operating_cost: 260.0,
        required_staff: 10,
        processing_efficiency: 1.0,
        power_demand: 15.0,
    },
    ServiceType {
        kind: ServiceKind::Clinic,
        label: "Clinic",
        department: Department::Healthcare,
        fleet: fleet(1, 5_500.0, 12.0),
        capacity: 20.0,
        is_school: false,
        construction_cost: 22_000.0,
        operating_cost: 320.0,
        required_staff: 14,
        processing_efficiency: 1.0,
        power_demand: 20.0,
    },
    ServiceType {
        kind: ServiceKind::Hospital,
        label: "Hospital",
        department: Department::Healthcare,
        fleet: fleet(3, 5_500.0, 9.0),
        capacity: 80.0,
        is_school: false,
        construction_cost: 65_000.0,
        operating_cost: 900.0,
        required_staff: 40,
        processing_efficiency: 1.0,
        power_demand: 60.0,
    },
    ServiceType {
        kind: ServiceKind::ElementarySchool,
        label: "Elementary School",
        department: Department::Education,
        fleet: None,
        capacity: 120.0,
        is_school: true,
        construction_cost: 16_000.0,
        operating_cost: 240.0,
        required_staff: 12,
        processing_efficiency: 1.0,
        power_demand: 25.0,
    },
    ServiceType {
        kind: ServiceKind::Landfill,
        label: "Landfill",
        department: Department::Garbage,
        fleet: fleet(2, 4_200.0, 8.0),
        capacity: 90.0,
        is_school: false,
        construction_cost: 10_000.0,
        operating_cost: 140.0,
        required_staff: 8,
        processing_efficiency: 1.0,
        power_demand: 5.0,
    },
    ServiceType {
        kind: ServiceKind::RecyclingCenter,
        label: "Recycling Center",
        department: Department::Garbage,
        fleet: fleet(2, 4_200.0, 8.0),
        capacity: 70.0,
        is_school: false,
        construction_cost: 14_000.0,
        operating_cost: 190.0,
        required_staff: 10,
        processing_efficiency: 1.15,
        power_demand: 40.0,
    },
    ServiceType {
        kind: ServiceKind::HighSchool,
        label: "High School",
        department: Department::Education,
        fleet: None,
        capacity: 192.0,
        is_school: true,
        construction_cost: 32_000.0,
        operating_cost: 420.0,
        required_staff: 20,
        processing_efficiency: 1.0,
        power_demand: 40.0,
    },
];

impl ServiceKind {
    pub fn all() -> impl Iterator<Item = &'static ServiceType> {
        SERVICE_TYPES.iter()
    }

    pub fn from_code(code: u32) -> Option<Self> {
        SERVICE_TYPES
            .iter()
            .map(|service| service.kind)
            .find(|&kind| kind as u32 == code)
    }

    pub fn definition(self) -> &'static ServiceType {
        &SERVICE_TYPES[self as usize - 1]
    }
}

impl From<SavedServiceKind> for ServiceKind {
    fn from(saved: SavedServiceKind) -> Self {
        match saved {
            SavedServiceKind::FireStation => Self::FireStation,
            SavedServiceKind::PoliceStation => Self::PoliceStation,
            SavedServiceKind::Clinic => Self::Clinic,
            SavedServiceKind::Hospital => Self::Hospital,
            SavedServiceKind::ElementarySchool => Self::ElementarySchool,
            SavedServiceKind::HighSchool => Self::HighSchool,
            SavedServiceKind::Landfill => Self::Landfill,
            SavedServiceKind::RecyclingCenter => Self::RecyclingCenter,
        }
    }
}

impl From<ServiceKind> for SavedServiceKind {
    fn from(kind: ServiceKind) -> Self {
        match kind {
            ServiceKind::FireStation => Self::FireStation,
            ServiceKind::PoliceStation => Self::PoliceStation,
            ServiceKind::Clinic => Self::Clinic,
            ServiceKind::Hospital => Self::Hospital,
            ServiceKind::ElementarySchool => Self::ElementarySchool,
            ServiceKind::HighSchool => Self::HighSchool,
            ServiceKind::Landfill => Self::Landfill,
            ServiceKind::RecyclingCenter => Self::RecyclingCenter,
        }
    }
}

/// People and equipment of one facility.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Upkeep {
    pub staff: u64,
    /// How many of the staff live in the city. The others commute.
    pub resident_staff: u64,
    /// Of the building, from 0 to 100.
    pub condition: f64,
    /// Always 100 without vehicles.
    pub fleet_condition: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    pub id: String,
    pub definition: &'static ServiceType,
    pub cell: usize,
    pub upkeep: Upkeep,
    /// The share of its power that it got last, from 0 to 1. All until it is known.
    pub power: f64,
    /// How many vehicles it has. None for schools.
    pub(crate) vehicles: u32,
}

/// Why a facility does not get this many vehicles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FleetRefusal {
    NoFacility,
    /// Schools have none.
    NoVehicles,
    NoSuchSize,
    /// Those that would go are still away.
    OnTheRoad,
    InsufficientFunds,
}

impl Service {
    fn new(id: String, definition: &'static ServiceType, cell: usize) -> Self {
        Self {
            id,
            definition,
            cell,
            upkeep: Upkeep::when_opened(definition),
            power: 1.0,
            vehicles: usual_vehicles(definition),
        }
    }

    /// What it is like with as many vehicles as it has. Each needs a crew, which costs as much
    /// as others there do. Engines and patrols are what a station can do, but more ambulances
    /// do not make more beds, nor more trucks a larger landfill.
    pub fn plan(&self) -> ServiceType {
        self.plan_with(self.vehicles)
    }

    pub fn plan_with(&self, vehicles: u32) -> ServiceType {
        let mut plan = *self.definition;
        let Some(fleet) = plan.fleet.as_mut().filter(|it| it.size != vehicles) else {
            return plan;
        };
        let crew = (plan.required_staff / (fleet.size + 1)).max(1);
        let others = plan.required_staff.saturating_sub(crew * fleet.size);
        let staff = (others + crew * vehicles).max(1);
        plan.operating_cost *= f64::from(staff) / f64::from(plan.required_staff);
        plan.required_staff = staff;
        if matches!(plan.department, Department::Fire | Department::Police) {
            plan.capacity *= f64::from(vehicles) / f64::from(fleet.size);
        }
        fleet.size = vehicles;
        plan
    }

    /// How many vehicles players can choose. None for schools.
    pub fn fleet_sizes(&self) -> RangeInclusive<u32> {
        1..=self
            .definition
            .fleet
            .map_or(0, |fleet| fleet.size * MOST_FLEET)
    }
}

/// Saved services off the map, or whose names, staff, patients or waste do not
/// fit together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidServices;

/// Other modules refer to a facility by its position in the list. Positions change
/// only when a landfill closes. See `City::close_landfill`.
#[derive(Clone, Debug, PartialEq)]
pub struct Services {
    /// In the order they were built.
    pub(crate) list: Vec<Service>,
    /// For the name of the next one.
    next_number: u64,
    /// Percent of the normal budget, in the order of `DEPARTMENTS`.
    funding: [f64; 5],
    /// By how much that is multiplied, by cell. Only where it differs. Comes from the areas
    /// that players draw, so saves have it there.
    local_funding: BTreeMap<usize, f64>,
    /// Share of its running costs that the city could pay.
    payment_ratio: f64,
    pub(crate) last_shift: Option<u64>,
    pub(crate) patients: Patients,
    pub(crate) waste: WasteSites,
}

impl Services {
    pub fn load(saved: SavedServices, grid: &Grid) -> Result<Self, InvalidServices> {
        let next_number = saved.next_id;
        if next_number < 1 || next_number > MAX_SAFE_INTEGER as u64 {
            return Err(InvalidServices);
        }
        let mut ids = BTreeSet::new();
        let mut list = Vec::with_capacity(saved.facilities.len());
        for facility in saved.facilities {
            let cell = grid
                .cell_at(facility.x, facility.y)
                .ok_or(InvalidServices)?;
            let is_reused = is_numbered(&facility.id)
                && number_in(&facility.id).is_none_or(|own| own >= next_number);
            if is_reused || !ids.insert(facility.id.clone()) {
                return Err(InvalidServices);
            }
            let definition = ServiceKind::from(facility.kind).definition();
            if definition.department != facility.department.into() {
                return Err(InvalidServices);
            }
            let mut service = Service::new(facility.id, definition, cell);
            if let Some(vehicles) = facility.vehicles {
                if vehicles == service.vehicles || !service.fleet_sizes().contains(&vehicles) {
                    return Err(InvalidServices);
                }
                service.vehicles = vehicles;
            }
            list.push(service);
        }

        let ByDepartment {
            fire,
            police,
            healthcare,
            education,
            garbage,
        } = saved.funding;
        let mut services = Self {
            list,
            next_number,
            funding: [fire, police, healthcare, education, garbage]
                .map(|percent| limit_funding(percent.unwrap_or(100.0))),
            local_funding: BTreeMap::new(),
            payment_ratio: saved.fiscal_payment_ratio.unwrap_or(1.0).clamp(0.0, 1.0),
            last_shift: None,
            patients: Patients::default(),
            waste: WasteSites::default(),
        };
        if let Some(upkeep) = saved.upkeep {
            services.load_upkeep(upkeep)?;
        } else {
            for service in &mut services.list {
                service.upkeep.staff = u64::from(service.plan().required_staff);
            }
        }
        if let Some(residents) = saved.resident_staff {
            services.load_resident_staff(&residents)?;
        }
        Ok(services)
    }

    fn load_upkeep(&mut self, saved: SavedUpkeep) -> Result<(), InvalidServices> {
        self.last_shift = match saved.last_shift_tick {
            -1 => None,
            tick => Some(tick.try_into().map_err(|_| InvalidServices)?),
        };
        let mut found = BTreeSet::new();
        for staffing in saved.facilities {
            let at = self.position(&staffing.facility_id)?;
            let percents = [staffing.condition, staffing.fleet_condition];
            let is_valid = found.insert(at)
                && staffing.staff <= MAX_SAFE_INTEGER as u64
                && percents.iter().all(|value| (0.0..=100.0).contains(value));
            if !is_valid {
                return Err(InvalidServices);
            }
            self.list[at].upkeep = Upkeep {
                staff: staffing.staff,
                resident_staff: 0,
                condition: staffing.condition,
                fleet_condition: staffing.fleet_condition,
            };
        }
        if let Some(patients) = saved.healthcare {
            self.patients =
                Patients::load(patients, |id| self.position_in(id, Department::Healthcare))?;
        }
        if let Some(waste) = saved.waste {
            self.waste = WasteSites::load(waste, |id| self.position_in(id, Department::Garbage))?;
        }
        Ok(())
    }

    /// Every facility must have an entry.
    fn load_resident_staff(&mut self, saved: &[SavedResidentStaff]) -> Result<(), InvalidServices> {
        let mut found = BTreeSet::new();
        for entry in saved {
            let at = self.position(&entry.facility_id)?;
            let upkeep = &mut self.list[at].upkeep;
            if !found.insert(at) || entry.residents > upkeep.staff {
                return Err(InvalidServices);
            }
            upkeep.resident_staff = entry.residents;
        }
        if found.len() == self.list.len() {
            Ok(())
        } else {
            Err(InvalidServices)
        }
    }

    fn position(&self, id: &str) -> Result<usize, InvalidServices> {
        let mut services = self.list.iter();
        services
            .position(|service| service.id == id)
            .ok_or(InvalidServices)
    }

    fn position_in(&self, id: &str, department: Department) -> Result<usize, InvalidServices> {
        self.position(id)
            .ok()
            .filter(|&at| self.list[at].definition.department == department)
            .ok_or(InvalidServices)
    }

    /// The parts of a save that come from here.
    pub fn saved(&self, grid: &Grid) -> SavedServices {
        let by_name = self.by_name();
        let id = |at: usize| self.list[at].id.clone();
        let [fire, police, healthcare, education, garbage] = self.funding.map(Some);
        SavedServices {
            facilities: by_name
                .iter()
                .map(|&at| {
                    let service = &self.list[at];
                    SavedService {
                        id: service.id.clone(),
                        kind: service.definition.kind.into(),
                        department: service.definition.department.into(),
                        x: (service.cell % grid.width) as f64,
                        y: (service.cell / grid.width) as f64,
                        vehicles: Some(service.vehicles)
                            .filter(|&it| it != usual_vehicles(service.definition)),
                    }
                })
                .collect(),
            funding: ByDepartment {
                fire,
                police,
                healthcare,
                education,
                garbage,
            },
            fiscal_payment_ratio: Some(self.payment_ratio),
            next_id: self.next_number,
            upkeep: Some(SavedUpkeep {
                last_shift_tick: self.last_shift.map_or(-1, |tick| tick as i64),
                facilities: by_name
                    .iter()
                    .map(|&at| {
                        let upkeep = self.list[at].upkeep;
                        SavedStaffing {
                            facility_id: id(at),
                            staff: upkeep.staff,
                            condition: upkeep.condition,
                            fleet_condition: upkeep.fleet_condition,
                        }
                    })
                    .collect(),
                healthcare: Some(self.patients.saved(id)),
                waste: Some(self.waste.saved(id)),
            }),
            resident_staff: Some(
                by_name
                    .iter()
                    .map(|&at| SavedResidentStaff {
                        facility_id: id(at),
                        residents: self.list[at].upkeep.resident_staff,
                    })
                    .collect(),
            ),
        }
    }

    pub fn list(&self) -> &[Service] {
        &self.list
    }

    /// The facilities of a kind, in the order of their names.
    pub(crate) fn of_kind(&self, kind: ServiceKind) -> Vec<&Service> {
        let all = self.of(kind.definition().department).into_iter();
        let all = all.map(|at| &self.list[at]);
        all.filter(|it| it.definition.kind == kind).collect()
    }

    /// Positions in the list, in the order of the game's names.
    pub(crate) fn by_name(&self) -> Vec<usize> {
        let mut order: Vec<_> = (0..self.list.len()).collect();
        order.sort_by_cached_key(|&at| id_key(&self.list[at].id));
        order
    }

    /// Positions of one department, in the order of the game's names.
    pub(crate) fn of(&self, department: Department) -> Vec<usize> {
        let all = 0..self.list.len();
        let own = all.filter(|&at| self.list[at].definition.department == department);
        let mut order: Vec<_> = own.collect();
        order.sort_by_cached_key(|&at| id_key(&self.list[at].id));
        order
    }

    /// The one with this name, for the player's orders.
    pub fn find(&self, id: &str) -> Option<usize> {
        self.position(id).ok()
    }

    /// The position in the list of the facility at a cell.
    pub fn at(&self, cell: usize) -> Option<usize> {
        self.list.iter().position(|service| service.cell == cell)
    }

    pub fn has_names_left(&self) -> bool {
        self.next_number < MAX_SAFE_INTEGER as u64
    }

    /// The caller has checked that it can stand there and has paid for it.
    pub fn add(&mut self, definition: &'static ServiceType, cell: usize) {
        let id = format!("service:{}", self.next_number);
        self.list.push(Service::new(id, definition, cell));
        self.next_number += 1;
    }

    /// Forgets a facility. Those after it move up.
    pub(crate) fn remove(&mut self, at: usize) {
        self.list.remove(at);
        self.patients.forget_facility(at);
        self.waste.forget_facility(at);
    }

    /// In percent of the normal budget.
    pub fn funding(&self, department: Department) -> f64 {
        self.funding[department as usize - 1]
    }

    /// Returns the percentage after applying the limits.
    pub fn set_funding(&mut self, department: Department, percent: f64) -> f64 {
        let limited = limit_funding(percent);
        self.funding[department as usize - 1] = limited;
        limited
    }

    pub fn payment_ratio(&self) -> f64 {
        self.payment_ratio
    }

    pub fn set_payment_ratio(&mut self, ratio: f64) {
        self.payment_ratio = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            1.0
        };
    }

    /// Percent of the normal budget of one facility.
    pub fn funding_at(&self, service: &Service) -> f64 {
        let factor = self.local_funding.get(&service.cell);
        self.funding(service.definition.department) * factor.copied().unwrap_or(1.0)
    }

    pub(crate) fn set_local_funding(&mut self, funding: BTreeMap<usize, f64>) {
        self.local_funding = funding;
    }

    /// Of all departments.
    pub fn total_operating_cost(&self) -> f64 {
        let costs = DEPARTMENTS.map(|department| self.operating_cost(department));
        costs.iter().fold(0.0, |sum, cost| sum + cost)
    }

    /// What a department costs to run, before knowing whether the city can pay.
    pub fn operating_cost(&self, department: Department) -> f64 {
        self.list
            .iter()
            .filter(|service| service.definition.department == department)
            .map(|service| service.plan().operating_cost * (self.funding_at(service) / 100.0))
            .fold(0.0, |sum, cost| sum + cost)
    }
}

fn usual_vehicles(definition: &ServiceType) -> u32 {
    definition.fleet.map_or(0, |fleet| fleet.size)
}

/// Anything that is not a number counts as the normal budget.
fn limit_funding(percent: f64) -> f64 {
    if percent.is_finite() {
        percent.clamp(LEAST_FUNDING, MOST_FUNDING)
    } else {
        100.0
    }
}

/// Whether a name looks like `service:12`.
/// The position of a facility after the one at `gone` has been removed.
pub(crate) fn moved_up(position: usize, gone: usize) -> usize {
    position - usize::from(position > gone)
}

fn is_numbered(id: &str) -> bool {
    id.strip_prefix("service:").is_some_and(|digits| {
        !digits.is_empty()
            && !digits.starts_with('0')
            && digits.bytes().all(|digit| digit.is_ascii_digit())
    })
}

fn number_in(id: &str) -> Option<u64> {
    is_numbered(id)
        .then(|| id["service:".len()..].parse().ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_have_their_own_definition() {
        for definition in &SERVICE_TYPES {
            assert_eq!(definition.kind.definition(), definition);
        }
        assert_eq!(ServiceKind::from_code(0), None);
        assert_eq!(ServiceKind::from_code(9), None);
    }

    #[test]
    fn funding_stays_within_limits() {
        assert_eq!(limit_funding(0.0), 50.0);
        assert_eq!(limit_funding(151.0), 150.0);
        assert_eq!(limit_funding(f64::NAN), 100.0);
    }
}
