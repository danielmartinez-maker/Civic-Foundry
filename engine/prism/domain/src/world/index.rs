use crate::cadastre::types::WorldPoint;
use crate::error::P2AError;
use crate::math::hypot;
use crate::spatial::{Bounds, BoundsIndex};

use super::import::WorldMirror;
use super::types::{GeographyEntity, GeographyKind, TerrainPhysicalSample};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HydrologySample<'a> {
    pub conditioned_elevation_meters: f64,
    pub watershed_id: &'a str,
    pub flow_accumulation: f64,
    pub flood_susceptibility: f64,
}

const EDGE_EPSILON: f64 = 1.0e-9;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct GeographyIndex {
    by_id: Vec<usize>,
    spatial: BoundsIndex<usize>,
    point_margin: f64,
}

impl GeographyIndex {
    pub(super) fn new(entities: &[GeographyEntity]) -> Self {
        let mut by_id: Vec<_> = (0..entities.len()).collect();
        by_id.sort_unstable_by(|left, right| entities[*left].id.cmp(&entities[*right].id));
        let mut point_margin = 0.0_f64;
        let entries = entities
            .iter()
            .enumerate()
            .map(|(index, entity)| {
                let points = &entity.boundary.points;
                // The exact edge test allows epsilon in both cross and dot products.
                // Keep that tolerance when filtering point queries by bounds.
                for (start, end) in points
                    .iter()
                    .zip(points.iter().cycle().skip(1))
                    .take(points.len())
                {
                    let length = hypot(end.x - start.x, end.y - start.y);
                    point_margin = point_margin.max(2.0 * EDGE_EPSILON / length);
                }
                let bounds = Bounds::from_points(points.iter().map(|point| (point.x, point.y)))
                    .expect("validated geography contains polygon vertices");
                (bounds, index)
            })
            .collect();
        Self {
            by_id,
            spatial: BoundsIndex::new(entries),
            point_margin,
        }
    }
}

impl WorldMirror {
    pub fn terrain_sample_at(&self, x: u32, y: u32) -> Result<&TerrainPhysicalSample, P2AError> {
        let terrain = &self.snapshot().terrain;
        let index = checked_grid_index(terrain.width, terrain.height, x, y, "terrain")?;
        terrain.samples.get(index).ok_or_else(|| {
            world_query_error(
                "query-out-of-bounds",
                "terrain sample index escaped validated grid",
            )
        })
    }

    pub fn hydrology_sample_at(&self, x: u32, y: u32) -> Result<HydrologySample<'_>, P2AError> {
        let hydrology = &self.snapshot().hydrology;
        let index = checked_grid_index(hydrology.width, hydrology.height, x, y, "hydrology")?;
        Ok(HydrologySample {
            conditioned_elevation_meters: hydrology.conditioned_elevation_meters[index],
            watershed_id: hydrology.watershed_ids[index].as_str(),
            flow_accumulation: hydrology.flow_accumulation[index],
            flood_susceptibility: hydrology.flood_susceptibility[index],
        })
    }

    pub fn flood_depth_at(&self, x: u32, y: u32) -> Result<f64, P2AError> {
        let terrain = &self.snapshot().terrain;
        let index = checked_grid_index(terrain.width, terrain.height, x, y, "flood")?;
        Ok(self
            .snapshot()
            .last_flood_result
            .as_ref()
            .map_or(0.0, |flood| flood.depth_meters[index]))
    }

    #[must_use]
    pub fn geography_by_id(&self, id: &str) -> Option<&GeographyEntity> {
        let entities = &self.snapshot().geography.entities;
        let order = &self.geography_index.by_id;
        let slot = order
            .binary_search_by(|index| entities[*index].id.as_str().cmp(id))
            .ok()?;
        Some(&entities[order[slot]])
    }

    #[must_use]
    pub fn geography_at(
        &self,
        point: WorldPoint,
        kind: Option<GeographyKind>,
    ) -> Option<&GeographyEntity> {
        if !point.x.is_finite() || !point.y.is_finite() {
            return None;
        }

        let entities = &self.snapshot().geography.entities;
        let margin = self.geography_index.point_margin;
        let bounds = Bounds::new(
            point.x - margin,
            point.y - margin,
            point.x + margin,
            point.y + margin,
        );
        let mut best: Option<&GeographyEntity> = None;
        self.geography_index.spatial.visit(bounds, |&index| {
            let entity = &entities[index];
            if kind.is_none_or(|kind| entity.kind == kind)
                && point_in_polygon(point, entity)
                && best.is_none_or(|other| {
                    geography_depth(entity.kind) > geography_depth(other.kind)
                        || (entity.kind == other.kind && entity.id < other.id)
                })
            {
                best = Some(entity);
            }
        });
        best
    }

    pub fn geography_ids_in_aabb(
        &self,
        min_x: f64,
        min_y: f64,
        max_x: f64,
        max_y: f64,
        kind: Option<GeographyKind>,
    ) -> Result<Vec<String>, P2AError> {
        validate_aabb(min_x, min_y, max_x, max_y, "geography")?;
        let entities = &self.snapshot().geography.entities;
        let mut matches = Vec::new();
        self.geography_index
            .spatial
            .visit(Bounds::new(min_x, min_y, max_x, max_y), |&index| {
                let entity = &entities[index];
                if kind.is_none_or(|kind| entity.kind == kind) {
                    matches.push(entity);
                }
            });
        matches.sort_unstable_by(|left, right| {
            geography_depth(right.kind)
                .cmp(&geography_depth(left.kind))
                .then_with(|| left.sort_key.cmp(&right.sort_key))
                .then_with(|| left.id.cmp(&right.id))
        });
        Ok(matches
            .into_iter()
            .map(|entity| entity.id.clone())
            .collect())
    }
}

fn checked_grid_index(
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    field: &str,
) -> Result<usize, P2AError> {
    if x >= width || y >= height {
        return Err(world_query_error(
            "query-out-of-bounds",
            format!("{field} coordinate ({x},{y}) is outside {width}x{height}"),
        ));
    }
    let index = u64::from(y)
        .checked_mul(u64::from(width))
        .and_then(|row| row.checked_add(u64::from(x)))
        .ok_or_else(|| world_query_error("query-index-overflow", field))?;
    usize::try_from(index).map_err(|_| world_query_error("query-index-overflow", field))
}

fn validate_aabb(
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
    field: &str,
) -> Result<(), P2AError> {
    if [min_x, min_y, max_x, max_y]
        .into_iter()
        .any(|value| !value.is_finite())
        || min_x > max_x
        || min_y > max_y
    {
        return Err(world_query_error("query-invalid-aabb", field));
    }
    Ok(())
}

fn geography_depth(kind: GeographyKind) -> u8 {
    match kind {
        GeographyKind::Region => 0,
        GeographyKind::Municipality => 1,
        GeographyKind::District => 2,
        GeographyKind::Neighborhood => 3,
        GeographyKind::Block => 4,
    }
}

fn point_in_polygon(point: WorldPoint, entity: &GeographyEntity) -> bool {
    let points = &entity.boundary.points;
    if points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .take(points.len())
        .any(|(start, end)| point_on_segment(point, start.x, start.y, end.x, end.y))
    {
        return true;
    }

    let mut inside = false;
    for (start, end) in points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .take(points.len())
    {
        let crosses = (start.y > point.y) != (end.y > point.y);
        if crosses {
            let x_intersection =
                (end.x - start.x) * (point.y - start.y) / (end.y - start.y) + start.x;
            if point.x < x_intersection {
                inside = !inside;
            }
        }
    }
    inside
}

fn point_on_segment(point: WorldPoint, start_x: f64, start_y: f64, end_x: f64, end_y: f64) -> bool {
    let cross = (point.y - start_y) * (end_x - start_x) - (point.x - start_x) * (end_y - start_y);
    if cross.abs() > EDGE_EPSILON {
        return false;
    }
    let dot = (point.x - start_x) * (end_x - start_x) + (point.y - start_y) * (end_y - start_y);
    if dot < -EDGE_EPSILON {
        return false;
    }
    let length_squared = (end_x - start_x).mul_add(end_x - start_x, (end_y - start_y).powi(2));
    dot <= length_squared + EDGE_EPSILON
}

fn world_query_error(code: &'static str, field: impl Into<String>) -> P2AError {
    P2AError::WorldValidation {
        code,
        field: field.into(),
    }
}
