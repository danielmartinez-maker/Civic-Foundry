//! Exact integer tests, from `Core.ts`. Coordinates are small enough that
//! `i128` holds every product, which is what the original falls back to.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Point {
    pub x: i64,
    pub y: i64,
}

fn product(left: i64, right: i64) -> i128 {
    i128::from(left) * i128::from(right)
}

/// JavaScript's `Math.round`: halves go up.
pub fn round_half_up(value: f64) -> f64 {
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

/// Turn direction at `b`: the sign tells left from right, zero is straight.
pub fn cross(a: Point, b: Point, c: Point) -> i128 {
    product(b.x - a.x, c.y - b.y) - product(b.y - a.y, c.x - b.x)
}

pub fn dot(a: Point, b: Point, c: Point) -> i128 {
    product(b.x - a.x, c.x - b.x) + product(b.y - a.y, c.y - b.y)
}

pub fn is_collinear(a: Point, shared: Point, b: Point) -> bool {
    cross(a, shared, b) == 0
}

/// Where two lines cross, cut toward zero, or `None` if they are parallel.
pub fn line_intersection(a1: Point, b1: Point, a2: Point, b2: Point) -> Option<Point> {
    let (dx1, dy1) = (b1.x - a1.x, b1.y - a1.y);
    let (dx2, dy2) = (b2.x - a2.x, b2.y - a2.y);
    let determinant = product(dy1, dx2) - product(dy2, dx1);
    if determinant == 0 {
        return None;
    }
    let t = (product(a1.x - a2.x, dy2) - product(a1.y - a2.y, dx2)) as f64 / determinant as f64;
    Some(if t <= 0.0 {
        a1
    } else if t >= 1.0 {
        b1
    } else {
        Point {
            x: (a1.x as f64 + t * dx1 as f64) as i64,
            y: (a1.y as f64 + t * dy1 as f64) as i64,
        }
    })
}

/// Whether two segments properly cross. Touching does not count.
pub fn segments_cross(a1: Point, b1: Point, a2: Point, b2: Point) -> bool {
    let splits = |left: i128, right: i128| left != 0 && right != 0 && (left > 0) != (right > 0);
    splits(cross(a1, a2, b2), cross(b1, a2, b2)) && splits(cross(a2, a1, b1), cross(b2, a1, b1))
}

pub fn closest_on_segment(point: Point, start: Point, end: Point) -> Point {
    if start == end {
        return start;
    }
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let along = (product(point.x - start.x, dx) + product(point.y - start.y, dy)) as f64
        / (product(dx, dx) + product(dy, dy)) as f64;
    let along = along.clamp(0.0, 1.0);
    Point {
        x: round_half_up(start.x as f64 + along * dx as f64) as i64,
        y: round_half_up(start.y as f64 + along * dy as f64) as i64,
    }
}

/// Whether a point is more than half a unit from a line.
pub fn is_off_line(point: Point, start: Point, end: Point) -> bool {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let cross = product(point.x - start.x, dy) - product(dx, point.y - start.y);
    4 * cross * cross > product(dx, dx) + product(dy, dy) && start != end
}

pub fn boxes_overlap(a1: Point, b1: Point, a2: Point, b2: Point) -> bool {
    let overlap =
        |a1: i64, b1: i64, a2: i64, b2: i64| a1.min(b1) <= a2.max(b2) && a2.min(b2) <= a1.max(b1);
    overlap(a1.x, b1.x, a2.x, b2.x) && overlap(a1.y, b1.y, a2.y, b2.y)
}

/// One edge's share of twice the area of a ring.
pub fn area_step(from: Point, to: Point) -> i128 {
    product(from.y + to.y, from.x - to.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: i64, y: i64) -> Point {
        Point { x, y }
    }

    #[test]
    fn halves_round_up_and_near_halves_do_not() {
        assert_eq!(round_half_up(-2.5), -2.0);
        assert_eq!(round_half_up(2.5), 3.0);
        assert_eq!(round_half_up(0.499_999_999_999_999_94), 0.0);
    }

    #[test]
    fn crossings_are_cut_toward_zero() {
        let crossing = line_intersection(point(0, 0), point(3, 3), point(0, 3), point(3, 0));
        assert_eq!(crossing, Some(point(1, 1)));
        let negative = line_intersection(point(0, 0), point(-3, -3), point(0, -3), point(-3, 0));
        assert_eq!(negative, Some(point(-1, -1)));
        let parallel = line_intersection(point(0, 0), point(3, 3), point(1, 0), point(4, 3));
        assert_eq!(parallel, None);
    }

    #[test]
    fn touching_segments_do_not_cross() {
        let (a, b) = (point(0, 0), point(4, 0));
        assert!(segments_cross(a, b, point(2, -1), point(2, 1)));
        assert!(!segments_cross(a, b, point(2, 0), point(2, 1)));
    }
}
