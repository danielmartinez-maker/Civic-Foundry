//! From cells to pixels and back, from `IsometricProjection.ts` and `IsometricCamera.ts`.
//!
//! *Logical* points depend on which way the camera is turned, but neither on zoom nor on
//! where the map was moved.

use std::ops::{Add, Mul, Sub};

use prism_domain::js_math::round;

/// How large a cell is without zoom.
pub const TILE_WIDTH: f64 = 64.0;
pub const TILE_HEIGHT: f64 = 32.0;

const FARTHEST: f64 = 0.45;
const NEAREST: f64 = 2.5;
const FOCUS_MS: f64 = 280.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl Add for Point {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Point {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f64> for Point {
    type Output = Self;

    fn mul(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor)
    }
}

/// How the map lies: its size in cells and how many quarters it is turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lay {
    pub width: usize,
    pub height: usize,
    /// From 0 to 3.
    pub turn: usize,
}

impl Lay {
    /// Where a point of the map is once that is turned, in cells.
    pub fn turned(self, at: Point) -> Point {
        let (right, bottom) = (self.width as f64 - 1.0, self.height as f64 - 1.0);
        match self.turn {
            1 => Point::new(bottom - at.y, at.x),
            2 => Point::new(right - at.x, bottom - at.y),
            3 => Point::new(at.y, right - at.x),
            _ => at,
        }
    }

    fn unturned(self, at: Point) -> Point {
        let (right, bottom) = (self.width as f64 - 1.0, self.height as f64 - 1.0);
        match self.turn {
            1 => Point::new(at.y, bottom - at.x),
            2 => Point::new(right - at.x, bottom - at.y),
            3 => Point::new(right - at.y, at.x),
            _ => at,
        }
    }

    fn turned_size(self) -> (usize, usize) {
        if self.turn.is_multiple_of(2) {
            (self.width, self.height)
        } else {
            (self.height, self.width)
        }
    }

    /// The logical point where the middle of the first turned cell goes.
    fn origin(self) -> Point {
        let (_, height) = self.turned_size();
        Point::new(height as f64 * TILE_WIDTH / 2.0, TILE_HEIGHT / 2.0)
    }

    pub fn logical(self, at: Point) -> Point {
        let turned = self.turned(at);
        self.origin() + project(turned)
    }

    /// Its corners, from the top clockwise.
    pub fn diamond(self, at: Point) -> [Point; 4] {
        diamond(self.logical(at), 1.0)
    }
}

fn project(turned: Point) -> Point {
    Point::new(
        (turned.x - turned.y) * TILE_WIDTH / 2.0,
        (turned.x + turned.y) * TILE_HEIGHT / 2.0,
    )
}

fn unproject(at: Point) -> Point {
    let (a, b) = (at.x / (TILE_WIDTH / 2.0), at.y / (TILE_HEIGHT / 2.0));
    Point::new((a + b) / 2.0, (b - a) / 2.0)
}

fn diamond(middle: Point, zoom: f64) -> [Point; 4] {
    let (x, y) = (TILE_WIDTH * zoom / 2.0, TILE_HEIGHT * zoom / 2.0);
    [
        Point::new(middle.x, middle.y - y),
        Point::new(middle.x + x, middle.y),
        Point::new(middle.x, middle.y + y),
        Point::new(middle.x - x, middle.y),
    ]
}

/// A way to a place that the player asked to see.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Focus {
    target: Point,
    /// How far away it was at first.
    offset: Point,
    started_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    zoom: f64,
    turn: usize,
    pan: Point,
    focus: Option<Focus>,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            turn: 0,
            pan: Point::new(36.0, 36.0),
            focus: None,
        }
    }
}

impl Camera {
    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    /// How many quarters the map is turned.
    pub fn turn(&self) -> usize {
        self.turn
    }

    /// Where the logical origin is on the screen.
    pub fn pan(&self) -> Point {
        self.pan
    }

    pub fn is_focusing(&self) -> bool {
        self.focus.is_some()
    }

    pub fn lay(&self, width: usize, height: usize) -> Lay {
        Lay {
            width,
            height,
            turn: self.turn,
        }
    }

    /// Brings a place to a point on the screen: from `started_ms` on, or at once.
    pub fn focus_on(&mut self, target: Point, lay: Lay, anchor: Point, started_ms: Option<f64>) {
        if !target.is_finite() || !anchor.is_finite() {
            return;
        }
        let offset = self.on_screen(target, lay) - anchor;
        match started_ms.filter(|it| it.is_finite()) {
            Some(started_ms) if offset != Point::default() => {
                self.focus = Some(Focus {
                    target,
                    offset,
                    started_ms,
                });
            }
            _ => {
                self.focus = None;
                self.place(target, lay, anchor);
            }
        }
    }

    /// Moves on to the place. `is_still` goes there at once.
    pub fn advance_focus(&mut self, now_ms: f64, lay: Lay, anchor: Point, is_still: bool) {
        let Some(focus) = self.focus else { return };
        if !now_ms.is_finite() || !anchor.is_finite() {
            return;
        }
        let time = if is_still {
            1.0
        } else {
            ((now_ms - focus.started_ms) / FOCUS_MS).clamp(0.0, 1.0)
        };
        let remaining = 1.0 - time * time * (3.0 - 2.0 * time);
        self.place(focus.target, lay, anchor + focus.offset * remaining);
        if time == 1.0 {
            self.focus = None;
        }
    }

    pub fn cancel_focus(&mut self) {
        self.focus = None;
    }

    fn place(&mut self, target: Point, lay: Lay, at: Point) {
        self.pan = at - lay.logical(target) * self.zoom;
    }

    pub fn move_by(&mut self, by: Point) {
        if by.is_finite() {
            self.focus = None;
            self.pan = self.pan + by;
        }
    }

    /// What is at the anchor stays there.
    pub fn zoom_by(&mut self, factor: f64, anchor: Point) {
        if !factor.is_finite() || factor <= 0.0 || !anchor.is_finite() {
            return;
        }
        self.focus = None;
        let zoom = (self.zoom * factor).clamp(FARTHEST, NEAREST);
        if zoom != self.zoom {
            self.pan = anchor - (anchor - self.pan) * (zoom / self.zoom);
            self.zoom = zoom;
        }
    }

    /// Turns the map by a quarter around a point on the screen, clockwise or back.
    pub fn rotate(&mut self, is_clockwise: bool, lay: Lay, anchor: Point) {
        let middle = lay.unturned(unproject(self.logical_at(anchor) - lay.origin()));
        self.turn = (self.turn + if is_clockwise { 1 } else { 3 }) % 4;
        self.focus = None;
        let after = self.on_screen(middle, self.lay(lay.width, lay.height));
        self.pan = self.pan + (anchor - after);
    }

    pub fn on_screen(&self, at: Point, lay: Lay) -> Point {
        self.pan + lay.logical(at) * self.zoom
    }

    /// The corners of a cell on the screen, from the top clockwise.
    pub fn cell_corners(&self, x: usize, y: usize, lay: Lay) -> [Point; 4] {
        let at = Point::new(x as f64, y as f64);
        diamond(self.on_screen(at, lay), self.zoom)
    }

    pub fn logical_at(&self, screen: Point) -> Point {
        let from_origin = screen - self.pan;
        Point::new(from_origin.x / self.zoom, from_origin.y / self.zoom)
    }

    /// The cell at a point on the screen, if that is on the map.
    pub fn cell_at(&self, screen: Point, lay: Lay) -> Option<(usize, usize)> {
        let turned = unproject(self.logical_at(screen) - lay.origin());
        let turned = Point::new((turned.x + 0.5).floor(), (turned.y + 0.5).floor());
        let (width, height) = lay.turned_size();
        let is_inside =
            |value: f64, size: usize| value.is_finite() && value >= 0.0 && value < size as f64;
        if !is_inside(turned.x, width) || !is_inside(turned.y, height) {
            return None;
        }
        let cell = lay.unturned(turned);
        Some((round(cell.x) as usize, round(cell.y) as usize))
    }
}
