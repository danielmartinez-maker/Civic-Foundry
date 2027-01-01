//! Vehicles that wait at junctions until it is their turn.
//!
//! What is kept here belongs to cells of the map, so it lasts for as long as the streets
//! do, however often the network is built again.

use std::cmp::Ordering;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};

use prism_domain::cadastre::id_order::{compare_ids, id_key};
use prism_domain::compat::city_save::{
    OldApproach, OldQueued, SavedControl, SavedCredit, SavedJunctionControl, SavedJunctionTiming,
    SavedJunctions, SavedPriority, SavedQueue, SavedQueued, SavedRelease, SavedReleases, SavedStep,
};
use prism_domain::js_math::MAX_SAFE_INTEGER;

use crate::congestion::Congestion;
use crate::ecs::Lookup;
use crate::ecs::Workers;
use crate::network::{Network, Turn, TurnCells};
use crate::roads::RoadKind;
use crate::signals::{Control, InvalidTiming, Light, SignalTiming};

pub(crate) const TICKS_PER_MINUTE: f64 = 600.0;
/// How much of a lane's traffic gets through where everybody stops.
pub(crate) const STOP_SHARE: f64 = 0.5;
/// How much of a lane's traffic gets into a roundabout if nobody comes from other ways.
const ENTRY_SHARE: f64 = 0.8;
/// How much less it is for each other way with traffic, which has to be let pass.
const YIELD_SHARE: f64 = 0.15;
/// What it costs to build a roundabout.
pub const ROUNDABOUT_COST: f64 = 2_500.0;
const MOST_CREDIT_TICKS: f64 = 10.0;
/// How often a full street takes in one more.
const TICKS_PER_SQUEEZE: u64 = 20;
/// Weights this close to nothing are.
const TOLERANCE: f64 = 1e-9;
/// Players control junctions from this many streets on.
const FEWEST_STREETS: usize = 3;

/// How much of a lane's traffic gets into a roundabout, by how many other ways have some.
pub(crate) fn entry_share(others: usize) -> f64 {
    // No more than four streets meet.
    ENTRY_SHARE - YIELD_SHARE * others.min(3) as f64
}

/// A vehicle that waits to make a turn.
#[derive(Clone, Debug, PartialEq)]
pub struct Queued {
    pub vehicle: String,
    /// How many travelers are still to get through.
    pub weight: f64,
    pub since: u64,
    pub is_emergency: bool,
}

impl Queued {
    fn priority(&self) -> SavedPriority {
        if self.is_emergency {
            SavedPriority::Emergency
        } else {
            SavedPriority::Normal
        }
    }

    /// Who goes first.
    fn order(&self, other: &Self) -> Ordering {
        other
            .is_emergency
            .cmp(&self.is_emergency)
            .then_with(|| self.since.cmp(&other.since))
            .then_with(|| compare_ids(&self.vehicle, &other.vehicle))
    }
}

impl TryFrom<SavedQueued> for Queued {
    type Error = InvalidVehicle;

    fn try_from(saved: SavedQueued) -> Result<Self, InvalidVehicle> {
        let is_valid = !saved.vehicle_id.is_empty()
            && saved.traveler_weight.is_finite()
            && saved.traveler_weight > 0.0
            && saved.queued_tick <= MAX_SAFE_INTEGER as u64;
        is_valid
            .then_some(Self {
                vehicle: saved.vehicle_id,
                weight: saved.traveler_weight,
                since: saved.queued_tick,
                is_emergency: saved.priority == SavedPriority::Emergency,
            })
            .ok_or(InvalidVehicle)
    }
}

/// A vehicle that may go, and the turn it makes.
#[derive(Clone, Debug, PartialEq)]
struct Released {
    vehicle: String,
    turn: TurnCells,
}

/// Something saved names no junction or turn, or does not fit together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidJunctions;

impl From<InvalidVehicle> for InvalidJunctions {
    fn from(_: InvalidVehicle) -> Self {
        Self
    }
}

impl From<InvalidTiming> for InvalidJunctions {
    fn from(_: InvalidTiming) -> Self {
        Self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlRefusal {
    NoJunction,
    TooFewStreets,
    InsufficientFunds,
}

/// The vehicle has no name or no weight, or came at no real time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidVehicle;

/// The turn from a street onto an edge. Without a street on that edge, the only turn there is.
fn turn_onto(network: &Network, [from, at]: [usize; 2], next: Option<&str>) -> Option<TurnCells> {
    let onto = next.and_then(|name| network.edge_cells(name));
    let onto = onto.filter(|edge| edge[0] == at);
    if let Some(turn) = onto.and_then(|[_, to]| network.turn_through([from, at, to])) {
        return Some(network.turn_cells(turn));
    }
    let way = network.way_through([from, at])?;
    match network.turns_after(way) {
        [only] => Some(network.turn_cells(only)),
        _ => None,
    }
}

/// Junctions and turns are given by position in the network, which must be the
/// one that `keep_existing` saw last.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Junctions {
    /// What the player chose, by cell.
    controls: HashMap<usize, Control>,
    timings: HashMap<usize, SignalTiming>,
    /// By cell and turn, in the order they go. Never empty.
    queues: HashMap<usize, Vec<(TurnCells, Vec<Queued>)>>,
    /// Vehicles that may go but have not left yet, by cell and in the order of
    /// their names. Never empty.
    released: HashMap<usize, Vec<Released>>,
    /// How many more travelers fit on each carriageway. It is found out again each tick and not
    /// saved.
    room_left: Vec<f64>,
    /// How many travelers a turn may still let through.
    credits: Lookup<TurnCells, f64>,
    last_steps: HashMap<usize, u64>,
    /// Everyone in `queues` and `released`, with their turn.
    vehicles: HashMap<String, TurnCells>,
}

impl Junctions {
    /// Those who wait to make a turn.
    fn queue(&self, turn: TurnCells) -> Option<&Vec<Queued>> {
        let queues = self.queues.get(&turn[1])?;
        let queue = queues.iter().find(|it| it.0 == turn)?;
        Some(&queue.1)
    }

    /// Changes the queue of a turn, if there is one.
    fn edit_queue(&mut self, turn: TurnCells, edit: impl FnOnce(&mut Vec<Queued>)) {
        let Entry::Occupied(mut queues) = self.queues.entry(turn[1]) else {
            return;
        };
        let all = queues.get_mut();
        let Some(at) = all.iter().position(|it| it.0 == turn) else {
            return;
        };
        edit(&mut all[at].1);
        if all[at].1.is_empty() {
            all.swap_remove(at);
            if all.is_empty() {
                queues.remove();
            }
        }
    }

    pub fn load(saved: SavedJunctions, network: &Network) -> Result<Self, InvalidJunctions> {
        let mut junctions = Self::default();
        let cells = network.cells_by_name();
        // Only busy cities need the names of all turns.
        let is_quiet = saved.queues.is_empty()
            && saved.pending_released.is_empty()
            && saved.service_credits.is_empty();
        let turns = if is_quiet {
            HashMap::new()
        } else {
            network.turns_by_name()
        };
        let cell = |name: &str| cells.get(name).copied().ok_or(InvalidJunctions);
        let turn = |name: &str| turns.get(name).copied().ok_or(InvalidJunctions);

        for control in saved.controls {
            let cell = cell(&control.junction_id)?;
            junctions.controls.insert(cell, control.control_type.into());
        }
        for name in saved.roundabouts.into_iter().flatten() {
            let old = junctions.controls.insert(cell(&name)?, Control::Roundabout);
            if old.is_some() {
                return Err(InvalidJunctions);
            }
        }
        for saved in saved.signal_timings.into_iter().flatten() {
            let timing = saved.timing.try_into()?;
            let old = junctions.timings.insert(cell(&saved.junction_id)?, timing);
            if old.is_some() {
                return Err(InvalidJunctions);
            }
        }
        for queue in saved.queues {
            let turn = turn(&queue.movement_id)?;
            for entry in queue.entries {
                junctions.enqueue(turn, entry.try_into()?);
            }
        }
        for releases in saved.pending_released {
            let cell = cell(&releases.junction_id)?;
            let mut released = Vec::with_capacity(releases.releases.len());
            for release in releases.releases {
                let turn = turn(&release.movement_id)?;
                let vehicle = release.vehicle_id;
                if turn[1] != cell || junctions.vehicles.insert(vehicle.clone(), turn).is_some() {
                    return Err(InvalidJunctions);
                }
                released.push(Released { vehicle, turn });
            }
            if released.is_empty() {
                continue;
            }
            released.sort_by(|a, b| compare_ids(&a.vehicle, &b.vehicle));
            if junctions.released.insert(cell, released).is_some() {
                return Err(InvalidJunctions);
            }
        }
        for credit in saved.service_credits {
            if credit.credit < 0.0 {
                return Err(InvalidJunctions);
            }
            let turn = turn(&credit.movement_id)?;
            junctions.credits.insert(turn, credit.credit);
        }
        for step in saved.last_stepped_ticks {
            // The game keeps those of junctions that are gone, and drops them here.
            if let Some(&cell) = cells.get(&step.junction_id) {
                junctions.last_steps.insert(cell, safe(step.tick)?);
            }
        }
        Ok(junctions)
    }

    /// Adds those who wait in a save from before V10. `next` gives the edge that a vehicle
    /// takes after the junction, or `None` if there is no such vehicle.
    pub fn restore_old_queues<'a>(
        &mut self,
        saved: &BTreeMap<String, Vec<OldApproach>>,
        network: &Network,
        next: impl Fn(&str) -> Option<Option<&'a str>>,
    ) -> Result<(), InvalidJunctions> {
        for (node, approaches) in saved {
            let at = network.node_cell(node).ok_or(InvalidJunctions)?;
            for approach in approaches {
                let edge = network.edge_cells(&approach.incoming_edge_id);
                let from = edge.filter(|edge| edge[1] == at).ok_or(InvalidJunctions)?[0];
                for entry in &approach.entries {
                    let next = next(&entry.vehicle_id).ok_or(InvalidJunctions)?;
                    let turn = turn_onto(network, [from, at], next).ok_or(InvalidJunctions)?;
                    let vehicle = entry.vehicle_id.clone();
                    if self.vehicles.contains_key(&vehicle) {
                        return Err(InvalidJunctions);
                    }
                    if entry.released {
                        self.vehicles.insert(vehicle.clone(), turn);
                        let released = self.released.entry(at).or_default();
                        released.push(Released { vehicle, turn });
                        released.sort_by(|a, b| compare_ids(&a.vehicle, &b.vehicle));
                        continue;
                    }
                    let queued = SavedQueued {
                        vehicle_id: vehicle,
                        traveler_weight: entry.traveler_weight,
                        queued_tick: entry.queued_tick,
                        priority: entry.priority,
                    };
                    self.enqueue(turn, queued.try_into()?);
                }
            }
        }
        Ok(())
    }

    /// As in a save, in the order of names.
    pub fn saved(&self, network: &Network) -> SavedJunctions {
        let mut saved = SavedJunctions::default();
        let (mut roundabouts, mut timings) = (Vec::new(), Vec::new());
        for (index, junction) in network.junctions().iter().enumerate() {
            let cell = junction.cell;
            let junction_id = || network.junction_name(index);
            if let Some(&control) = self.controls.get(&cell) {
                let mut keep = |control_type| {
                    saved.controls.push(SavedJunctionControl {
                        junction_id: junction_id(),
                        control_type,
                    });
                };
                match control {
                    Control::Stop => keep(SavedControl::Stop),
                    Control::Signal => keep(SavedControl::Signal),
                    Control::Roundabout => roundabouts.push(junction_id()),
                }
            }
            if let Some(&timing) = self.timings.get(&cell) {
                timings.push(SavedJunctionTiming {
                    junction_id: junction_id(),
                    timing: timing.into(),
                });
            }
            if let Some(released) = self.released.get(&cell) {
                let release = |released: &Released| {
                    let turn = network.turn_through(released.turn)?;
                    Some(SavedRelease {
                        vehicle_id: released.vehicle.clone(),
                        movement_id: network.turn_name(turn),
                    })
                };
                saved.pending_released.push(SavedReleases {
                    junction_id: junction_id(),
                    releases: released.iter().filter_map(release).collect(),
                });
            }
            if let Some(&tick) = self.last_steps.get(&cell) {
                saved.last_stepped_ticks.push(SavedStep {
                    junction_id: junction_id(),
                    tick,
                });
            }
        }
        saved.roundabouts = (!roundabouts.is_empty()).then_some(roundabouts);
        saved.signal_timings = (!timings.is_empty()).then_some(timings);
        for turn in network.turns() {
            let cells = network.turn_cells(turn);
            if let Some(queue) = self.queue(cells) {
                saved.queues.push(SavedQueue {
                    movement_id: network.turn_name(turn),
                    entries: queue.iter().map(save_queued).collect(),
                });
            }
            if let Some(&credit) = self.credits.get(&cells) {
                saved.service_credits.push(SavedCredit {
                    movement_id: network.turn_name(turn),
                    credit,
                });
            }
        }
        saved
    }

    /// As in saves from before V10, by junction and then by the street that those who
    /// wait come from. Later saves still have it.
    pub fn saved_by_street(&self, network: &Network) -> BTreeMap<String, Vec<OldApproach>> {
        let mut entries: BTreeMap<(usize, String), Vec<Queued>> = BTreeMap::new();
        let mut released = entries.clone();
        for ([from, at, _], queue) in self.queues.values().flatten() {
            let edge = network.edge_name([*from, *at]);
            let entries = entries.entry((*at, edge)).or_default();
            entries.extend(queue.iter().cloned());
        }
        for Released { vehicle, turn } in self.released.values().flatten() {
            let [from, at, _] = *turn;
            let key = (at, network.edge_name([from, at]));
            entries.entry(key.clone()).or_default();
            released.entry(key).or_default().push(Queued {
                vehicle: vehicle.clone(),
                weight: 0.0,
                since: 0,
                is_emergency: false,
            });
        }
        let mut saved: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (key, mut waiting) in entries {
            let mut released = released.remove(&key).unwrap_or_default();
            waiting.sort_by(Queued::order);
            released.sort_by(Queued::order);
            let entry = |queued: &Queued, released| OldQueued {
                vehicle_id: queued.vehicle.clone(),
                traveler_weight: queued.weight,
                queued_tick: queued.since,
                priority: queued.priority(),
                released,
            };
            let waiting = waiting.iter().map(|queued| entry(queued, false));
            let released = released.iter().map(|queued| entry(queued, true));
            let (at, incoming_edge_id) = key;
            let approaches = saved.entry(network.node_name(at)).or_default();
            approaches.push(OldApproach {
                incoming_edge_id,
                entries: waiting.chain(released).collect(),
            });
        }
        for approaches in saved.values_mut() {
            let edge = |approach: &OldApproach| id_key(&approach.incoming_edge_id);
            approaches.sort_by_cached_key(edge);
        }
        saved
    }

    /// Forgets what belongs to streets that are gone, with the vehicles there.
    pub(crate) fn keep_existing(&mut self, network: &Network) {
        let has_junction = |cell: usize| network.junction_at(cell).is_some();
        let has_turn = |cells: TurnCells| network.turn_through(cells).is_some();
        self.controls.retain(|&cell, _| has_junction(cell));
        self.timings.retain(|&cell, _| has_junction(cell));
        self.last_steps.retain(|&cell, _| has_junction(cell));
        self.credits.retain(|&cells, _| has_turn(cells));
        let vehicles = &mut self.vehicles;
        self.queues.retain(|_, queues| {
            queues.retain(|(cells, queue)| {
                let stays = has_turn(*cells);
                if !stays {
                    for queued in queue {
                        vehicles.remove(&queued.vehicle);
                    }
                }
                stays
            });
            !queues.is_empty()
        });
        self.released.retain(|_, released| {
            released.retain(|released| {
                let stays = has_turn(released.turn);
                if !stays {
                    vehicles.remove(&released.vehicle);
                }
                stays
            });
            !released.is_empty()
        });
    }

    /// Where an arterial arrives, there are signals unless the player chose stops.
    pub fn control(&self, network: &Network, junction: usize) -> Control {
        let cell = network.junctions()[junction].cell;
        let mut arriving = network.arriving(junction).iter();
        self.controls.get(&cell).copied().unwrap_or_else(|| {
            if arriving.any(|&way| network.road_kind(way) == RoadKind::Arterial) {
                Control::Signal
            } else {
                Control::Stop
            }
        })
    }

    pub fn set_control(
        &mut self,
        network: &Network,
        cell: usize,
        control: Control,
    ) -> Result<(), ControlRefusal> {
        controllable(network, cell)?;
        self.controls.insert(cell, control);
        Ok(())
    }

    /// Goes back to what is usual there.
    pub(crate) fn reset_control(&mut self, cell: usize) {
        self.controls.remove(&cell);
    }

    pub fn timing(&self, cell: usize) -> SignalTiming {
        self.timings.get(&cell).copied().unwrap_or_default()
    }

    /// `None` goes back to the usual timing. Without signals it has no effect.
    pub fn set_timing(
        &mut self,
        network: &Network,
        cell: usize,
        timing: Option<SignalTiming>,
    ) -> Result<(), ControlRefusal> {
        controllable(network, cell)?;
        match timing {
            Some(timing) => self.timings.insert(cell, timing),
            None => self.timings.remove(&cell),
        };
        Ok(())
    }

    /// Lets a vehicle wait to make a turn, unless it already waits somewhere.
    pub fn enqueue(&mut self, turn: TurnCells, vehicle: Queued) {
        if self.vehicles.contains_key(&vehicle.vehicle) {
            return;
        }
        self.vehicles.insert(vehicle.vehicle.clone(), turn);
        let queues = self.queues.entry(turn[1]).or_default();
        let at = queues.iter().position(|it| it.0 == turn);
        let at = at.unwrap_or_else(|| {
            queues.push((turn, Vec::new()));
            queues.len() - 1
        });
        let queue = &mut queues[at].1;
        let place = queue.partition_point(|other| other.order(&vehicle).is_le());
        queue.insert(place, vehicle);
    }

    /// Takes a vehicle away, because it has left or is gone.
    pub fn remove(&mut self, vehicle: &str) {
        let Some(turn) = self.vehicles.remove(vehicle) else {
            return;
        };
        self.edit_queue(turn, |queue| queue.retain(|it| it.vehicle != vehicle));
        if let Entry::Occupied(mut released) = self.released.entry(turn[1]) {
            released.get_mut().retain(|it| it.vehicle != vehicle);
            if released.get().is_empty() {
                released.remove();
            }
        }
    }

    /// Whether a vehicle waits here or may go.
    pub fn holds(&self, vehicle: &str) -> bool {
        self.vehicles.contains_key(vehicle)
    }

    /// Whether a vehicle may make its turn now.
    pub fn lets_go(&self, vehicle: &str) -> bool {
        let turn = self.vehicles.get(vehicle);
        let released = turn.and_then(|turn| self.released.get(&turn[1]));
        released.is_some_and(|it| it.iter().any(|it| it.vehicle == vehicle))
    }

    /// Takes all vehicles away for which this is true.
    pub(crate) fn remove_if(&mut self, is_removed: impl Fn(&str) -> bool) {
        let names = self.vehicles.keys().filter(|name| is_removed(name));
        for name in names.cloned().collect::<Vec<_>>() {
            self.remove(&name);
        }
    }

    /// The junctions with vehicles, by position.
    pub fn busy(&self, network: &Network) -> Vec<usize> {
        let cells = self.queues.keys().chain(self.released.keys()).copied();
        let mut busy: Vec<_> = cells.filter_map(|cell| network.junction_at(cell)).collect();
        busy.sort_unstable();
        busy.dedup();
        busy
    }

    /// Finds out how many more fit on each carriageway, before anyone moves in a tick. Now and
    /// then one more squeezes in where none do, or streets that wait for each other in a ring
    /// would do so forever.
    pub fn see_streets(&mut self, streets: &[Congestion], network: &Network, tick: u64) {
        let least = if tick.is_multiple_of(TICKS_PER_SQUEEZE) {
            f64::MIN_POSITIVE
        } else {
            0.0
        };
        let left = |(way, it): (usize, &Congestion)| {
            f64::max(network.road_kind(way).room() - it.weighted_vehicles, least)
        };
        self.room_left.clear();
        self.room_left.extend(streets.iter().enumerate().map(left));
    }

    /// Someone moves onto a carriageway.
    pub fn enter(&mut self, way: usize, weight: f64) {
        if let Some(left) = self.room_left.get_mut(way) {
            *left -= weight;
        }
    }

    /// Whether a carriageway takes nobody in for the rest of the tick.
    pub fn is_full(&self, way: usize) -> bool {
        self.room_left.get(way).is_some_and(|&left| left <= 0.0)
    }

    /// How many vehicles wait at a cell.
    pub fn queue_length(&self, cell: usize) -> usize {
        let queues = self.queues.get(&cell).into_iter().flatten();
        queues.map(|(_, queue)| queue.len()).sum()
    }

    /// Who may go at a junction already, in the order of their names.
    pub fn released_at(&self, network: &Network, junction: usize) -> impl Iterator<Item = &str> {
        let released = self.released.get(&network.junctions()[junction].cell);
        released.into_iter().flatten().map(|it| it.vehicle.as_str())
    }

    /// Lets vehicles through a junction and returns who may go, in the order of
    /// their names. Until they have all been removed, nobody else goes.
    /// `open_share` says how much of a carriageway is free of crashes, from 0 to 1.
    pub fn step(
        &mut self,
        network: &Network,
        junction: usize,
        tick: u64,
        open_share: impl Fn(usize) -> f64,
    ) -> Vec<&str> {
        let cell = network.junctions()[junction].cell;
        if !self.released.contains_key(&cell) {
            let Some(elapsed) = self.elapsed(cell, tick) else {
                return Vec::new();
            };
            let Some(mut queues) = self.queues.remove(&cell) else {
                return Vec::new();
            };
            let outcome = self.release(network, junction, &mut queues, tick, elapsed, open_share);
            let new = self.apply(cell, queues, outcome);
            self.credits.extend(new);
            if !self.released.contains_key(&cell) {
                return Vec::new();
            }
        }
        let released = self.released[&cell].iter();
        released.map(|released| released.vehicle.as_str()).collect()
    }

    /// Lets those through who wait at a junction. Nothing but `queues` changes.
    fn release(
        &self,
        network: &Network,
        junction: usize,
        queues: &mut Vec<(TurnCells, Vec<Queued>)>,
        tick: u64,
        elapsed: f64,
        open_share: impl Fn(usize) -> f64,
    ) -> Outcome {
        // In no order that means anything.
        let turn = |at: usize| Some((at, *network.turn_through(queues[at].0)?));
        let waiting: Vec<(usize, Turn)> = (0..queues.len()).filter_map(turn).collect();
        if waiting.is_empty() {
            return Outcome::default();
        }
        let place = |(at, _): &(usize, Turn)| self.credits.find(&queues[*at].0);
        let places: Vec<_> = waiting.iter().map(place).collect();
        let credit = |place: &Option<_>| (place.map_or(0.0, |it| *self.credits.at(it)), false);
        let credits = places.iter().map(credit).collect();
        let mut gate = Gate {
            queues,
            credits,
            elapsed,
            released: Vec::new(),
        };
        let capacity = |turn: &Turn, lanes: u32| {
            let lane = network.road_kind(turn.from).lane_capacity();
            f64::from(lanes) * lane * open_share(turn.from) / TICKS_PER_MINUTE
        };

        // An ambulance gets through where others do not fit.
        let may_enter = |gate: &Gate, at: usize, turn: &Turn| {
            gate.queues[at].1[0].is_emergency || !self.is_full(turn.to)
        };

        match self.control(network, junction) {
            Control::Stop => {
                let ways: HashSet<_> = waiting.iter().map(|(_, turn)| turn.from).collect();
                for (row, (_, turn)) in waiting.iter().enumerate() {
                    gate.add_credit(row, capacity(turn, 1) * STOP_SHARE / ways.len() as f64);
                }
                let free = waiting.iter().enumerate();
                let free = free.filter(|(_, (at, turn))| may_enter(&gate, *at, turn));
                let free: Vec<_> = free.map(|(row, &(at, _))| (row, at)).collect();
                gate.discharge_first(&free);
            }
            Control::Roundabout => {
                let mut turns_of: BTreeMap<usize, u32> = BTreeMap::new();
                for (_, turn) in &waiting {
                    *turns_of.entry(turn.from).or_default() += 1;
                }
                let share = entry_share(turns_of.len() - 1);
                for (row, (at, turn)) in waiting.iter().enumerate() {
                    // The turns of a street share its lane.
                    let per_tick = capacity(turn, 1) * share / f64::from(turns_of[&turn.from]);
                    gate.add_credit(row, per_tick);
                    if may_enter(&gate, *at, turn) {
                        gate.discharge(row, *at);
                    }
                }
            }
            Control::Signal => {
                let timing = self.timing(network.junctions()[junction].cell);
                let mut on_red = Vec::new();
                for (row, (at, turn)) in waiting.iter().enumerate() {
                    let light = timing.light(turn.kind, network.is_horizontal(turn.from), tick);
                    if light == Light::Red {
                        continue;
                    }
                    let lanes = network.road_kind(turn.from).lanes();
                    gate.add_credit(row, capacity(turn, lanes));
                    if !may_enter(&gate, *at, turn) {
                        continue;
                    }
                    if light == Light::Green {
                        gate.discharge(row, *at);
                    } else {
                        on_red.push((row, *at));
                    }
                }
                if gate.released.is_empty() {
                    gate.discharge_first(&on_red);
                }
            }
        }
        let Gate {
            queues,
            credits,
            mut released,
            ..
        } = gate;
        released.sort_by(|a, b| compare_ids(&a.vehicle, &b.vehicle));
        let (mut known, mut new_credits) = (Vec::with_capacity(places.len()), Vec::new());
        // The others keep what they have, if anything.
        for (row, (credit, _)) in credits.into_iter().enumerate().filter(|it| it.1.1) {
            match places[row] {
                Some(place) => known.push((place, credit)),
                None => new_credits.push((queues[waiting[row].0].0, credit)),
            }
        }
        queues.retain(|it| !it.1.is_empty());
        Outcome {
            released,
            credits: known,
            new_credits,
        }
    }

    /// Notes what happened at a junction, and puts back those who still wait. Returns the credit
    /// of turns that had none, which would change where that of others is.
    fn apply(
        &mut self,
        cell: usize,
        queues: Vec<(TurnCells, Vec<Queued>)>,
        outcome: Outcome,
    ) -> Vec<(TurnCells, f64)> {
        if !queues.is_empty() {
            self.queues.insert(cell, queues);
        }
        for (place, credit) in outcome.credits {
            *self.credits.at_mut(place) = credit;
        }
        if !outcome.released.is_empty() {
            self.released.insert(cell, outcome.released);
        }
        outcome.new_credits
    }

    /// For how many ticks nobody was let through a junction, or `None` if that was done in this
    /// one. Now it is.
    fn elapsed(&mut self, cell: usize, tick: u64) -> Option<f64> {
        let last = self.last_steps.insert(cell, tick);
        let elapsed = last.map_or(1, |last| tick.saturating_sub(last).max(1));
        (last != Some(tick)).then_some(elapsed as f64)
    }

    /// Calls `step` for all junctions, as long as nobody moves onto another street meanwhile.
    pub fn step_all(
        &mut self,
        network: &Network,
        tick: u64,
        open_share: impl Fn(usize) -> f64 + Sync,
        cores: &Workers,
    ) {
        let mut work = Vec::new();
        for junction in self.busy(network) {
            let cell = network.junctions()[junction].cell;
            if self.released.contains_key(&cell) {
                continue;
            }
            if let Some(elapsed) = self.elapsed(cell, tick)
                && let Some(queues) = self.queues.remove(&cell)
            {
                work.push((junction, elapsed, queues));
            }
        }
        let release = |_: usize, (junction, elapsed, queues): &mut (usize, f64, Vec<_>)| {
            Some(self.release(network, *junction, queues, tick, *elapsed, &open_share))
        };
        let outcomes = cores.change(&mut work, release);
        let mut new = Vec::new();
        for ((junction, _, queues), outcome) in work.into_iter().zip(outcomes) {
            new.extend(self.apply(network.junctions()[junction].cell, queues, outcome));
        }
        self.credits.extend(new);
    }
}

/// What a step does at a junction.
#[derive(Default)]
struct Outcome {
    /// In the order of their names.
    released: Vec<Released>,
    /// What the turns have left.
    credits: Vec<((usize, usize), f64)>,
    /// The same of those that had nothing yet.
    new_credits: Vec<(TurnCells, f64)>,
}

/// A junction while it lets vehicles through.
struct Gate<'a> {
    queues: &'a mut Vec<(TurnCells, Vec<Queued>)>,
    /// Of the turns that exist and where somebody waits, and whether they got more.
    credits: Vec<(f64, bool)>,
    elapsed: f64,
    released: Vec<Released>,
}

impl Gate<'_> {
    fn add_credit(&mut self, row: usize, per_tick: f64) {
        let most = f64::max(1.0, per_tick * MOST_CREDIT_TICKS);
        let credit = self.credits[row].0 + per_tick * self.elapsed;
        self.credits[row] = (most.min(credit), true);
    }

    /// Lets the turn go whose first vehicle comes before all others.
    fn discharge_first(&mut self, turns: &[(usize, usize)]) {
        let first = |it: &(usize, usize)| &self.queues[it.1].1[0];
        if let Some(&(row, at)) = turns.iter().min_by(|a, b| first(a).order(first(b))) {
            self.discharge(row, at);
        }
    }

    /// Lets vehicles through while the credit lasts. A large one can take several
    /// steps.
    fn discharge(&mut self, row: usize, at: usize) {
        let credit = &mut self.credits[row].0;
        let (turn, queue) = &mut self.queues[at];
        let mut gone = 0;
        while gone < queue.len() && *credit > TOLERANCE {
            let first = &mut queue[gone];
            if first.weight > *credit + TOLERANCE {
                first.weight -= *credit;
                *credit = 0.0;
                break;
            }
            *credit = f64::max(0.0, *credit - first.weight);
            gone += 1;
        }
        self.released
            .extend(queue.drain(..gone).map(|queued| Released {
                vehicle: queued.vehicle,
                turn: *turn,
            }));
    }
}

/// Whether the player can control the junction at a cell.
pub fn controllable(network: &Network, cell: usize) -> Result<(), ControlRefusal> {
    let junction = network
        .junction_at(cell)
        .ok_or(ControlRefusal::NoJunction)?;
    if network.arriving(junction).len() < FEWEST_STREETS {
        return Err(ControlRefusal::TooFewStreets);
    }
    Ok(())
}

fn save_queued(queued: &Queued) -> SavedQueued {
    SavedQueued {
        vehicle_id: queued.vehicle.clone(),
        traveler_weight: queued.weight,
        queued_tick: queued.since,
        priority: queued.priority(),
    }
}

fn safe(tick: u64) -> Result<u64, InvalidJunctions> {
    if tick > MAX_SAFE_INTEGER as u64 {
        return Err(InvalidJunctions);
    }
    Ok(tick)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use crate::roads::Roads;

    /// A crossing of two streets, whose middle is cell 4.
    fn crossing(kind: RoadKind) -> Network {
        let mut cells = vec![None; 9];
        for cell in [1, 3, 4, 5, 7] {
            cells[cell] = Some(kind);
        }
        Network::build(&Roads::from_cells(cells), 3)
    }

    fn car(name: &str, since: u64) -> Queued {
        Queued {
            vehicle: name.into(),
            weight: 1.0,
            since,
            is_emergency: false,
        }
    }

    /// Steps until someone may go.
    fn next(junctions: &mut Junctions, network: &Network, tick: &mut u64) -> Vec<String> {
        let junction = network.junction_at(4).unwrap();
        for _ in 0..1000 {
            *tick += 1;
            let released = junctions.step(network, junction, *tick, |_| 1.0);
            if !released.is_empty() {
                return released.into_iter().map(String::from).collect();
            }
        }
        panic!("nobody may go");
    }

    #[test]
    fn at_a_stop_the_first_to_come_goes_first_but_emergencies_go_before() {
        let network = crossing(RoadKind::Local);
        let mut junctions = Junctions::default();
        let ways = [[3, 4, 5], [1, 4, 7], [5, 4, 3]];
        let ambulance = Queued {
            is_emergency: true,
            ..car("c", 3)
        };
        for (way, vehicle) in ways.into_iter().zip([car("a", 2), car("b", 1), ambulance]) {
            junctions.enqueue(way, vehicle);
        }
        let mut tick = 0;
        for expected in ["c", "b", "a"] {
            assert_eq!(next(&mut junctions, &network, &mut tick), [expected]);
            // Nobody else goes until it has left.
            assert_eq!(next(&mut junctions, &network, &mut tick), [expected]);
            junctions.remove(expected);
        }
        assert_eq!(junctions.queue_length(4), 0);
    }

    #[test]
    fn at_a_signal_only_the_street_with_a_green_light_goes() {
        let network = crossing(RoadKind::Arterial);
        let mut junctions = Junctions::default();
        for (cells, name) in [([3, 4, 5], "east"), ([1, 4, 7], "south")] {
            junctions.enqueue(cells, car(name, 0));
        }
        let mut tick = 0;
        assert_eq!(next(&mut junctions, &network, &mut tick), ["east"]);
        assert!(tick < 30);
        junctions.remove("east");
        assert_eq!(next(&mut junctions, &network, &mut tick), ["south"]);
        assert!((40..70).contains(&tick));
    }

    #[test]
    fn who_stands_at_a_red_light_gets_nothing_for_it() {
        let network = crossing(RoadKind::Arterial);
        let mut junctions = Junctions::default();
        // One goes straight on, and the other comes from the side.
        junctions.enqueue([3, 4, 5], car("a", 0));
        junctions.enqueue([1, 4, 7], car("b", 0));
        let light = |from: usize, tick| {
            let turn = network.turn_through([from, 4, 8 - from]).unwrap();
            let is_horizontal = network.is_horizontal(turn.from);
            junctions.timing(4).light(turn.kind, is_horizontal, tick)
        };
        let tick = (1..100).find(|&it| [light(3, it), light(1, it)].contains(&Light::Green));
        let tick = tick.unwrap();
        junctions.step_all(&network, tick, |_| 1.0, &Workers::default());
        assert_eq!(junctions.saved(&network).service_credits.len(), 1);
    }

    #[test]
    fn all_junctions_together_do_the_same_as_one_by_one() {
        // Two streets with three crossings, and one kind of control at each.
        let kinds = [RoadKind::Arterial, RoadKind::Local];
        for kind in kinds {
            let mut cells = vec![None; 21];
            for cell in [1, 3, 5, 7, 8, 9, 10, 11, 12, 13, 15, 17, 19] {
                cells[cell] = Some(kind);
            }
            let network = Network::build(&Roads::from_cells(cells), 7);
            let mut one_by_one = Junctions::default();
            let round = one_by_one.set_control(&network, 10, Control::Roundabout);
            assert_eq!(round, Ok(()));
            for (at, turn) in network.turns().iter().enumerate() {
                for car_of in 0..3 {
                    let name = format!("car:{}", at * 3 + car_of);
                    one_by_one.enqueue(network.turn_cells(turn), car(&name, at as u64 % 5));
                }
            }
            let mut together = one_by_one.clone();
            let share = |way: usize| if way % 5 == 0 { 0.5 } else { 1.0 };
            for tick in 1..3_000 {
                let mut gone = Vec::new();
                for junction in one_by_one.busy(&network) {
                    let released = one_by_one.step(&network, junction, tick, share);
                    gone.extend(released.into_iter().map(String::from));
                }
                together.step_all(&network, tick, share, &Workers::threads(3));
                assert_eq!(together.saved(&network), one_by_one.saved(&network));
                for name in gone {
                    assert!(together.lets_go(&name));
                    one_by_one.remove(&name);
                    together.remove(&name);
                }
            }
            assert!(one_by_one.busy(&network).is_empty(), "all got through");
        }
    }

    #[test]
    fn vehicles_can_be_taken_away_while_they_wait_and_once_they_may_go() {
        let network = crossing(RoadKind::Local);
        let mut junctions = Junctions::default();
        junctions
            .set_control(&network, 4, Control::Roundabout)
            .unwrap();
        for (way, name) in FROM_ALL_SIDES.into_iter().zip(["a", "b", "c", "d"]) {
            junctions.enqueue(way, car(name, 0));
        }
        junctions.enqueue(FROM_ALL_SIDES[0], car("e", 1));
        junctions.remove("b");
        junctions.remove("nobody");
        let mut tick = 0;
        assert_eq!(next(&mut junctions, &network, &mut tick), ["a", "c", "d"]);
        for name in ["c", "a", "d"] {
            assert!(junctions.holds(name));
            junctions.remove(name);
            assert!(!junctions.holds(name));
        }
        assert_eq!(junctions.queue_length(4), 1);
        assert_eq!(next(&mut junctions, &network, &mut tick), ["e"]);
        junctions.remove("e");
        assert!(junctions.busy(&network).is_empty());
        // A vehicle that left can come back.
        junctions.enqueue(FROM_ALL_SIDES[1], car("a", 2));
        assert_eq!(junctions.queue_length(4), 1);
    }

    /// How many travelers get through the crossing in a while if each way is always busy.
    fn through(kind: RoadKind, control: Control, ways: &[TurnCells]) -> usize {
        let network = crossing(kind);
        let mut junctions = Junctions::default();
        junctions.set_control(&network, 4, control).unwrap();
        for (at, way) in ways.iter().enumerate() {
            for number in 0..2_000 {
                junctions.enqueue(*way, car(&format!("{at}-{number}"), number));
            }
        }
        let mut count = 0;
        for tick in 1..=1_200 {
            let junction = network.junction_at(4).unwrap();
            let released = junctions.step(&network, junction, tick, |_| 1.0);
            let released: Vec<_> = released.into_iter().map(String::from).collect();
            count += released.len();
            for vehicle in released {
                junctions.remove(&vehicle);
            }
        }
        count
    }

    const FROM_ALL_SIDES: [TurnCells; 4] = [[3, 4, 5], [1, 4, 7], [5, 4, 3], [7, 4, 1]];

    #[test]
    fn at_a_roundabout_all_sides_enter_in_the_same_step() {
        let network = crossing(RoadKind::Local);
        let mut junctions = Junctions::default();
        let set = junctions.set_control(&network, 4, Control::Roundabout);
        set.unwrap();
        for (way, name) in FROM_ALL_SIDES.into_iter().zip(["a", "b", "c", "d"]) {
            junctions.enqueue(way, car(name, 0));
        }
        let mut tick = 0;
        let released = next(&mut junctions, &network, &mut tick);
        assert_eq!(released, ["a", "b", "c", "d"]);
    }

    #[test]
    fn roundabouts_beat_stops_and_signals_beat_them_where_it_is_busy() {
        use Control::{Roundabout, Signal, Stop};
        for kind in [RoadKind::Local, RoadKind::Arterial] {
            let [stop, round, signal] =
                [Stop, Roundabout, Signal].map(|it| through(kind, it, &FROM_ALL_SIDES));
            assert!(stop * 2 < round, "{kind:?}: {stop} {round}");
            assert!(round < signal, "{kind:?}: {round} {signal}");
        }
        // One street alone does not have to wait for a light.
        let alone = &FROM_ALL_SIDES[..1];
        let local = |it| through(RoadKind::Local, it, alone);
        assert!(local(Signal) < local(Roundabout));
    }

    #[test]
    fn those_who_go_around_hold_up_the_others() {
        let one = through(RoadKind::Local, Control::Roundabout, &FROM_ALL_SIDES[..1]);
        let all = through(RoadKind::Local, Control::Roundabout, &FROM_ALL_SIDES);
        assert!(one < all && all < 4 * one, "{one} {all}");
        // The turns of one street share its lane.
        let turns = [[3, 4, 5], [3, 4, 1], [3, 4, 7]];
        let shared = through(RoadKind::Local, Control::Roundabout, &turns);
        assert!(shared.abs_diff(one) <= 3, "{shared} {one}");
    }

    #[test]
    fn roundabouts_are_saved_apart_from_other_controls() {
        let network = crossing(RoadKind::Local);
        let mut junctions = Junctions::default();
        assert_eq!(junctions.saved(&network).roundabouts, None);
        let set = junctions.set_control(&network, 4, Control::Roundabout);
        set.unwrap();
        let saved = junctions.saved(&network);
        assert!(saved.controls.is_empty());
        let name = network.junction_name(network.junction_at(4).unwrap());
        assert_eq!(saved.roundabouts, Some(vec![name.clone()]));
        let loaded = Junctions::load(saved.clone(), &network).unwrap();
        assert_eq!(loaded, junctions);

        let with = |names: Vec<String>| SavedJunctions {
            roundabouts: Some(names),
            ..saved.clone()
        };
        let mut both = saved.clone();
        both.controls.push(SavedJunctionControl {
            junction_id: name.clone(),
            control_type: SavedControl::Signal,
        });
        for wrong in [with(vec![name.clone(), name]), with(vec!["x".into()]), both] {
            assert_eq!(Junctions::load(wrong, &network), Err(InvalidJunctions));
        }
    }

    #[test]
    fn vehicles_go_with_their_street() {
        let mut junctions = Junctions::default();
        junctions.enqueue([3, 4, 5], car("a", 0));
        let mut cells = vec![None; 9];
        for cell in [1, 3, 4, 7] {
            cells[cell] = Some(RoadKind::Local);
        }
        let network = Network::build(&Roads::from_cells(cells), 3);
        junctions.keep_existing(&network);
        assert_eq!(junctions, Junctions::default());
    }

    #[test]
    fn a_roundabout_is_paid_for_once_and_goes_back_to_what_is_usual() {
        let mut city = City::living().ok().unwrap();
        let at = city.network().junctions().iter().map(|it| it.cell);
        let at = at.filter(|&it| controllable(city.network(), it).is_ok());
        let cells: Vec<_> = at.take(2).collect();
        let [first, second] = cells[..] else {
            panic!("there are too few junctions");
        };
        let control = |city: &City, cell| city.junction(cell).unwrap().control;
        let usual = control(&city, first);
        let cash = city.treasury.balance();
        assert_eq!(city.toggle_roundabout(first), Ok(true));
        assert_eq!(control(&city, first), Control::Roundabout);
        city.set_junction_control(first, Control::Roundabout)
            .unwrap();
        assert_eq!(city.treasury.balance(), cash - ROUNDABOUT_COST);
        assert_eq!(city.toggle_roundabout(first), Ok(false));
        assert_eq!(control(&city, first), usual);
        city.set_junction_control(first, Control::Signal).unwrap();
        assert_eq!(city.treasury.balance(), cash - ROUNDABOUT_COST);

        let left = city.treasury.balance();
        city.treasury
            .try_debit(left - 1.0, "Test".to_owned())
            .unwrap();
        let before = control(&city, second);
        let refused = Err(ControlRefusal::InsufficientFunds);
        assert_eq!(city.toggle_roundabout(second), refused);
        assert_eq!(control(&city, second), before);
        let free = city.roads().cells().iter().position(Option::is_none);
        let refused = Err(ControlRefusal::NoJunction);
        assert_eq!(city.toggle_roundabout(free.unwrap()), refused);
        assert_eq!(city.treasury.balance(), 1.0);
    }

    #[test]
    fn a_loaded_city_with_roundabouts_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let cells: Vec<_> = city
            .network()
            .junctions()
            .iter()
            .map(|it| it.cell)
            .collect();
        let built = cells
            .iter()
            .filter(|&&it| city.toggle_roundabout(it).is_ok());
        assert!(built.count() > 2);
        let run = |city: &mut City| (0..150).for_each(|_| city.step().unwrap());
        let save = |city: &City| serde_json::to_vec(&city.saved()).unwrap();
        run(&mut city);
        let text = save(&city);
        let mut loaded = City::load(&text).ok().unwrap();
        assert!(text == save(&loaded));
        run(&mut city);
        run(&mut loaded);
        assert!(save(&city) == save(&loaded));
    }
}
