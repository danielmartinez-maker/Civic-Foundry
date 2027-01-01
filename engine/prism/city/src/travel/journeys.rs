//! Finding the best journey by transit. People walk to a stop, ride, maybe change, and walk
//! on.

use std::collections::BTreeMap;

use prism_domain::transit::Direction;
use prism_world::terrain::Terrain;

use crate::coverage::Streets;
use crate::economy::names::{LineNumber, StopNumber};
use crate::ecs::Workers;
use crate::network::Network;
use crate::road_groups::RoadGroups;
use crate::routes::{Board, Candidate};
use crate::transit::Transit;
use crate::transit::passengers::Leg;

use super::WALK_TICKS;

const TOLERANCE: f64 = 1e-9;
/// Between a stop and a road beside it.
pub const DOOR_TICKS: f64 = 8.0;
const ALIGHT_TICKS: f64 = 1.0;
pub(super) const CHANGE_TICKS: f64 = 20.0;
const TICKS_PER_FARE: f64 = 4.0;
/// Nobody walks farther to a stop.
const MOST_CELLS_TO_STOP: u64 = 8;
/// Some people cannot walk farther than this.
const MOST_CELLS_FOR_ALL: u64 = 4;
/// Nobody boards more often than this.
const MOST_BOARDINGS: usize = 6;
/// The steepest way to a stop that everyone can use.
const GENTLE_SLOPE: f64 = 0.08;

/// Whether everyone can get from a road cell to a stop beside it.
pub(crate) fn is_gentle(terrain: &Terrain, stop: usize, road: usize) -> bool {
    let rise = (terrain.elevation[stop] - terrain.elevation[road]).abs();
    rise / terrain.meters_per_cell <= GENTLE_SLOPE + TOLERANCE
}

/// Where people can be, in the order of the game's names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Junction(usize),
    /// Waiting for a line, or on it, at a stop.
    Platform {
        line: LineNumber,
        stop: StopNumber,
    },
    Stop(StopNumber),
}

/// In the order of the game's names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum StepKind {
    Alight,
    Board,
    Ride,
    /// Along a street.
    Stroll,
    /// Between a stop and a road beside it, or a little farther.
    Walk,
}

/// By number.
const KINDS: [StepKind; 5] = [
    StepKind::Alight,
    StepKind::Board,
    StepKind::Ride,
    StepKind::Stroll,
    StepKind::Walk,
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    kind: StepKind,
    to: usize,
    ticks: f64,
    fare: f64,
    /// A modeled street approach or interior that a step-free itinerary cannot use.
    blocks_step_free: bool,
    ride_direction: Option<Direction>,
}

/// A whole journey. Times are in ticks.
#[derive(Clone, Debug, PartialEq)]
pub struct Journey {
    /// All of the times below, and those for getting off.
    pub ticks: f64,
    pub walking: f64,
    pub waiting: f64,
    pub riding: f64,
    pub fare: f64,
    pub rides: Vec<Leg>,
    /// Whether this journey uses a known step-free barrier.
    pub blocks_step_free: bool,
}

/// A change from one line to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transfer {
    pub from: LineNumber,
    pub to: LineNumber,
    pub to_stop: StopNumber,
    /// For the way between the stops.
    pub ticks: f64,
    /// Whether the modeled street connection is too steep.
    pub is_steep: bool,
    /// Either station has an assessed interior without an operating lift.
    pub interior_blocks_step_free: bool,
}

/// All ways to get around by transit at one moment.
pub(crate) struct TransitMap {
    /// Nodes have numbers. Those of junctions come first, in the order of the network.
    junctions: usize,
    /// All other nodes, sorted.
    others: Vec<Node>,
    /// The steps from each node, in the order of the game's names.
    steps: Steps,
    /// A street may be open in only one direction.
    has_incoming: Vec<bool>,
    /// The ways on foot between each junction and the stops that are near, but not beside it.
    /// Empty if nobody walks to stops.
    walks: Steps,
}

/// The steps from each node. Most junctions are near no stop, so only nodes with steps need a
/// list.
#[derive(Debug, Default)]
struct Steps {
    /// By node, which list has its steps, counted from 1. 0 if it has none.
    places: Vec<u32>,
    lists: Vec<Vec<Step>>,
}

impl Steps {
    fn new(nodes: usize) -> Self {
        Self {
            places: vec![0; nodes],
            lists: Vec::new(),
        }
    }

    fn from(&self, node: usize) -> &[Step] {
        match self.places.get(node) {
            None | Some(0) => &[],
            Some(&place) => &self.lists[place as usize - 1],
        }
    }

    fn push(&mut self, node: usize, step: Step) {
        if self.places[node] == 0 {
            self.lists.push(Vec::new());
            self.places[node] = u32::try_from(self.lists.len()).expect("fewer than 2^32 nodes");
        }
        self.lists[self.places[node] as usize - 1].push(step);
    }

    fn sort(&mut self) {
        for steps in &mut self.lists {
            steps.sort_unstable_by_key(|step| (step.kind, step.to));
        }
    }
}

impl TransitMap {
    pub fn of(cores: &Workers, transit: &Transit, streets: &Streets, terrain: &Terrain) -> Self {
        let lines = || {
            transit
                .lines()
                .iter()
                .filter(|(number, _)| transit.runs(**number))
        };
        let platforms = lines().flat_map(|(&line, it)| {
            let stops = it.stops.iter();
            stops.map(move |&stop| Node::Platform { line, stop })
        });
        let stops = transit.stops().keys().copied().map(Node::Stop);
        let mut others: Vec<_> = platforms.chain(stops).collect();
        others.sort_unstable();
        let junctions = streets.network.junctions().len();
        let nodes = junctions + others.len();
        let mut map = Self {
            junctions,
            others,
            steps: Steps::new(nodes),
            has_incoming: vec![false; nodes],
            walks: Steps::default(),
        };

        for (&number, stop) in transit.stops() {
            for junction in streets.doors(stop.cell) {
                let road = streets.network.junctions()[junction].cell;
                let ends = [Node::Stop(number), Node::Junction(junction)];
                let is_steep = !is_gentle(terrain, stop.cell, road);
                for [from, to] in [ends, [ends[1], ends[0]]] {
                    map.add(from, to, StepKind::Walk, DOOR_TICKS, 0.0, is_steep);
                }
            }
        }
        // How long rides take is the most work.
        let all: Vec<_> = lines().map(|(_, line)| line).collect();
        let rides = cores.map(
            all.len(),
            || (),
            |(), at| {
                let line = all[at];
                let cell = |stop: StopNumber| transit.stops()[&stop].cell;
                let rides = line.stops.iter().enumerate().map(|(at, &from)| {
                    let next = [at.checked_sub(1), Some(at + 1)].into_iter().flatten();
                    let next: Vec<_> = next.filter_map(|at| line.stops.get(at).copied()).collect();
                    let cells: Vec<_> = next.iter().copied().map(cell).collect();
                    let rides = streets.ride_ticks(line.mode, cell(from), &cells);
                    next.into_iter().zip(rides).collect::<Vec<_>>()
                });
                rides.collect::<Vec<_>>()
            },
        );
        for ((&number, line), rides) in lines().zip(rides) {
            let platform = |stop| Node::Platform { line: number, stop };
            for &stop in &line.stops {
                let wait = line.headway as f64 / 2.0;
                let ends = [Node::Stop(stop), platform(stop)];
                let barrier = transit.stops()[&stop].interior_blocks_step_free();
                map.add(ends[0], ends[1], StepKind::Board, wait, line.fare, barrier);
                map.add(
                    ends[1],
                    ends[0],
                    StepKind::Alight,
                    ALIGHT_TICKS,
                    0.0,
                    barrier,
                );
            }
            for (at, (&from, rides)) in line.stops.iter().zip(rides).enumerate() {
                for (to, ticks) in rides {
                    if let Some(ticks) = ticks.filter(|&ticks| ticks > 0.0) {
                        let direction =
                            if at.checked_sub(1).and_then(|at| line.stops.get(at)) == Some(&to) {
                                Direction::Reverse
                            } else {
                                Direction::Forward
                            };
                        let step = Step {
                            kind: StepKind::Ride,
                            to: map.at(platform(to)),
                            ticks,
                            fare: 0.0,
                            blocks_step_free: false,
                            ride_direction: Some(direction),
                        };
                        map.add_step(platform(from), step);
                    }
                }
            }
        }
        map.steps.sort();
        map
    }

    /// Lets people walk to stops that are near where they start, and from those near where
    /// they go.
    pub fn with_walks(
        mut self,
        cores: &Workers,
        transit: &Transit,
        streets: &Streets,
        terrain: &Terrain,
    ) -> Self {
        let network = streets.network;
        self.walks = Steps::new(network.junctions().len());
        let stops: Vec<_> = transit.stops().iter().collect();
        // The last stop that each junction was looked at for, counted from 1.
        let begin = || vec![0; network.junctions().len()];
        let walks = cores.map(stops.len(), begin, |seen, at| {
            let mut walks = Vec::new();
            let (&number, stop) = stops[at];
            let to = self.at(Node::Stop(number));
            let doors = streets.doors(stop.cell);
            let is_gentle_door = doors.iter().any(|&door| {
                let road = network.junctions()[door].cell;
                is_gentle(terrain, stop.cell, road)
            });
            let search = at + 1;
            for &door in &doors {
                seen[door] = search;
            }
            let mut here = doors;
            for cells in 1..=MOST_CELLS_TO_STOP {
                let mut next = Vec::new();
                for &junction in &here {
                    for &way in network.leaving(junction) {
                        let there = network.carriageways()[way].to;
                        if streets.costs[way].is_finite() && seen[there] != search {
                            seen[there] = search;
                            next.push(there);
                        }
                    }
                }
                for &junction in &next {
                    let step = Step {
                        kind: StepKind::Walk,
                        to,
                        ticks: DOOR_TICKS + (cells * WALK_TICKS) as f64,
                        fare: 0.0,
                        blocks_step_free: !is_gentle_door || cells > MOST_CELLS_FOR_ALL,
                        ride_direction: None,
                    };
                    walks.push((junction, step));
                }
                here = next;
            }
            walks
        });
        for (junction, step) in walks.into_iter().flatten() {
            self.walks.push(junction, step);
        }
        self
    }

    /// The ways on foot from a junction to stops that are not beside it.
    fn walks_at(&self, node: usize) -> &[Step] {
        self.walks.from(node)
    }

    /// Lets people walk along all streets that are open.
    pub fn with_strolls(mut self, streets: &Streets) -> Self {
        for (way, ends) in streets.network.carriageways().iter().enumerate() {
            if streets.costs[way].is_finite() {
                let [from, to] = [ends.from, ends.to].map(Node::Junction);
                self.add(from, to, StepKind::Stroll, WALK_TICKS as f64, 0.0, false);
            }
        }
        self.steps.sort();
        self
    }

    fn at(&self, node: Node) -> usize {
        if let Node::Junction(junction) = node {
            return junction;
        }
        let other = self.others.binary_search(&node);
        self.junctions + other.expect("all nodes are there")
    }

    fn node(&self, at: usize) -> Node {
        at.checked_sub(self.junctions)
            .map_or(Node::Junction(at), |other| self.others[other])
    }

    fn add(
        &mut self,
        from: Node,
        to: Node,
        kind: StepKind,
        ticks: f64,
        fare: f64,
        blocks_step_free: bool,
    ) {
        let step = Step {
            kind,
            to: self.at(to),
            ticks,
            fare,
            blocks_step_free,
            ride_direction: None,
        };
        self.add_step(from, step);
    }

    fn add_step(&mut self, from: Node, step: Step) {
        self.has_incoming[step.to] = true;
        let from = self.at(from);
        self.steps.push(from, step);
    }

    /// The journey between two junctions that costs the least time and money.
    pub fn plan(
        &self,
        board: &mut Board,
        transit: &Transit,
        [start, end]: [usize; 2],
        avoids_slopes: bool,
    ) -> Option<Journey> {
        // Most junctions are not by a stop. Reject impossible trips before
        // allocating seven search states for every node on the map.
        let can_walk = |step: &Step| !(avoids_slopes && step.blocks_step_free);
        let is_far = |node: usize| !self.walks_at(node).iter().any(can_walk);
        let cannot_start = !self.steps.from(start).iter().any(can_walk) && is_far(start);
        let cannot_end = !self.has_incoming[end] && is_far(end);
        if start != end && (cannot_start || cannot_end) {
            return None;
        }
        self.search(board, transit, (&[start], &[end]), avoids_slopes)
    }

    /// The rides of the best journey from a stop to a road. None if there is no such journey,
    /// or if it is best to walk.
    pub fn rides_from(&self, transit: &Transit, stop: StopNumber, junction: usize) -> Vec<Leg> {
        let start = self.at(Node::Stop(stop));
        let journey = self.search(
            &mut Board::default(),
            transit,
            (&[start], &[junction]),
            false,
        );
        journey.map_or_else(Vec::new, |it| it.rides)
    }

    /// Where people who arrive at a stop can change to a line of another mode, at the same
    /// stop or one that is on the same road. The nearest stops come first.
    pub fn transfers_at(&self, transit: &Transit, stop: StopNumber) -> Vec<Transfer> {
        let is_ride = |step: &Step| step.kind == StepKind::Ride;
        let boards = |stop: StopNumber| {
            let steps = self.steps.from(self.at(Node::Stop(stop))).iter();
            let steps = steps.filter(|step| step.kind == StepKind::Board);
            steps.filter_map(|step| match self.node(step.to) {
                Node::Platform { line, .. } => Some((line, step.to)),
                Node::Junction(_) | Node::Stop(_) => None,
            })
        };
        let arrivals: Vec<_> = boards(stop)
            .filter(|&(_, platform)| {
                let mut steps = self.steps.lists.iter().flatten();
                steps.any(|step| is_ride(step) && step.to == platform)
            })
            .map(|(line, _)| line)
            .collect();

        // By stop, whether every way to it is steep.
        let mut near = BTreeMap::new();
        for first in self.steps.from(self.at(Node::Stop(stop))) {
            let Node::Junction(_) = self.node(first.to) else {
                continue;
            };
            for second in self.steps.from(first.to) {
                if let Node::Stop(other) = self.node(second.to)
                    && other != stop
                {
                    let is_steep = first.blocks_step_free || second.blocks_step_free;
                    *near.entry(other).or_insert(true) &= is_steep;
                }
            }
        }
        let near = near.into_iter();
        let near = near.map(|(other, is_steep)| (other, 2.0 * DOOR_TICKS, is_steep));
        let mode = |line: LineNumber| transit.lines()[&line].mode;
        let mut transfers = Vec::new();
        let from_barrier = transit.stops()[&stop].interior_blocks_step_free();
        for (to_stop, ticks, is_steep) in std::iter::once((stop, 0.0, false)).chain(near) {
            let interior_blocks_step_free =
                from_barrier || transit.stops()[&to_stop].interior_blocks_step_free();
            let onward: Vec<_> = boards(to_stop)
                .filter(|&(_, platform)| self.steps.from(platform).iter().any(is_ride))
                .collect();
            for &from in &arrivals {
                for &(to, _) in &onward {
                    if mode(from) != mode(to) {
                        transfers.push(Transfer {
                            from,
                            to,
                            to_stop,
                            ticks,
                            is_steep,
                            interior_blocks_step_free,
                        });
                    }
                }
            }
        }
        transfers
    }

    /// The same between two stops.
    pub fn plan_between_stops(
        &self,
        transit: &Transit,
        stops: [StopNumber; 2],
        avoids_slopes: bool,
    ) -> Option<Journey> {
        let [start, end] = stops.map(|stop| self.at(Node::Stop(stop)));
        self.search(
            &mut Board::default(),
            transit,
            (&[start], &[end]),
            avoids_slopes,
        )
    }

    /// The best journey from any of the starts to any of the ends. They are positions in
    /// the map, which are the same as those of junctions.
    pub fn search(
        &self,
        board: &mut Board,
        transit: &Transit,
        (starts, ends): (&[usize], &[usize]),
        avoids_slopes: bool,
    ) -> Option<Journey> {
        // The extra phase exists only with integrated fares. A fictitious Board/Alight
        // loop cannot establish the preceding ride required for a discounted connection.
        let integrated = transit.integrated_fares();
        // A ride must continue in one direction once started: even a fictitious
        // out-and-back ride cannot create a zero-distance ticket.
        let phases = if integrated { 3 } else { 1 };
        let state = |node: usize, boardings: usize, phase: usize| {
            (node * (MOST_BOARDINGS + 1) + boardings) * phases + if integrated { phase } else { 0 }
        };
        let states = state(self.junctions + self.others.len(), 0, 0);
        // From where a state was reached and by which kind of step, as one number. Of steps to the
        // same place, the names go by kind and then by start, and so do these numbers.
        let name = |from: usize, kind: StepKind| kind as usize * states + from;
        board.begin(states);
        for &start in starts {
            let state = state(start, 0, 0);
            board.set(state, 0.0, None);
            board.queue.push(Candidate::new(state, 0.0, 0.0));
        }
        // From which stops people can walk to an end.
        let last = ends.iter().flat_map(|&end| {
            let walks = self.walks_at(end).iter();
            walks.map(move |step| (step.to, Step { to: end, ..*step }))
        });
        let mut last: Vec<_> = last.collect();
        last.sort_unstable_by_key(|(stop, step)| (*stop, step.to));
        let mut found: Option<(usize, f64)> = None;
        while let Some(current) = board.queue.pop() {
            let (at, cost) = (current.place, current.cost());
            if cost > board.cost(at) + TOLERANCE {
                continue;
            }
            let node = at / phases / (MOST_BOARDINGS + 1);
            let boardings = at / phases % (MOST_BOARDINGS + 1);
            let phase = at % phases;
            let is_better = found.is_none_or(|(state, least)| {
                cost < least - TOLERANCE || (cost - least).abs() <= TOLERANCE && at < state
            });
            if ends.contains(&node) {
                if is_better {
                    found = Some((at, cost));
                }
                continue;
            }
            if found.is_some_and(|(_, least)| cost >= least) {
                continue;
            }
            // Nobody walks to a stop only to go on from there on foot.
            let (first, last) = if boardings == 0 {
                (self.walks_at(node), &[][..])
            } else {
                let from = last.partition_point(|it| it.0 < node);
                let to = last.partition_point(|it| it.0 <= node);
                (&[][..], &last[from..to])
            };
            let walks = first.iter().chain(last.iter().map(|it| &it.1));
            for step in self.steps.from(node).iter().chain(walks) {
                let is_boarding = step.kind == StepKind::Board;
                let boardings_then = boardings + usize::from(is_boarding);
                let ride = match step.ride_direction {
                    Some(Direction::Forward) => 1,
                    Some(Direction::Reverse) => 2,
                    None => 0,
                };
                if avoids_slopes && step.blocks_step_free
                    || boardings_then > MOST_BOARDINGS
                    || integrated && step.kind == StepKind::Alight && phase == 0
                    || integrated && ride != 0 && phase != 0 && ride != phase
                {
                    continue;
                }
                let mut ticks = step.ticks;
                if is_boarding {
                    ticks += estimated_fare(step, integrated && boardings > 0) * TICKS_PER_FARE;
                    if boardings > 0 {
                        ticks += CHANGE_TICKS;
                    }
                }
                let phase_then = if is_boarding {
                    0
                } else if ride != 0 {
                    ride
                } else {
                    phase
                };
                let next = state(step.to, boardings_then, phase_then);
                let cost = cost + ticks;
                let known = board.cost(next);
                let name = name(at, step.kind);
                let is_better = cost < known - TOLERANCE
                    || (cost - known).abs() <= TOLERANCE
                        && board.from(next).is_none_or(|before| name < before);
                if is_better {
                    board.set(next, cost, Some(name));
                    board.queue.push(Candidate::new(next, cost, cost));
                }
            }
        }

        let (mut at, _) = found?;
        let mut path = Vec::new();
        let is_start = |at: usize| starts.iter().any(|&start| state(start, 0, 0) == at);
        while !is_start(at) {
            let name = board.from(at)?;
            let (from, kind) = (name % states, KINDS[name / states]);
            let [from_node, node] = [from, at].map(|state| state / phases / (MOST_BOARDINGS + 1));
            let steps = self
                .steps
                .from(from_node)
                .iter()
                .chain(self.walks_at(from_node));
            let mut steps = steps.filter(|step| step.kind == kind);
            let step = steps.find(|step| step.to == node).copied().or_else(|| {
                let mut back = self.walks_at(node).iter();
                let back = back.find(|step| kind == StepKind::Walk && step.to == from_node);
                back.map(|step| Step { to: node, ..*step })
            })?;
            path.push((self.node(from_node), self.node(node), step));
            at = from;
        }
        path.reverse();
        Some(journey(&path, transit))
    }
}

/// Expected wait on the onward platform is an estimate; live payment uses actual waiting.
fn estimated_fare(step: &Step, connection: bool) -> f64 {
    if connection && step.ticks <= crate::transit::TRANSFER_FARE_WINDOW as f64 {
        crate::transit::transfer_fare(step.fare)
    } else {
        step.fare
    }
}

fn journey(path: &[(Node, Node, Step)], transit: &Transit) -> Journey {
    let ticks = |kinds: &[StepKind]| {
        let steps = path.iter().filter(|(.., step)| kinds.contains(&step.kind));
        steps.fold(0.0, |sum, (.., step)| sum + step.ticks)
    };
    let mut rides: Vec<Leg> = Vec::new();
    for (from, to, step) in path {
        match (step.kind, from, to) {
            (StepKind::Board, _, &Node::Platform { line, stop }) => rides.push(Leg {
                line,
                direction: Direction::Forward,
                boarding: stop,
                alighting: stop,
            }),
            (
                StepKind::Ride,
                &Node::Platform { line, stop: from },
                &Node::Platform { stop: to, .. },
            ) => {
                let ride = rides.last_mut().expect("people board before they ride");
                if ride.alighting == ride.boarding {
                    let stops = &transit.lines()[&line].stops;
                    let position = |stop| stops.iter().position(|&other| other == stop);
                    if position(to) < position(from) {
                        ride.direction = Direction::Reverse;
                    }
                }
                ride.alighting = to;
            }
            _ => {}
        }
    }
    Journey {
        ticks: path.iter().fold(0.0, |sum, (.., step)| sum + step.ticks),
        walking: ticks(&[StepKind::Walk, StepKind::Stroll]),
        waiting: ticks(&[StepKind::Board]),
        riding: ticks(&[StepKind::Ride]),
        fare: {
            let mut boarded = false;
            path.iter().fold(0.0, |sum, (.., step)| {
                let fare = estimated_fare(step, transit.integrated_fares() && boarded);
                boarded |= step.kind == StepKind::Board;
                sum + fare
            })
        },
        rides,
        blocks_step_free: path.iter().any(|(.., step)| step.blocks_step_free),
    }
}

impl Network {
    /// Two junctions beside two buildings, if possible connected ones.
    pub(super) fn connect(
        &self,
        groups: &RoadGroups,
        starts: &[usize],
        ends: &[usize],
    ) -> Option<[usize; 2]> {
        let nothing = [*starts.first()?, *ends.first()?];
        let connected = starts.iter().find_map(|&start| {
            if ends.contains(&start) {
                return Some([start, start]);
            }
            // Road groups follow the same two-way links as this search. Only
            // a choice of reachable doors needs distance and the BFS tie order.
            let group = |junction: usize| groups.at(self.junctions()[junction].cell);
            let from = group(start);
            let mut reachable = ends.iter().copied().filter(|&end| group(end) == from);
            let end = reachable.next()?;
            if reachable.next().is_none() {
                return Some([start, end]);
            }
            let mut seen = vec![false; self.junctions().len()];
            seen[start] = true;
            let mut queue = vec![start];
            let mut next = 0;
            while let Some(&junction) = queue.get(next) {
                next += 1;
                for &way in self.leaving(junction) {
                    let to = self.carriageways()[way].to;
                    if !std::mem::replace(&mut seen[to], true) {
                        if ends.contains(&to) {
                            return Some([start, to]);
                        }
                        queue.push(to);
                    }
                }
            }
            None
        });
        Some(connected.unwrap_or(nothing))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use crate::roads::{RoadKind, Roads};
    use prism_world::drainage::Grid;

    #[test]
    fn reachable_doors_keep_start_priority_distance_and_disconnected_fallback() {
        let grid = Grid {
            width: 7,
            height: 1,
        };
        let mut cells = vec![Some(RoadKind::Local); grid.len()];
        cells[2] = None;
        let roads = Roads::from_cells(cells);
        let network = Network::build(&roads, grid.width);
        let groups = RoadGroups::build(&roads, grid);
        let at = |cell| network.junction_at(cell).unwrap();
        let starts = [at(0), at(3)];
        let connect = |ends: &[usize]| network.connect(&groups, &starts, ends);
        assert_eq!(connect(&[]), None);
        assert_eq!(connect(&[at(3), at(1)]), Some([at(0), at(1)]));
        assert_eq!(connect(&[at(6), at(4)]), Some([at(3), at(4)]));
        assert_eq!(
            network.connect(&groups, &[at(0)], &[at(6)]),
            Some([at(0), at(6)])
        );
    }

    #[test]
    fn no_stop_is_needed_to_stay_put_or_walk_along_an_open_street() {
        let city = City::starter().ok().unwrap();
        let streets = city.streets();
        let transit = city.transit();
        let map = TransitMap::of(&Workers::default(), transit, &streets, city.world.terrain());
        let way = streets.network.carriageways()[0];
        assert!(
            map.plan(&mut Board::default(), transit, [way.from, way.to], false)
                .is_none()
        );
        assert_eq!(
            map.plan(&mut Board::default(), transit, [way.from, way.from], true)
                .unwrap()
                .ticks,
            0.0
        );
        let map = map.with_strolls(&streets);
        assert_eq!(
            map.plan(&mut Board::default(), transit, [way.from, way.to], false)
                .unwrap()
                .walking,
            WALK_TICKS as f64
        );
    }

    #[test]
    #[ignore = "manual timing of transit queries at junctions without stops"]
    fn transit_without_stops() {
        use std::{hint::black_box, time::Instant};
        let city = City::starter().ok().unwrap();
        let grid = Grid {
            width: 81,
            height: 81,
        };
        let roads = Roads::from_cells(vec![Some(RoadKind::Local); grid.len()]);
        let network = Network::build(&roads, grid.width);
        let costs = vec![1.0; network.carriageways().len()];
        let streets = Streets {
            network: &network,
            grid,
            costs: &costs,
        };
        let transit = city.transit();
        let map = TransitMap::of(&Workers::default(), transit, &streets, city.world.terrain());
        let start = Instant::now();
        for end in 1..=2000 {
            assert!(
                black_box(&map)
                    .plan(&mut Board::default(), transit, [0, black_box(end)], false)
                    .is_none()
            );
        }
        eprintln!("2000 transit queries: {:?}", start.elapsed());
    }

    #[test]
    fn people_walk_a_little_to_a_stop() {
        let city = City::living().ok().unwrap();
        let (transit, streets) = (city.transit(), city.streets());
        let terrain = city.world.terrain();
        let door = TransitMap::of(&Workers::default(), transit, &streets, terrain);
        let map = TransitMap::of(&Workers::default(), transit, &streets, terrain);
        let map = map.with_walks(&Workers::default(), transit, &streets, terrain);
        let line = transit.lines().values().next().unwrap();
        let ends = [line.stops[0], line.stops[line.stops.len() - 1]];
        let ends = ends.map(|stop| streets.doors(transit.stops()[&stop].cell)[0]);
        let near = (0..streets.network.junctions().len()).filter(|&junction| {
            let is_there = |stop: StopNumber| {
                let stop = map.at(Node::Stop(stop));
                map.walks.from(junction).iter().any(|step| step.to == stop)
            };
            is_there(line.stops[0]) && map.steps.from(junction).is_empty()
        });
        let near: Vec<_> = near.collect();
        assert!(!near.is_empty());
        for start in near {
            assert!(
                door.plan(&mut Board::default(), transit, [start, ends[1]], false)
                    .is_none()
            );
            let journey = map
                .plan(&mut Board::default(), transit, [start, ends[1]], false)
                .unwrap();
            assert!(!journey.rides.is_empty(), "nobody walks through a stop");
            let least = DOOR_TICKS + WALK_TICKS as f64;
            assert!(journey.walking >= least, "{journey:?}");
            let back = map
                .plan(&mut Board::default(), transit, [ends[1], start], false)
                .unwrap();
            assert!(!back.rides.is_empty() && back.walking >= least);
        }
        // Without stops nearby nobody rides.
        assert!(
            map.walks.lists.iter().all(|it| it.iter().all(|step| {
                step.ticks <= DOOR_TICKS + (MOST_CELLS_TO_STOP * WALK_TICKS) as f64
            }))
        );
    }
}
