use std::collections::{BTreeSet, HashMap};

use crate::error::P2AError;
use crate::spatial::{Bounds, BoundsIndex};

use super::geometry::normalize_ring;
use super::types::{
    CadastralSnapshot, Easement, Parcel, ParcelEdge, ParcelLineageEvent, ParcelNode, PolygonRing,
    UrbanBlock, WorldPoint,
};
use super::validator::validate_with_bounds;

/// The parcels of a city.
///
/// Rows and the lists inside them keep the order the save gave them, because
/// the game's edits depend on that order. Canonical hashing sorts for itself.
#[derive(Clone, Debug, PartialEq)]
pub struct CadastralGraph {
    snapshot: CadastralSnapshot,
    nodes: HashMap<String, usize>,
    edges: HashMap<String, usize>,
    blocks: HashMap<String, usize>,
    parcels: HashMap<String, usize>,
    easements: HashMap<String, usize>,
    parcel_index: BoundsIndex<String>,
}

impl CadastralGraph {
    pub fn try_from_snapshot(snapshot: CadastralSnapshot) -> Result<Self, P2AError> {
        let validation = validate_with_bounds(&snapshot);
        if let Some(issue) = validation.issues.into_iter().next() {
            return Err(P2AError::CadastreValidation {
                code: issue.code,
                entity_id: issue.entity_id,
            });
        }

        let mut indexed_parcels: Vec<_> = validation
            .parcel_bounds
            .into_iter()
            .map(|(bounds, id)| (bounds, id.to_owned()))
            .collect();
        indexed_parcels.sort_unstable_by(|left, right| left.1.cmp(&right.1));
        Ok(Self {
            parcel_index: BoundsIndex::new(indexed_parcels),
            nodes: positions(&snapshot.nodes, |row| &row.id),
            edges: positions(&snapshot.edges, |row| &row.id),
            blocks: positions(&snapshot.blocks, |row| &row.id),
            parcels: positions(&snapshot.parcels, |row| &row.id),
            easements: positions(&snapshot.easements, |row| &row.id),
            snapshot,
        })
    }

    #[must_use]
    pub fn get_node(&self, id: &str) -> Option<&ParcelNode> {
        self.nodes.get(id).map(|&row| &self.snapshot.nodes[row])
    }

    #[must_use]
    pub fn get_edge(&self, id: &str) -> Option<&ParcelEdge> {
        self.edges.get(id).map(|&row| &self.snapshot.edges[row])
    }

    #[must_use]
    pub fn get_block(&self, id: &str) -> Option<&UrbanBlock> {
        self.blocks.get(id).map(|&row| &self.snapshot.blocks[row])
    }

    #[must_use]
    pub fn get_parcel(&self, id: &str) -> Option<&Parcel> {
        self.parcels.get(id).map(|&row| &self.snapshot.parcels[row])
    }

    #[must_use]
    pub fn get_easement(&self, id: &str) -> Option<&Easement> {
        self.easements
            .get(id)
            .map(|&row| &self.snapshot.easements[row])
    }

    #[must_use]
    pub fn list_nodes(&self) -> &[ParcelNode] {
        &self.snapshot.nodes
    }

    #[must_use]
    pub fn list_edges(&self) -> &[ParcelEdge] {
        &self.snapshot.edges
    }

    #[must_use]
    pub fn list_blocks(&self) -> &[UrbanBlock] {
        &self.snapshot.blocks
    }

    #[must_use]
    pub fn list_parcels(&self) -> &[Parcel] {
        &self.snapshot.parcels
    }

    #[must_use]
    pub fn list_easements(&self) -> &[Easement] {
        &self.snapshot.easements
    }

    #[must_use]
    pub fn list_lineage(&self) -> &[ParcelLineageEvent] {
        &self.snapshot.lineage
    }

    #[must_use]
    pub fn snapshot(&self) -> CadastralSnapshot {
        self.snapshot.clone()
    }

    #[must_use]
    pub fn adjacent_parcel_ids(&self, parcel_id: &str) -> Vec<String> {
        if !self.parcels.contains_key(parcel_id) {
            return Vec::new();
        }
        let mut adjacent = BTreeSet::new();
        for edge in &self.snapshot.edges {
            if edge.left_parcel_id.as_deref() == Some(parcel_id)
                && let Some(right) = &edge.right_parcel_id
            {
                adjacent.insert(right.clone());
            }
            if edge.right_parcel_id.as_deref() == Some(parcel_id)
                && let Some(left) = &edge.left_parcel_id
            {
                adjacent.insert(left.clone());
            }
        }
        adjacent.into_iter().collect()
    }

    pub fn parcel_polygon(&self, parcel_id: &str) -> Result<PolygonRing, P2AError> {
        let parcel = self
            .get_parcel(parcel_id)
            .ok_or_else(|| P2AError::CadastreValidation {
                code: "missing-parcel",
                entity_id: Some(parcel_id.to_owned()),
            })?;
        trace_boundary(parcel, self)
    }

    pub fn parcel_ids_in_aabb(
        &self,
        min_x: f64,
        min_y: f64,
        max_x: f64,
        max_y: f64,
    ) -> Result<Vec<String>, P2AError> {
        validate_query_aabb(min_x, min_y, max_x, max_y)?;

        let mut ids = Vec::new();
        self.parcel_index
            .visit(Bounds::new(min_x, min_y, max_x, max_y), |id| {
                ids.push(id.clone())
            });
        ids.sort_unstable();
        Ok(ids)
    }
}

impl TryFrom<CadastralSnapshot> for CadastralGraph {
    type Error = P2AError;

    fn try_from(snapshot: CadastralSnapshot) -> Result<Self, Self::Error> {
        Self::try_from_snapshot(snapshot)
    }
}

fn positions<Row>(rows: &[Row], id: impl Fn(&Row) -> &String) -> HashMap<String, usize> {
    rows.iter()
        .enumerate()
        .map(|(position, row)| (id(row).clone(), position))
        .collect()
}

fn trace_boundary(parcel: &Parcel, graph: &CadastralGraph) -> Result<PolygonRing, P2AError> {
    if parcel.boundary_edge_ids.len() < 3 {
        return Err(boundary_error(&parcel.id));
    }
    let boundary_edges = parcel
        .boundary_edge_ids
        .iter()
        .map(|edge_id| {
            graph
                .get_edge(edge_id)
                .ok_or_else(|| boundary_error(&parcel.id))
        })
        .collect::<Result<Vec<_>, _>>()?;

    if let Some(points) = walk_boundary(&boundary_edges, graph, false) {
        return normalize_ring(&points).map_err(|_| boundary_error(&parcel.id));
    }
    if let Some(points) = walk_boundary(&boundary_edges, graph, true) {
        return normalize_ring(&points).map_err(|_| boundary_error(&parcel.id));
    }
    Err(boundary_error(&parcel.id))
}

fn walk_boundary(
    edges: &[&ParcelEdge],
    graph: &CadastralGraph,
    reverse_first: bool,
) -> Option<Vec<WorldPoint>> {
    let first = edges.first().copied()?;
    let start_node_id = if reverse_first {
        first.to_node_id.as_str()
    } else {
        first.from_node_id.as_str()
    };
    let mut current_node_id = if reverse_first {
        first.from_node_id.as_str()
    } else {
        first.to_node_id.as_str()
    };
    let start = graph.get_node(start_node_id)?;
    let mut points = vec![start.point];

    for edge in edges.iter().skip(1) {
        let node = graph.get_node(current_node_id)?;
        points.push(node.point);
        if edge.from_node_id == current_node_id {
            current_node_id = edge.to_node_id.as_str();
        } else if edge.to_node_id == current_node_id {
            current_node_id = edge.from_node_id.as_str();
        } else {
            return None;
        }
    }

    (current_node_id == start_node_id).then_some(points)
}

fn validate_query_aabb(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Result<(), P2AError> {
    if [min_x, min_y, max_x, max_y]
        .into_iter()
        .any(|value| !value.is_finite())
        || min_x > max_x
        || min_y > max_y
    {
        return Err(P2AError::CadastreValidation {
            code: "query-invalid-aabb",
            entity_id: None,
        });
    }
    Ok(())
}

fn boundary_error(parcel_id: &str) -> P2AError {
    P2AError::CadastreValidation {
        code: "parcel-boundary-invalid",
        entity_id: Some(parcel_id.to_owned()),
    }
}
