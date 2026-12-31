//! Vehicles that keep to their lane and turn smoothly. Only this game has it: the reference
//! moves them along the middle of the street and shows four sides of them.

use std::f64::consts::{PI, TAU};

use prism_city::roads::RoadKind;
use prism_domain::math::{atan2, cos, hypot, sin};

use super::art::{Model, Picture, Sheet};
use super::camera::{Lay, Point};
use super::daylight::Glow;
use super::drawing::{Drawing, Outline, see_through, solid};
use super::extras::{FLEET, VEHICLE, VEHICLE_ANGLES, rear};
use super::motion::{Beacon, Pace};

/// How far a vehicle turns within a tick at most.
const TURN: f64 = 0.3 * PI;
/// Farther than this, vehicles are just somewhere else.
const LONGEST: f64 = 1.5;
/// How far those who drive through the middle of a roundabout are moved away from it.
const DETOUR: f64 = 0.22;
/// How many pixels something is higher up for each cell above the ground.
pub const RISE: f64 = 39.2;

type Way = (f64, f64);

/// Where a vehicle is and how it lies, in cells of the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: Point,
    /// Where it drives.
    way: Way,
    /// Where it points, which follows later in turns.
    pub facing: f64,
}

/// One of the four ways along streets.
fn straight((dx, dy): Way) -> Way {
    if dx.abs() >= dy.abs() {
        (if dx < 0.0 { -1.0 } else { 1.0 }, 0.0)
    } else {
        (0.0, dy.signum())
    }
}

fn turned_by(from: f64, to: f64) -> f64 {
    (to - from + PI).rem_euclid(TAU) - PI
}

impl Spot {
    /// On the right side of a street, and there in one of the two lanes of an avenue.
    pub fn in_lane(middle: Point, heading: Way, road: Option<RoadKind>, is_outer: bool) -> Self {
        let lane = match road {
            Some(RoadKind::Arterial) if is_outer => 0.295,
            Some(RoadKind::Arterial) => 0.135,
            Some(RoadKind::Collector) => 0.15,
            _ => 0.125,
        };
        let way = straight(heading);
        Self {
            at: middle + Point::new(-way.1, way.0) * lane,
            way,
            facing: atan2(way.1, way.0),
        }
    }

    /// The same around the island of a roundabout. From the edge of its cell on, vehicles
    /// are farther from the middle the closer they would get to it.
    pub fn around(self, middle: Point) -> Self {
        let way = self.at - middle;
        let distance = hypot(way.x, way.y);
        if distance >= 0.5 {
            return self;
        }
        let away = if distance > 1e-6 {
            way * (1.0 / distance)
        } else {
            // To the right.
            Point::new(-self.way.1, self.way.0)
        };
        let share = 1.0 - 2.0 * distance;
        let moved = distance + DETOUR * share * share;
        // How much longer steps get away from the middle, and across.
        let outward = 1.0 - 4.0 * DETOUR * share;
        let across = moved / distance.max(1e-6);
        let ahead = Point::new(cos(self.facing), sin(self.facing));
        let out = ahead.x * away.x + ahead.y * away.y;
        let side = ahead.y * away.x - ahead.x * away.y;
        let before = atan2(side, out);
        let after = atan2(side * across, out * outward);
        Self {
            at: middle + away * moved,
            facing: self.facing + turned_by(before, after),
            ..self
        }
    }

    /// Where a vehicle gets that drives at most some way toward this place. On the way
    /// there, it looks where it goes.
    pub fn within(self, from: Self, reach: f64) -> Self {
        let way = self.at - from.at;
        let distance = hypot(way.x, way.y);
        if distance <= reach || distance > LONGEST {
            return self;
        }
        Self {
            at: from.at + way * (reach / distance),
            way: (way.x / distance, way.y / distance),
            facing: atan2(way.y, way.x),
        }
    }

    pub fn angle(self, turn: usize) -> usize {
        let share = self.facing / TAU + turn as f64 / 4.0;
        let count = VEHICLE_ANGLES as f64;
        (share * count).round().rem_euclid(count) as usize % VEHICLE_ANGLES
    }

    /// Finds places on the model of the vehicle: ahead of its middle, to its right and up.
    fn on(self, lay: Lay) -> impl Fn([f64; 3]) -> Point {
        let (sin, cos) = (sin(self.facing), cos(self.facing));
        move |place| {
            let [ahead, right, up] = place.map(|it| it * VEHICLE);
            let at = self.at + Point::new(cos * ahead - sin * right, sin * ahead + cos * right);
            lay.logical(at) - Point::new(0.0, up * RISE)
        }
    }
}

/// The way of a vehicle during a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ride {
    from: Spot,
    to: Spot,
    pace: Pace,
}

impl Ride {
    pub fn standing(to: Spot) -> Self {
        Self {
            from: to,
            to,
            pace: Pace::Steady,
        }
    }

    pub fn next(from: Spot, to: Spot, pace: Pace) -> Self {
        let way = to.at - from.at;
        if hypot(way.x, way.y) > LONGEST {
            return Self::standing(to);
        }
        let turn = turned_by(from.facing, to.facing).clamp(-TURN, TURN);
        Self {
            from,
            to: Spot {
                facing: from.facing + turn,
                ..to
            },
            pace,
        }
    }

    pub fn is_moving(self) -> bool {
        self.from != self.to
    }

    pub fn goes_on(self) -> bool {
        self.from.at != self.to.at
    }

    /// Where it is after a share of the tick, on a curve that starts and ends along the
    /// streets.
    pub fn at(self, phase: f64) -> Spot {
        let Self { from, to, pace } = self;
        if phase >= 1.0 || from == to {
            return to;
        }
        let t = pace.way(phase);
        let way = to.at - from.at;
        let distance = hypot(way.x, way.y);
        let along = |way: Way| Point::new(way.0, way.1) * distance;
        let (start, end) = (along(from.way), along(to.way));
        let (t2, t3) = (t * t, t * t * t);
        let at = from.at * (2.0 * t3 - 3.0 * t2 + 1.0)
            + start * (t3 - 2.0 * t2 + t)
            + to.at * (3.0 * t2 - 2.0 * t3)
            + end * (t3 - t2);
        Spot {
            at,
            way: if t < 0.5 { from.way } else { to.way },
            facing: from.facing + turned_by(from.facing, to.facing) * phase,
        }
    }
}

/// The light of a vehicle on the street before it and behind it.
pub fn headlights(spot: Spot, picture: Picture, lay: Lay) -> [Glow; 2] {
    let (rear, on) = (rear(picture), spot.on(lay));
    let glow = |ahead: f64, long: f64, wide: f64, color: u32, strength: f64| {
        let at = on([ahead, 0.0, 0.0]);
        let reach = [[ahead + long, 0.0, 0.0], [ahead, wide, 0.0]];
        Glow {
            at,
            reach: reach.map(|it| on(it) - at),
            color,
            strength,
        }
    };
    [
        glow(rear + 0.3, 0.42, 0.2, 0xff_e2b0, 0.4),
        glow(-rear - 0.03, 0.13, 0.13, 0xff_3020, 0.35),
    ]
}

pub fn brake_lights(spot: Spot, picture: Picture, lay: Lay, drawing: &mut Drawing) {
    // The lamps are hidden behind the vehicle if it comes closer.
    let on = spot.on(lay);
    let (behind, front) = (-rear(picture), on([1.0, 0.0, 0.0]));
    if front.y > lay.logical(spot.at).y + 6.0 {
        return;
    }
    for side in [-0.062, 0.062] {
        let at = on([behind, side, 0.05]);
        drawing.fill(Outline::circle(at, 1.4), see_through(0xff_321e, 0.35));
        drawing.fill(Outline::circle(at, 0.6), solid(0xff_5b42));
    }
}

/// The lights on the roof of a vehicle on duty.
pub fn beacon(
    (beacon, frame): (Beacon, Option<u32>),
    spot: Spot,
    picture: Picture,
    lay: Lay,
    drawing: &mut Drawing,
) {
    let model = match picture.sheet {
        Sheet::Fleet => FLEET[picture.slot / VEHICLE_ANGLES].1,
        _ => return,
    };
    let (ahead, side, up) = match model {
        Model::FireEngine => (0.22, 0.04, 0.18),
        Model::Police => (-0.03, 0.03, 0.17),
        Model::Ambulance => (0.09, 0.036, 0.212),
        _ => (0.2, 0.028, 0.186),
    };
    let on = spot.on(lay);
    for (lobe, side) in beacon.lobes(frame).into_iter().zip([-side, side]) {
        let at = on([ahead, side, up]);
        for (radius, share) in [(4.0, 0.22), (2.0, 0.4), (0.8, 1.0)] {
            let paint = see_through(lobe.color, lobe.opacity * share);
            drawing.fill(Outline::circle(at, radius), paint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EAST: Way = (1.0, 0.0);
    const SOUTH: Way = (0.0, 1.0);

    fn spot(x: f64, y: f64, way: Way) -> Spot {
        Spot::in_lane(Point::new(x, y), way, Some(RoadKind::Local), false)
    }

    #[test]
    fn everyone_drives_on_the_right() {
        assert_eq!(spot(3.0, 4.0, EAST).at, Point::new(3.0, 4.125));
        assert_eq!(spot(3.0, 4.0, (-1.0, 0.0)).at, Point::new(3.0, 3.875));
        assert_eq!(spot(3.0, 4.0, SOUTH).at, Point::new(2.875, 4.0));
    }

    #[test]
    fn avenues_have_two_lanes_each_way() {
        let at = |is_outer| {
            let road = Some(RoadKind::Arterial);
            Spot::in_lane(Point::new(3.0, 4.0), EAST, road, is_outer)
                .at
                .y
        };
        assert!(4.0 < at(false) && at(false) + 0.15 < at(true) && at(true) < 4.38);
    }

    #[test]
    fn straight_ways_stay_straight() {
        let ride = Ride::next(spot(1.0, 1.0, EAST), spot(1.4, 1.0, EAST), Pace::Steady);
        let middle = ride.at(0.5);
        assert!((middle.at.x - 1.2).abs() < 1e-9);
        assert!((middle.at.y - 1.125).abs() < 1e-9);
        assert_eq!(middle.angle(0), 0);
        assert_eq!(middle.angle(1), 4);
    }

    #[test]
    fn turns_are_smooth_and_end_along_the_new_street() {
        let mut from = spot(1.8, 2.0, EAST);
        let mut angles = Vec::new();
        for step in 1..=4 {
            let to = spot(2.0, 2.0 + f64::from(step) * 0.2, SOUTH);
            let ride = Ride::next(from, to, Pace::Steady);
            let mut last = from;
            for picture in 1..=6 {
                let now = ride.at(f64::from(picture) / 6.0);
                let (way, turn) = (now.at - last.at, turned_by(last.facing, now.facing));
                assert!(hypot(way.x, way.y) < 0.12);
                assert!(turn.abs() < 0.2);
                angles.push(now.angle(0));
                last = now;
            }
            from = last;
        }
        assert!(angles.windows(2).all(|it| it[0] <= it[1]));
        assert_eq!(angles.last(), Some(&4));
        assert_eq!(from.at, spot(2.0, 2.8, SOUTH).at);
    }

    #[test]
    fn vehicles_go_around_the_island_of_a_roundabout() {
        let middle = Point::new(2.0, 2.0);
        let from = |spot: Spot| hypot(spot.at.x - 2.0, spot.at.y - 2.0);
        let along = |step: i32| 2.0 + f64::from(step) * 0.2;
        // Straight on, to the left and to the right.
        let north = (0.0, -1.0);
        for turned in [None, Some(north), Some(SOUTH)] {
            let stop = |step: i32| match turned {
                Some(way) if step > 0 => spot(2.0, 2.0 + way.1 * (along(step) - 2.0), way),
                _ => spot(along(step), 2.0, EAST),
            };
            let mut last = stop(-4);
            let mut shown = last.around(middle);
            assert_eq!(shown, last);
            for step in -3..=4 {
                let ride = Ride::next(last, stop(step), Pace::Steady);
                for picture in 1..=6 {
                    last = ride.at(f64::from(picture) / 6.0);
                    let next = last.around(middle);
                    let way = next.at - shown.at;
                    assert!(from(next) > 0.23, "{turned:?} {step} {}", from(next));
                    assert!(hypot(way.x, way.y) < 0.18, "{turned:?} {step} {way:?}");
                    let turn = turned_by(shown.facing, next.facing);
                    assert!(turn.abs() < 0.6, "{turned:?} {step} {turn}");
                    // Against the clock, as all drive on the right.
                    if turned != Some(SOUTH) && from(next) < 0.4 {
                        assert!(next.at.x + next.at.y > 3.7, "{turned:?} {:?}", next.at);
                    }
                    shown = next;
                }
            }
            assert_eq!(shown, last);
        }
        let exact = Spot {
            at: middle,
            ..spot(2.0, 2.0, EAST)
        };
        assert!(from(exact.around(middle)) > 0.2);
    }

    #[test]
    fn long_ways_take_some_ticks() {
        let goal = spot(2.0, 3.0, EAST);
        let mut at = spot(2.0, 2.0, EAST);
        for _ in 0..2 {
            let next = goal.within(at, 0.4);
            assert!((next.at.y - at.at.y - 0.4).abs() < 1e-9);
            assert!((next.facing - PI / 2.0).abs() < 1e-9);
            at = next;
        }
        assert_eq!(goal.within(at, 0.4), goal);
        let far = spot(9.0, 3.0, EAST);
        assert_eq!(far.within(at, 0.4), far);
    }

    #[test]
    fn nobody_flies_across_the_map() {
        let to = spot(9.0, 1.0, EAST);
        let ride = Ride::next(spot(1.0, 1.0, EAST), to, Pace::Steady);
        assert!(!ride.is_moving());
        assert_eq!(ride.at(0.0), to);
    }
}
