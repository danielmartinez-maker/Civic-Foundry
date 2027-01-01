//! Finding who is nearest, and their ways there and back, over and over in a large city.
//!
//! Someone who answers a call is looked for from the call outwards. What that finds out says how
//! far every junction on the way is from the call, so the way there is found nearly without
//! looking anywhere else. The work does not grow with the size of the city, only with how far
//! away the nearest is.

use std::collections::HashMap;

use crate::network::Network;
use crate::routes::{Board, Ends, Route, explore_around, search};

/// By how much estimates are too low. Places that are equally good must be looked at in the
/// order in which someone gets to them, whatever the last digits of sums are.
const CAREFUL: f64 = 1.0 - 1e-6;

/// What must not differ between a search and those before it.
#[derive(Debug)]
pub(crate) struct Finder<'a, C> {
    network: &'a Network,
    /// Of each carriageway. Infinite if it is closed.
    cost: C,
    /// No street costs less for each cell.
    per_cell: f64,
    /// How far it is to where the last ones were looked for.
    back: Board,
    /// Up to where that is known.
    radius: f64,
    board: Board,
    starts: Ends,
}

/// The least that any street costs for each cell of its length.
pub(crate) fn least_per_cell(network: &Network, cost: impl Fn(usize) -> f64) -> f64 {
    let ways = network.carriageways().iter().enumerate();
    let costs = ways.map(|(way, ends)| cost(way) / network.distance(ends.from, ends.to));
    let least = costs.fold(f64::INFINITY, f64::min);
    if least.is_finite() { least } else { 0.0 }
}

impl<'a, C: Fn(usize) -> f64> Finder<'a, C> {
    /// `per_cell` is as `least_per_cell` says for these costs.
    pub fn new(network: &'a Network, cost: C, per_cell: f64) -> Self {
        Self {
            network,
            cost,
            per_cell,
            back: Board::default(),
            radius: 0.0,
            board: Board::default(),
            starts: network.ends([]),
        }
    }

    pub fn network(&self) -> &'a Network {
        self.network
    }

    /// The least that it costs to get from these starts to any of the ends. Those that are
    /// farther than `enough` are left out. It is told each start and its cost, the nearest first,
    /// and says how far to look from then on.
    pub fn look_around(
        &mut self,
        ends: &[usize],
        starts: impl IntoIterator<Item = usize>,
        mut enough: impl FnMut(usize, f64) -> f64,
    ) -> HashMap<usize, f64> {
        let mut costs = HashMap::new();
        self.starts.replace(starts);
        self.radius = f64::INFINITY;
        let (network, radius) = (self.network, &mut self.radius);
        let (cost, starts) = (&self.cost, &self.starts);
        let steps = |junction: usize, step: &mut dyn FnMut(usize, f64)| {
            for &way in network.arriving(junction) {
                step(network.carriageways()[way].from, cost(way));
            }
        };
        let mut farthest = f64::INFINITY;
        let arrive = |junction, cost, _: &Board| {
            let is_too_far = cost > farthest;
            if !is_too_far && starts.contains(junction) && !costs.contains_key(&junction) {
                costs.insert(junction, cost);
                farthest = enough(junction, cost);
            }
            let is_done = is_too_far || costs.len() == starts.count();
            if is_done {
                *radius = cost;
            }
            is_done
        };
        let count = network.junctions().len();
        explore_around(&mut self.back, count, ends, f64::INFINITY, steps, arrive);
        costs
    }

    /// The cheapest route from a start to one of the ends of the last `look_around`.
    pub fn way_there(&mut self, start: usize, end: usize) -> Option<Route> {
        let (back, radius) = (&self.back, self.radius);
        let left = |junction| f64::min(back.cost(junction), radius) * CAREFUL;
        Self::way(
            &mut self.board,
            self.network,
            &self.cost,
            [start, end],
            left,
        )
    }

    /// The cheapest route between any two junctions.
    pub fn way_anywhere(&mut self, start: usize, end: usize) -> Option<Route> {
        let (network, per_cell) = (self.network, self.per_cell * CAREFUL);
        let left = |junction| network.distance(junction, end) * per_cell;
        Self::way(&mut self.board, network, &self.cost, [start, end], left)
    }

    fn way(
        board: &mut Board,
        network: &Network,
        cost: impl Fn(usize) -> f64,
        [start, end]: [usize; 2],
        left: impl Fn(usize) -> f64,
    ) -> Option<Route> {
        let steps = |junction: usize, step: &mut dyn FnMut(usize, f64)| {
            for &way in network.leaving(junction) {
                step(network.carriageways()[way].to, cost(way));
            }
        };
        let is_end = |junction| junction == end;
        let count = network.junctions().len();
        let (junctions, cost) = search(board, count, start, is_end, f64::INFINITY, left, steps)?;
        network.follow(junctions, cost)
    }
}
