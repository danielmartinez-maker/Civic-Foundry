//! Finding ways with the time in mind.
//!
//! Whoever plans a way knows where the cars that are on their way will be by then, how long
//! queues at junctions will still be, and which lights will be green. Everything here follows
//! from what is on the streets, so nothing of it is saved.

use std::cell::{RefCell, RefMut};
use std::collections::BinaryHeap;

use crate::congestion::Congestion;
use crate::junctions::{Junctions, STOP_SHARE, TICKS_PER_MINUTE, entry_share};
use crate::network::{Network, PRIVATE_CAR, Turn};
use crate::obstructions::Effect;
use crate::responders::EMERGENCY_DELAY;
use crate::routes::Candidate;
use crate::signals::{Control, SignalTiming};
use crate::traffic::STREETS_WITHOUT_QUEUE;
use crate::travel::USUAL_MONEY_WEIGHT;

/// Costs this close are a tie.
const TOLERANCE: f64 = 1e-9;
/// How exactly the planner knows when streets will be full.
const SLOT_TICKS: f64 = 10.0;
/// It looks this many slots ahead. After that, streets only have what is not a car.
const SLOTS: usize = 40;
/// The time on the fastest road, for a guess that is never too high.
const FASTEST_CELL: f64 = 2.5;
/// Another way must save this much of the time that is left, and this many ticks.
const WORTHWHILE_SHARE: f64 = 0.8;
const WORTHWHILE_TICKS: f64 = 10.0;

/// Who looks for a way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mover {
    /// How much it adds to traffic.
    pub weight: f64,
    /// Whether it waits its turn at junctions.
    pub queues: bool,
    pub has_siren: bool,
    /// Whether it heeds turns that are closed to private cars.
    pub is_private: bool,
}

impl Mover {
    pub(crate) fn car(weight: f64) -> Self {
        Self {
            weight,
            queues: true,
            has_siren: false,
            is_private: true,
        }
    }

    pub(crate) fn truck(weight: f64) -> Self {
        Self {
            weight,
            queues: false,
            has_siren: false,
            is_private: false,
        }
    }

    pub(crate) fn responder(weight: f64, has_siren: bool) -> Self {
        Self {
            weight,
            queues: true,
            has_siren,
            is_private: false,
        }
    }

    fn can_turn(&self, turn: &Turn) -> bool {
        !self.is_private || turn.permissions() & PRIVATE_CAR != 0
    }
}

/// Where a way begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Start {
    Junction(usize),
    /// On a carriageway, that many ticks before its end.
    Along(usize, f64),
}

/// Someone who gets to a junction, and how long it takes to let them through.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Arrival {
    /// The carriageway they come on.
    from: usize,
    at: f64,
    work: f64,
}

/// Those who get to one place, in the order of time.
#[derive(Clone, Debug, Default)]
struct Queue {
    arrivals: Vec<Arrival>,
    /// When each of them is through. Nobody is before someone who came earlier.
    through: Vec<f64>,
}

impl Queue {
    fn insert(&mut self, arrival: Arrival) {
        let position = self
            .arrivals
            .partition_point(|other| other.at <= arrival.at);
        self.arrivals.insert(position, arrival);
        self.update(position);
    }

    fn remove(&mut self, arrival: &Arrival) {
        if let Some(position) = self.arrivals.iter().position(|other| other == arrival) {
            self.arrivals.remove(position);
            self.update(position);
        }
    }

    /// Lets everyone through again, from a position on.
    fn update(&mut self, from: usize) {
        self.through.truncate(from);
        let mut free = self.through.last().copied().unwrap_or(0.0);
        for arrival in &self.arrivals[from..] {
            free = f64::max(free, arrival.at) + arrival.work;
            self.through.push(free);
        }
    }

    /// Whether someone is there at a time.
    fn is_busy(&self, at: f64) -> bool {
        self.free_at(at) > at
    }

    // Signals and roundabout entries have separate queues. Only stop signs
    // need to count how many approaches share a queue.
    fn free_at(&self, at: f64) -> f64 {
        if self.through.last().is_none_or(|&last| last <= at) {
            return at;
        }
        let count = self.arrivals.partition_point(|arrival| arrival.at <= at);
        self.through[..count]
            .last()
            .map_or(at, |&free| at.max(free))
    }

    /// When those who are there before a time are through, and from how many carriageways
    /// people wait then, with someone who comes from one more.
    fn wait(&self, from: usize, at: f64) -> (f64, usize) {
        let count = self.arrivals.partition_point(|arrival| arrival.at <= at);
        let Some(&free) = self.through[..count].last() else {
            return (at, 1);
        };
        // No more than four streets meet.
        let mut waiting = [from; 4];
        let mut streets = 1;
        let before = self.arrivals[..count].iter().zip(&self.through);
        for (arrival, _) in before.rev().take_while(|&(_, &through)| through > at) {
            if !waiting[..streets].contains(&arrival.from) {
                waiting[streets] = arrival.from;
                streets += 1;
            }
        }
        (f64::max(free, at), streets)
    }
}

/// A way with its times. Times count from now.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Plan {
    /// Carriageways with when they are entered and left. The first may be the one that
    /// someone is on.
    stays: Vec<(usize, f64, f64)>,
    arrivals: Vec<(usize, Arrival)>,
    /// How long it takes. Infinite if something on it is closed.
    pub ticks: f64,
    /// The time, and what else there is to dislike.
    pub cost: f64,
}

/// A step of a search: when it ends, and what there is to dislike about it.
pub(crate) type Step = Option<(f64, f64)>;

pub(crate) struct Planner<'a> {
    network: &'a Network,
    // Controls are fixed throughout a round of forecasts. Queues are not.
    controls: Vec<Option<Control>>,
    timings: Vec<SignalTiming>,
    effects: &'a [Effect],
    now: u64,
    /// What a traveler in a private car pays at the end of each carriageway, or nothing.
    tolls: &'a [f64],
    /// What is on each carriageway besides cars.
    others: Vec<f64>,
    /// The cars on each carriageway, slot by slot.
    cars: Vec<f64>,
    /// Who gets to each junction with stop signs, after those, who gets to each turn, and
    /// after those, who gets to a roundabout on each carriageway, in the order of time.
    arrivals: Vec<Queue>,
    notes: RefCell<Notes>,
}

/// What a search notes down. Others use it again, as making it takes long.
#[derive(Debug, Default)]
pub(crate) struct Notes {
    /// By carriageway.
    known: Vec<Known>,
    queue: BinaryHeap<Candidate>,
    /// The number of searches.
    search: u32,
}

/// How someone gets to the end of a carriageway.
#[derive(Clone, Copy, Debug, Default)]
struct Known {
    cost: f64,
    at: f64,
    /// `NOWHERE` at the start.
    from: u32,
    /// The search that found this. It says nothing about others.
    search: u32,
}

const NOWHERE: u32 = u32::MAX;

impl Notes {
    fn begin(&mut self, ways: usize) {
        self.queue.clear();
        self.search = self.search.wrapping_add(1);
        if self.known.len() != ways || self.search == 0 {
            self.known.clear();
            self.known.resize(ways, Known::default());
            self.search = 1;
        }
    }

    fn get(&self, way: usize) -> Option<&Known> {
        let known = &self.known[way];
        (known.search == self.search).then_some(known)
    }

    fn set(&mut self, way: usize, cost: f64, at: f64, from: Option<usize>) {
        self.known[way] = Known {
            cost,
            at,
            from: from.map_or(NOWHERE, |from| from as u32),
            search: self.search,
        };
    }
}

impl<'a> Planner<'a> {
    /// `others` is what is on each carriageway besides cars.
    pub(crate) fn new(
        network: &'a Network,
        junctions: &'a Junctions,
        effects: &'a [Effect],
        others: Vec<f64>,
        now: u64,
    ) -> Self {
        let places = network.junctions().len() + network.turns().len() + others.len();
        let mut controls = Vec::with_capacity(network.junctions().len());
        let mut timings = Vec::with_capacity(network.junctions().len());
        for (at, junction) in network.junctions().iter().enumerate() {
            let control = (network.leaving(at).len() > STREETS_WITHOUT_QUEUE)
                .then(|| junctions.control(network, at));
            controls.push(control);
            timings.push(if control == Some(Control::Signal) {
                junctions.timing(junction.cell)
            } else {
                SignalTiming::default()
            });
        }
        Self {
            network,
            controls,
            timings,
            effects,
            now,
            tolls: &[],
            cars: vec![0.0; others.len() * SLOTS],
            others,
            arrivals: vec![Queue::default(); places],
            notes: RefCell::default(),
        }
    }

    /// See `Tolls::prices`.
    pub(crate) fn with_tolls(mut self, tolls: &'a [f64]) -> Self {
        self.tolls = tolls;
        self
    }

    /// For searches of others.
    pub(crate) fn notes(&self) -> RefMut<'_, Notes> {
        self.notes.borrow_mut()
    }

    /// What someone pays at the end of a carriageway, in ticks.
    fn toll_ticks(&self, way: usize, mover: Mover) -> f64 {
        match self.tolls.get(way) {
            Some(toll) if mover.is_private => toll * USUAL_MONEY_WEIGHT,
            _ => 0.0,
        }
    }

    /// The travelers on a carriageway at a time.
    pub(crate) fn load(&self, way: usize, at: f64) -> f64 {
        // No time is before now, so this rounds down.
        let slot = (at / SLOT_TICKS) as usize;
        let cars = if slot < SLOTS {
            self.cars[way * SLOTS + slot]
        } else {
            0.0
        };
        self.others[way] + f64::max(0.0, cars)
    }

    /// How full a carriageway is at a time, from 0 to 1.
    pub(crate) fn bustle(&self, way: usize, at: f64) -> f64 {
        f64::min(
            1.0,
            self.load(way, at) / self.network.road_kind(way).capacity(),
        )
    }

    /// How long a carriageway takes with this many travelers in cars on it now.
    pub(crate) fn ticks_with(&self, way: usize, weight: f64) -> f64 {
        Congestion::of(self.network.road_kind(way), self.others[way] + weight).ticks
    }

    /// How long a carriageway takes someone who gets there at a time. Infinite if closed.
    fn street_ticks(&self, way: usize, at: f64, mover: Mover) -> f64 {
        let effect = &self.effects[way];
        if effect.is_closed() || effect.has_no_lanes {
            return f64::INFINITY;
        }
        let road = self.network.road_kind(way);
        let free = road.free_flow_ticks();
        let ticks = Congestion::of(road, self.load(way, at) + mover.weight).ticks + effect.delay;
        if mover.has_siren {
            free + (ticks - free) * EMERGENCY_DELAY
        } else {
            ticks
        }
    }

    /// The place of those who get to a roundabout on a carriageway.
    fn entry(&self, way: usize) -> usize {
        self.network.junctions().len() + self.network.turns().len() + way
    }

    /// When someone who gets to a junction at a time is through, and what that adds to the
    /// queue there. `turn` is the position of a turn.
    fn pass(&self, turn: usize, at: f64, mover: Mover) -> (f64, Option<(usize, Arrival)>) {
        let network = self.network;
        let Turn { from, kind, .. } = network.turns()[turn];
        let junction = network.carriageways()[from].to;
        let Some(control) = self.controls[junction].filter(|_| mover.queues) else {
            return (at, None);
        };
        let road = network.road_kind(from);
        let lane = road.lane_capacity() * self.effects[from].open_share / TICKS_PER_MINUTE;
        let (place, rate) = match control {
            Control::Stop => (junction, lane * STOP_SHARE),
            Control::Roundabout => (self.entry(from), lane),
            Control::Signal => (
                network.junctions().len() + turn,
                f64::from(road.lanes()) * lane,
            ),
        };
        let mut arrival = Arrival {
            from,
            at,
            work: mover.weight / rate,
        };
        let mut start = at;
        if !mover.has_siren {
            if control == Control::Stop {
                // Streets take turns, and none makes up for what the others leave.
                let (free, approaches) = self.arrivals[place].wait(from, at);
                arrival.work *= approaches as f64;
                start = free;
            } else {
                start = self.arrivals[place].free_at(at);
            }
        }
        if control == Control::Stop {
            return (start + arrival.work, Some((place, arrival)));
        }
        if control == Control::Roundabout {
            let is_busy = |&&way: &&usize| {
                way != from && !mover.has_siren && self.arrivals[self.entry(way)].is_busy(start)
            };
            let others = network.arriving(junction).iter().filter(is_busy).count();
            arrival.work /= entry_share(others);
            return (start + arrival.work, Some((place, arrival)));
        }
        let timing = &self.timings[junction];
        let is_horizontal = network.is_horizontal(from);
        let now = self.now as f64;
        let through = timing.get_through(kind, is_horizontal, now + start, arrival.work) - now;
        arrival.work *= timing.slowdown(kind, is_horizontal);
        (through, Some((place, arrival)))
    }

    /// When the carriageways of a way are passed. They must follow each other.
    pub(crate) fn follow(&self, start: Start, ways: &[usize], mover: Mover) -> Plan {
        let mut plan = Plan {
            stays: Vec::with_capacity(ways.len() + 1),
            arrivals: Vec::with_capacity(ways.len()),
            ..Plan::default()
        };
        let mut before = None;
        if let Start::Along(way, left) = start {
            plan.stays.push((way, 0.0, left));
            plan.ticks = left;
            before = Some(way);
        }
        let mut dislike = 0.0;
        for &way in ways {
            let mut enter = plan.ticks;
            if let Some(before) = before {
                let turn = self.network.turn_between(before, way);
                let Some(turn) = turn else {
                    plan.ticks = f64::INFINITY;
                    break;
                };
                let (through, arrival) = self.pass(turn, enter, mover);
                plan.arrivals.extend(arrival);
                enter = through;
                dislike += self.network.turns()[turn].kind.penalty_ticks();
            }
            plan.ticks = enter + self.street_ticks(way, enter, mover);
            if !plan.ticks.is_finite() {
                break;
            }
            dislike += self.toll_ticks(way, mover);
            plan.stays.push((way, enter, plan.ticks));
            before = Some(way);
        }
        plan.cost = plan.ticks + dislike;
        plan
    }

    /// Lets others know of a car's plan.
    pub(crate) fn add(&mut self, plan: &Plan, weight: f64) {
        self.count(plan, weight);
        for &(place, arrival) in &plan.arrivals {
            self.arrivals[place].insert(arrival);
        }
    }

    /// Forgets a plan that was added.
    pub(crate) fn remove(&mut self, plan: &Plan, weight: f64) {
        self.count(plan, -weight);
        for (place, arrival) in &plan.arrivals {
            self.arrivals[*place].remove(arrival);
        }
    }

    /// Adds a weight to the slots of a plan, by how much of each it takes.
    fn count(&mut self, plan: &Plan, weight: f64) {
        let end = SLOTS as f64 * SLOT_TICKS;
        for &(way, enter, leave) in &plan.stays {
            let leave = f64::min(leave, end);
            let mut from = enter;
            while from < leave {
                let slot = (from / SLOT_TICKS).floor();
                let until = f64::min(leave, (slot + 1.0) * SLOT_TICKS);
                self.cars[way * SLOTS + slot as usize] += weight * (until - from) / SLOT_TICKS;
                from = until;
            }
        }
    }

    /// The best way to a junction, without the carriageway that it starts on.
    pub(crate) fn best_way(&self, start: Start, end: usize, mover: Mover) -> Option<Vec<usize>> {
        self.way_within(f64::INFINITY, start, end, mover)
    }

    /// The best way, if it costs no more than a limit. Knowing that there is none is much
    /// less work than finding it.
    fn way_within(&self, limit: f64, start: Start, end: usize, mover: Mover) -> Option<Vec<usize>> {
        let step = |turn: Option<usize>, way: usize, at: f64| {
            let (enter, dislike) = match turn {
                Some(turn) => {
                    let it = &self.network.turns()[turn];
                    if !mover.can_turn(it) {
                        return None;
                    }
                    (self.pass(turn, at, mover).0, it.kind.penalty_ticks())
                }
                None => (at, 0.0),
            };
            let dislike = dislike + self.toll_ticks(way, mover);
            Some((enter + self.street_ticks(way, enter, mover), dislike))
        };
        // Nobody is faster than on an empty road.
        let least = |way| self.network.road_kind(way).free_flow_ticks();
        let mut notes = self.notes();
        let way = (start, end);
        let found = search(
            self.network,
            way,
            (FASTEST_CELL, least),
            limit,
            step,
            &mut notes,
        );
        found.map(|(ways, _)| ways)
    }

    /// Whether someone loses enough time on their way to look for another one.
    pub(crate) fn is_held_up(&self, plan: &Plan) -> bool {
        let mut stays = plan.stays.iter();
        let lead = stays.next().map_or(0.0, |&(_, _, leave)| leave);
        let free = stays.fold(lead, |sum, &(way, ..)| {
            sum + self.network.road_kind(way).free_flow_ticks()
        });
        plan.ticks >= free + WORTHWHILE_TICKS
    }

    /// Another way for someone who follows `ahead`, if it is clearly better.
    pub(crate) fn diversion(
        &self,
        start: Start,
        ahead: &[usize],
        mover: Mover,
    ) -> Option<Vec<usize>> {
        let network = self.network;
        let end = network.carriageways()[*ahead.last()?].to;
        let now = self.follow(start, ahead, mover);
        if !self.is_held_up(&now) {
            return None;
        }
        let limit = f64::min(now.cost * WORTHWHILE_SHARE, now.cost - WORTHWHILE_TICKS);
        let ways = self.way_within(limit + TOLERANCE, start, end, mover)?;
        let is_better = self.follow(start, &ways, mover).cost < limit;
        (is_better && ways != ahead).then_some(ways)
    }
}

/// Finds the way with the least cost, and returns it with that cost. `step` is given a turn,
/// the carriageway after it and when someone gets to the turn. At the start there is no turn.
/// `cell_ticks` is the least that any carriageway can cost, and `least` that of one. Ways that cost more than `limit`
/// are not looked for.
///
/// Among equal ways, a carriageway is reached from the lowest numbered one.
pub(crate) fn search(
    network: &Network,
    (start, end): (Start, usize),
    (cell_ticks, least): (f64, impl Fn(usize) -> f64),
    limit: f64,
    step: impl Fn(Option<usize>, usize, f64) -> Step,
    notes: &mut Notes,
) -> Option<(Vec<usize>, f64)> {
    let target = network.position(end);
    let estimate = |way: usize| {
        let (x, y) = network.position(network.carriageways()[way].to);
        (x.abs_diff(target.0) + y.abs_diff(target.1)) as f64 * cell_ticks
    };
    notes.begin(network.carriageways().len());
    let first = match start {
        Start::Junction(junction) => {
            if junction == end {
                return Some((Vec::new(), 0.0));
            }
            for &way in network.leaving(junction) {
                let Some((at, dislike)) = step(None, way, 0.0).filter(|step| step.0.is_finite())
                else {
                    continue;
                };
                let cost = at + dislike;
                notes.set(way, cost, at, None);
                notes
                    .queue
                    .push(Candidate::new(way, cost, cost + estimate(way)));
            }
            None
        }
        Start::Along(way, left) => {
            notes.set(way, left, left, None);
            notes
                .queue
                .push(Candidate::new(way, left, left + estimate(way)));
            Some(way)
        }
    };
    let mut continuation = None;
    while let Some(candidate) = continuation.take().or_else(|| notes.queue.pop()) {
        if candidate.expected() > limit {
            return None;
        }
        let (place, cost) = (candidate.place, candidate.cost());
        let known = *notes.get(place).expect("queued places are known");
        if cost > known.cost + TOLERANCE {
            continue;
        }
        let (cost, at) = (known.cost, known.at);
        if network.carriageways()[place].to == end {
            let mut ways = vec![place];
            let mut way = place;
            while let Some(known) = notes.get(way).filter(|it| it.from != NOWHERE) {
                way = known.from as usize;
                ways.push(way);
            }
            ways.reverse();
            if first.is_some() {
                ways.remove(0);
            }
            return Some((ways, cost));
        }
        let turns = network.turn_numbers_after(place);
        let forced = turns.len() == 1;
        for turn in turns {
            let way = network.turns()[turn].to;
            // To work out a step takes longer than to see that it cannot be of use.
            let least = cost + least(way);
            let is_known = |known: &Known| known.cost + TOLERANCE < least;
            if notes.get(way).is_some_and(is_known) || least + estimate(way) > limit {
                continue;
            }
            let Some((then, dislike)) = step(Some(turn), way, at) else {
                continue;
            };
            let total = cost + (then - at) + dislike;
            if !total.is_finite() {
                continue;
            }
            let is_better = notes.get(way).is_none_or(|known| {
                total < known.cost - TOLERANCE
                    || (total - known.cost).abs() <= TOLERANCE
                        && known.from != NOWHERE
                        && place < known.from as usize
            });
            if is_better {
                notes.set(way, total, then, Some(place));
                let expected = total + estimate(way);
                if expected <= limit {
                    let next = Candidate::new(way, total, expected);
                    // On a two-way street with no U-turn, a forced step has a
                    // single predecessor. Follow the corridor without heap work.
                    // Put every choice and the destination back in priority order.
                    if forced
                        && network.carriageways()[way].to != end
                        && network.turn_numbers_after(way).len() == 1
                    {
                        continuation = Some(next);
                    } else {
                        notes.queue.push(next);
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use crate::roads::{RoadKind, Roads};

    const WIDTH: usize = 7;

    /// Two streets of the same length from cell 7 to cell 13, along the top and the bottom.
    /// At both ends, one more cell leads away.
    fn ring(top: RoadKind) -> Network {
        let local = Some(RoadKind::Local);
        let mut cells = vec![Some(top); WIDTH];
        cells.extend([local, None, None, None, None, None, local]);
        cells.extend([local; WIDTH]);
        Network::build(&Roads::from_cells(cells), WIDTH)
    }

    /// The same with a street down the middle, so that junctions have stop signs.
    fn ladder() -> Network {
        let local = Some(RoadKind::Local);
        let mut cells = vec![local; WIDTH];
        cells.extend([local, None, None, local, None, None, local]);
        cells.extend([local; WIDTH]);
        Network::build(&Roads::from_cells(cells), WIDTH)
    }

    fn planner<'a>(
        network: &'a Network,
        junctions: &'a Junctions,
        effects: &'a [Effect],
    ) -> Planner<'a> {
        let others = vec![0.0; network.carriageways().len()];
        Planner::new(network, junctions, effects, others, 0)
    }

    fn open(network: &Network) -> Vec<Effect> {
        vec![Effect::NONE; network.carriageways().len()]
    }

    fn cells(network: &Network, ways: &[usize]) -> Vec<usize> {
        ways.iter().map(|&way| network.ends_of(way)[1]).collect()
    }

    fn ends(network: &Network) -> (Start, usize) {
        let [start, end] = [7, 13].map(|cell| network.junction_at(cell).unwrap());
        (Start::Junction(start), end)
    }

    fn passes(network: &Network, ways: &[usize], cell: usize) -> bool {
        cells(network, ways).contains(&cell)
    }

    #[test]
    fn cars_spread_over_streets_before_they_are_full() {
        let network = ring(RoadKind::Local);
        let (junctions, effects) = (Junctions::default(), open(&network));
        let mut planner = planner(&network, &junctions, &effects);
        let (start, end) = ends(&network);
        let mover = Mover::car(40.0);
        let first = planner.best_way(start, end, mover).unwrap();
        planner.add(&planner.follow(start, &first, mover), 40.0);
        let second = planner.best_way(start, end, mover).unwrap();
        assert_eq!(first.len(), second.len());
        assert_ne!(passes(&network, &first, 3), passes(&network, &second, 3));
    }

    #[test]
    fn a_plan_that_is_taken_back_leaves_nothing() {
        let network = ladder();
        let (junctions, effects) = (Junctions::default(), open(&network));
        let mut planner = planner(&network, &junctions, &effects);
        let (start, end) = ends(&network);
        let mover = Mover::car(4.0);
        let way = planner.best_way(start, end, mover).unwrap();
        let plan = planner.follow(start, &way, mover);
        assert!(!plan.arrivals.is_empty());
        planner.add(&plan, 4.0);
        assert!(planner.follow(start, &way, mover).ticks > plan.ticks);
        planner.remove(&plan, 4.0);
        assert!(planner.arrivals.iter().all(|it| it.arrivals.is_empty()));
        assert!((planner.follow(start, &way, mover).ticks - plan.ticks).abs() < 1e-6);
    }

    #[test]
    fn cars_know_that_others_enter_a_roundabout_beside_them() {
        let network = ladder();
        let effects = open(&network);
        let mover = Mover::car(4.0);
        // From below and from the left, across the junction in the middle of the top.
        let [middle, left, right, below] =
            [3, 0, 6, 17].map(|cell| network.junction_at(cell).unwrap());
        let across = |control| {
            let mut junctions = Junctions::default();
            junctions.set_control(&network, 3, control).unwrap();
            let mut planner = planner(&network, &junctions, &effects);
            let [ahead, up] = [left, below].map(|from| {
                let start = Start::Junction(from);
                let way = planner.best_way(start, middle, mover).unwrap();
                let on = planner.best_way(Start::Junction(middle), right, mover);
                (start, [way, on.unwrap()].concat())
            });
            let ticks = |planner: &Planner, (start, way): &(Start, Vec<usize>)| {
                planner.follow(*start, way, mover).ticks
            };
            let alone = ticks(&planner, &ahead);
            let plan = planner.follow(up.0, &up.1, mover);
            planner.add(&plan, 4.0);
            let beside = ticks(&planner, &ahead);
            planner.remove(&plan, 4.0);
            planner.add(&planner.follow(ahead.0, &ahead.1, mover), 4.0);
            [alone, beside, ticks(&planner, &ahead)]
        };
        let stop = across(Control::Stop);
        let round = across(Control::Roundabout);
        for (round, stop) in round.iter().zip(stop) {
            assert!(*round < stop, "{round} {stop}");
        }
        let [alone, beside, behind] = round;
        assert!(alone < beside && beside < behind, "{round:?}");
    }

    #[test]
    fn a_closed_street_is_avoided() {
        let network = ring(RoadKind::Arterial);
        let junctions = Junctions::default();
        let (start, end) = ends(&network);
        let mover = Mover::car(1.0);
        let mut effects = open(&network);
        let usual = planner(&network, &junctions, &effects).best_way(start, end, mover);
        let usual = usual.unwrap();
        assert!(passes(&network, &usual, 3));
        let closed = usual[usual.len() / 2];
        effects[closed].open_share = 0.0;
        let planner = planner(&network, &junctions, &effects);
        let other = planner.best_way(start, end, mover).unwrap();
        assert!(!passes(&network, &other, 3));
        assert_eq!(planner.follow(start, &usual, mover).ticks, f64::INFINITY);
        // Someone who is already on the way turns off, or turns back if the street allows it.
        let ahead = &usual[1..];
        let along = Start::Along(usual[0], 1.0);
        let diversion = planner.diversion(along, ahead, mover);
        assert_ne!(diversion.as_deref(), Some(ahead));
    }

    #[test]
    fn cars_go_around_a_toll_if_it_is_worth_it() {
        let network = ring(RoadKind::Arterial);
        let junctions = Junctions::default();
        let effects = open(&network);
        let (start, end) = ends(&network);
        // The fast street is that much better.
        let free = planner(&network, &junctions, &effects);
        let car = Mover::car(1.0);
        let usual = free.best_way(start, end, car).unwrap();
        assert!(passes(&network, &usual, 3));
        let without = free.follow(start, &usual, car);
        let with_toll = |toll: f64, mover| {
            let mut tolls = vec![0.0; network.carriageways().len()];
            tolls[usual[usual.len() / 2]] = toll;
            let planner = planner(&network, &junctions, &effects).with_tolls(&tolls);
            let way = planner.best_way(start, end, mover).unwrap();
            (way, planner.follow(start, &usual, mover))
        };
        let (way, plan) = with_toll(0.1, car);
        assert_eq!((&way, plan.ticks), (&usual, without.ticks));
        assert!((plan.cost - without.cost - 0.1 * USUAL_MONEY_WEIGHT).abs() < 1e-9);
        assert_ne!(with_toll(100.0, car).0, usual);
        assert_eq!(with_toll(100.0, Mover::truck(1.0)).0, usual);
    }

    #[test]
    fn corridor_search_keeps_destination_order_and_limits() {
        let network = ring(RoadKind::Local);
        let (start, end) = ends(&network);
        let step = |_: Option<usize>, way: usize, at: f64| {
            let slow = network.ends_of(way)[1] == 5;
            Some((at + if slow { 7.0 } else { 1.0 }, 0.0))
        };
        let route = |limit| {
            let notes = &mut Notes::default();
            search(&network, (start, end), (1.0, |_| 1.0), limit, step, notes)
        };
        assert!(route(7.9).is_none());
        let (ways, cost) = route(8.0).unwrap();
        assert_eq!(cost, 8.0);
        assert_eq!(cells(&network, &ways), [14, 15, 16, 17, 18, 19, 20, 13]);
        assert_eq!(route(f64::INFINITY), Some((ways, cost)));
    }

    #[test]
    fn a_queue_is_gone_after_a_while() {
        let mut queue = Queue::default();
        let arrive = |from, at| Arrival {
            from,
            at,
            work: 30.0,
        };
        // They need not be told in the order of time.
        for (from, at) in [(2, 12.0), (4, 11.0), (1, 10.0)] {
            queue.insert(arrive(from, at));
        }
        queue.remove(&arrive(4, 11.0));
        assert_eq!(queue.wait(1, 5.0), (5.0, 1));
        assert_eq!(queue.wait(1, 11.0), (40.0, 1));
        assert_eq!(queue.wait(3, 20.0), (70.0, 3));
        assert_eq!(queue.wait(3, 50.0), (70.0, 2));
        assert_eq!(queue.wait(3, 80.0), (80.0, 1));
    }

    #[test]
    fn sirens_do_not_wait_for_the_queue() {
        let network = ladder();
        let (junctions, effects) = (Junctions::default(), open(&network));
        let mut planner = planner(&network, &junctions, &effects);
        let (start, end) = ends(&network);
        let car = Mover::car(5.0);
        let way = planner.best_way(start, end, car).unwrap();
        for _ in 0..4 {
            planner.add(&planner.follow(start, &way, car), 5.0);
        }
        let ticks = |mover| planner.follow(start, &way, mover).ticks;
        assert!(ticks(Mover::responder(1.0, true)) < ticks(Mover::responder(1.0, false)));
        assert!(ticks(Mover::truck(1.0)) < ticks(Mover::car(1.0)));
    }

    /// Nothing about plans is saved, so a loaded city must come to the same ones.
    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..137 {
            city.step().ok().unwrap();
        }
        let save = |city: &City| serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&save(&city)).ok().unwrap();
        for _ in 0..250 {
            city.step().ok().unwrap();
            loaded.step().ok().unwrap();
        }
        assert!(city.traffic().finished()[0] > 0);
        assert!(save(&city) == save(&loaded));
    }
}
