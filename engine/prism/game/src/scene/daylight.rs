//! The time of day on the map, and all that shines after dark. It follows the ticks of the
//! city but never changes it. Only this game has it.

use prism_city::city::City;
use prism_city::roads::RoadKind;
use prism_domain::js_math::round;

use super::camera::{Lay, Point};
use super::drawing::{Drawing, Outline, Paint, see_through, solid, stroke};
use super::mesh::Kept;
use super::rides::RISE;

/// Four minutes at normal speed.
pub const DAY_TICKS: u64 = 2400;
/// How often the light changes, so that a quiet city is not drawn anew with every tick.
const STEP_TICKS: u64 = 2;
/// The hours in which most of a day passes, and their share of it. Nights are shorter.
const WAKING: (f64, f64) = (6.0, 20.0);
const WAKING_SHARE: f64 = 0.7;
/// When a new city starts.
const FIRST_HOUR: f64 = 9.0;

/// How the map is lit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Daylight {
    /// What all colors are multiplied with.
    pub ambient: [f32; 3],
    /// How far lamps are on, from 0 to 1.
    pub lamps: f32,
    /// Windows that are marked lighter than this are lit.
    pub late: f32,
}

impl Daylight {
    pub const NOON: Self = Self {
        ambient: [1.0; 3],
        lamps: 0.0,
        late: 0.0,
    };

    /// A color as it looks in this light.
    pub fn on(self, paint: Paint) -> Paint {
        let [_, red, green, blue] = paint.color.to_be_bytes();
        let [red, green, blue] = [(red, 0), (green, 1), (blue, 2)]
            .map(|(it, at)| (f32::from(it) * self.ambient[at]).round() as u8);
        Paint {
            color: u32::from_be_bytes([0, red, green, blue]),
            ..paint
        }
    }

    pub fn at_hour(hour: f64) -> Self {
        const NIGHT: [f64; 3] = [0.34, 0.41, 0.66];
        const DAY: [f64; 3] = [1.0; 3];
        let ambient = [
            (0.0, NIGHT),
            (4.8, NIGHT),
            (6.2, [0.76, 0.66, 0.74]),
            (7.4, [1.0, 0.93, 0.85]),
            (9.0, DAY),
            (16.5, DAY),
            (18.4, [1.0, 0.85, 0.68]),
            (19.5, [0.72, 0.56, 0.64]),
            (21.0, NIGHT),
            (24.0, NIGHT),
        ];
        let lamps = [
            (0.0, [1.0]),
            (5.4, [1.0]),
            (6.8, [0.0]),
            (18.2, [0.0]),
            (19.6, [1.0]),
            (24.0, [1.0]),
        ];
        let late = [
            (0.0, [0.22]),
            (1.5, [0.29]),
            (4.5, [0.29]),
            (6.0, [0.1]),
            (18.0, [0.08]),
            (21.5, [0.08]),
            (24.0, [0.22]),
        ];
        Self {
            ambient: between(&ambient, hour),
            lamps: between(&lamps, hour)[0],
            late: between(&late, hour)[0],
        }
    }
}

/// From hours and values in order, which both start at 0 and end at 24.
fn between<const N: usize>(all: &[(f64, [f64; N])], hour: f64) -> [f32; N] {
    let next = all.partition_point(|it| it.0 <= hour);
    let next = next.clamp(1, all.len() - 1);
    let ((from, a), (to, b)) = (all[next - 1], all[next]);
    let share = ((hour - from) / (to - from)).clamp(0.0, 1.0);
    std::array::from_fn(|at| (a[at] + (b[at] - a[at]) * share) as f32)
}

/// The hour of the day after some ticks, from 0 to 24.
pub fn hour(tick: u64) -> f64 {
    let (start, end) = WAKING;
    let first = (FIRST_HOUR - start) / (end - start) * WAKING_SHARE;
    let day = (tick / STEP_TICKS * STEP_TICKS % DAY_TICKS) as f64 / DAY_TICKS as f64;
    let share = (first + day).fract();
    let hour = if share < WAKING_SHARE {
        start + share / WAKING_SHARE * (end - start)
    } else {
        end + (share - WAKING_SHARE) / (1.0 - WAKING_SHARE) * (24.0 - end + start)
    };
    hour % 24.0
}

/// Light on the ground or around a lamp, which gets weaker toward the edge of an ellipse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub at: Point,
    /// From the middle to two places on the edge.
    pub reach: [Point; 2],
    pub color: u32,
    pub strength: f64,
}

/// A street lamp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    /// Its foot on the map.
    pub at: Point,
    /// Where it leans, toward the street.
    way: (f64, f64),
    is_large: bool,
}

const LAMP: u32 = 0xff_c878;

impl Lamp {
    /// All along the roads of a city: at every other cell, on one side and then the other.
    pub fn all(city: &City, lay: Lay) -> Vec<Self> {
        const SIDES: [(isize, isize); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        let roads = city.roads().cells();
        let lamp = |cell: usize, kind: RoadKind| {
            let (x, y) = (cell % lay.width, cell / lay.width);
            if (x + y) % 2 == 1 {
                return None;
            }
            let is_closed = |&(dx, dy): &(isize, isize)| {
                let x = x.checked_add_signed(dx).filter(|&x| x < lay.width);
                let y = y.checked_add_signed(dy).filter(|&y| y < lay.height);
                // Roads lead on at the edges of the map.
                let beside = x.zip(y).map(|(x, y)| roads[y * lay.width + x]);
                beside.is_some_and(|it| it.is_none())
            };
            let closed: Vec<_> = SIDES.into_iter().filter(is_closed).collect();
            // Junctions have signals and signs.
            if closed.len() < 2 {
                return None;
            }
            let (dx, dy) = closed[(x + y) / 2 % closed.len()];
            let (dx, dy) = (dx as f64, dy as f64);
            Some(Self {
                at: Point::new(x as f64 + dx * 0.42, y as f64 + dy * 0.42),
                way: (-dx, -dy),
                is_large: kind != RoadKind::Local,
            })
        };
        let roads = roads.iter().enumerate();
        roads
            .filter_map(|(cell, &kind)| lamp(cell, kind?))
            .collect()
    }

    /// A place `out` from its foot over the street, in cells.
    fn over(self, out: f64, up: f64, lay: Lay) -> Point {
        let at = self.at + Point::new(self.way.0, self.way.1) * out;
        lay.logical(at) - Point::new(0.0, up * RISE)
    }

    fn height(self) -> f64 {
        if self.is_large { 0.4 } else { 0.32 }
    }

    /// The post, and then what shines.
    pub fn draw(self, lay: Lay) -> [Drawing; 2] {
        let height = self.height();
        let [foot, top, end] = [(0.0, 0.0), (0.0, height), (0.1, height + 0.01)]
            .map(|(out, up)| self.over(out, up, lay));
        let mut post = Drawing::default();
        let lines = Outline::Lines(vec![vec![foot, top, end]]);
        post.trace(lines, stroke(solid(0x4a_5358), 0.9));
        post.fill(Outline::Ellipse(foot, 1.3, 0.7), solid(0x3c_4448));
        post.fill(Outline::Ellipse(end, 1.7, 0.9), solid(0xe9_e2cc));
        let mut shine = Drawing::default();
        shine.fill(Outline::Ellipse(end, 1.8, 1.1), see_through(0xff_f0c4, 1.0));
        [post, shine]
    }

    /// Around the lamp itself.
    pub fn halo(self, lay: Lay) -> Glow {
        Glow {
            at: self.over(0.1, self.height(), lay),
            reach: [Point::new(7.0, 0.0), Point::new(0.0, 7.0)],
            color: LAMP,
            strength: 0.55,
        }
    }

    /// On the ground.
    pub fn pool(self, lay: Lay) -> Glow {
        let size = if self.is_large { 1.0 } else { 0.82 };
        Glow {
            at: self.over(0.16, 0.0, lay),
            reach: [Point::new(60.0, 0.0) * size, Point::new(0.0, 30.0) * size],
            color: LAMP,
            strength: 0.42,
        }
    }
}

/// A street lamp with all that is drawn of it, which only changes with the roads.
#[derive(Clone, Debug)]
pub struct Post {
    /// Its foot.
    pub at: Point,
    pub post: Kept,
    pub shine: Kept,
    /// Only one, as a part of a frame has it.
    pub halo: [Glow; 1],
    pub pool: Glow,
}

impl Post {
    pub fn of(lamp: Lamp, lay: Lay) -> Self {
        let [post, shine] = lamp.draw(lay);
        Self {
            at: lay.logical(lamp.at),
            post: Kept::of(post),
            shine: Kept::bright(shine),
            halo: [lamp.halo(lay)],
            pool: lamp.pool(lay),
        }
    }
}

/// `09:05` for people who want to know.
pub fn clock(hour: f64) -> String {
    let minutes = round(hour * 60.0) as u32 % (24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_starts_in_the_morning_and_comes_again() {
        assert!((hour(0) - 9.0).abs() < 1e-9);
        assert_eq!(hour(0), hour(DAY_TICKS));
        assert_eq!(Daylight::at_hour(9.0).ambient, Daylight::NOON.ambient);
        let mut before = hour(0);
        let mut midnights = 0;
        for tick in (STEP_TICKS..=DAY_TICKS).step_by(STEP_TICKS as usize) {
            let now = hour(tick);
            assert!((0.0..24.0).contains(&now));
            let passed = (now - before).rem_euclid(24.0);
            assert!(passed > 0.0 && passed < 0.1, "{before} {now}");
            midnights += usize::from(now < before);
            before = now;
        }
        assert_eq!(midnights, 1);
    }

    #[test]
    fn light_never_jumps() {
        let mut before = Daylight::at_hour(24.0);
        for step in 0..=2400 {
            let now = Daylight::at_hour(f64::from(step) / 100.0);
            for (a, b) in before.ambient.into_iter().zip(now.ambient) {
                assert!((a - b).abs() < 0.01, "{step}");
            }
            assert!((before.lamps - now.lamps).abs() < 0.01, "{step}");
            assert!((before.late - now.late).abs() < 0.01, "{step}");
            before = now;
        }
        let night = Daylight::at_hour(0.0);
        assert!(night.lamps == 1.0 && night.ambient[0] < 0.5);
        assert_eq!(Daylight::at_hour(12.0).ambient, Daylight::NOON.ambient);
        assert_eq!(Daylight::at_hour(12.0).lamps, 0.0);
    }

    #[test]
    fn clocks_show_minutes() {
        assert_eq!(clock(9.0), "09:00");
        assert_eq!(clock(23.9999), "00:00");
    }
}
