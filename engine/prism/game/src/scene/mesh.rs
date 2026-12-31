//! Turns parts of a frame into triangles.

use std::cell::RefCell;
use std::f64::consts::TAU;
use std::rc::Rc;

use prism_domain::math::hypot;

use super::art::Sheet;
use super::camera::{Camera, Point, TILE_WIDTH};
use super::daylight::Glow;
use super::drawing::{Drawing, Outline, Paint, Stroke};
use super::look::{Cut, Shown};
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
    /// The colors of dyed parts, by their positions in the palette, and then what night does
    /// to it: nothing special, [`BRIGHT`] or [`LIGHT`].
    pub dyes: [u8; 4],
}

/// Stays as it is at night.
pub const BRIGHT: u8 = 1;
/// Is only there at night, as light on what is below. Its place on the sheet is instead that
/// in a circle around 0, at whose edge it ends.
pub const LIGHT: u8 = 2;

/// Triangles from back to front, three corners each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh(pub Vec<Vertex>);

/// A drawing in its place on the map with its triangles, for what stays the same from frame to
/// frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    pub drawing: Drawing,
    mesh: Mesh,
}

impl Kept {
    pub fn of(drawing: Drawing) -> Self {
        let mesh = Mesh::of(&drawing, 1.0);
        Self { drawing, mesh }
    }

    /// Night does not make it darker.
    pub fn bright(drawing: Drawing) -> Self {
        let mut mesh = Mesh::default();
        let (at, scale) = (Point::default(), 1.0);
        mesh.bright(|mesh| mesh.drawing(&drawing, Place { at, scale }));
        Self { drawing, mesh }
    }
}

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

/// Sines and cosines.
type Ring = Rc<[(f64, f64)]>;

/// The ways in equal steps around a circle, also of the last one, which ends where the first one
/// starts. Frames have thousands of circles, but only of a few sizes.
fn ring(steps: usize) -> Ring {
    thread_local! {
        /// By the number of steps.
        static RINGS: RefCell<Vec<Option<Ring>>> = RefCell::default();
    }
    RINGS.with_borrow_mut(|rings| {
        if steps >= rings.len() {
            rings.resize(steps + 1, None);
        }
        let ways = || (0..=steps).map(|it| (it as f64 * TAU / steps as f64).sin_cos());
        rings[steps].get_or_insert_with(|| ways().collect()).clone()
    })
}

impl Mesh {
    /// Only the shapes of a drawing.
    pub fn of(drawing: &Drawing, scale: f64) -> Self {
        let mut mesh = Self::default();
        let at = Point::default();
        mesh.drawing(drawing, Place { at, scale });
        mesh
    }

    pub fn add(&mut self, part: Part, camera: &Camera) {
        match part {
            Part::Tiles(tiles) => {
                for tile in tiles {
                    self.shown(&Shown {
                        tint: tile.tint,
                        is_mirrored: tile.is_mirrored,
                        ..Shown::new(tile.picture, tile.at)
                    });
                }
            }
            Part::Picture(picture, at, opacity) => {
                self.shown(&Shown {
                    opacity,
                    ..Shown::new(picture, at)
                });
            }
            Part::Shown(shown) => self.shown(&shown),
            Part::Kept(kept) => self.0.extend_from_slice(&kept.mesh.0),
            Part::Drawing(drawing, at, scale) => self.drawing(drawing, Place { at, scale }),
            Part::Bright(drawing, at, scale) => {
                self.bright(|mesh| mesh.drawing(drawing, Place { at, scale }));
            }
            Part::Glows(glows) => {
                for glow in glows {
                    self.glow(glow);
                }
            }
            Part::Fixed(drawing) => {
                // Undoes what the camera does to all corners.
                let at = camera.logical_at(Point::default());
                let scale = 1.0 / camera.zoom();
                self.bright(|mesh| mesh.drawing(drawing, Place { at, scale }));
            }
        }
    }

    fn bright(&mut self, add: impl FnOnce(&mut Self)) {
        let first = self.0.len();
        add(self);
        for corner in &mut self.0[first..] {
            corner.dyes[3] = BRIGHT;
        }
    }

    fn glow(&mut self, glow: &Glow) {
        let color = color(glow.color, glow.strength);
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
            let at = glow.at + glow.reach[0] * x + glow.reach[1] * y;
            Vertex {
                at: [at.x as f32, at.y as f32],
                on_sheet: [x as f32, y as f32],
                sheet: NO_SHEET,
                color,
                dyes: [0, 0, 0, LIGHT],
            }
        });
        self.0.extend([0, 1, 2, 0, 2, 3].map(|it| corners[it]));
    }

    fn shown(&mut self, shown: &Shown) {
        let layout = shown.picture.sheet.layout();
        let (left, top) = shown.picture.corner();
        let (width, height) = (layout.width as f64, layout.height as f64);
        let anchor = Point::new(layout.anchor.0 as f64, layout.anchor.1 as f64);
        let scale = layout.scale * shown.size;
        let [x_scale, y_scale] = shown.is_mirrored.map(|it| if it { -scale } else { scale });
        let color = color(shown.tint, shown.opacity);
        let [main, second, third] = shown.dyes;
        let corner = |x: f64, y: f64| {
            let away = Point::new(
                (x - anchor.x) * x_scale,
                (y - anchor.y) * y_scale * shown.stretch,
            );
            let at = shown.at + away;
            Vertex {
                at: [at.x as f32, at.y as f32],
                on_sheet: [(left as f64 + x) as f32, (top as f64 + y) as f32],
                sheet: sheet_number(shown.picture.sheet),
                color,
                dyes: [main, second, third, 0],
            }
        };
        let mut piece = |corners: [Vertex; 4]| {
            self.0.extend([0, 1, 2, 0, 2, 3].map(|it| corners[it]));
        };
        let (h, is_below) = match shown.cut {
            Cut::Whole => {
                piece([
                    corner(0.0, 0.0),
                    corner(width, 0.0),
                    corner(width, height),
                    corner(0.0, height),
                ]);
                return;
            }
            Cut::Below(h) => (h, true),
            Cut::Above(h) => (h, false),
        };
        // At one height, the two walls in front form a V.
        let reach = TILE_WIDTH / 2.0 / layout.scale;
        let line = |x: f64| {
            let aside = (x - anchor.x).abs().min(reach);
            (anchor.y + (reach - aside) / 2.0 - h / layout.scale).clamp(0.0, height)
        };
        let columns = [0.0, anchor.x - reach, anchor.x, anchor.x + reach, width];
        let columns = columns.map(|x| x.clamp(0.0, width));
        for pair in columns.windows(2).filter(|it| it[1] > it[0]) {
            let (from, to) = (pair[0], pair[1]);
            let (a, b) = (line(from), line(to));
            let end = if is_below { height } else { 0.0 };
            if (a - end).abs() + (b - end).abs() > 0.0 {
                piece([
                    corner(from, a),
                    corner(to, b),
                    corner(to, end),
                    corner(from, end),
                ]);
            }
        }
    }

    fn drawing(&mut self, drawing: &Drawing, place: Place) {
        for shape in &drawing.0 {
            if let (&Outline::Haze(at, x, y), Some(paint)) = (&shape.outline, shape.fill) {
                self.haze(at, Point::new(x, y), paint, place);
                continue;
            }
            let is_line = matches!(shape.outline, Outline::Lines(_));
            each_line(&shape.outline, |points| {
                if let Some(paint) = shape.fill.filter(|_| !is_line) {
                    self.fill(points, paint, place);
                }
                if let Some(stroke) = shape.stroke {
                    self.stroke(points, stroke, !is_line, place);
                }
            });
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
                dyes: [0; 4],
            }
        }));
    }

    fn haze(&mut self, middle: Point, reach: Point, paint: Paint, place: Place) {
        const STEPS: usize = 6;
        let ring = ring(STEPS);
        let around = |step: usize| {
            let (sin, cos) = ring[step];
            middle + Point::new(cos * reach.x, sin * reach.y)
        };
        for step in 0..STEPS {
            let first = self.0.len();
            self.triangle([middle, around(step), around(step + 1)], paint, place);
            for corner in &mut self.0[first + 1..] {
                corner.color[3] = 0;
            }
        }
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

/// Goes through the lines of an outline, or around it.
fn each_line(outline: &Outline, mut see: impl FnMut(&[Point])) {
    match outline {
        Outline::Lines(lines) => lines.iter().for_each(|it| see(it)),
        Outline::Polygon(corners) => see(corners),
        Outline::Haze(..) => {}
        Outline::Ellipse(at, x, y) => {
            let steps = 4 * (2.3 * (x + y).sqrt()).ceil().max(2.0) as usize;
            let ring = ring(steps);
            let around = ring[..steps].iter();
            let around = around.map(|(sin, cos)| *at + Point::new(cos * x, sin * y));
            see(&around.collect::<Vec<_>>());
        }
        Outline::Rectangle(at, width, height) => {
            let corner = |x, y| *at + Point::new(x, y);
            see(&[
                *at,
                corner(*width, 0.0),
                corner(*width, *height),
                corner(0.0, *height),
            ]);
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
    fn rings_go_around_in_equal_steps() {
        for steps in [6, 16, 8, 16, 100] {
            let ring = ring(steps);
            assert_eq!(ring.len(), steps + 1);
            for (step, &way) in ring.iter().enumerate() {
                assert_eq!(way, (step as f64 * TAU / steps as f64).sin_cos());
            }
        }
    }

    #[test]
    fn what_is_kept_looks_as_if_it_was_drawn_now() {
        let mut drawing = Drawing::default();
        let at = Point::new(3.0, 4.0);
        drawing.fill(Outline::Haze(at, 5.0, 2.0), solid(0xff_0000));
        drawing.fill(Outline::circle(at, 9.0), solid(0x00_ff00));
        drawing.trace(Outline::circle(at, 9.0), stroke(solid(0), 2.0));
        let (camera, middle) = (Camera::default(), Point::default());
        let mesh = |part: Part| {
            let mut mesh = Mesh::default();
            mesh.add(part, &camera);
            mesh
        };
        let kept = Kept::of(drawing.clone());
        assert!(!kept.mesh.0.is_empty());
        let drawn = mesh(Part::Drawing(&drawing, middle, 1.0));
        assert_eq!(mesh(Part::Kept(&kept)), drawn);
        let bright = Kept::bright(drawing.clone());
        let drawn = mesh(Part::Bright(&drawing, middle, 1.0));
        assert_eq!(mesh(Part::Kept(&bright)), drawn);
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
