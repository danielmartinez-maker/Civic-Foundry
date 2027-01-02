//! Finding ways through the street network.

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

use crate::network::{ALL_TRAFFIC, Network, TurnKind};
use crate::roads::RoadKind;

/// Costs this close are a tie.
const TOLERANCE: f64 = 1e-9;
const TICKS_PER_SECOND: f64 = 10.0;
const METERS_PER_CELL: f64 = 10.0;
const KPH_PER_METER_PER_SECOND: f64 = 3.6;

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    /// From the start to the end. Never empty.
    pub junctions: Vec<usize>,
    /// The carriageways between them.
    pub carriageways: Vec<usize>,
    pub cost: f64,
}

/// What a search notes down. Searches use it one after another, because to clear a list for a
/// whole city takes longer than most of them.
#[derive(Debug, Default)]
pub(crate) struct Board {
    notes: Vec<Note>,
    pub queue: BinaryHeap<Candidate>,
    /// For searches in all directions. See `near_first`.
    around: BinaryHeap<Reverse<u128>>,
    /// The number of searches.
    search: u32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Note {
    cost: f64,
    /// `NOWHERE` at a start.
    from: u32,
    /// The search that wrote this. It says nothing about others.
    search: u32,
}

const NOWHERE: u32 = u32::MAX;

impl Board {
    /// Forgets everything. Places have numbers below `places`.
    pub fn begin(&mut self, places: usize) {
        self.queue.clear();
        self.around.clear();
        self.search = self.search.wrapping_add(1);
        if self.search == 0 {
            self.notes.clear();
            self.search = 1;
        }
        if self.notes.len() < places {
            self.notes.resize(places, Note::default());
        }
    }

    /// Infinite for a place that was not reached.
    pub fn cost(&self, place: usize) -> f64 {
        let note = &self.notes[place];
        if note.search == self.search {
            note.cost
        } else {
            f64::INFINITY
        }
    }

    /// From where a place was reached. `None` also for those where a search began.
    pub fn from(&self, place: usize) -> Option<usize> {
        let note = &self.notes[place];
        (note.search == self.search && note.from != NOWHERE).then_some(note.from as usize)
    }

    pub fn set(&mut self, place: usize, cost: f64, from: Option<usize>) {
        self.notes[place] = Note {
            cost,
            from: from.map_or(NOWHERE, |from| from as u32),
            search: self.search,
        };
    }
}

/// Junctions to look for from any number of starts.
#[derive(Clone, Debug)]
pub struct Ends {
    /// By junction.
    contains: Vec<bool>,
    /// The same ones. To take them out one by one is faster than to clear a whole city.
    listed: Vec<usize>,
}

impl Ends {
    pub fn count(&self) -> usize {
        self.listed.len()
    }

    pub(crate) fn contains(&self, junction: usize) -> bool {
        self.contains[junction]
    }

    /// Looks for these instead.
    pub(crate) fn replace(&mut self, junctions: impl IntoIterator<Item = usize>) {
        for junction in self.listed.drain(..) {
            self.contains[junction] = false;
        }
        for junction in junctions {
            if !std::mem::replace(&mut self.contains[junction], true) {
                self.listed.push(junction);
            }
        }
    }
}

/// How far some junctions are from a start. See `Network::reach`.
#[derive(Clone, Debug)]
pub struct Reach {
    start: usize,
    /// Of the ends that were asked for and can be reached.
    costs: Vec<Option<f64>>,
    /// The junction before each.
    previous: Vec<Option<usize>>,
}

impl Reach {
    pub fn cost_to(&self, end: usize) -> Option<f64> {
        self.costs[end]
    }
}

impl RoadKind {
    /// Time to cross one cell of empty road.
    pub fn free_flow_ticks(self) -> f64 {
        TICKS_PER_SECOND / self.cells_per_second()
    }

    /// As `free_flow_ticks`, but converted to kilometers per hour and back. The
    /// game does so where turns count, and the last digits differ.
    fn traversal_ticks(self) -> f64 {
        let kph = self.cells_per_second() * METERS_PER_CELL * KPH_PER_METER_PER_SECOND;
        METERS_PER_CELL / (kph / KPH_PER_METER_PER_SECOND) * TICKS_PER_SECOND
    }
}

/// Where a vehicle can be when turns count: at its start, or at the end of a
/// carriageway.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Start(usize),
    After(usize),
}

impl Network {
    /// The quickest route on empty roads. Turns are free and never banned.
    pub fn quickest_route(&self, start: usize, end: usize) -> Option<Route> {
        let distance = |junction| self.distance(junction, end);
        let cost = |way| self.road_kind(way).free_flow_ticks();
        self.route(
            &mut Board::default(),
            [start, end],
            f64::INFINITY,
            cost,
            distance,
        )
    }

    /// The cheapest route where each carriageway has its own cost. Those without
    /// a cost, or with a negative one, are closed.
    pub fn cheapest_route(
        &self,
        start: usize,
        end: usize,
        cost: impl Fn(usize) -> f64,
    ) -> Option<Route> {
        self.route(
            &mut Board::default(),
            [start, end],
            f64::INFINITY,
            cost,
            |_| 0.0,
        )
    }

    /// The number of cells of the shortest route, if it is not longer than a limit.
    pub(crate) fn cells_within(
        &self,
        board: &mut Board,
        limit: f64,
        start: usize,
        end: usize,
        is_open: impl Fn(usize) -> bool,
    ) -> Option<f64> {
        let cost = |way| if is_open(way) { 1.0 } else { f64::INFINITY };
        let route = self.route(board, [start, end], limit, cost, |at| {
            self.distance(at, end)
        })?;
        Some(route.cost)
    }

    /// As `cells_within`, for traffic that heeds bans on turns.
    pub(crate) fn cells_with_turns_within(
        &self,
        board: &mut Board,
        limit: f64,
        [start, end]: [usize; 2],
        traffic: u32,
        is_open: impl Fn(usize) -> bool,
    ) -> Option<f64> {
        let cost = |way| if is_open(way) { 1.0 } else { f64::INFINITY };
        let least = |at| self.distance(at, end);
        let free = |_| 0.0;
        let route =
            self.route_with_turns(board, [start, end], limit, traffic, cost, free, least)?;
        Some(route.cost)
    }

    /// The least number of cells between two junctions, if there were streets everywhere.
    pub(crate) fn distance(&self, from: usize, to: usize) -> f64 {
        let [from, to] = [from, to].map(|junction| self.position(junction));
        (from.0.abs_diff(to.0) + from.1.abs_diff(to.1)) as f64
    }

    pub fn ends(&self, junctions: impl IntoIterator<Item = usize>) -> Ends {
        let mut ends = Ends {
            contains: vec![false; self.junctions().len()],
            listed: Vec::new(),
        };
        ends.replace(junctions);
        ends
    }

    /// How far these ends are from a start. That is much less work than all routes. Every
    /// street that is open must cost something.
    pub fn reach(&self, start: usize, ends: &Ends, cost: impl Fn(usize) -> f64) -> Reach {
        let steps = |junction: usize, step: &mut dyn FnMut(usize, f64)| {
            for &way in self.leaving(junction) {
                step(self.carriageways()[way].to, cost(way));
            }
        };
        let mut board = Board::default();
        let costs = self.costs_along(&mut board, &[start], ends, f64::INFINITY, steps);
        let previous = (0..costs.len()).map(|junction| board.from(junction));
        let previous = previous.collect();
        Reach {
            start,
            costs,
            previous,
        }
    }

    /// The least that it costs to get to each of these ends from any of the starts, by
    /// junction, if that is no more than `limit`.
    pub(crate) fn costs_from(
        &self,
        board: &mut Board,
        starts: &[usize],
        ends: &Ends,
        limit: f64,
        cost: impl Fn(usize) -> f64,
    ) -> Vec<Option<f64>> {
        let steps = |junction: usize, step: &mut dyn FnMut(usize, f64)| {
            for &way in self.leaving(junction) {
                step(self.carriageways()[way].to, cost(way));
            }
        };
        self.costs_along(board, starts, ends, limit, steps)
    }

    /// The least that it costs to get from each of these starts to any of the ends, if that is
    /// no more than `limit`.
    pub(crate) fn costs_to(
        &self,
        board: &mut Board,
        ends: &[usize],
        starts: &Ends,
        limit: f64,
        cost: impl Fn(usize) -> f64,
    ) -> Vec<Option<f64>> {
        let steps = |junction: usize, step: &mut dyn FnMut(usize, f64)| {
            for &way in self.arriving(junction) {
                step(self.carriageways()[way].from, cost(way));
            }
        };
        self.costs_along(board, ends, starts, limit, steps)
    }

    /// Calls `found` with the ends that are no more than `limit` from any of the starts, or to
    /// them if `is_back`, and with what that costs. It tells whether that
    /// one is new, as some come twice, and only the first cost counts. Returns whether the limit kept it from looking farther. Unlike `costs_from`,
    /// the work does not grow with the size of the city.
    pub(crate) fn near(
        &self,
        board: &mut Board,
        (starts, is_back): (&[usize], bool),
        ends: &Ends,
        limit: f64,
        cost: impl Fn(usize) -> f64,
        mut found: impl FnMut(usize, f64) -> bool,
    ) -> bool {
        let mut left = ends.listed.len();
        if left == 0 {
            return false;
        }
        let steps = |junction: usize, step: &mut dyn FnMut(usize, f64)| {
            let ways = if is_back {
                self.arriving(junction)
            } else {
                self.leaving(junction)
            };
            for &way in ways {
                let ends = self.carriageways()[way];
                step(if is_back { ends.from } else { ends.to }, cost(way));
            }
        };
        let arrive = |junction: usize, cost, _: &Board| {
            left -= usize::from(ends.contains[junction] && found(junction, cost));
            left == 0
        };
        let count = self.junctions().len();
        explore_around(board, count, starts, limit, steps, arrive)
    }

    /// The cost to each end. The board then has the junction before each.
    fn costs_along(
        &self,
        board: &mut Board,
        starts: &[usize],
        ends: &Ends,
        limit: f64,
        steps: impl Fn(usize, &mut dyn FnMut(usize, f64)),
    ) -> Vec<Option<f64>> {
        let count = self.junctions().len();
        let mut costs = vec![None; count];
        board.begin(count);
        let mut left = ends.listed.len();
        if left == 0 {
            return costs;
        }
        let arrive = |junction: usize, cost, _: &Board| {
            if ends.contains[junction] && costs[junction].is_none() {
                costs[junction] = Some(cost);
                left -= 1;
            }
            left == 0
        };
        explore_around(board, count, starts, limit, steps, arrive);
        costs
    }

    /// Adds up the cost to each of the ends once more, from the start on. The search may leave
    /// out a difference below its tolerance.
    pub fn exact_costs(&self, reach: &Reach, cost: impl Fn(usize) -> f64) -> Vec<Option<f64>> {
        let mut sums = vec![None; reach.costs.len()];
        sums[reach.start] = Some(0.0);
        let mut path = Vec::new();
        for end in (0..sums.len()).filter(|&end| reach.costs[end].is_some()) {
            let mut junction = end;
            while sums[junction].is_none()
                && let Some(before) = reach.previous[junction]
            {
                path.push([before, junction]);
                junction = before;
            }
            while let Some([from, to]) = path.pop() {
                let way = self.way_between([from, to]);
                sums[to] = sums[from].zip(way).map(|(sum, way)| sum + cost(way));
            }
        }
        sums
    }

    /// The route to one of the ends that were asked for.
    pub fn route_within(&self, reach: &Reach, end: usize) -> Option<Route> {
        let cost = reach.cost_to(end)?;
        let before = |junction: usize| reach.previous[junction];
        let path = retrace(reach.start, end, reach.previous.len(), before)?;
        self.follow(path, cost)
    }

    /// The route through these junctions.
    pub(crate) fn follow(&self, junctions: Vec<usize>, cost: f64) -> Option<Route> {
        let carriageways = junctions
            .windows(2)
            .map(|pair| self.way_between([pair[0], pair[1]]))
            .collect::<Option<_>>()?;
        Some(Route {
            junctions,
            carriageways,
            cost,
        })
    }

    fn route(
        &self,
        board: &mut Board,
        [start, end]: [usize; 2],
        limit: f64,
        cost: impl Fn(usize) -> f64,
        distance: impl Fn(usize) -> f64,
    ) -> Option<Route> {
        let steps = |junction: usize, step: &mut dyn FnMut(usize, f64)| {
            for &way in self.leaving(junction) {
                step(self.carriageways()[way].to, cost(way));
            }
        };
        let (junctions, cost) = search(
            board,
            self.junctions().len(),
            start,
            |junction| junction == end,
            limit,
            distance,
            steps,
        )?;
        self.follow(junctions, cost)
    }

    /// The cheapest route for some traffic when turns take time and may be
    /// banned. `cost` is as in `cheapest_route`.
    pub fn cheapest_route_with_turns(
        &self,
        start: usize,
        end: usize,
        traffic: u32,
        cost: impl Fn(usize) -> f64,
    ) -> Option<Route> {
        let penalty = TurnKind::penalty_ticks;
        let least = |_| 0.0;
        let board = &mut Board::default();
        let limit = f64::INFINITY;
        self.route_with_turns(board, [start, end], limit, traffic, cost, penalty, least)
    }

    #[expect(clippy::too_many_arguments, reason = "all say what to look for")]
    fn route_with_turns(
        &self,
        board: &mut Board,
        [start, end]: [usize; 2],
        limit: f64,
        traffic: u32,
        cost: impl Fn(usize) -> f64,
        penalty: impl Fn(TurnKind) -> f64,
        distance: impl Fn(usize) -> f64,
    ) -> Option<Route> {
        if start == end {
            return Some(Route {
                junctions: vec![start],
                carriageways: Vec::new(),
                cost: 0.0,
            });
        }
        // Places in the order of the game's names: at each junction, starting
        // there comes before arriving there.
        let start_place = self.arrivals_before(start);
        let place_after = |way: usize| {
            let is_later = self.carriageways()[way].to >= start;
            self.arrival_number(way) + usize::from(is_later)
        };
        let count = self.carriageways().len() + 1;
        let place_at = |place: usize| match place.cmp(&start_place) {
            Ordering::Less => Place::After(self.arrival(place)),
            Ordering::Equal => Place::Start(start),
            Ordering::Greater => Place::After(self.arrival(place - 1)),
        };

        let is_end = |place: usize| match place_at(place) {
            Place::Start(_) => false,
            Place::After(way) => self.carriageways()[way].to == end,
        };
        let steps = |place: usize, step: &mut dyn FnMut(usize, f64)| match place_at(place) {
            Place::Start(junction) if traffic & ALL_TRAFFIC != 0 => {
                for &way in self.leaving(junction) {
                    step(place_after(way), cost(way));
                }
            }
            Place::Start(_) => {}
            Place::After(way) => {
                for turn in self.turns_after(way) {
                    let cost = cost(turn.to);
                    // The penalty must not reopen a street with a negative cost.
                    if turn.permissions() & traffic != 0 && is_open(cost) {
                        step(place_after(turn.to), cost + penalty(turn.kind));
                    }
                }
            }
        };
        let distance = |place: usize| match place_at(place) {
            Place::Start(junction) => distance(junction),
            Place::After(way) => distance(self.carriageways()[way].to),
        };
        let (path, cost) = search(board, count, start_place, is_end, limit, distance, steps)?;
        let carriageways: Vec<_> = path
            .into_iter()
            .filter_map(|place| match place_at(place) {
                Place::Start(_) => None,
                Place::After(way) => Some(way),
            })
            .collect();
        let junctions = std::iter::once(start)
            .chain(carriageways.iter().map(|&way| self.carriageways()[way].to))
            .collect();
        Some(Route {
            junctions,
            carriageways,
            cost,
        })
    }

    /// The time a carriageway takes on empty roads, for routes with turns.
    pub fn traversal_ticks(&self, way: usize) -> f64 {
        self.road_kind(way).traversal_ticks()
    }
}

/// Finds the cheapest path between numbered places. See `explore`.
pub(crate) fn search(
    board: &mut Board,
    places: usize,
    start: usize,
    is_end: impl Fn(usize) -> bool,
    limit: f64,
    estimate: impl Fn(usize) -> f64,
    steps: impl Fn(usize, &mut dyn FnMut(usize, f64)),
) -> Option<(Vec<usize>, f64)> {
    let mut found = None;
    explore(
        board,
        places,
        &[start],
        limit,
        estimate,
        steps,
        |place, cost, board| {
            if !is_end(place) {
                return false;
            }
            found = retrace(start, place, places, |at| board.from(at)).map(|path| (path, cost));
            true
        },
    );
    found
}

/// Goes to places from the nearest to the farthest, from any of the starts. `steps` reports each place that
/// can come next and its cost. `estimate` must never be more than the cost still
/// to come. Places are only looked for while that adds up to no more than `limit`.
/// `reach` is told each place, its cost, and the board with all places that were reached so far,
/// and returns whether to stop.
///
/// Among equal paths, a place is reached from the lowest numbered one, because the
/// game compares the names of the steps, and they begin with where a step starts.
fn explore(
    board: &mut Board,
    places: usize,
    starts: &[usize],
    limit: f64,
    estimate: impl Fn(usize) -> f64,
    steps: impl Fn(usize, &mut dyn FnMut(usize, f64)),
    mut reach: impl FnMut(usize, f64, &Board) -> bool,
) -> bool {
    board.begin(places);
    for &start in starts {
        board.set(start, 0.0, None);
        let candidate = Candidate::new(start, 0.0, estimate(start));
        board.queue.push(candidate);
    }

    while let Some(candidate) = board.queue.pop() {
        if candidate.expected() > limit {
            return true;
        }
        let (place, cost) = (candidate.place, candidate.cost());
        let known = board.cost(place);
        if cost > known + TOLERANCE {
            continue;
        }
        if reach(place, known, board) {
            break;
        }
        steps(place, &mut |next, step| {
            if !is_open(step) {
                return;
            }
            let total = cost + step;
            let known = board.cost(next);
            let is_better = total < known - TOLERANCE
                || (total - known).abs() <= TOLERANCE
                    && board.from(next).is_none_or(|before| place < before);
            if is_better {
                board.set(next, total, Some(place));
                let candidate = Candidate::new(next, total, total + estimate(next));
                board.queue.push(candidate);
            }
        });
    }
    false
}

/// The same as `explore` for those who look for no place in particular, which is faster. Returns
/// whether there is more beyond the limit.
pub(crate) fn explore_around(
    board: &mut Board,
    places: usize,
    starts: &[usize],
    limit: f64,
    steps: impl Fn(usize, &mut dyn FnMut(usize, f64)),
    mut reach: impl FnMut(usize, f64, &Board) -> bool,
) -> bool {
    board.begin(places);
    for &start in starts {
        board.set(start, 0.0, None);
        board.around.push(near_first(0.0, start));
    }
    let mut is_cut = false;
    while let Some(Reverse(nearest)) = board.around.pop() {
        let (cost, place) = (f64::from_bits((nearest >> 64) as u64), nearest as usize);
        let known = board.cost(place);
        if cost > known + TOLERANCE {
            continue;
        }
        if reach(place, known, board) {
            return false;
        }
        steps(place, &mut |next, step| {
            if !is_open(step) {
                return;
            }
            let total = cost + step;
            let known = board.cost(next);
            let is_better = total < known - TOLERANCE
                || (total - known).abs() <= TOLERANCE
                    && board.from(next).is_none_or(|before| place < before);
            if is_better && total > limit {
                is_cut = true;
            } else if is_better {
                board.set(next, total, Some(place));
                board.around.push(near_first(total, next));
            }
        });
    }
    is_cut
}

/// A number that is lowest for the nearest place, and of those as near for the first. Costs are
/// kept as bits, as in `Candidate`.
fn near_first(cost: f64, place: usize) -> Reverse<u128> {
    Reverse(u128::from(cost.to_bits()) << 64 | place as u128)
}

fn is_open(cost: f64) -> bool {
    cost.is_finite() && cost >= 0.0
}

/// `None` if steps that cost nothing led around in a circle.
fn retrace(
    start: usize,
    end: usize,
    places: usize,
    before: impl Fn(usize) -> Option<usize>,
) -> Option<Vec<usize>> {
    let mut path = vec![end];
    let mut place = end;
    while place != start {
        place = before(place)?;
        path.push(place);
        if path.len() > places {
            return None;
        }
    }
    path.reverse();
    Some(path)
}

/// The greatest candidate is the one to look at first. Costs are kept as bits: these are
/// in the order of the numbers, as none is negative, and comparing them is faster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    /// What the whole way is expected to cost, and after that what it costs until here.
    key: u128,
    pub place: usize,
}

impl Candidate {
    pub fn new(place: usize, cost: f64, expected: f64) -> Self {
        let [expected, cost] = [expected, cost].map(|it| u128::from(it.to_bits()));
        Self {
            key: expected << 64 | cost,
            place,
        }
    }

    pub fn expected(&self) -> f64 {
        f64::from_bits((self.key >> 64) as u64)
    }

    pub fn cost(&self) -> f64 {
        f64::from_bits(self.key as u64)
    }
}

impl Ord for Candidate {
    fn cmp(&self, other: &Self) -> Ordering {
        let by_cost = other.key.cmp(&self.key);
        by_cost.then_with(|| other.place.cmp(&self.place))
    }
}

impl PartialOrd for Candidate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Network {
    /// A bounded legal private-car cost to or from each junction, with the
    /// same directed carriageway and turn penalties as ordinary static routes.
    /// A reverse sweep follows the original directed turn, not its opposite.
    pub(crate) fn gateway_reach(
        &self,
        gate: usize,
        costs: &[f64],
        limit: f64,
        reverse: bool,
    ) -> Vec<f64> {
        let mut at_junction = vec![f64::INFINITY; self.junctions().len()];
        at_junction[gate] = 0.0;
        let mut at_way = vec![f64::INFINITY; self.carriageways().len()];
        let mut queue = BinaryHeap::new();
        let starts = if reverse {
            self.arriving(gate)
        } else {
            self.leaving(gate)
        };
        let mut offer = |way: usize, cost: f64| {
            if is_open(cost) && cost <= limit && cost < at_way[way] {
                at_way[way] = cost;
                queue.push(Candidate::new(way, cost, cost));
            }
        };
        for &way in starts {
            offer(way, costs[way]);
        }
        while let Some(candidate) = queue.pop() {
            let way = candidate.place;
            let cost = candidate.cost();
            if cost != at_way[way] {
                continue;
            }
            let edge = self.carriageways()[way];
            let junction = if reverse { edge.from } else { edge.to };
            at_junction[junction] = at_junction[junction].min(cost);
            let mut step = |next: usize, turn: &crate::network::Turn| {
                let edge_cost = costs[next];
                if turn.permissions() & crate::network::PRIVATE_CAR == 0 || !is_open(edge_cost) {
                    return;
                }
                let next_cost = cost + turn.kind.penalty_ticks() + edge_cost;
                if next_cost <= limit && next_cost < at_way[next] {
                    at_way[next] = next_cost;
                    queue.push(Candidate::new(next, next_cost, next_cost));
                }
            };
            if reverse {
                for &previous in self.arriving(junction) {
                    if let Some(number) = self.turn_between(previous, way) {
                        step(previous, &self.turns()[number]);
                    }
                }
            } else {
                for turn in self.turns_after(way) {
                    step(turn.to, turn);
                }
            }
        }
        at_junction
    }
}

#[cfg(test)]
mod tests {
    use prism_world::random::SeededRandom;

    use super::*;
    use crate::network::PRIVATE_CAR;
    use crate::roads::Roads;

    const BUS: u32 = 1 << 4;

    /// A block with a street all around it: cells 0 to 8 without the middle.
    fn block() -> Network {
        let cells = (0..9).map(|cell| (cell != 4).then_some(RoadKind::Local));
        Network::build(&Roads::from_cells(cells.collect()), 3)
    }

    fn cells(network: &Network, route: Option<Route>) -> Vec<usize> {
        let junctions = route.map_or(Vec::new(), |route| route.junctions);
        let cell = |junction: usize| network.junctions()[junction].cell;
        junctions.into_iter().map(cell).collect()
    }

    fn at(network: &Network, cell: usize) -> usize {
        network.junction_at(cell).unwrap()
    }

    #[test]
    fn those_who_look_around_find_the_same_as_others() {
        let mut random = SeededRandom::new(11);
        let mut cut = 0;
        for _ in 0..300 {
            let places = 40;
            // Many cost the same, and some lead nowhere.
            let mut ways = vec![Vec::new(); places];
            for _ in 0..100 {
                let [from, to] = [0; 2].map(|_| random.next_below(40));
                let cost = match random.next_below(8) {
                    0 => f64::INFINITY,
                    cost => cost as f64 / 3.0,
                };
                ways[from].push((to, cost));
            }
            let steps = |at: usize, step: &mut dyn FnMut(usize, f64)| {
                for &(to, cost) in &ways[at] {
                    step(to, cost);
                }
            };
            let starts = [random.next_below(40), 7];
            let limit = [2.5, 6.0, f64::INFINITY][random.next_below(3)];
            let last = random.next_below(60);
            let look = |is_around: bool| {
                let mut found = Vec::new();
                let mut board = Board::default();
                let arrive = |place: usize, cost: f64, board: &Board| {
                    found.push((place, cost, board.from(place)));
                    place == last
                };
                let is_cut = if is_around {
                    explore_around(&mut board, places, &starts, limit, steps, arrive)
                } else {
                    explore(&mut board, places, &starts, limit, |_| 0.0, steps, arrive)
                };
                (found, is_cut)
            };
            let found = look(true);
            assert_eq!(found, look(false));
            cut += usize::from(found.1);
        }
        assert!((20..280).contains(&cut), "{cut}");
    }

    #[test]
    fn of_two_equal_ways_the_first_by_name_is_taken() {
        let network = block();
        let [start, end] = [at(&network, 0), at(&network, 8)];
        // The last cell before the end is 1,2 or 2,1.
        let route = network.quickest_route(start, end);
        assert_eq!(cells(&network, route), [0, 3, 6, 7, 8]);
    }

    #[test]
    fn costs_from_several_places_are_those_from_the_nearest() {
        let network = block();
        let all = network.ends(0..network.junctions().len());
        // No two ways cost the same, and it matters in which direction one goes.
        let cost = |way: usize| 1.0 + way as f64 / 100.0;
        let starts = [at(&network, 0), at(&network, 5)];
        let ways = starts.map(|start| network.reach(start, &all, cost));
        let costs = network.costs_from(&mut Board::default(), &starts, &all, f64::INFINITY, cost);
        let near = network.costs_from(&mut Board::default(), &starts, &all, 1.5, cost);
        for end in 0..network.junctions().len() {
            let nearest = ways.iter().filter_map(|way| way.cost_to(end));
            let nearest = nearest.min_by(f64::total_cmp);
            assert_eq!(costs[end], nearest);
            assert_eq!(near[end], nearest.filter(|&cost| cost <= 1.5));
            let one = network.ends([end]);
            let back = starts.map(|start| {
                network.costs_from(&mut Board::default(), &[start], &one, 9.0, cost)[end]
            });
            let to = network.costs_to(
                &mut Board::default(),
                &[end],
                &network.ends(starts),
                f64::INFINITY,
                cost,
            );
            assert_eq!(
                starts.map(|start| to[start].map(round)),
                back.map(|it| it.map(round))
            );
        }
        assert!(near.iter().flatten().count() < costs.iter().flatten().count());
    }

    /// Sums in another order can differ in their last digits.
    fn round(cost: f64) -> i64 {
        (cost * 1e6).round() as i64
    }

    #[test]
    fn gateway_sweeps_match_legal_directed_routes_and_limits() {
        let mut network = block();
        let gate = at(&network, 0);
        let corner = at(&network, 6);
        let end = at(&network, 7);
        let left = network
            .turns()
            .iter()
            .position(|turn| {
                let [from, to] = [turn.from, turn.to].map(|way| network.carriageways()[way]);
                from.to == corner && to.to == end
            })
            .expect("left turn");
        assert!(network.set_ban(left, true));
        let mut costs = (0..network.carriageways().len())
            .map(|way| network.traversal_ticks(way))
            .collect::<Vec<_>>();
        let closed = network.leaving(gate)[0];
        costs[closed] = f64::INFINITY;
        for limit in [0.0, 12.0, 1000.0] {
            for reverse in [false, true] {
                let shed = network.gateway_reach(gate, &costs, limit, reverse);
                for (junction, &sample) in shed.iter().enumerate() {
                    let (from, to) = if reverse {
                        (junction, gate)
                    } else {
                        (gate, junction)
                    };
                    let route =
                        network.cheapest_route_with_turns(from, to, PRIVATE_CAR, |way| costs[way]);
                    match route.filter(|route| route.cost <= limit) {
                        Some(route) => assert_eq!(round(sample), round(route.cost)),
                        None => assert!(sample.is_infinite()),
                    }
                }
            }
        }
    }

    #[test]
    fn gateway_shed_obeys_directional_through_bans_on_a_single_corridor() {
        // A single road row has no alternative path, so banning one directed
        // straight movement disconnects only that direction for new cars.
        let mut network = Network::build(&Roads::from_cells(vec![Some(RoadKind::Local); 7]), 7);
        let [gate, home, opposite] = [0, 4, 6].map(|cell| at(&network, cell));
        let costs: Vec<_> = (0..network.carriageways().len())
            .map(|way| network.traversal_ticks(way))
            .collect();
        let reach = |network: &Network, gateway, reverse| {
            network.gateway_reach(gateway, &costs, 1000.0, reverse)[home]
        };
        let before = [reach(&network, gate, false), reach(&network, gate, true)];
        let other = [
            reach(&network, opposite, false),
            reach(&network, opposite, true),
        ];
        assert!(before.iter().chain(&other).all(|cost| cost.is_finite()));
        let turn = network
            .turns()
            .iter()
            .position(|turn| network.turn_cells(turn) == [0, 1, 2])
            .expect("eastbound straight corridor movement");
        assert!(network.set_through_ban(turn, true));
        assert!(reach(&network, gate, false).is_infinite());
        assert_eq!(reach(&network, gate, true), before[1]);
        assert_eq!(reach(&network, opposite, false), other[0]);
        assert_eq!(reach(&network, opposite, true), other[1]);
        assert!(
            network
                .cheapest_route_with_turns(gate, home, PRIVATE_CAR, |way| costs[way])
                .is_none()
        );
        assert!(
            network
                .cheapest_route_with_turns(gate, home, BUS, |way| costs[way])
                .is_some()
        );
        assert!(network.set_through_ban(turn, false));
        assert_eq!(
            [reach(&network, gate, false), reach(&network, gate, true)],
            before
        );
    }

    #[test]
    fn a_banned_left_sends_cars_but_not_buses_around() {
        let mut network = block();
        let [start, end] = [at(&network, 0), at(&network, 7)];
        let direct = [0, 3, 6, 7];
        let drive = |network: &Network, traffic| {
            let route = network
                .cheapest_route_with_turns(start, end, traffic, |way| network.traversal_ticks(way));
            cells(network, route)
        };
        assert_eq!(drive(&network, PRIVATE_CAR), direct);

        let corner = at(&network, 6);
        let left = network
            .turns()
            .iter()
            .position(|turn| {
                let [from, to] = [turn.from, turn.to].map(|way| network.carriageways()[way]);
                from.to == corner && to.to == end
            })
            .unwrap();
        assert!(network.set_ban(left, true));
        assert_eq!(drive(&network, PRIVATE_CAR), [0, 1, 2, 5, 8, 7]);
        assert_eq!(drive(&network, BUS), direct);
        assert!(drive(&network, 0).is_empty());
    }

    #[test]
    fn a_banned_through_turn_diverts_cars_only_in_that_direction() {
        let mut network = block();
        let route = |network: &Network, from, to, traffic| {
            cells(
                network,
                network.cheapest_route_with_turns(
                    at(network, from),
                    at(network, to),
                    traffic,
                    |way| network.traversal_ticks(way),
                ),
            )
        };
        assert_eq!(route(&network, 0, 2, PRIVATE_CAR), [0, 1, 2]);
        let through = network
            .turns()
            .iter()
            .position(|turn| network.turn_cells(turn) == [0, 1, 2])
            .unwrap();
        assert!(network.set_through_ban(through, true));
        assert_eq!(route(&network, 0, 2, PRIVATE_CAR), [0, 3, 6, 7, 8, 5, 2]);
        assert_eq!(route(&network, 2, 0, PRIVATE_CAR), [2, 1, 0]);
        assert_eq!(route(&network, 0, 2, BUS), [0, 1, 2]);
        assert!(network.set_through_ban(through, false));
        assert_eq!(route(&network, 0, 2, PRIVATE_CAR), [0, 1, 2]);
    }

    #[test]
    fn closed_streets_are_not_used() {
        let network = block();
        let [start, end] = [at(&network, 0), at(&network, 2)];
        let closed = |way: usize| {
            if network.carriageways()[way].to == at(&network, 1) {
                f64::NAN
            } else {
                1.0
            }
        };
        let route = network.cheapest_route(start, end, closed);
        assert_eq!(cells(&network, route), [0, 3, 6, 7, 8, 5, 2]);
        assert_eq!(network.cheapest_route(start, end, |_| -1.0), None);
        assert_eq!(
            network.cheapest_route(start, start, |_| 1.0).unwrap().cost,
            0.0
        );
    }
}
