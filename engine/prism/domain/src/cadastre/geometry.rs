//! Polygon arithmetic for parcels, ported from `Geometry.ts`.
//!
//! Points are snapped to whole centimeters and kept in meters. Sums are taken
//! in meters, in the game's order, because areas must equal the game's to the
//! last bit.

use std::cmp::Ordering;

pub use crate::clipper::Operation as PolygonOperation;
use crate::clipper::{self, MAX_COORDINATE, Path, Point, round_half_up};
use crate::error::P2AError;

use super::types::{PolygonRing, WorldPoint};

const CENTIMETERS_PER_METER: f64 = 100.0;
/// Differences this small count as zero in a turn or an area.
const TOLERANCE: f64 = 1e-9;

fn geometry_error(code: &'static str) -> P2AError {
    P2AError::Geometry {
        code,
        entity_id: None,
    }
}

pub fn normalize_point(point: WorldPoint) -> Result<WorldPoint, P2AError> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return Err(geometry_error("non-finite-coordinate"));
    }
    // Adding zero turns -0 into 0.
    let snap =
        |value: f64| round_half_up(value * CENTIMETERS_PER_METER) / CENTIMETERS_PER_METER + 0.0;
    let (x, y) = (snap(point.x), snap(point.y));
    if !x.is_finite() || !y.is_finite() {
        return Err(geometry_error("coordinate-overflow"));
    }
    Ok(WorldPoint { x, y })
}

/// Snaps every point and drops repeats, including a closing point.
pub fn normalize_ring(ring: &[WorldPoint]) -> Result<PolygonRing, P2AError> {
    let mut normalized = PolygonRing::with_capacity(ring.len());
    for &point in ring {
        let point = normalize_point(point)?;
        if normalized.last() != Some(&point) {
            normalized.push(point);
        }
    }
    if normalized.len() > 1 && normalized.first() == normalized.last() {
        normalized.pop();
    }
    if normalized.len() < 3 {
        return Err(geometry_error("ring-too-small"));
    }
    Ok(normalized)
}

/// Area in square meters.
pub fn polygon_area(ring: &[WorldPoint]) -> Result<f64, P2AError> {
    Ok(signed_double_area(&normalize_ring(ring)?).abs() / 2.0)
}

fn signed_double_area(ring: &[WorldPoint]) -> f64 {
    let mut total = 0.0;
    for (index, current) in ring.iter().enumerate() {
        let next = ring[(index + 1) % ring.len()];
        total += current.x * next.y - next.x * current.y;
    }
    total
}

pub fn polygon_centroid(ring: &[WorldPoint]) -> Result<WorldPoint, P2AError> {
    let ring = normalize_ring(ring)?;
    let (mut double_area, mut x, mut y) = (0.0, 0.0, 0.0);
    for (index, current) in ring.iter().enumerate() {
        let next = ring[(index + 1) % ring.len()];
        let cross = current.x * next.y - next.x * current.y;
        double_area += cross;
        x += (current.x + next.x) * cross;
        y += (current.y + next.y) * cross;
    }
    if f64::abs(double_area) < f64::EPSILON {
        return Err(geometry_error("zero-area-ring"));
    }
    normalize_point(WorldPoint {
        x: x / (3.0 * double_area),
        y: y / (3.0 * double_area),
    })
}

/// `hasSelfIntersection` in `CadastralValidator.ts`: whether two sides that are
/// not neighbors touch.
pub fn ring_self_intersects(ring: &[WorldPoint]) -> Result<bool, P2AError> {
    let ring = normalize_ring(ring)?;
    let side = |index: usize| (ring[index], ring[(index + 1) % ring.len()]);
    for left in 0..ring.len() {
        for right in left + 2..ring.len() {
            if left == 0 && right == ring.len() - 1 {
                continue;
            }
            if segments_intersect(side(left), side(right)) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn segments_intersect((a, b): (WorldPoint, WorldPoint), (c, d): (WorldPoint, WorldPoint)) -> bool {
    let (ab_c, ab_d) = (orientation(a, b, c), orientation(a, b, d));
    let (cd_a, cd_b) = (orientation(c, d, a), orientation(c, d, b));
    (ab_c == 0 && in_box(c, a, b))
        || (ab_d == 0 && in_box(d, a, b))
        || (cd_a == 0 && in_box(a, c, d))
        || (cd_b == 0 && in_box(b, c, d))
        || (ab_c != ab_d && cd_a != cd_b)
}

fn orientation(a: WorldPoint, b: WorldPoint, c: WorldPoint) -> i8 {
    let value = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if value.abs() <= TOLERANCE {
        0
    } else if value > 0.0 {
        1
    } else {
        -1
    }
}

fn in_box(point: WorldPoint, start: WorldPoint, end: WorldPoint) -> bool {
    point.x >= start.x.min(end.x) - TOLERANCE
        && point.x <= start.x.max(end.x) + TOLERANCE
        && point.y >= start.y.min(end.y) - TOLERANCE
        && point.y <= start.y.max(end.y) + TOLERANCE
}

/// Whether a point is inside a ring or on its edge.
pub fn point_in_ring(point: WorldPoint, ring: &[WorldPoint]) -> Result<bool, P2AError> {
    let target = normalize_point(point)?;
    let ring = normalize_ring(ring)?;
    let mut inside = false;
    let mut a = ring[ring.len() - 1];
    for &b in &ring {
        if point_on_segment(target, a, b) {
            return Ok(true);
        }
        if (b.y > target.y) != (a.y > target.y)
            && target.x < ((a.x - b.x) * (target.y - b.y)) / (a.y - b.y) + b.x
        {
            inside = !inside;
        }
        a = b;
    }
    Ok(inside)
}

fn point_on_segment(point: WorldPoint, start: WorldPoint, end: WorldPoint) -> bool {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let cross = (point.y - start.y) * dx - (point.x - start.x) * dy;
    if cross.abs() > TOLERANCE {
        return false;
    }
    let along = (point.x - start.x) * dx + (point.y - start.y) * dy;
    along >= 0.0 && along <= dx * dx + dy * dy
}

pub fn polygon_intersection(
    subject: &[WorldPoint],
    clip: &[WorldPoint],
) -> Result<Vec<PolygonRing>, P2AError> {
    combine_polygons(PolygonOperation::Intersection, &[subject], &[clip])
}

pub fn polygon_difference(
    subject: &[WorldPoint],
    clip: &[WorldPoint],
) -> Result<Vec<PolygonRing>, P2AError> {
    combine_polygons(PolygonOperation::Difference, &[subject], &[clip])
}

pub fn polygon_union(rings: &[PolygonRing]) -> Result<Vec<PolygonRing>, P2AError> {
    combine_polygons(PolygonOperation::Union, rings, &[] as &[PolygonRing])
}

/// Combines any number of rings. The result has the largest first, and holes
/// are returned as rings too.
pub fn combine_polygons(
    operation: PolygonOperation,
    subject: &[impl AsRef<[WorldPoint]>],
    clip: &[impl AsRef<[WorldPoint]>],
) -> Result<Vec<PolygonRing>, P2AError> {
    let subject = to_paths(subject)?;
    let clip = to_paths(clip)?;
    let mut rings = Vec::new();
    let paths = clipper::combine(operation, &subject, &clip)
        .map_err(|clipper::Endless| geometry_error("polygons-too-tangled"))?;
    for path in paths {
        let ring = canonical_ring(&path)?;
        let area = polygon_area(&ring)?;
        if area > 0.0 {
            rings.push((area, ring));
        }
    }
    rings.sort_by(|(left_area, left), (right_area, right)| {
        if (right_area - left_area).abs() > TOLERANCE {
            right_area.total_cmp(left_area)
        } else {
            compare_rings(left, right)
        }
    });
    Ok(rings.into_iter().map(|(_, ring)| ring).collect())
}

fn to_paths(rings: &[impl AsRef<[WorldPoint]>]) -> Result<Vec<Path>, P2AError> {
    rings.iter().map(|ring| to_path(ring.as_ref())).collect()
}

fn to_path(ring: &[WorldPoint]) -> Result<Path, P2AError> {
    normalize_ring(ring)?
        .into_iter()
        .map(|point| {
            let units = |value: f64| round_half_up(value * CENTIMETERS_PER_METER) as i64;
            let point = Point {
                x: units(point.x),
                y: units(point.y),
            };
            let largest = point.x.unsigned_abs().max(point.y.unsigned_abs());
            if largest > MAX_COORDINATE {
                return Err(geometry_error("coordinate-overflow"));
            }
            Ok(point)
        })
        .collect()
}

/// Turns a ring to a positive area and starts it at its leftmost, lowest point.
fn canonical_ring(path: &[Point]) -> Result<PolygonRing, P2AError> {
    let ring: PolygonRing = path
        .iter()
        .map(|point| WorldPoint {
            x: point.x as f64 / CENTIMETERS_PER_METER,
            y: point.y as f64 / CENTIMETERS_PER_METER,
        })
        .collect();
    let mut ring = normalize_ring(&ring)?;
    if signed_double_area(&ring) < 0.0 {
        ring.reverse();
    }
    let mut start = 0;
    for (index, point) in ring.iter().enumerate() {
        if compare_points(*point, ring[start]).is_lt() {
            start = index;
        }
    }
    ring.rotate_left(start);
    Ok(ring)
}

fn compare_points(left: WorldPoint, right: WorldPoint) -> Ordering {
    left.x.total_cmp(&right.x).then(left.y.total_cmp(&right.y))
}

fn compare_rings(left: &[WorldPoint], right: &[WorldPoint]) -> Ordering {
    compare_points(left[0], right[0])
        .then(left.len().cmp(&right.len()))
        .then_with(|| {
            left.iter()
                .zip(right)
                .map(|(&left, &right)| compare_points(left, right))
                .find(|order| order.is_ne())
                .unwrap_or(Ordering::Equal)
        })
}
