//! Depots and the units they keep, from `TransitFleetSystem`. A contractor lends
//! units to cities whose depots are full.

use std::collections::BTreeMap;

use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_domain::transit::{DepotKind, TransitMode};

use super::Line;
use super::modes;
use crate::economy::names::Number;

pub(super) const CONTRACT_UNITS: u64 = 6;
const CONTRACT_BAYS: usize = 2;
const CONTRACT_COST: f64 = 1.5;
const WEAR_PER_TICK: f64 = 0.02;
/// Units worse than this go to maintenance.
const WORN: f64 = 60.0;
/// Units worse than this must not leave.
pub(super) const UNSAFE: f64 = 25.0;
const MAINTENANCE_TICKS: u64 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Depot {
    pub kind: DepotKind,
    pub cell: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitState {
    Ready,
    /// On the road as this vehicle.
    InService(Number),
    AwaitingBay,
    Maintenance,
}

/// The rolling stock behind a vehicle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unit {
    /// `None` if it is the contractor's.
    pub depot: Option<u64>,
    pub line: Number,
    pub mode: TransitMode,
    /// From 0 to 100.
    pub condition: f64,
    pub state: UnitState,
    /// Until maintenance is done.
    pub remaining: u64,
    pub service_start: u64,
}

impl Unit {
    pub(super) fn new(depot: Option<u64>, line: Number, mode: TransitMode) -> Self {
        Self {
            depot,
            line,
            mode,
            condition: 100.0,
            state: UnitState::Ready,
            remaining: 0,
            service_start: 0,
        }
    }

    pub fn is_in_service(&self) -> bool {
        matches!(self.state, UnitState::InService(_))
    }

    /// Also while it waits for that.
    pub fn is_in_maintenance(&self) -> bool {
        matches!(self.state, UnitState::Maintenance | UnitState::AwaitingBay)
    }

    /// Whether it is ready and safe.
    pub fn can_leave(&self) -> bool {
        self.state == UnitState::Ready && self.condition >= UNSAFE
    }
}

/// Depots and units by their numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Fleet {
    pub(super) depots: BTreeMap<u64, Depot>,
    pub(super) units: BTreeMap<u64, Unit>,
    /// How many units the contractor can lend.
    pub(super) contract_capacity: u64,
    pub(super) next_depot: u64,
    pub(super) next_unit: u64,
}

impl Default for Fleet {
    fn default() -> Self {
        Self {
            depots: BTreeMap::new(),
            units: BTreeMap::new(),
            contract_capacity: CONTRACT_UNITS,
            next_depot: 1,
            next_unit: 1,
        }
    }
}

/// The units of a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FleetReport {
    pub units: usize,
    pub ready: usize,
    pub in_service: usize,
    /// Those that wait for it too.
    pub in_maintenance: usize,
    pub on_contract: usize,
    /// From 0 to 100, on average.
    pub condition: f64,
}

impl Fleet {
    pub fn report(&self, line: Number) -> FleetReport {
        let mut units: Vec<_> = self.units.iter().collect();
        units.retain(|(_, unit)| unit.line == line);
        units.sort_by_key(|&(&number, _)| Number(number));
        let count = |is_counted: fn(&Unit) -> bool| {
            let units = units.iter();
            units.filter(|(_, unit)| is_counted(unit)).count()
        };
        let conditions = units.iter().map(|(_, unit)| unit.condition);
        FleetReport {
            units: units.len(),
            ready: count(|unit| unit.state == UnitState::Ready),
            in_service: count(Unit::is_in_service),
            in_maintenance: count(Unit::is_in_maintenance),
            on_contract: count(|unit| unit.depot.is_none()),
            condition: if units.is_empty() {
                100.0
            } else {
                conditions.fold(0.0, |sum, it| sum + it) / units.len() as f64
            },
        }
    }

    pub fn depots(&self) -> &BTreeMap<u64, Depot> {
        &self.depots
    }

    pub fn units(&self) -> &BTreeMap<u64, Unit> {
        &self.units
    }

    pub(crate) fn has_names_left(&self) -> bool {
        self.next_depot < MAX_SAFE_INTEGER as u64
    }

    pub(crate) fn add_depot(&mut self, kind: DepotKind, cell: usize) {
        self.depots.insert(self.next_depot, Depot { kind, cell });
        self.next_depot += 1;
    }

    fn units_at(&self, depot: Option<u64>) -> usize {
        let units = self.units.values();
        units.filter(|unit| unit.depot == depot).count()
    }

    fn bays(&self, depot: Option<u64>) -> usize {
        depot.map_or(CONTRACT_BAYS, |depot| {
            modes::depot(self.depots[&depot].kind).bays
        })
    }

    fn depot_with_room(&self, mode: TransitMode) -> Option<u64> {
        let mut depots = self.depots.iter();
        let found = depots.find(|(number, depot)| {
            let definition = modes::depot(depot.kind);
            definition.modes.contains(&mode) && self.units_at(Some(**number)) < definition.storage
        });
        found.map(|(&number, _)| number)
    }

    /// Maintains units, and gives each line as many as it should have.
    pub(super) fn prepare(&mut self, lines: &mut BTreeMap<Number, Line>) {
        self.maintain(lines);
        let numbers: Vec<_> = lines.keys().copied().collect();
        for number in numbers {
            let shortfall = self.equip(number, lines);
            let line = lines.get_mut(&number).expect("the line was just there");
            line.schedule.unit_shortfall = shortfall;
        }
    }

    fn maintain(&mut self, lines: &BTreeMap<Number, Line>) {
        let mut busy: BTreeMap<Option<u64>, usize> = BTreeMap::new();
        for unit in self.units.values_mut() {
            if unit.state != UnitState::Maintenance {
                continue;
            }
            unit.remaining = unit.remaining.saturating_sub(1);
            if unit.remaining == 0 {
                unit.state = UnitState::Ready;
                unit.condition = 100.0;
            } else {
                *busy.entry(unit.depot).or_default() += 1;
            }
        }
        let numbers: Vec<_> = self.units.keys().copied().collect();
        for number in numbers {
            let unit = self.units[&number];
            // Units of lines that do not run let others go first.
            if unit.state != UnitState::AwaitingBay || !lines[&unit.line].is_enabled {
                continue;
            }
            let bays = self.bays(unit.depot);
            let busy = busy.entry(unit.depot).or_default();
            if *busy < bays {
                *busy += 1;
                self.units.insert(
                    number,
                    Unit {
                        state: UnitState::Maintenance,
                        remaining: MAINTENANCE_TICKS,
                        ..unit
                    },
                );
            }
        }
    }

    /// Gives a line units or takes some, and returns how many it still lacks.
    fn equip(&mut self, number: Number, lines: &BTreeMap<Number, Line>) -> u64 {
        let line = &lines[&number];
        let target = line.ledger.fleet_limit;
        let units = self.units.iter();
        let mut owned: Vec<_> = units
            .filter(|(_, unit)| unit.line == number)
            .map(|(&unit, _)| unit)
            .collect();
        for at in (0..owned.len()).rev() {
            if owned.len() as u64 <= target {
                break;
            }
            if !self.units[&owned[at]].is_in_service() {
                self.units.remove(&owned.remove(at));
            }
        }
        if !line.is_enabled {
            return 0;
        }
        for unit in &owned {
            let borrowed = &self.units[unit];
            if borrowed.depot.is_some() || borrowed.state != UnitState::Ready {
                continue;
            }
            if let Some(depot) = self.depot_with_room(line.mode)
                && let Some(unit) = self.units.get_mut(unit)
            {
                unit.depot = Some(depot);
            }
        }
        let mut count = owned.len() as u64;
        while count < target {
            let own = self.depot_with_room(line.mode);
            let own = own.or_else(|| self.retire_idle(number, lines));
            let can_borrow = (self.units_at(None) as u64) < self.contract_capacity;
            let is_possible = own.is_some() || can_borrow;
            if !is_possible || self.next_unit >= MAX_SAFE_INTEGER as u64 {
                break;
            }
            self.add_unit(Unit::new(own, number, line.mode));
            count += 1;
        }
        target.saturating_sub(count)
    }

    pub(super) fn add_unit(&mut self, unit: Unit) -> u64 {
        let number = self.next_unit;
        self.units.insert(number, unit);
        self.next_unit += 1;
        number
    }

    /// Scraps a unit of a line that does not run, and returns the depot that has room
    /// for another line then.
    fn retire_idle(&mut self, line: Number, lines: &BTreeMap<Number, Line>) -> Option<u64> {
        let mode = lines[&line].mode;
        let mut units = self.units.iter();
        let (number, depot) = units.find_map(|(&number, unit)| {
            let depot = unit.depot?;
            let is_idle = matches!(unit.state, UnitState::Ready | UnitState::AwaitingBay)
                && unit.line != line
                && !lines[&unit.line].is_enabled;
            let definition = modes::depot(self.depots[&depot].kind);
            (is_idle && definition.modes.contains(&mode)).then_some((number, depot))
        })?;
        self.units.remove(&number);
        Some(depot)
    }

    /// A unit that can leave for a line.
    pub(super) fn ready_unit(&self, line: Number) -> Option<u64> {
        let mut units = self.units.iter();
        let ready = units.find(|(_, unit)| {
            unit.line == line && unit.state == UnitState::Ready && unit.condition >= UNSAFE
        });
        ready.map(|(&number, _)| number)
    }

    pub(super) fn start(&mut self, unit: u64, vehicle: Number, tick: u64) {
        let unit = self.units.get_mut(&unit).expect("the unit is there");
        unit.state = UnitState::InService(vehicle);
        unit.service_start = tick;
    }

    /// Takes a unit back whose vehicle is gone.
    pub(super) fn release(&mut self, unit: u64, tick: u64) {
        let unit = self.units.get_mut(&unit).expect("the unit is there");
        let wear = tick.saturating_sub(unit.service_start) as f64 * WEAR_PER_TICK;
        unit.condition = f64::max(0.0, unit.condition - wear);
        unit.state = if unit.condition < WORN {
            UnitState::AwaitingBay
        } else {
            UnitState::Ready
        };
    }

    /// How much more a unit costs than the city's own.
    pub(super) fn cost_factor(&self, unit: u64) -> f64 {
        if self.units[&unit].depot.is_none() {
            CONTRACT_COST
        } else {
            1.0
        }
    }
}
