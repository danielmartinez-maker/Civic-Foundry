//! Native shortest paths over the game's typed movement-aware topology.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

const COST_EPSILON: f64 = 1.0e-9;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RouteState {
    junction_id: String,
    incoming_carriageway_id: Option<String>,
}

impl RouteState {
    fn key(&self) -> String {
        let incoming = self.incoming_carriageway_id.as_deref().unwrap_or("-");
        format!("{}|{incoming}", self.junction_id)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RouteArc {
    id: String,
    from_state_key: String,
    to_state: RouteState,
    carriageway_id: String,
    movement_id: Option<String>,
    permissions: u32,
    traversal_ticks: f64,
    movement_penalty_ticks: f64,
}

#[derive(Deserialize)]
struct RouteQuery {
    from: String,
    to: String,
    permissions: u32,
}

/// The state and arc arrays are supplied in the reference topology's
/// canonical key/ID order, which also defines deterministic tie-breaking.
#[derive(Deserialize)]
pub struct RoutingBatch {
    states: Vec<RouteState>,
    arcs: Vec<RouteArc>,
    queries: Vec<RouteQuery>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteResult {
    junction_ids: Vec<String>,
    carriageway_ids: Vec<String>,
    movement_ids: Vec<String>,
    total_cost: f64,
}

#[derive(Debug, Eq, PartialEq)]
pub enum RoutingError {
    DuplicateState(String),
    DuplicateArc(String),
    UnknownState(String),
    InvalidArcCost(String),
    InvalidArcEndpoint(String),
}

struct IndexedArc {
    from: usize,
    to: usize,
    cost: f64,
    carriageway: String,
    movement: Option<String>,
    permissions: u32,
}

struct RoutingGraph {
    states: Vec<RouteState>,
    origins: HashMap<String, usize>,
    arcs: Vec<IndexedArc>,
    outgoing: Vec<Vec<usize>>,
}

impl RoutingGraph {
    fn build(states: Vec<RouteState>, arcs: Vec<RouteArc>) -> Result<Self, RoutingError> {
        let mut indices = HashMap::with_capacity(states.len());
        let mut origins = HashMap::new();
        for (index, state) in states.iter().enumerate() {
            let key = state.key();
            if indices.insert(key.clone(), index).is_some() {
                return Err(RoutingError::DuplicateState(key));
            }
            if state.incoming_carriageway_id.is_none() {
                origins.insert(state.junction_id.clone(), index);
            }
        }

        let mut outgoing = vec![Vec::new(); states.len()];
        let mut arc_ids = HashSet::with_capacity(arcs.len());
        let mut indexed = Vec::with_capacity(arcs.len());
        for arc in arcs {
            let from = indices
                .get(&arc.from_state_key)
                .copied()
                .ok_or(RoutingError::UnknownState(arc.from_state_key))?;
            let target_key = arc.to_state.key();
            let to = indices
                .get(&target_key)
                .copied()
                .ok_or(RoutingError::UnknownState(target_key))?;
            if states[to].incoming_carriageway_id.as_deref() != Some(&arc.carriageway_id) {
                return Err(RoutingError::InvalidArcEndpoint(arc.id));
            }
            let cost = arc.traversal_ticks + arc.movement_penalty_ticks;
            if !cost.is_finite() || cost <= COST_EPSILON {
                return Err(RoutingError::InvalidArcCost(arc.id));
            }
            if arc_ids.contains(&arc.id) {
                return Err(RoutingError::DuplicateArc(arc.id));
            }
            arc_ids.insert(arc.id);
            outgoing[from].push(indexed.len());
            indexed.push(IndexedArc {
                from,
                to,
                cost,
                carriageway: arc.carriageway_id,
                movement: arc.movement_id,
                permissions: arc.permissions,
            });
        }
        Ok(Self {
            states,
            origins,
            arcs: indexed,
            outgoing,
        })
    }

    fn route(&self, query: RouteQuery) -> Option<RouteResult> {
        let start = *self.origins.get(&query.from)?;
        self.origins.get(&query.to)?;
        let mut queue = BinaryHeap::new();
        let mut best = vec![f64::INFINITY; self.states.len()];
        let mut previous = vec![None; self.states.len()];
        best[start] = 0.0;
        queue.push(QueueEntry {
            state: start,
            cost: 0.0,
            via: None,
        });

        while let Some(current) = queue.pop() {
            if current.cost > best[current.state] + COST_EPSILON {
                continue;
            }
            if self.states[current.state].junction_id == query.to {
                return self.reconstruct(start, current.state, best[current.state], &previous);
            }
            for &rank in &self.outgoing[current.state] {
                let arc = &self.arcs[rank];
                if arc.permissions & query.permissions == 0 {
                    continue;
                }
                let cost = current.cost + arc.cost;
                if !cost.is_finite() || cost <= current.cost {
                    continue;
                }
                let known = best[arc.to];
                let improves = cost < known - COST_EPSILON;
                let preferred_tie = (cost - known).abs() <= COST_EPSILON
                    && previous[arc.to].is_none_or(|prior| rank < prior);
                if improves || preferred_tie {
                    best[arc.to] = cost;
                    previous[arc.to] = Some(rank);
                    queue.push(QueueEntry {
                        state: arc.to,
                        cost,
                        via: Some(rank),
                    });
                }
            }
        }
        None
    }

    fn reconstruct(
        &self,
        start: usize,
        mut state: usize,
        total_cost: f64,
        previous: &[Option<usize>],
    ) -> Option<RouteResult> {
        let mut junction_ids = Vec::new();
        let mut carriageway_ids = Vec::new();
        let mut movement_ids = Vec::new();
        while state != start {
            if junction_ids.len() >= self.states.len() {
                return None;
            }
            junction_ids.push(self.states[state].junction_id.clone());
            let arc = &self.arcs[previous[state]?];
            carriageway_ids.push(arc.carriageway.clone());
            movement_ids.extend(arc.movement.iter().cloned());
            state = arc.from;
        }
        junction_ids.push(self.states[start].junction_id.clone());
        junction_ids.reverse();
        carriageway_ids.reverse();
        movement_ids.reverse();
        Some(RouteResult {
            junction_ids,
            carriageway_ids,
            movement_ids,
            total_cost,
        })
    }
}

struct QueueEntry {
    state: usize,
    cost: f64,
    via: Option<usize>,
}

impl Ord for QueueEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| other.state.cmp(&self.state))
            .then_with(|| other.via.cmp(&self.via))
    }
}

impl PartialOrd for QueueEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for QueueEntry {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for QueueEntry {}

pub fn route_batch(batch: RoutingBatch) -> Result<Vec<Option<RouteResult>>, RoutingError> {
    let graph = RoutingGraph::build(batch.states, batch.arcs)?;
    Ok(batch
        .queries
        .into_iter()
        .map(|query| graph.route(query))
        .collect())
}
