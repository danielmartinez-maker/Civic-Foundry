//! Depots and the units they keep, from `TransitFleetSystem`. A contractor lends
//! units to cities whose depots are full.

use std::collections::{BTreeMap, HashMap};

use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_domain::transit::{DepotKind, TransitMode};

use super::Line;
use super::modes;
use crate::economy::names::{LineNumber, Number, VehicleNumber};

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
    InService(VehicleNumber),
    AwaitingBay,
    Maintenance,
}

/// The rolling stock behind a vehicle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unit {
    /// `None` if it is the contractor's.
    pub depot: Option<u64>,
    pub line: LineNumber,
    pub mode: TransitMode,
    /// From 0 to 100.
    pub condition: f64,
    pub state: UnitState,
    /// Until maintenance is done.
    pub remaining: u64,
    pub service_start: u64,
}

impl Unit {
    pub(super) fn new(depot: Option<u64>, line: LineNumber, mode: TransitMode) -> Self {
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

/// Ephemeral scheduling index. Rebuilt only at prepare; never saved, and updated
/// alongside the authoritative unit map for every mutation inside the pass.
#[derive(Default)]
struct FleetIndex {
    // These are lookup-only; iteration always follows the authoritative BTreeMaps.
    by_line: HashMap<LineNumber, Vec<u64>>,
    occupancy: HashMap<Option<u64>, usize>,
}

impl FleetIndex {
    fn new(fleet: &Fleet) -> Self {
        let mut index = Self::default();
        for (&number, unit) in &fleet.units {
            index.by_line.entry(unit.line).or_default().push(number);
            index.add(unit.depot);
        }
        index
    }

    fn units_at(&self, depot: Option<u64>) -> usize {
        self.occupancy.get(&depot).copied().unwrap_or(0)
    }

    fn add(&mut self, depot: Option<u64>) {
        *self.occupancy.entry(depot).or_default() += 1;
    }

    fn remove(&mut self, depot: Option<u64>) {
        let count = self.occupancy.get_mut(&depot).expect("unit was indexed");
        *count -= 1;
    }

    fn move_to_depot(&mut self, depot: u64) {
        self.remove(None);
        self.add(Some(depot));
    }

    /// Earlier lines can retire a disabled later line's idle unit. Those retired
    /// IDs are removed lazily, without touching any other line's ordered bucket.
    fn take_line(&mut self, number: LineNumber, fleet: &Fleet) -> Vec<u64> {
        let mut units = self.by_line.remove(&number).unwrap_or_default();
        units.retain(|unit| fleet.units.contains_key(unit));
        units
    }
}

impl Fleet {
    pub fn report(&self, line: LineNumber) -> FleetReport {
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

    /// Forgets all units of a line.
    pub(super) fn scrap(&mut self, line: LineNumber) {
        self.units.retain(|_, unit| unit.line != line);
    }

    fn bays(&self, depot: Option<u64>) -> usize {
        depot.map_or(CONTRACT_BAYS, |depot| {
            modes::depot(self.depots[&depot].kind).bays
        })
    }

    fn depot_with_room(&self, mode: TransitMode, index: &FleetIndex) -> Option<u64> {
        let mut depots = self.depots.iter();
        let found = depots.find(|(number, depot)| {
            let definition = modes::depot(depot.kind);
            definition.modes.contains(&mode) && index.units_at(Some(**number)) < definition.storage
        });
        found.map(|(&number, _)| number)
    }

    /// Maintains units, and gives each line as many as it should have.
    pub(super) fn prepare(&mut self, lines: &mut BTreeMap<LineNumber, Line>) {
        self.maintain(lines);
        let mut index = FleetIndex::new(self);
        let numbers: Vec<_> = lines.keys().copied().collect();
        for number in numbers {
            let shortfall = self.equip(number, lines, &mut index);
            let line = lines.get_mut(&number).expect("the line was just there");
            line.schedule.unit_shortfall = shortfall;
        }
    }

    fn maintain(&mut self, lines: &BTreeMap<LineNumber, Line>) {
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
    fn equip(
        &mut self,
        number: LineNumber,
        lines: &BTreeMap<LineNumber, Line>,
        index: &mut FleetIndex,
    ) -> u64 {
        let line = &lines[&number];
        let target = line.ledger.fleet_limit;
        let mut owned = index.take_line(number, self);
        for at in (0..owned.len()).rev() {
            if owned.len() as u64 <= target {
                break;
            }
            if !self.units[&owned[at]].is_in_service() {
                let unit = self
                    .units
                    .remove(&owned.remove(at))
                    .expect("unit was just there");
                index.remove(unit.depot);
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
            if let Some(depot) = self.depot_with_room(line.mode, index)
                && let Some(unit) = self.units.get_mut(unit)
            {
                unit.depot = Some(depot);
                index.move_to_depot(depot);
            }
        }
        let mut count = owned.len() as u64;
        while count < target {
            let own = self.depot_with_room(line.mode, index);
            let own = own.or_else(|| self.retire_idle(number, lines, index));
            let can_borrow = (index.units_at(None) as u64) < self.contract_capacity;
            let is_possible = own.is_some() || can_borrow;
            if !is_possible || self.next_unit >= MAX_SAFE_INTEGER as u64 {
                break;
            }
            self.add_unit(Unit::new(own, number, line.mode));
            index.add(own);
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
    fn retire_idle(
        &mut self,
        line: LineNumber,
        lines: &BTreeMap<LineNumber, Line>,
        index: &mut FleetIndex,
    ) -> Option<u64> {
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
        index.remove(Some(depot));
        Some(depot)
    }

    /// A unit that can leave for a line.
    pub(super) fn ready_unit(&self, line: LineNumber) -> Option<u64> {
        let mut units = self.units.iter();
        let ready = units.find(|(_, unit)| {
            unit.line == line && unit.state == UnitState::Ready && unit.condition >= UNSAFE
        });
        ready.map(|(&number, _)| number)
    }

    pub(super) fn start(&mut self, unit: u64, vehicle: VehicleNumber, tick: u64) {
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

#[cfg(test)]
mod index_tests {
    use super::*;
    use crate::economy::names::StopNumber;
    use std::hint::black_box;
    use std::time::{Duration, Instant};

    // Frozen scan-based algorithm: retain previous allocation decisions as a reference
    // for the tick-local index, including the differing line and unit ID orderings.
    fn reference_units_at(fleet: &Fleet, depot: Option<u64>) -> usize {
        let units = fleet.units.values();
        units.filter(|unit| unit.depot == depot).count()
    }

    fn reference_depot_with_room(fleet: &Fleet, mode: TransitMode) -> Option<u64> {
        let mut depots = fleet.depots.iter();
        let found = depots.find(|(number, depot)| {
            let definition = modes::depot(depot.kind);
            definition.modes.contains(&mode)
                && reference_units_at(fleet, Some(**number)) < definition.storage
        });
        found.map(|(&number, _)| number)
    }

    fn reference_equip(
        fleet: &mut Fleet,
        number: LineNumber,
        lines: &BTreeMap<LineNumber, Line>,
    ) -> u64 {
        let line = &lines[&number];
        let target = line.ledger.fleet_limit;
        let units = fleet.units.iter();
        let mut owned: Vec<_> = units
            .filter(|(_, unit)| unit.line == number)
            .map(|(&unit, _)| unit)
            .collect();
        for at in (0..owned.len()).rev() {
            if owned.len() as u64 <= target {
                break;
            }
            if !fleet.units[&owned[at]].is_in_service() {
                fleet.units.remove(&owned.remove(at));
            }
        }
        if !line.is_enabled {
            return 0;
        }
        for unit in &owned {
            let borrowed = &fleet.units[unit];
            if borrowed.depot.is_some() || borrowed.state != UnitState::Ready {
                continue;
            }
            if let Some(depot) = reference_depot_with_room(fleet, line.mode)
                && let Some(unit) = fleet.units.get_mut(unit)
            {
                unit.depot = Some(depot);
            }
        }
        let mut count = owned.len() as u64;
        while count < target {
            let own = reference_depot_with_room(fleet, line.mode);
            let own = own.or_else(|| reference_retire_idle(fleet, number, lines));
            let can_borrow = (reference_units_at(fleet, None) as u64) < fleet.contract_capacity;
            let is_possible = own.is_some() || can_borrow;
            if !is_possible || fleet.next_unit >= MAX_SAFE_INTEGER as u64 {
                break;
            }
            fleet.add_unit(Unit::new(own, number, line.mode));
            count += 1;
        }
        target.saturating_sub(count)
    }

    fn reference_retire_idle(
        fleet: &mut Fleet,
        line: LineNumber,
        lines: &BTreeMap<LineNumber, Line>,
    ) -> Option<u64> {
        let mode = lines[&line].mode;
        let mut units = fleet.units.iter();
        let (number, depot) = units.find_map(|(&number, unit)| {
            let depot = unit.depot?;
            let is_idle = matches!(unit.state, UnitState::Ready | UnitState::AwaitingBay)
                && unit.line != line
                && !lines[&unit.line].is_enabled;
            let definition = modes::depot(fleet.depots[&depot].kind);
            (is_idle && definition.modes.contains(&mode)).then_some((number, depot))
        })?;
        fleet.units.remove(&number);
        Some(depot)
    }

    fn reference_prepare(fleet: &mut Fleet, lines: &mut BTreeMap<LineNumber, Line>) {
        fleet.maintain(lines);
        let numbers: Vec<_> = lines.keys().copied().collect();
        for number in numbers {
            let shortfall = reference_equip(fleet, number, lines);
            lines.get_mut(&number).unwrap().schedule.unit_shortfall = shortfall;
        }
    }

    fn fixture(n: usize, ample: bool) -> (Fleet, BTreeMap<LineNumber, Line>) {
        let mut fleet = Fleet::default();
        let mut lines = BTreeMap::new();
        for (i, mode) in [
            TransitMode::Bus,
            TransitMode::Brt,
            TransitMode::Tram,
            TransitMode::Metro,
        ]
        .into_iter()
        .cycle()
        .take(n)
        .enumerate()
        {
            let line = LineNumber::new((i + 1) as u64);
            let item = Line {
                name: format!("Line {}", i + 1),
                mode,
                stops: [1, 2].map(StopNumber::new).to_vec(),
                headway: 20,
                fare: 0.0,
                is_enabled: true,
                ledger: prism_domain::transit::LineLedger {
                    fleet_limit: 6,
                    ..Default::default()
                },
                connection_hold_ticks: 0,
                schedule: Default::default(),
                last_arrivals: BTreeMap::new(),
            };
            lines.insert(line, item);
            let kind = if i % 4 == 3 {
                DepotKind::RailYard
            } else {
                DepotKind::BusDepot
            };
            if ample || i.is_multiple_of(3) {
                let id = fleet.next_depot;
                fleet.add_depot(kind, i);
                if ample {
                    for _ in 0..6 {
                        fleet.add_unit(Unit::new(Some(id), line, mode));
                    }
                }
            }
        }
        if !ample {
            reference_prepare(&mut fleet, &mut lines);
        }
        (fleet, lines)
    }

    #[test]
    fn fleet_index_matches_reference() {
        for n in [0, 1, 5, 23, 101] {
            for ample in [false, true] {
                let (mut actual, mut lines) = fixture(n, ample);
                for (i, unit) in actual.units.values_mut().enumerate() {
                    match i % 7 {
                        0 => unit.state = UnitState::InService(VehicleNumber::new(123)),
                        1 => {
                            unit.state = UnitState::Maintenance;
                            unit.remaining = 2;
                            unit.condition = 40.0;
                        }
                        2 => {
                            unit.state = UnitState::AwaitingBay;
                            unit.condition = 30.0;
                        }
                        _ => {}
                    }
                }
                let (mut expected, mut reference_lines) = (actual.clone(), lines.clone());
                for tick in 0..15 {
                    for (id, line) in &mut lines {
                        line.is_enabled = !(id.get() + tick).is_multiple_of(4);
                        line.ledger.fleet_limit = (id.get() + tick) % 9;
                    }
                    reference_lines.clone_from(&lines);
                    reference_prepare(&mut expected, &mut reference_lines);
                    actual.prepare(&mut lines);
                    assert_eq!(actual, expected, "n={n}, ample={ample}, tick={tick}");
                    assert_eq!(lines, reference_lines, "n={n}, ample={ample}, tick={tick}");
                }
            }
        }
    }

    #[test]
    fn fleet_index_retires_later_line_units_and_updates_contract_room() {
        let (_, mut lines) = fixture(2, true);
        let mut fleet = Fleet::default();
        fleet.add_depot(DepotKind::BusDepot, 1);
        lines
            .get_mut(&LineNumber::new(1))
            .unwrap()
            .ledger
            .fleet_limit = 3;
        let later = lines.get_mut(&LineNumber::new(2)).unwrap();
        later.ledger.fleet_limit = 12;
        later.is_enabled = false;
        for _ in 0..12 {
            fleet.add_unit(Unit::new(Some(1), LineNumber::new(2), TransitMode::Brt));
        }
        // The contractor's ready unit can go to a depot only after capacity
        // is freed; the first line must retire the lowest eligible IDs.
        fleet.add_unit(Unit::new(None, LineNumber::new(1), TransitMode::Bus));
        let (mut expected, mut reference_lines) = (fleet.clone(), lines.clone());
        reference_prepare(&mut expected, &mut reference_lines);
        fleet.prepare(&mut lines);
        assert_eq!(fleet, expected);
        assert_eq!(lines, reference_lines);
        assert!(!fleet.units.contains_key(&1));
        assert!(!fleet.units.contains_key(&2));
        assert_eq!(fleet.units[&13].depot, None);
        assert_eq!(fleet.units[&14].depot, Some(1));
        assert_eq!(fleet.units[&15].depot, Some(1));
        assert_eq!(lines[&LineNumber::new(1)].schedule.unit_shortfall, 0);

        // A newly placed depot receives the contract unit, so the indexed
        // contract occupancy must be decremented during the pass.
        fleet.add_depot(DepotKind::BusDepot, 2);
        expected.clone_from(&fleet);
        reference_prepare(&mut expected, &mut reference_lines);
        fleet.prepare(&mut lines);
        assert_eq!(fleet, expected);
        assert_eq!(lines, reference_lines);
        assert_eq!(fleet.units[&13].depot, Some(2));
    }

    // Run explicitly with --release and --ignored. Time only prepare, not allocation
    // of the test fixture or cloning the old/new city state.
    #[test]
    #[ignore = "manual wall-clock benchmark"]
    fn fleet_index_benchmark() {
        for n in [20, 200, 1000] {
            let (fleet, lines) = fixture(n, true);
            let mut index = Duration::ZERO;
            let mut reference = Duration::ZERO;
            for _ in 0..8 {
                let (mut a, mut al) = (fleet.clone(), lines.clone());
                let (mut b, mut bl) = (fleet.clone(), lines.clone());
                let start = Instant::now();
                black_box(&mut a).prepare(black_box(&mut al));
                index += start.elapsed();
                let start = Instant::now();
                reference_prepare(black_box(&mut b), black_box(&mut bl));
                reference += start.elapsed();
                assert_eq!(a, b);
                assert_eq!(al, bl);
            }
            eprintln!(
                "{n} lines, {} units: scan {:.3} ms, indexed {:.3} ms, ratio {:.2}x",
                fleet.units.len(),
                reference.as_secs_f64() * 125.0,
                index.as_secs_f64() * 125.0,
                reference.as_secs_f64() / index.as_secs_f64()
            );
        }
    }
}
