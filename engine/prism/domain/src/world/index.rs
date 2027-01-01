use crate::cadastre::types::WorldPoint;
use crate::math::hypot;
use crate::spatial::{Bounds, BoundsIndex};

use super::import::WorldMirror;
use super::types::{GeographyEntity, GeographyKind};

const EDGE_EPSILON: f64 = 1.0e-9;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct GeographyIndex {
    spatial: BoundsIndex<usize>,
    point_margin: f64,
}

impl GeographyIndex {
    pub(super) fn new(entities: &[GeographyEntity]) -> Self {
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
            spatial: BoundsIndex::new(entries),
            point_margin,
        }
    }
}

impl WorldMirror {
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
