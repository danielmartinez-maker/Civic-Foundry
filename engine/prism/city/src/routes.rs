//! Finding ways through the street network.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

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

/// Junctions to look for from any number of starts.
#[derive(Clone, Debug)]
pub struct Ends {
    /// By junction.
    contains: Vec<bool>,
    count: usize,
}

impl Ends {
    pub fn count(&self) -> usize {
        self.count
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
        self.route(start, end, f64::INFINITY, cost, distance)
    }

    /// The cheapest route where each carriageway has its own cost. Those without
    /// a cost, or with a negative one, are closed.
    pub fn cheapest_route(
        &self,
        start: usize,
        end: usize,
        cost: impl Fn(usize) -> f64,
    ) -> Option<Route> {
        self.route(start, end, f64::INFINITY, cost, |_| 0.0)
    }

    /// The number of cells of the shortest route, if it is not longer than a limit.
    pub fn cells_within(
        &self,
        limit: f64,
        start: usize,
        end: usize,
        is_open: impl Fn(usize) -> bool,
    ) -> Option<f64> {
        let cost = |way| if is_open(way) { 1.0 } else { f64::INFINITY };
        let route = self.route(start, end, limit, cost, |at| self.distance(at, end))?;
        Some(route.cost)
    }

    /// As `cells_within`, for traffic that heeds bans on turns.
    pub fn cells_with_turns_within(
        &self,
        limit: f64,
        start: usize,
        end: usize,
        traffic: u32,
        is_open: impl Fn(usize) -> bool,
    ) -> Option<f64> {
        let cost = |way| if is_open(way) { 1.0 } else { f64::INFINITY };
        let least = |at| self.distance(at, end);
        let free = |_| 0.0;
        let route = self.route_with_turns([start, end], limit, traffic, cost, free, least)?;
        Some(route.cost)
    }

    /// The least number of cells between two junctions, if there were streets everywhere.
    fn distance(&self, from: usize, to: usize) -> f64 {
        let [from, to] = [from, to].map(|junction| self.position(junction));
        (from.0.abs_diff(to.0) + from.1.abs_diff(to.1)) as f64
    }

    /// The routes that `cheapest_route` finds from a start to all of these ends.
    pub fn cheapest_routes(
        &self,
        start: usize,
        ends: &HashSet<usize>,
        cost: impl Fn(usize) -> f64,
    ) -> HashMap<usize, Route> {
        let reach = self.reach(start, &self.ends(ends.iter().copied()), cost);
        let routes = ends.iter();
        let routes = routes.filter_map(|&end| Some((end, self.route_within(&reach, end)?)));
        routes.collect()
    }

    pub fn ends(&self, junctions: impl IntoIterator<Item = usize>) -> Ends {
        let mut ends = Ends {
            contains: vec![false; self.junctions().len()],
            count: 0,
        };
        for junction in junctions {
            let is_known = std::mem::replace(&mut ends.contains[junction], true);
            ends.count += usize::from(!is_known);
        }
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
        let (costs, previous) = self.costs_along(&[start], ends, f64::INFINITY, steps);
        Reach {
            start,
            costs,
            previous,
        }
    }

    /// The least that it costs to get to each of these ends from any of the starts, by
    /// junction, if that is no more than `limit`.
    pub fn costs_from(
        &self,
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
        self.costs_along(starts, ends, limit, steps).0
    }

    /// The least that it costs to get from each of these starts to any of the ends, if that is
    /// no more than `limit`.
    pub fn costs_to(
        &self,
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
        self.costs_along(ends, starts, limit, steps).0
    }

    /// The cost to each end, and the junction before each.
    fn costs_along(
        &self,
        starts: &[usize],
        ends: &Ends,
        limit: f64,
        steps: impl Fn(usize, &mut dyn FnMut(usize, f64)),
    ) -> (Vec<Option<f64>>, Vec<Option<usize>>) {
        let mut costs = vec![None; self.junctions().len()];
        let mut left = ends.count;
        if left == 0 {
            return (costs, Vec::new());
        }
        let arrive = |junction: usize, cost, _: &[_]| {
            if ends.contains[junction] && costs[junction].is_none() {
                costs[junction] = Some(cost);
                left -= 1;
            }
            left == 0
        };
        let count = self.junctions().len();
        let previous = explore(count, starts, limit, |_| 0.0, steps, arrive);
        (costs, previous)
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
        self.follow(retrace(reach.start, end, &reach.previous)?, cost)
    }

    /// The route through these junctions.
    fn follow(&self, junctions: Vec<usize>, cost: f64) -> Option<Route> {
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
        start: usize,
        end: usize,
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
        self.route_with_turns([start, end], f64::INFINITY, traffic, cost, penalty, least)
    }

    fn route_with_turns(
        &self,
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
        let mut places = Vec::with_capacity(self.junctions().len() + self.carriageways().len());
        let mut start_place = 0;
        let mut place_after = vec![0; self.carriageways().len()];
        for junction in 0..self.junctions().len() {
            if junction == start {
                start_place = places.len();
                places.push(Place::Start(junction));
            }
            for &way in self.arriving(junction) {
                place_after[way] = places.len();
                places.push(Place::After(way));
            }
        }

        let is_end = |place: usize| match places[place] {
            Place::Start(_) => false,
            Place::After(way) => self.carriageways()[way].to == end,
        };
        let steps = |place: usize, step: &mut dyn FnMut(usize, f64)| match places[place] {
            Place::Start(junction) if traffic & ALL_TRAFFIC != 0 => {
                for &way in self.leaving(junction) {
                    step(place_after[way], cost(way));
                }
            }
            Place::Start(_) => {}
            Place::After(way) => {
                for turn in self.turns_after(way) {
                    let cost = cost(turn.to);
                    // The penalty must not reopen a street with a negative cost.
                    if turn.permissions() & traffic != 0 && is_open(cost) {
                        step(place_after[turn.to], cost + penalty(turn.kind));
                    }
                }
            }
        };
        let distance = |place: usize| match places[place] {
            Place::Start(junction) => distance(junction),
            Place::After(way) => distance(self.carriageways()[way].to),
        };
        let (path, cost) = search(places.len(), start_place, is_end, limit, distance, steps)?;
        let carriageways: Vec<_> = path
            .into_iter()
            .filter_map(|place| match places[place] {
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
fn search(
    places: usize,
    start: usize,
    is_end: impl Fn(usize) -> bool,
    limit: f64,
    estimate: impl Fn(usize) -> f64,
    steps: impl Fn(usize, &mut dyn FnMut(usize, f64)),
) -> Option<(Vec<usize>, f64)> {
    let mut found = None;
    explore(
        places,
        &[start],
        limit,
        estimate,
        steps,
        |place, cost, previous| {
            if !is_end(place) {
                return false;
            }
            found = retrace(start, place, previous).map(|path| (path, cost));
            true
        },
    );
    found
}

/// Goes to places from the nearest to the farthest, from any of the starts. `steps` reports each place that
/// can come next and its cost. `estimate` must never be more than the cost still
/// to come. Places are only looked for while that adds up to no more than `limit`.
/// `reach` is told each place, its cost, and from where all places were
/// reached so far, and returns whether to stop. Returns from where all were reached.
///
/// Among equal paths, a place is reached from the lowest numbered one, because the
/// game compares the names of the steps, and they begin with where a step starts.
fn explore(
    places: usize,
    starts: &[usize],
    limit: f64,
    estimate: impl Fn(usize) -> f64,
    steps: impl Fn(usize, &mut dyn FnMut(usize, f64)),
    mut reach: impl FnMut(usize, f64, &[Option<usize>]) -> bool,
) -> Vec<Option<usize>> {
    let mut best = vec![f64::INFINITY; places];
    let mut previous: Vec<Option<usize>> = vec![None; places];
    let mut queue = BinaryHeap::new();
    for &start in starts {
        best[start] = 0.0;
        queue.push(Candidate::new(start, 0.0, estimate(start)));
    }

    while let Some(candidate) = queue.pop() {
        if candidate.expected() > limit {
            break;
        }
        let (place, cost) = (candidate.place, candidate.cost());
        let known = best[place];
        if cost > known + TOLERANCE {
            continue;
        }
        if reach(place, known, &previous) {
            break;
        }
        steps(place, &mut |next, step| {
            if !is_open(step) {
                return;
            }
            let total = cost + step;
            let known = best[next];
            let is_better = total < known - TOLERANCE
                || (total - known).abs() <= TOLERANCE
                    && previous[next].is_none_or(|before| place < before);
            if is_better {
                best[next] = total;
                previous[next] = Some(place);
                queue.push(Candidate::new(next, total, total + estimate(next)));
            }
        });
    }
    previous
}

fn is_open(cost: f64) -> bool {
    cost.is_finite() && cost >= 0.0
}

/// `None` if steps that cost nothing led around in a circle.
fn retrace(start: usize, end: usize, previous: &[Option<usize>]) -> Option<Vec<usize>> {
    let mut path = vec![end];
    let mut place = end;
    while place != start {
        place = previous[place]?;
        path.push(place);
        if path.len() > previous.len() {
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

#[cfg(test)]
mod tests {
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
        let costs = network.costs_from(&starts, &all, f64::INFINITY, cost);
        let near = network.costs_from(&starts, &all, 1.5, cost);
        for end in 0..network.junctions().len() {
            let nearest = ways.iter().filter_map(|way| way.cost_to(end));
            let nearest = nearest.min_by(f64::total_cmp);
            assert_eq!(costs[end], nearest);
            assert_eq!(near[end], nearest.filter(|&cost| cost <= 1.5));
            let one = network.ends([end]);
            let back = starts.map(|start| network.costs_from(&[start], &one, 9.0, cost)[end]);
            let to = network.costs_to(&[end], &network.ends(starts), f64::INFINITY, cost);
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
