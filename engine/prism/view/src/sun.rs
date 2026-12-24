//! The light at some hour, and where its shadows fall.

use std::f32::consts::PI;

use glam::{Mat4, Vec3, Vec4};

use crate::camera::{Eye, looking};

/// Maps of shadows, each for a wider part of the ground.
pub const SHADOWS: usize = 3;
/// How many pixels each is wide.
pub const SHADOW_SIZE: u32 = 2048;
/// How far the light comes from, in cells.
const FAR: f32 = 160.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// The way to the sun, or to the moon at night.
    pub way: Vec3,
    pub color: Vec3,
    /// From straight above and from the horizon.
    pub sky: Vec3,
    pub horizon: Vec3,
    /// How much windows and lamps shine, from 0 to 1.
    pub night: f32,
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let at = ((at - from) / (to - from)).clamp(0.0, 1.0);
    at * at * (3.0 - 2.0 * at)
}

impl Light {
    pub fn at(hour: f32) -> Self {
        let angle = (hour - 6.0) / 12.0 * PI;
        let height = angle.sin();
        let day = smooth(-0.05, 0.3, height);
        let night = 1.0 - smooth(-0.12, 0.12, height);
        let dusk = (1.0 - day - night).max(0.0);
        let gold = 1.0 - smooth(0.1, 0.6, height);
        let blue = Vec3::new(0.52, 0.65, 0.82).lerp(Vec3::new(0.95, 0.55, 0.3), gold * 0.75);
        Self {
            // From the east in the morning, over the south, to the west.
            way: Vec3::new(angle.cos() * 0.85, -0.5, height.abs().max(0.12)).normalize(),
            color: Vec3::new(3.1, 2.85 - gold, 2.5 - gold * 1.75) * day
                + Vec3::new(0.11, 0.15, 0.24) * night,
            sky: Vec3::new(0.24, 0.38, 0.68) * day
                + Vec3::new(0.02, 0.03, 0.06) * night
                + Vec3::new(0.12, 0.1, 0.16) * dusk,
            horizon: blue * day
                + Vec3::new(0.03, 0.045, 0.08) * night
                + Vec3::new(0.6, 0.3, 0.2) * dusk,
            night,
        }
    }

    /// From places on the map to those on each map of shadows.
    pub fn shadows(&self, eye: &Eye) -> [Mat4; SHADOWS] {
        let away = eye.distance;
        let sizes = [
            (away * 0.55).max(1.5),
            (away * 1.7).max(6.0),
            (away * 5.0).clamp(30.0, 260.0),
        ];
        let forward = -self.way;
        let right = forward.cross(Vec3::Z).normalize();
        let turn = looking(Vec3::ZERO, forward, right, right.cross(forward));
        sizes.map(|size| {
            let middle = turn.transform_point3(eye.at + eye.forward * away.min(size));
            // Whole pixels, or edges of shadows would crawl while the camera moves.
            let pixel = 2.0 * size / SHADOW_SIZE as f32;
            let on_pixel = |it: f32| (it / pixel).floor() * pixel;
            let (x, y) = (on_pixel(middle.x), on_pixel(middle.y));
            let deep = 0.5 / FAR;
            let project = Mat4::from_cols(
                Vec4::new(1.0 / size, 0.0, 0.0, 0.0),
                Vec4::new(0.0, 1.0 / size, 0.0, 0.0),
                Vec4::new(0.0, 0.0, -deep, 0.0),
                Vec4::new(-x / size, -y / size, 0.5 + middle.z * deep, 1.0),
            );
            project * turn
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use crate::land::tests_land;
    use crate::on_ground;

    #[test]
    fn the_sun_goes_from_east_over_south_to_west() {
        let [morning, noon, evening] = [8.0, 12.0, 17.0].map(|it| Light::at(it).way);
        assert!(morning.x > 0.3 && evening.x < -0.3);
        assert!(noon.x.abs() < 0.01 && noon.y < 0.0 && noon.z > morning.z);
        assert_eq!(Light::at(12.0).night, 0.0);
        assert_eq!(Light::at(0.0).night, 1.0);
        let steps = (0..=2400).map(|it| Light::at(it as f32 / 100.0));
        let steps: Vec<_> = steps.collect();
        assert!(
            steps
                .windows(2)
                .all(|it| (it[0].color - it[1].color).length() < 0.1)
        );
    }

    #[test]
    fn what_the_camera_looks_at_is_on_every_map_of_shadows() {
        let land = tests_land(60, 60);
        for hour in [6.2, 9.0, 12.0, 17.8, 23.0] {
            for distance in [0.5, 4.0, 30.0] {
                let camera = Camera::over(on_ground(30.0, 30.0), distance);
                let eye = camera.eye(&land, 1.6);
                let focus = eye.at + eye.forward * eye.distance;
                for matrix in Light::at(hour).shadows(&eye) {
                    let there = matrix.project_point3(focus);
                    assert!(there.x.abs() < 1.0 && there.y.abs() < 1.0, "{there}");
                    assert!((0.0..1.0).contains(&there.z), "{there}");
                    // Nearer to the sun is nearer to 0.
                    let above = matrix.project_point3(focus + Light::at(hour).way);
                    assert!(above.z < there.z);
                }
            }
        }
    }
}
