//! Shapes to paint, without how they get to the screen.

use prism_domain::js_math::round;
use prism_domain::math::hypot;

use super::camera::Point;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    /// Red, green and blue, 8 bits each.
    pub color: u32,
    /// From 0 to 1.
    pub opacity: f64,
}

/// A color that covers all below it.
pub const fn solid(color: u32) -> Paint {
    see_through(color, 1.0)
}

pub const fn see_through(color: u32, opacity: f64) -> Paint {
    Paint { color, opacity }
}

/// The color of a hue in whole degrees; saturation and lightness are in percent.
pub fn hue(degrees: f64, saturation: f64, lightness: f64) -> u32 {
    let degrees = degrees.rem_euclid(360.0);
    let spread = saturation * f64::min(lightness, 100.0 - lightness) / 100.0;
    let value = lightness + spread;
    let share = if spread > 0.0 {
        2.0 * spread / (lightness + spread) * 100.0
    } else {
        0.0
    };
    let (sixth, share, value) = (degrees / 360.0 * 6.0, share / 100.0, value / 100.0);
    let into = sixth - sixth.floor();
    let low = value * (1.0 - share);
    let falling = value * (1.0 - into * share);
    let rising = value * (1.0 - (1.0 - into) * share);
    let [red, green, blue] = match sixth.floor() as usize % 6 {
        0 => [value, rising, low],
        1 => [falling, value, low],
        2 => [low, value, rising],
        3 => [low, falling, value],
        4 => [rising, low, value],
        _ => [value, low, falling],
    };
    // Cut off instead of rounded, and not quite exact, as PixiJS does it.
    let byte = |share: f64| (f64::from(share as f32) * 255.0) as u32;
    byte(red) << 16 | byte(green) << 8 | byte(blue)
}

/// Each from 0 to 255.
pub fn rgb(red: f64, green: f64, blue: f64) -> u32 {
    let byte = |value: f64| round(value) as u32;
    byte(red) << 16 | byte(green) << 8 | byte(blue)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub paint: Paint,
    pub width: f64,
    pub has_round_ends: bool,
}

pub const fn stroke(paint: Paint, width: f64) -> Stroke {
    Stroke {
        paint,
        width,
        has_round_ends: false,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    /// Each through all of its points.
    Lines(Vec<Vec<Point>>),
    /// Closed.
    Polygon(Vec<Point>),
    /// The middle and the two radii.
    Ellipse(Point, f64, f64),
    /// The same, but it fades from the middle to nothing at its edge. Cannot be traced.
    Haze(Point, f64, f64),
    /// The corner at the top left, the width and the height.
    Rectangle(Point, f64, f64),
}

impl Outline {
    pub fn line(from: Point, to: Point) -> Self {
        Self::Lines(vec![vec![from, to]])
    }

    pub fn circle(middle: Point, radius: f64) -> Self {
        Self::Ellipse(middle, radius, radius)
    }

    /// Pieces of a line of some length, with gaps between them.
    pub fn dashes(from: Point, to: Point, dash: f64, gap: f64) -> Self {
        let way = to - from;
        let length = hypot(way.x, way.y);
        let mut pieces = Vec::new();
        let mut start = 0.0;
        while start < length {
            let end = f64::min(length, start + dash);
            pieces.push(vec![
                from + way * (start / length),
                from + way * (end / length),
            ]);
            start += dash + gap;
        }
        Self::Lines(pieces)
    }
}

/// Filled first, and then drawn around.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub outline: Outline,
    pub fill: Option<Paint>,
    pub stroke: Option<Stroke>,
}

/// Later shapes cover earlier ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing(pub Vec<Shape>);

impl Drawing {
    pub fn fill(&mut self, outline: Outline, paint: Paint) {
        self.0.push(Shape {
            outline,
            fill: Some(paint),
            stroke: None,
        });
    }

    pub fn trace(&mut self, outline: Outline, stroke: Stroke) {
        self.0.push(Shape {
            outline,
            fill: None,
            stroke: Some(stroke),
        });
    }

    pub fn fill_and_trace(&mut self, outline: Outline, paint: Paint, stroke: Stroke) {
        self.0.push(Shape {
            outline,
            fill: Some(paint),
            stroke: Some(stroke),
        });
    }

    pub fn polygon(&mut self, corners: &[Point], paint: Paint) {
        self.fill(Outline::Polygon(corners.to_vec()), paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hues_become_colors() {
        assert_eq!(hue(0.0, 100.0, 50.0), 0xff_0000);
        assert_eq!(hue(120.0, 100.0, 50.0), 0x00_ff00);
        assert_eq!(hue(240.0, 100.0, 25.0), 0x00_007f);
        assert_eq!(hue(77.0, 0.0, 100.0), 0xff_ffff);
    }

    #[test]
    fn dashes_end_with_the_line() {
        let (from, to) = (Point::default(), Point::new(10.0, 0.0));
        let Outline::Lines(pieces) = Outline::dashes(from, to, 3.0, 4.0) else {
            panic!("not lines");
        };
        let ends = pieces.iter().map(|it| (it[0].x, it[1].x));
        assert_eq!(ends.collect::<Vec<_>>(), [(0.0, 3.0), (7.0, 10.0)]);
    }
}
