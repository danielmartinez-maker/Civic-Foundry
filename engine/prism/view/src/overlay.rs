//! What a layer of the game shows, on the ground.

use glam::{Vec2, Vec3};
use prism_game::scene::charts::{PLAN_CELL, Plan};
use prism_game::scene::drawing::{Drawing, Paint, Shape};
use prism_game::scene::mesh::Mesh;

use crate::land::{FINE, Land};

/// Bytes of a corner: its place and its color.
pub const POINT_SIZE: usize = 16;

/// What the graphics card gets of a [`Plan`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    /// Red, green, blue and opacity of each cell.
    pub cells: Vec<u8>,
    /// Triangles of lines and symbols, three corners each, from back to front.
    pub points: Vec<u8>,
    /// What the triangles were made from, and where those of each shape end.
    shapes: Vec<(Shape, usize)>,
}

impl Overlay {
    pub fn of(plan: &Plan, land: &Land) -> Self {
        Self::default().renewed(plan, land)
    }

    /// Shows another plan on the same land. Most lines only get another color, and to lay them
    /// on the ground again would take too long for every tick.
    pub fn renewed(&self, plan: &Plan, land: &Land) -> Self {
        let (width, height) = land.size();
        let mut cells = vec![0; width * height * 4];
        for &(cell, paint) in &plan.cells {
            if let Some(to) = cells.as_chunks_mut::<4>().0.get_mut(cell) {
                *to = bytes(paint);
            }
        }
        let mut points = Vec::with_capacity(self.points.len());
        let mut shapes = Vec::with_capacity(plan.shapes.0.len());
        for (at, shape) in plan.shapes.0.iter().enumerate() {
            let first = points.len();
            let old = self.shapes.get(at);
            match old.and_then(|(old, _)| kept(old, shape)) {
                Some(color) => {
                    let from = at.checked_sub(1).map_or(0, |it| self.shapes[it].1);
                    points.extend_from_slice(&self.points[from..self.shapes[at].1]);
                    if let Some(color) = color {
                        for point in points[first..].as_chunks_mut::<POINT_SIZE>().0 {
                            point[POINT_SIZE - 4..].copy_from_slice(&color);
                        }
                    }
                }
                None => lay(shape, land, &mut points),
            }
            shapes.push((shape.clone(), points.len()));
        }
        Self {
            cells,
            points,
            shapes,
        }
    }

    /// Corners of triangles.
    pub fn count(&self) -> usize {
        self.points.len() / POINT_SIZE
    }
}

/// Whether the triangles of a shape can stay, and their new color if they need one.
fn kept(old: &Shape, new: &Shape) -> Option<Option<[u8; 4]>> {
    if old == new {
        return Some(None);
    }
    let (Some(from), Some(to), None, None) = (old.stroke, new.stroke, old.fill, new.fill) else {
        return None;
    };
    let is_same = old.outline == new.outline
        && from.width == to.width
        && from.has_round_ends == to.has_round_ends;
    is_same.then(|| Some(bytes(to.paint)))
}

fn bytes(paint: Paint) -> [u8; 4] {
    let [_, red, green, blue] = paint.color.to_be_bytes();
    [red, green, blue, (paint.opacity * 255.0).round() as u8]
}

/// Adds the triangles of a shape.
fn lay(shape: &Shape, land: &Land, points: &mut Vec<u8>) {
    let flat = Mesh::of(&Drawing(vec![shape.clone()]), 1.0 / PLAN_CELL);
    for corners in flat.0.as_chunks::<3>().0 {
        // In steps of the ground, to the east and to the south.
        let at = |[x, y]: [f32; 2]| (Vec2::new(x, y) + 0.5) * FINE as f32;
        let color = corners[0].color;
        drape(&corners.map(|it| at(it.at)), land, |it| {
            points.extend(it.to_array().into_iter().flat_map(f32::to_le_bytes));
            points.extend(color);
        });
    }
}

/// Cuts a shape without dents where the triangles of the ground meet, so that it lies on them.
fn drape(shape: &[Vec2], land: &Land, mut corner: impl FnMut(Vec3)) {
    let (columns, rows) = land.steps();
    let low = shape.iter().copied().fold(Vec2::INFINITY, Vec2::min);
    let high = shape.iter().copied().fold(Vec2::NEG_INFINITY, Vec2::max);
    let steps = |low: f32, high: f32, count: usize| {
        let last = high.ceil().clamp(0.0, (count - 1) as f32) as usize;
        low.floor().max(0.0) as usize..last
    };
    for row in steps(low.y, high.y, rows) {
        let (top, bottom) = (row as f32, (row + 1) as f32);
        let strip = cut(shape, |it| it.y - top);
        let strip = cut(&strip, |it| bottom - it.y);
        if strip.len() < 3 {
            continue;
        }
        for column in steps(low.x, high.x, columns) {
            let (left, right) = (column as f32, (column + 1) as f32);
            let square = cut(&strip, |it| it.x - left);
            let square = cut(&square, |it| right - it.x);
            // Squares are two triangles, which meet from the lower left to the upper right.
            let middle = right + top;
            for half in [
                cut(&square, |it| middle - it.x - it.y),
                cut(&square, |it| it.x + it.y - middle),
            ] {
                let place = |at: Vec2| {
                    let at = at / FINE as f32 - 0.5;
                    let at = Vec2::new(at.x, -at.y);
                    at.extend(land.top(at))
                };
                for at in 2..half.len() {
                    let (a, b, c) = (half[0], half[at - 1], half[at]);
                    if (b - a).perp_dot(c - a).abs() > 1e-6 {
                        [a, b, c].map(place).into_iter().for_each(&mut corner);
                    }
                }
            }
        }
    }
}

/// The part of a shape without dents where `inside` is not negative.
fn cut(shape: &[Vec2], inside: impl Fn(Vec2) -> f32) -> Vec<Vec2> {
    let mut left = Vec::with_capacity(shape.len() + 1);
    for (at, &to) in shape.iter().enumerate() {
        let from = shape[(at + shape.len() - 1) % shape.len()];
        let (a, b) = (inside(from), inside(to));
        if (a < 0.0) != (b < 0.0) {
            left.push(from + (to - from) * (a / (a - b)));
        }
        if b >= 0.0 {
            left.push(to);
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_city::city::City;
    use prism_game::overlays::View;
    use prism_game::scene::camera::Point;
    use prism_game::scene::charts::plan;
    use prism_game::scene::daylight::Daylight;
    use prism_game::scene::drawing::{Outline, see_through, solid, stroke};
    use prism_game::scene::palette::Colors;

    fn corners(overlay: &Overlay) -> Vec<Vec3> {
        let points = overlay.points.as_chunks::<POINT_SIZE>().0.iter();
        let number = |it: &[u8]| f32::from_le_bytes([it[0], it[1], it[2], it[3]]);
        points
            .map(|it| Vec3::new(number(it), number(&it[4..]), number(&it[8..])))
            .collect()
    }

    fn area(corners: &[Vec3]) -> f32 {
        let triangles = corners.as_chunks::<3>().0.iter();
        let flat = triangles.map(|it| [0, 1, 2].map(|at: usize| it[at].truncate()));
        flat.map(|[a, b, c]| (b - a).perp_dot(c - a).abs() / 2.0)
            .sum()
    }

    #[test]
    fn lines_lie_on_hills() {
        let city = City::mountain_valley().map_err(|it| it.0).expect("a city");
        let land = Land::of(&city, 1.5);
        let mut plan = Plan::default();
        let place = |x: f64, y: f64| Point::new(x, y) * PLAN_CELL;
        let line = Outline::line(place(10.3, 8.2), place(41.7, 55.1));
        let wide = 0.1 * PLAN_CELL;
        plan.shapes.trace(line, stroke(solid(0xff_0000), wide));
        let all = corners(&Overlay::of(&plan, &land));
        let length = Vec2::new(31.4, 46.9).length();
        assert!((area(&all) / (length * 0.1) - 1.0).abs() < 0.01);
        let heights = all.iter().map(|it| it.z);
        let (low, high) = heights.fold((f32::MAX, f32::MIN), |(a, b), it| (a.min(it), b.max(it)));
        assert!(high - low > 1.0, "the line has no hills: {low} to {high}");
        for corners in all.as_chunks::<3>().0 {
            // Also between its corners.
            let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
            let away = middle.z - land.top(middle.truncate());
            assert!(away.abs() < 0.03, "{away} at {middle}");
        }
    }

    #[test]
    fn cells_have_colors_and_nothing_reaches_beyond_the_map() {
        let city = City::starter().map_err(|it| it.0).expect("a city");
        let land = Land::of(&city, 1.0);
        let (width, height) = land.size();
        let mut plan = Plan::default();
        plan.cells.push((width + 2, see_through(0x11_2233, 0.5)));
        let circle = Outline::circle(Point::default(), 2.0 * PLAN_CELL);
        plan.shapes.fill(circle, solid(0));
        let overlay = Overlay::of(&plan, &land);
        assert_eq!(overlay.cells.len(), width * height * 4);
        let at = (width + 2) * 4;
        assert_eq!(overlay.cells[at..at + 4], [0x11, 0x22, 0x33, 128]);
        assert_eq!(overlay.cells.iter().filter(|&&it| it > 0).count(), 4);
        let all = corners(&overlay);
        assert!(!all.is_empty());
        assert!(all.iter().all(|it| it.x >= -0.5 && it.y <= 0.5));
    }

    #[test]
    fn a_renewed_layer_is_the_same_as_a_new_one() {
        let mut city = City::living().map_err(|it| it.0).expect("a city");
        let land = Land::of(&city, 1.5);
        let mut last = Overlay::default();
        for _ in 0..3 {
            for view in (0..).map_while(View::from_code) {
                // The same view twice in a row, as in a game, and then another one.
                for _ in 0..2 {
                    city.step().expect("a good tick");
                    let plan = plan(&city, Some(view), None, Colors::Clear, Daylight::NOON);
                    last = last.renewed(&plan, &land);
                    assert!(last == Overlay::of(&plan, &land), "{view:?}");
                }
            }
        }
    }
}
