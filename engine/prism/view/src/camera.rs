//! A camera that goes from the whole map down to a street.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_6, PI, TAU};

use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::land::Land;

/// The lowest view, 12 degrees above the ground.
pub const LOWEST: f32 = 12.0 * TAU / 360.0;
/// How near and how far it goes, in cells.
const NEAREST: f32 = 0.35;
/// How far the eye stays above the ground, which is 2 meters.
const CLEAR: f32 = 2.0 / 30.0;
/// The same as a share of the distance, so that no slope fills a picture of the whole map.
const CLEAR_SHARE: f32 = 0.05;
/// Half of what it sees from the top to the bottom.
const HALF_ANGLE: f32 = 23.0 * TAU / 360.0;

/// Where it looks and from where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// What is in the middle of the picture.
    focus: Vec2,
    distance: f32,
    /// Counterclockwise from a look to the north.
    turn: f32,
    /// Above the ground, up to a look straight down.
    tilt: f32,
}

/// A camera at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub at: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// How far it sees to the right and up, one ahead.
    pub reach: Vec2,
    /// How far what it looks at is away.
    pub distance: f32,
}

fn farthest(land: &Land) -> f32 {
    1.6 * land.size().0.max(land.size().1) as f32
}

impl Camera {
    /// Looks from the side and as steeply as the flat map does.
    pub fn over(focus: Vec2, distance: f32) -> Self {
        Self {
            focus,
            distance: distance.max(NEAREST),
            turn: FRAC_PI_4,
            tilt: FRAC_PI_6,
        }
    }

    pub fn focus(&self) -> Vec2 {
        self.focus
    }

    pub fn distance(&self) -> f32 {
        self.distance
    }

    pub fn turn(&self) -> f32 {
        self.turn
    }

    pub fn tilt(&self) -> f32 {
        self.tilt
    }

    pub fn look_at(&mut self, focus: Vec2, land: &Land) {
        self.focus = land.nearest(focus);
    }

    pub fn turn_by(&mut self, by: f32) {
        self.turn = (self.turn + by).rem_euclid(TAU);
    }

    pub fn tilt_by(&mut self, by: f32) {
        self.tilt = (self.tilt + by).clamp(LOWEST, FRAC_PI_2);
    }

    /// Goes to the right and ahead, by shares of the distance.
    pub fn go(&mut self, right: f32, ahead: f32, land: &Land) {
        let (sin, cos) = self.turn.sin_cos();
        let way = Vec2::new(cos, sin) * right + Vec2::new(-sin, cos) * ahead;
        self.look_at(self.focus + way * self.distance, land);
    }

    /// On the way to another camera, which is reached at a `share` of 1. Turns the shorter way.
    pub fn toward(self, other: Self, share: f32) -> Self {
        if share >= 1.0 {
            return other;
        }
        let share = share.max(0.0);
        let share = share * share * (3.0 - 2.0 * share);
        let turn = (other.turn - self.turn + PI).rem_euclid(TAU) - PI;
        Self {
            focus: self.focus.lerp(other.focus, share),
            distance: self.distance * (other.distance / self.distance).powf(share),
            turn: (self.turn + turn * share).rem_euclid(TAU),
            tilt: self.tilt + (other.tilt - self.tilt) * share,
        }
    }

    /// How many quarters it is turned from where it starts, from 0 to 3.
    pub fn quarter(&self) -> usize {
        ((self.turn - FRAC_PI_4) / FRAC_PI_2)
            .round()
            .rem_euclid(4.0) as usize
    }

    /// Looks from one of the four sides of the flat map.
    pub fn turn_to(&mut self, quarter: usize) {
        self.turn = FRAC_PI_4 + (quarter % 4) as f32 * FRAC_PI_2;
    }

    /// Goes to a distance, as far as that is allowed.
    pub fn go_to(&mut self, distance: f32, land: &Land) {
        self.distance = distance.clamp(NEAREST, farthest(land));
    }

    /// The eye for a picture that is `aspect` times as wide as high.
    pub fn eye(&self, land: &Land, aspect: f32) -> Eye {
        let ((sin, cos), (high, level)) = (self.turn.sin_cos(), self.tilt.sin_cos());
        let focus = self.focus.extend(land.height(self.focus));
        let mut at = focus + Vec3::new(sin * level, -cos * level, high) * self.distance;
        let clear = CLEAR.max(self.distance * CLEAR_SHARE);
        at.z = at.z.max(land.height(at.truncate()) + clear);
        let forward = (focus - at).normalize();
        let right = Vec3::new(cos, sin, 0.0);
        let half = HALF_ANGLE.tan();
        Eye {
            at,
            forward,
            right,
            up: right.cross(forward),
            reach: Vec2::new(half * aspect, half),
            distance: self.distance,
        }
    }

    /// Nearer for factors below 1. What is at `pointer` stays there.
    pub fn zoom(&mut self, factor: f32, pointer: Vec2, aspect: f32, land: &Land) {
        let before = self.eye(land, aspect);
        let held = land.hit(before.at, before.ray(pointer));
        self.distance = (self.distance * factor).clamp(NEAREST, farthest(land));
        if let Some(held) = held {
            self.hold(held, pointer, aspect, land);
        }
    }

    /// Moves so that what was at one place of the picture comes to another one.
    pub fn drag(&mut self, from: Vec2, to: Vec2, aspect: f32, land: &Land) {
        let eye = self.eye(land, aspect);
        if let Some(held) = land.hit(eye.at, eye.ray(from)) {
            self.hold(held, to, aspect, land);
        }
    }

    fn hold(&mut self, held: Vec3, pointer: Vec2, aspect: f32, land: &Land) {
        // The eye rises and falls with the ground below the middle, so one step is not enough.
        for _ in 0..12 {
            let eye = self.eye(land, aspect);
            let way = eye.ray(pointer);
            // Near the horizon, a small move would lead across the whole map.
            if way.z > -0.02 {
                return;
            }
            let there = eye.at + way * ((held.z - eye.at.z) / way.z);
            let off = (held - there).truncate();
            if off.length() < 1e-4 * self.distance {
                return;
            }
            self.look_at(self.focus + off.clamp_length_max(self.distance * 2.0), land);
        }
    }
}

impl Eye {
    /// The way to a place in the picture, from -1 on the left and at the bottom to 1.
    pub fn ray(&self, at: Vec2) -> Vec3 {
        let aside = self.right * (at.x * self.reach.x) + self.up * (at.y * self.reach.y);
        (self.forward + aside).normalize()
    }

    /// The nearest that is drawn. Depths are exact enough far away without a larger one, which
    /// would cut mountains open.
    pub fn near(&self) -> f32 {
        0.01
    }

    /// From places on the map to those in the picture. Near is 1, and infinitely far is 0.
    pub fn matrix(&self) -> Mat4 {
        let project = Mat4::from_cols(
            Vec4::new(1.0 / self.reach.x, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 1.0 / self.reach.y, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 0.0, -1.0),
            Vec4::new(0.0, 0.0, self.near(), 0.0),
        );
        project * looking(self.at, self.forward, self.right, self.up)
    }

    /// Where a place on the map is in the picture. `None` behind the camera.
    pub fn project(&self, at: Vec3) -> Option<Vec2> {
        let there = self.matrix() * at.extend(1.0);
        (there.w > 0.0).then(|| Vec2::new(there.x, there.y) / there.w)
    }
}

/// Turns the map so that the eye is at 0 and looks down along `z`.
pub fn looking(at: Vec3, forward: Vec3, right: Vec3, up: Vec3) -> Mat4 {
    let axes = Mat4::from_cols(
        right.extend(0.0),
        up.extend(0.0),
        (-forward).extend(0.0),
        Vec4::W,
    );
    axes.transpose() * Mat4::from_translation(-at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::tests_land as land;
    use crate::on_ground;

    const ASPECT: f32 = 1.6;

    #[test]
    fn it_starts_with_the_view_of_the_flat_map() {
        let land = land(30, 20);
        let eye = Camera::over(on_ground(15.0, 10.0), 12.0).eye(&land, ASPECT);
        let on_screen = |column: f64, row: f64| {
            let at = on_ground(column, row);
            eye.project(at.extend(land.height(at)))
                .expect("it is in front")
        };
        let middle = on_screen(15.0, 10.0);
        assert!(middle.length() < 1e-4);
        // There, columns run to the lower right and rows to the lower left.
        let (column, row) = (
            on_screen(16.0, 10.0) - middle,
            on_screen(15.0, 11.0) - middle,
        );
        assert!(column.x > 0.0 && column.y < 0.0, "{column}");
        assert!(row.x < 0.0 && row.y < 0.0, "{row}");
    }

    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let land = land(60, 60);
        for turn in 0..8 {
            for pointer in [(0.0, 0.0), (0.6, -0.5), (-0.7, 0.2)].map(Vec2::from) {
                let mut camera = Camera::over(on_ground(30.0, 30.0), 14.0);
                camera.turn_by(turn as f32 * 0.8);
                camera.tilt_by(0.3);
                let under = |camera: &Camera, pointer| {
                    let eye = camera.eye(&land, ASPECT);
                    land.hit(eye.at, eye.ray(pointer))
                        .expect("it is the ground")
                };
                let before = under(&camera, pointer);
                camera.zoom(0.7, pointer, ASPECT, &land);
                let after = under(&camera, pointer);
                assert!((before - after).length() < 0.05, "{before} {after}");

                let to = pointer * 0.5 + Vec2::new(0.1, 0.1);
                camera.drag(pointer, to, ASPECT, &land);
                let dragged = under(&camera, to);
                assert!((before - dragged).length() < 0.05, "{before} {dragged}");
            }
        }
    }

    #[test]
    fn it_stays_above_the_ground_and_within_its_limits() {
        let land = land(40, 40);
        let mut camera = Camera::over(on_ground(20.0, 20.0), 10.0);
        for step in 0..400 {
            camera.turn_by(0.37);
            camera.tilt_by(if step % 90 < 45 { -0.1 } else { 0.2 });
            camera.go(0.4, 1.3, &land);
            let pointer = Vec2::new(0.3, if step % 3 == 0 { 0.95 } else { -0.4 });
            let factor = if step % 60 < 30 { 0.8 } else { 1.3 };
            camera.zoom(factor, pointer, ASPECT, &land);
            let eye = camera.eye(&land, ASPECT);
            assert!(eye.at.z >= land.height(eye.at.truncate()) + CLEAR - 1e-4);
            assert!((LOWEST..=FRAC_PI_2).contains(&camera.tilt()));
            assert!((NEAREST..=64.0).contains(&camera.distance()));
            assert_eq!(land.nearest(camera.focus()), camera.focus());
            assert!(eye.matrix().is_finite());
        }
    }

    #[test]
    fn nothing_moves_when_the_sky_is_dragged() {
        let land = land(40, 40);
        let mut camera = Camera::over(on_ground(20.0, 20.0), 10.0);
        camera.tilt_by(-1.0);
        let before = camera;
        camera.drag(Vec2::new(0.0, 0.99), Vec2::new(0.2, 0.5), ASPECT, &land);
        assert_eq!(camera, before);
    }

    #[test]
    fn a_place_in_the_picture_is_the_cell_that_is_seen_there() {
        let land = land(40, 40);
        for turn in 0..12 {
            for tilt in [-0.2, 0.2, 0.9] {
                let mut camera = Camera::over(on_ground(20.0, 20.0), 9.0);
                camera.turn_by(turn as f32 * 0.55);
                camera.tilt_by(tilt);
                let eye = camera.eye(&land, ASPECT);
                for (x, y) in (17..24).flat_map(|x| (17..24).map(move |y| (x, y))) {
                    let at = on_ground(x as f64, y as f64);
                    let at = at.extend(land.height(at));
                    let slope = |by: Vec2| {
                        land.height(at.truncate() + by) - land.height(at.truncate() - by)
                    };
                    let normal = Vec3::new(
                        -slope(Vec2::X * 0.1) * 5.0,
                        -slope(Vec2::Y * 0.1) * 5.0,
                        1.0,
                    );
                    // The line would only graze it.
                    if normal.normalize().dot((eye.at - at).normalize()) < 0.15 {
                        continue;
                    }
                    let pointer = eye.project(at).expect("it is in front");
                    let hit = land
                        .hit(eye.at, eye.ray(pointer))
                        .expect("it is the ground");
                    // Or a hill hides it.
                    let is_hidden = (hit - eye.at).length() < (at - eye.at).length() - 0.1;
                    let cell = land.cell_at(hit.truncate());
                    assert!(is_hidden || cell == Some((x, y)), "{x} {y} {cell:?}");
                }
            }
        }
    }

    #[test]
    fn mountains_are_never_cut_open() {
        let city =
            prism_city::city::City::mountain_valley().unwrap_or_else(|it| panic!("{}", it.0));
        let land = Land::of(&city, 1.5);
        for (column, row) in [(60.0, 36.0), (20.0, 12.0), (100.0, 60.0)] {
            for distance in [0.5, 3.0, 12.0, 40.0, 90.0] {
                let mut camera = Camera::over(on_ground(column, row), distance);
                camera.tilt_by(-1.0);
                for _ in 0..24 {
                    camera.turn_by(TAU / 24.0);
                    let eye = camera.eye(&land, ASPECT);
                    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                        let aside = eye.right * (x * eye.reach.x) + eye.up * (y * eye.reach.y);
                        let corner = eye.at + (eye.forward + aside) * eye.near();
                        let ground = land.height(corner.truncate());
                        assert!(corner.z > ground, "{camera:?} {corner} {ground}");
                    }
                }
            }
        }
    }

    #[test]
    fn quarters_turn_the_map_as_on_the_flat_one() {
        let land = land(30, 20);
        let mut camera = Camera::over(on_ground(15.0, 10.0), 12.0);
        for quarter in 0..4 {
            camera.turn_to(quarter);
            assert_eq!(camera.quarter(), quarter);
            let eye = camera.eye(&land, ASPECT);
            let seen = |x: f64, y: f64| {
                let at = on_ground(15.0 + x, 10.0 + y);
                eye.project(at.extend(land.height(at))).expect("in front")
            };
            // Clockwise: what ran to the lower right runs to the lower left next.
            let east = seen(1.0, 0.0) - seen(0.0, 0.0);
            let signs = [(1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)][quarter];
            assert!(
                east.x * signs.0 > 0.0 && east.y * signs.1 > 0.0,
                "{quarter} {east}"
            );
        }
    }

    #[test]
    fn flights_end_where_they_should_and_turn_the_shorter_way() {
        let land = land(30, 20);
        let from = Camera::over(on_ground(5.0, 5.0), 10.0);
        let mut to = from;
        to.turn_by(-1.0);
        to.go(1.0, 0.5, &land);
        assert_eq!(from.toward(to, 1.0), to);
        assert!((from.toward(to, 0.0).focus() - from.focus()).length() < 1e-5);
        let half = from.toward(to, 0.5).turn();
        assert!((half - (FRAC_PI_4 - 0.5)).abs() < 1e-4, "{half}");
    }
}
