//! What of the map is on the screen, from `IsometricCulling.ts`.

use super::art::{Picture, SCALE};
use super::camera::Point;

/// A rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// The top left corner.
    pub from: Point,
    /// The bottom right corner.
    pub to: Point,
}

impl Bounds {
    /// Contains nothing.
    pub const NONE: Self = Self {
        from: Point::new(f64::INFINITY, f64::INFINITY),
        to: Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
    };

    /// All that a picture at some place covers.
    pub fn of_picture(picture: Picture, at: Point) -> Self {
        let layout = picture.sheet.layout();
        let size = |(x, y): (usize, usize)| Point::new(x as f64, y as f64) * SCALE;
        let from = at - size(layout.anchor);
        let to = from + size((layout.width, layout.height));
        Self { from, to }
    }

    pub fn include(&mut self, other: Self) {
        self.from.x = self.from.x.min(other.from.x);
        self.from.y = self.from.y.min(other.from.y);
        self.to.x = self.to.x.max(other.to.x);
        self.to.y = self.to.y.max(other.to.y);
    }

    /// Also true where they only touch.
    pub fn touches(self, other: Self) -> bool {
        self.to.x >= other.from.x
            && self.from.x <= other.to.x
            && self.to.y >= other.from.y
            && self.from.y <= other.to.y
    }

    /// Farther out on each side.
    pub fn grown(self, by: f64) -> Self {
        let by = Point::new(by, by);
        Self {
            from: self.from - by,
            to: self.to + by,
        }
    }

    pub fn contains(self, at: Point) -> bool {
        self.touches(Self { from: at, to: at })
    }
}
