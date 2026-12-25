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
    /// The way to the sun, or to the moon at night. Its light and shadows come from there.
    pub way: Vec3,
    /// The way to the sun, also while it is below the horizon.
    pub sun: Vec3,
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
        // The sky stays bright for a while after the sun has gone.
        let dark = 1.0 - smooth(-0.35, 0.05, height);
        let dusk = (1.0 - day - dark).max(0.0);
        // The moon rises when the sun sets, on the other side.
        let side = if height < 0.0 { -1.0 } else { 1.0 };
        let way = |up: f32| Vec3::new(angle.cos() * 0.85, -0.5, up);
        // Neither shines at the horizon, where one takes over from the other.
        let [sunlight, moonlight] = [height, -height].map(|it| smooth(0.0, 0.3, it));
        let gold = 1.0 - smooth(0.1, 0.6, height);
        let blue = Vec3::new(0.52, 0.65, 0.82).lerp(Vec3::new(0.95, 0.55, 0.3), gold * 0.75);
        Self {
            // From the east in the morning, over the south, to the west.
            way: (way(height.abs().max(0.12)) * Vec3::new(side, 1.0, 1.0)).normalize(),
            sun: way(if height < 0.0 {
                height
            } else {
                height.max(0.12 * sunlight)
            })
            .normalize(),
            color: Vec3::new(3.1, 2.85 - gold, 2.5 - gold * 1.75) * sunlight
                + Vec3::new(0.17, 0.23, 0.36) * moonlight,
            sky: Vec3::new(0.24, 0.38, 0.68) * day
                + Vec3::new(0.03, 0.043, 0.085) * dark
                + Vec3::new(0.27, 0.25, 0.38) * dusk,
            horizon: blue * day
                + Vec3::new(0.035, 0.052, 0.095) * dark
                + Vec3::new(0.36, 0.27, 0.32) * dusk,
            night: 1.0 - smooth(-0.12, 0.12, height),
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
    fn the_moon_takes_over_while_neither_gives_light() {
        // Shadows turn around at once, which must not be seen.
        for hour in [6.0, 18.0] {
            assert!(Light::at(hour).color.max_element() < 0.01);
        }
        let [evening, morning] = [20.0, 4.0].map(Light::at);
        assert!(evening.way.x > 0.3 && morning.way.x < -0.3);
        for light in [evening, morning] {
            assert!(light.way.z > 0.1 && light.sun.z < 0.0);
            assert!(light.color.length() > 0.1);
        }
        let noon = Light::at(12.0);
        assert_eq!(noon.sun, noon.way);
    }

    #[test]
    fn evenings_grow_dark_slowly() {
        let brightness = |hour| Light::at(hour).sky.element_sum();
        let evening: Vec<_> = (170..=200).map(|it| brightness(it as f32 / 10.0)).collect();
        assert!(evening.windows(2).all(|it| it[1] <= it[0] + 0.005));
        assert!(brightness(18.6) > 1.5 * brightness(21.0));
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
