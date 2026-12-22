//! Polygons and segments, from `src/world/geometry/`.
//!
//! A polygon is a slice of vertices without a repeated closing vertex.

use crate::js_math::{max, min};

pub const EPSILON: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// The vertices do not form a simple polygon with some area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidPolygon;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Point,
    pub max: Point,
}

pub fn nearly_equal(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() <= EPSILON && (a.y - b.y).abs() <= EPSILON
}

/// Each edge of a polygon, including the closing one.
pub fn edges(polygon: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    polygon
        .iter()
        .copied()
        .zip(polygon.iter().copied().cycle().skip(1))
}

pub fn midpoint(a: Point, b: Point) -> Point {
    Point {
        x: (a.x + b.x) / 2.0,
        y: (a.y + b.y) / 2.0,
    }
}

fn cross(a: Point, b: Point, c: Point) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn on_opposite_sides(first: f64, second: f64) -> bool {
    (first > EPSILON && second < -EPSILON) || (first < -EPSILON && second > EPSILON)
}

/// Whether two segments cross at a point inside both.
pub fn segments_cross(a: (Point, Point), b: (Point, Point)) -> bool {
    on_opposite_sides(cross(a.0, a.1, b.0), cross(a.0, a.1, b.1))
        && on_opposite_sides(cross(b.0, b.1, a.0), cross(b.0, b.1, a.1))
}

/// Whether two segments cross or touch.
pub fn segments_intersect(a: (Point, Point), b: (Point, Point)) -> bool {
    segments_cross(a, b)
        || point_on_segment(b.0, a)
        || point_on_segment(b.1, a)
        || point_on_segment(a.0, b)
        || point_on_segment(a.1, b)
}

pub fn point_on_segment(point: Point, (a, b): (Point, Point)) -> bool {
    cross(a, b, point).abs() <= EPSILON
        && point.x >= min(a.x, b.x) - EPSILON
        && point.x <= max(a.x, b.x) + EPSILON
        && point.y >= min(a.y, b.y) - EPSILON
        && point.y <= max(a.y, b.y) + EPSILON
}

/// Checks the vertices and returns them with positive signed area.
pub fn normalize(mut points: Vec<Point>) -> Result<Vec<Point>, InvalidPolygon> {
    if points
        .iter()
        .any(|point| !point.x.is_finite() || !point.y.is_finite())
    {
        return Err(InvalidPolygon);
    }
    if points.len() > 1 && nearly_equal(points[0], points[points.len() - 1]) {
        points.pop();
    }
    let count = points.len();
    if count < 3 {
        return Err(InvalidPolygon);
    }
    for (i, &point) in points.iter().enumerate() {
        if points[i + 1..]
            .iter()
            .any(|&other| nearly_equal(point, other))
        {
            return Err(InvalidPolygon);
        }
    }
    let edge = |index: usize| (points[index], points[(index + 1) % count]);
    for i in 0..count {
        // Skip the next edge and, for the first edge, the last: they share a
        // vertex.
        let last = if i == 0 { count - 1 } else { count };
        if (i + 2..last).any(|j| segments_intersect(edge(i), edge(j))) {
            return Err(InvalidPolygon);
        }
    }
    let signed = signed_area(&points);
    if signed.abs() <= EPSILON {
        return Err(InvalidPolygon);
    }
    if signed <= 0.0 {
        points.reverse();
    }
    Ok(points)
}

pub fn signed_area(polygon: &[Point]) -> f64 {
    edges(polygon).fold(0.0, |sum, (a, b)| sum + (a.x * b.y - b.x * a.y)) / 2.0
}

pub fn area(polygon: &[Point]) -> f64 {
    signed_area(polygon).abs()
}

pub fn centroid(polygon: &[Point]) -> Result<Point, InvalidPolygon> {
    let (mut cross_sum, mut x_sum, mut y_sum) = (0.0, 0.0, 0.0);
    for (a, b) in edges(polygon) {
        let factor = a.x * b.y - b.x * a.y;
        cross_sum += factor;
        x_sum += (a.x + b.x) * factor;
        y_sum += (a.y + b.y) * factor;
    }
    if f64::abs(cross_sum) <= EPSILON {
        return Err(InvalidPolygon);
    }
    Ok(Point {
        x: x_sum / (3.0 * cross_sum),
        y: y_sum / (3.0 * cross_sum),
    })
}

pub fn bounds(polygon: &[Point]) -> Bounds {
    let fold = |start: f64, pick: fn(f64, f64) -> f64| Point {
        x: polygon
            .iter()
            .fold(start, |edge, point| pick(edge, point.x)),
        y: polygon
            .iter()
            .fold(start, |edge, point| pick(edge, point.y)),
    };
    Bounds {
        min: fold(f64::INFINITY, min),
        max: fold(f64::NEG_INFINITY, max),
    }
}

/// Points on the boundary count as `include_boundary` says.
pub fn contains(polygon: &[Point], point: Point, include_boundary: bool) -> bool {
    let mut inside = false;
    let mut previous = polygon.last().copied();
    for &b in polygon {
        let Some(a) = previous.replace(b) else {
            return false;
        };
        if point_on_segment(point, (a, b)) {
            return include_boundary;
        }
        if (a.y > point.y) != (b.y > point.y)
            && point.x < ((b.x - a.x) * (point.y - a.y)) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    fn polygon(points: &[(f64, f64)]) -> Vec<Point> {
        points.iter().map(|&(x, y)| Point { x, y }).collect()
    }

    #[test]
    fn clockwise_vertices_are_reversed_and_a_closing_vertex_dropped() {
        let clockwise = polygon(&[(0.0, 0.0), (0.0, 2.0), (2.0, 2.0), (2.0, 0.0), (0.0, 0.0)]);
        let square = normalize(clockwise).unwrap();
        assert_eq!(square.len(), 4);
        assert_eq!(signed_area(&square), 4.0);
        assert_eq!(centroid(&square), Ok(Point { x: 1.0, y: 1.0 }));
    }

    #[test]
    fn unusable_polygons_are_rejected() {
        for points in [
            vec![(0.0, 0.0), (1.0, 0.0)],
            vec![(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)],
            vec![(0.0, 0.0), (2.0, 2.0), (2.0, 0.0), (0.0, 2.0)],
            vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (1.0, 0.0), (0.0, 1.0)],
            vec![(0.0, 0.0), (f64::NAN, 0.0), (1.0, 1.0)],
        ] {
            assert_eq!(normalize(polygon(&points)), Err(InvalidPolygon));
        }
    }

    #[test]
    fn the_boundary_counts_only_when_asked() {
        let square = polygon(&[(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)]);
        assert!(contains(&square, Point { x: 1.0, y: 1.0 }, false));
        assert!(contains(&square, Point { x: 2.0, y: 1.0 }, true));
        assert!(!contains(&square, Point { x: 2.0, y: 1.0 }, false));
        assert!(!contains(&square, Point { x: 3.0, y: 1.0 }, true));
    }
}
