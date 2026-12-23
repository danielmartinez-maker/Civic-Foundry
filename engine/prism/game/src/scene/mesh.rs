//! Turns parts of a frame into triangles.

use std::f64::consts::TAU;

use prism_domain::math::hypot;

use super::art::{Picture, Sheet};
use super::camera::{Camera, Point};
use super::drawing::{Drawing, Outline, Paint, Stroke};
use super::show::Part;

/// Of a miter, as a multiple of half the width of the line.
const LONGEST_MITER: f64 = 10.0;
/// Points closer than this are the same.
const NEAR: f64 = 1e-4;
/// Says that a triangle has a plain color.
pub const NO_SHEET: f32 = -1.0;

/// A corner of a triangle, as the graphics card gets it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    /// In logical pixels.
    pub at: [f32; 2],
    /// In pixels of the sheet.
    pub on_sheet: [f32; 2],
    /// The number of the sheet, or [`NO_SHEET`].
    pub sheet: f32,
    /// Red, green, blue and opacity.
    pub color: [u8; 4],
}

/// Triangles from back to front, three corners each.
#[derive(Clone, Debug, Default)]
pub struct Mesh(pub Vec<Vertex>);

/// Where a drawing lies: a factor and then an offset.
#[derive(Clone, Copy)]
struct Place {
    at: Point,
    scale: f64,
}

fn color(rgb: u32, opacity: f64) -> [u8; 4] {
    let [_, red, green, blue] = rgb.to_be_bytes();
    // The cast also keeps opacities within bounds.
    [red, green, blue, (opacity * 255.0).round() as u8]
}

impl Mesh {
    pub fn add(&mut self, part: Part, camera: &Camera) {
        match part {
            Part::Tiles(tiles) => {
                for tile in tiles {
                    self.picture(tile.picture, tile.at, color(tile.tint, 1.0));
                }
            }
            Part::Picture(picture, at, opacity) => {
                self.picture(picture, at, color(0xff_ffff, opacity));
            }
            Part::Drawing(drawing, at, scale) => self.drawing(drawing, Place { at, scale }),
            Part::Fixed(drawing) => {
                // Undoes what the camera does to all corners.
                let at = camera.logical_at(Point::default());
                let scale = 1.0 / camera.zoom();
                self.drawing(drawing, Place { at, scale });
            }
        }
    }

    fn picture(&mut self, picture: Picture, at: Point, color: [u8; 4]) {
        let layout = picture.sheet.layout();
        let (left, top) = picture.corner();
        let corner = |x: usize, y: usize| {
            let from_anchor = Point::new(
                x as f64 - layout.anchor.0 as f64,
                y as f64 - layout.anchor.1 as f64,
            );
            let at = at + from_anchor * layout.scale;
            Vertex {
                at: [at.x as f32, at.y as f32],
                on_sheet: [(left + x) as f32, (top + y) as f32],
                sheet: sheet_number(picture.sheet),
                color,
            }
        };
        let (width, height) = (layout.width, layout.height);
        let corners = [
            corner(0, 0),
            corner(width, 0),
            corner(width, height),
            corner(0, height),
        ];
        self.0.extend([0, 1, 2, 0, 2, 3].map(|it| corners[it]));
    }

    fn drawing(&mut self, drawing: &Drawing, place: Place) {
        for shape in &drawing.0 {
            let is_line = matches!(shape.outline, Outline::Lines(_));
            for points in lines_of(&shape.outline) {
                if let Some(paint) = shape.fill.filter(|_| !is_line) {
                    self.fill(&points, paint, place);
                }
                if let Some(stroke) = shape.stroke {
                    self.stroke(&points, stroke, !is_line, place);
                }
            }
        }
    }

    fn triangle(&mut self, corners: [Point; 3], paint: Paint, place: Place) {
        let color = color(paint.color, paint.opacity);
        self.0.extend(corners.map(|it| {
            let at = place.at + it * place.scale;
            Vertex {
                at: [at.x as f32, at.y as f32],
                on_sheet: [0.0; 2],
                sheet: NO_SHEET,
                color,
            }
        }));
    }

    /// Only for shapes without dents.
    fn fill(&mut self, points: &[Point], paint: Paint, place: Place) {
        for at in 2..points.len() {
            self.triangle([points[0], points[at - 1], points[at]], paint, place);
        }
    }

    fn stroke(&mut self, points: &[Point], stroke: Stroke, is_closed: bool, place: Place) {
        let mut points = points.to_vec();
        points.dedup_by(|a, b| is_near(*a, *b));
        if is_closed && points.len() > 1 && is_near(points[0], points[points.len() - 1]) {
            points.pop();
        }
        if points.len() < 2 {
            return;
        }
        let half = stroke.width / 2.0;
        let count = points.len();
        let segments = if is_closed { count } else { count - 1 };
        // Sideways from each segment.
        let sides: Vec<Point> = (0..segments)
            .map(|at| {
                let way = points[(at + 1) % count] - points[at];
                let length = hypot(way.x, way.y);
                Point::new(-way.y / length, way.x / length) * half
            })
            .collect();
        for at in 0..segments {
            let next = (at + 1) % count;
            let before = (is_closed || at > 0).then(|| sides[(at + segments - 1) % segments]);
            let after = (is_closed || at + 1 < segments).then(|| sides[(at + 1) % segments]);
            let from = before.and_then(|it| miter(it, sides[at], half));
            let to = after.and_then(|it| miter(sides[at], it, half));
            let (from, to) = (from.unwrap_or(sides[at]), to.unwrap_or(sides[at]));
            let corners = [
                points[at] + from,
                points[next] + to,
                points[next] - to,
                points[at] - from,
            ];
            self.fill(&corners, stroke.paint, place);
        }
        if stroke.has_round_ends && !is_closed {
            self.cap(points[0], sides[0], stroke.paint, place);
            let back = Point::default() - sides[segments - 1];
            self.cap(points[count - 1], back, stroke.paint, place);
        }
    }

    /// Half a circle behind a point, from one side to the other.
    fn cap(&mut self, at: Point, side: Point, paint: Paint, place: Place) {
        const STEPS: usize = 8;
        let around = |step: usize| {
            let (sin, cos) = (step as f64 * TAU / 2.0 / STEPS as f64).sin_cos();
            at + Point::new(side.x * cos - side.y * sin, side.x * sin + side.y * cos)
        };
        let points: Vec<_> = (0..=STEPS).map(around).collect();
        self.fill(&points, paint, place);
    }
}

pub fn sheet_number(sheet: Sheet) -> f32 {
    f32::from(sheet as u8)
}

fn is_near(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < NEAR && (a.y - b.y).abs() < NEAR
}

/// From a point to where the sides of two segments meet. `None` if that is too far away.
fn miter(a: Point, b: Point, half: f64) -> Option<Point> {
    let sum = a + b;
    let square = sum.x * sum.x + sum.y * sum.y;
    let factor = 2.0 * half * half / square;
    let length = factor * square.sqrt();
    (length <= LONGEST_MITER * half).then(|| sum * factor)
}

fn lines_of(outline: &Outline) -> Vec<Vec<Point>> {
    match outline {
        Outline::Lines(lines) => lines.clone(),
        Outline::Polygon(corners) => vec![corners.clone()],
        Outline::Ellipse(at, x, y) => {
            let steps = 4 * (2.3 * (x + y).sqrt()).ceil().max(2.0) as usize;
            let around = |step: usize| {
                let (sin, cos) = (step as f64 * TAU / steps as f64).sin_cos();
                *at + Point::new(cos * x, sin * y)
            };
            vec![(0..steps).map(around).collect()]
        }
        Outline::Rectangle(at, width, height) => {
            let corner = |x, y| *at + Point::new(x, y);
            vec![vec![
                *at,
                corner(*width, 0.0),
                corner(*width, *height),
                corner(0.0, *height),
            ]]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::drawing::{solid, stroke};
    use super::*;

    fn mesh(outline: Outline, width: f64) -> Vec<[f32; 2]> {
        let mut drawing = Drawing::default();
        drawing.trace(outline, stroke(solid(0x12_3456), width));
        let mut mesh = Mesh::default();
        let part = Part::Drawing(&drawing, Point::default(), 1.0);
        mesh.add(part, &Camera::default());
        assert!(mesh.0.iter().all(|it| it.color == [0x12, 0x34, 0x56, 255]));
        mesh.0.iter().map(|it| it.at).collect()
    }

    #[test]
    fn a_line_has_its_width() {
        let line = Outline::line(Point::default(), Point::new(10.0, 0.0));
        let corners = mesh(line, 2.0);
        assert_eq!(corners.len(), 6);
        assert!(
            corners
                .iter()
                .all(|&[x, y]| (x == 0.0 || x == 10.0) && y.abs() == 1.0)
        );
    }

    #[test]
    fn the_edges_of_a_square_meet_in_its_corners() {
        let square = Outline::Rectangle(Point::default(), 10.0, 10.0);
        let corners = mesh(square, 2.0);
        assert_eq!(corners.len(), 4 * 6);
        let is_corner = |at: f32| {
            [-1.0, 1.0, 9.0, 11.0]
                .iter()
                .any(|it| (it - at).abs() < 1e-6)
        };
        assert!(corners.iter().flatten().all(|&it| is_corner(it)));
    }

    #[test]
    fn a_line_that_turns_back_has_no_endless_corner() {
        let (from, to) = (Point::default(), Point::new(10.0, 0.0));
        let corners = mesh(Outline::Lines(vec![vec![from, to, from]]), 2.0);
        assert!(corners.iter().all(|&[x, _]| (0.0..=10.0).contains(&x)));
    }

    #[test]
    fn what_is_fixed_stays_on_the_screen() {
        let mut camera = Camera::default();
        camera.zoom_by(2.0, Point::new(5.0, 7.0));
        let mut drawing = Drawing::default();
        let corners = [(10.0, 10.0), (20.0, 10.0), (20.0, 30.0)];
        let corners = corners.map(|(x, y)| Point::new(x, y));
        drawing.polygon(&corners, solid(0));
        let mut mesh = Mesh::default();
        mesh.add(Part::Fixed(&drawing), &camera);
        for (vertex, corner) in mesh.0.iter().zip(corners) {
            let [x, y] = vertex.at.map(f64::from);
            let at = camera.pan() + Point::new(x, y) * camera.zoom();
            assert!((at.x - corner.x).abs() < 1e-4 && (at.y - corner.y).abs() < 1e-4);
        }
    }
}
