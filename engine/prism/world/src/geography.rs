//! Districts, neighborhoods and blocks, from `AdministrativeBoundaryGenerator.ts`
//! and `GeographyHierarchy.ts`.

use prism_domain::math;
use std::cmp::Ordering;
use std::f64::consts::PI;

use crate::geometry::{
    EPSILON, InvalidPolygon, Point, area, bounds, centroid, contains, edges, midpoint,
    nearly_equal, normalize, segments_cross,
};
use crate::js_math::max;
use crate::random::SeededRandom;

/// Marks the region, which has no parent.
pub const NO_PARENT: i32 = -1;

/// From widest to narrowest. Codes follow declaration order and are shared with
/// `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kind {
    Region,
    Municipality,
    District,
    Neighborhood,
    Block,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeographyError {
    Polygon,
    Split,
    OutsideParent,
    SiblingOverlap,
}

impl From<InvalidPolygon> for GeographyError {
    fn from(_: InvalidPolygon) -> Self {
        Self::Polygon
    }
}

/// Areas with every parent followed by its descendants, which is also the
/// order of the game's sort keys. The first four columns have one entry per
/// area, except that `point_starts` has one more.
#[derive(Clone, Debug, PartialEq)]
pub struct Geography {
    pub kind: Vec<Kind>,
    /// Position of the parent, or `NO_PARENT`.
    pub parent: Vec<i32>,
    /// Position among siblings.
    pub ordinal: Vec<u32>,
    /// Area `i` owns `points[point_starts[i]..point_starts[i + 1]]`.
    pub point_starts: Vec<u32>,
    pub points: Vec<Point>,
}

impl Geography {
    /// Divides a map of this size. Coordinates are in cells.
    pub fn generate(
        width: usize,
        height: usize,
        random: &mut SeededRandom,
    ) -> Result<Self, GeographyError> {
        let (width, height) = (width as f64, height as f64);
        let root = normalize(vec![
            Point { x: 0.0, y: 0.0 },
            Point { x: width, y: 0.0 },
            Point {
                x: width,
                y: height,
            },
            Point { x: 0.0, y: height },
        ])?;
        let mut geography = Self {
            kind: Vec::new(),
            parent: Vec::new(),
            ordinal: Vec::new(),
            point_starts: vec![0],
            points: Vec::new(),
        };
        let region = geography.push(Kind::Region, NO_PARENT, 0, &root);
        let municipality = geography.push(Kind::Municipality, region, 0, &root);
        let districts = partition(root, 2 + random.next_below(3), random)?;
        for (ordinal, boundary) in districts.into_iter().enumerate() {
            let district = geography.push(Kind::District, municipality, ordinal, &boundary);
            let neighborhoods = partition(boundary, 2 + random.next_below(3), random)?;
            for (ordinal, boundary) in neighborhoods.into_iter().enumerate() {
                let neighborhood = geography.push(Kind::Neighborhood, district, ordinal, &boundary);
                let blocks = partition(boundary, 2 + random.next_below(5), random)?;
                for (ordinal, boundary) in blocks.into_iter().enumerate() {
                    geography.push(Kind::Block, neighborhood, ordinal, &boundary);
                }
            }
        }
        geography.validate()?;
        Ok(geography)
    }

    pub fn len(&self) -> usize {
        self.kind.len()
    }

    pub fn is_empty(&self) -> bool {
        self.kind.is_empty()
    }

    pub fn boundary(&self, area: usize) -> &[Point] {
        &self.points[self.point_starts[area] as usize..self.point_starts[area + 1] as usize]
    }

    /// The narrowest area holding a point, or the one of the given kind.
    pub fn area_at(&self, point: Point, kind: Option<Kind>) -> Option<usize> {
        let mut found: Option<usize> = None;
        for area in 0..self.len() {
            let is_candidate = kind.is_none_or(|kind| kind == self.kind[area])
                && found.is_none_or(|found| self.kind[area] > self.kind[found]);
            if is_candidate && contains(self.boundary(area), point, true) {
                found = Some(area);
            }
        }
        found
    }

    fn push(&mut self, kind: Kind, parent: i32, ordinal: usize, boundary: &[Point]) -> i32 {
        self.kind.push(kind);
        self.parent.push(parent);
        self.ordinal.push(ordinal as u32);
        self.points.extend_from_slice(boundary);
        self.point_starts.push(self.points.len() as u32);
        self.len() as i32 - 1
    }

    /// Children must lie inside their parent and not overlap each other.
    fn validate(&self) -> Result<(), GeographyError> {
        for area in 0..self.len() {
            let Ok(parent) = usize::try_from(self.parent[area]) else {
                continue;
            };
            let boundary = self.boundary(area);
            if !is_inside(boundary, self.boundary(parent))? {
                return Err(GeographyError::OutsideParent);
            }
            for sibling in area + 1..self.len() {
                if self.parent[sibling] == self.parent[area]
                    && overlap(boundary, self.boundary(sibling))?
                {
                    return Err(GeographyError::SiblingOverlap);
                }
            }
        }
        Ok(())
    }
}

fn is_inside(child: &[Point], parent: &[Point]) -> Result<bool, InvalidPolygon> {
    let center = centroid(child)?;
    Ok(child.iter().all(|&point| contains(parent, point, true)) && contains(parent, center, true))
}

/// Whether two polygons share more than their borders.
fn overlap(a: &[Point], b: &[Point]) -> Result<bool, InvalidPolygon> {
    let reaches_into = |from: &[Point], into: &[Point]| -> Result<bool, InvalidPolygon> {
        let center = centroid(from)?;
        Ok(from.iter().any(|&point| contains(into, point, false))
            || contains(into, center, false)
            || edges(from).any(|(start, end)| contains(into, midpoint(start, end), false)))
    };
    Ok(reaches_into(a, b)?
        || reaches_into(b, a)?
        || edges(a).any(|first| edges(b).any(|second| segments_cross(first, second))))
}

/// Splits the largest part until there are `count`, then orders them west to
/// east.
fn partition(
    polygon: Vec<Point>,
    count: usize,
    random: &mut SeededRandom,
) -> Result<Vec<Vec<Point>>, GeographyError> {
    let mut parts = vec![polygon];
    while parts.len() < count {
        let mut largest = 0;
        for index in 1..parts.len() {
            if area(&parts[index]) > area(&parts[largest]) {
                largest = index;
            }
        }
        let source = parts.remove(largest);
        parts.extend(split(&source, random)?);
    }
    let mut centered = parts
        .into_iter()
        .map(|part| Ok((centroid(&part)?, part)))
        .collect::<Result<Vec<_>, InvalidPolygon>>()?;
    let compare = |a: f64, b: f64| a.partial_cmp(&b).unwrap_or(Ordering::Equal);
    centered.sort_by(|(a, _), (b, _)| compare(a.x, b.x).then_with(|| compare(a.y, b.y)));
    Ok(centered.into_iter().map(|(_, part)| part).collect())
}

fn split(polygon: &[Point], random: &mut SeededRandom) -> Result<[Vec<Point>; 2], GeographyError> {
    const ATTEMPTS: usize = 8;
    let extent = bounds(polygon);
    let width = extent.max.x - extent.min.x;
    let height = extent.max.y - extent.min.y;
    let base_angle = if width >= height { 0.0 } else { PI / 2.0 };
    let scale = max(width, height);
    for _ in 0..ATTEMPTS {
        let angle = base_angle + (random.next_f64() - 0.5) * 0.9;
        let offset = (random.next_f64() - 0.5) * scale * 0.16;
        if let Some(parts) = try_split(polygon, angle, offset)? {
            return Ok(parts);
        }
    }
    try_split(polygon, base_angle, 0.0)?.ok_or(GeographyError::Split)
}

/// A line `normal · point = distance`.
#[derive(Clone, Copy)]
struct Line {
    normal: Point,
    distance: f64,
}

impl Line {
    fn signed_distance(self, point: Point) -> f64 {
        self.normal.x * point.x + self.normal.y * point.y - self.distance
    }
}

/// Cuts near the center. `None` if a part would be broken or under 8%.
fn try_split(
    polygon: &[Point],
    angle: f64,
    offset: f64,
) -> Result<Option<[Vec<Point>; 2]>, InvalidPolygon> {
    let center = centroid(polygon)?;
    let normal = Point {
        x: math::cos(angle),
        y: math::sin(angle),
    };
    let line = Line {
        normal,
        distance: normal.x * center.x + normal.y * center.y + offset,
    };
    let below = normalize(clip(polygon, line, |distance| distance <= EPSILON));
    let above = normalize(clip(polygon, line, |distance| distance >= -EPSILON));
    let (Ok(below), Ok(above)) = (below, above) else {
        return Ok(None);
    };
    let smallest = area(polygon) * 0.08;
    Ok((area(&below) >= smallest && area(&above) >= smallest).then_some([below, above]))
}

fn clip(polygon: &[Point], line: Line, is_kept: fn(f64) -> bool) -> Vec<Point> {
    let mut output: Vec<Point> = Vec::with_capacity(polygon.len() + 2);
    let mut push = |point: Point| {
        if output.last().is_none_or(|&last| !nearly_equal(last, point)) {
            output.push(point);
        }
    };
    for (a, b) in edges(polygon) {
        let (from, to) = (line.signed_distance(a), line.signed_distance(b));
        if is_kept(from) {
            push(a);
        }
        if is_kept(from) != is_kept(to) {
            let span = from - to;
            let t = if span.abs() <= EPSILON {
                0.5
            } else {
                from / span
            };
            push(Point {
                x: a.x + (b.x - a.x) * t,
                y: a.y + (b.y - a.y) * t,
            });
        }
    }
    if output.len() > 1 && nearly_equal(output[0], output[output.len() - 1]) {
        output.pop();
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generated() -> Geography {
        let mut random = SeededRandom::stream(42, "world.boundaries");
        Geography::generate(40, 24, &mut random).unwrap()
    }

    #[test]
    fn blocks_cover_the_whole_map() {
        let geography = generated();
        let covered: f64 = (0..geography.len())
            .filter(|&index| geography.kind[index] == Kind::Block)
            .map(|index| area(geography.boundary(index)))
            .sum();
        assert!((covered - 960.0).abs() < 1e-6);
    }

    #[test]
    fn lookups_find_the_narrowest_area_or_the_kind_asked_for() {
        let geography = generated();
        let point = Point { x: 11.3, y: 7.9 };
        let found = geography.area_at(point, None).unwrap();
        assert_eq!(geography.kind[found], Kind::Block);
        let district = geography.area_at(point, Some(Kind::District)).unwrap();
        assert_eq!(geography.kind[district], Kind::District);
        assert_eq!(geography.area_at(Point { x: -1.0, y: 0.0 }, None), None);
    }

    #[test]
    fn overlapping_siblings_are_rejected() {
        let mut geography = generated();
        let district = 2;
        assert_eq!(geography.kind[district], Kind::District);
        let copied = geography.boundary(district).to_vec();
        geography.push(Kind::District, geography.parent[district], 9, &copied);
        assert_eq!(geography.validate(), Err(GeographyError::SiblingOverlap));
    }
}
